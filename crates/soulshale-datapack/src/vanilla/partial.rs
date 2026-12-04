//! Downloads one entry of a zip file on a web server with HTTP range requests: the end of the
//! file (its central directory), then only the bytes of that entry. Mojang's server jar is a
//! bundler whose inner server jar, the part with the data pack, is a third of its size.

use std::fmt::Write as _;
use std::io::{Read, Seek, SeekFrom};

use sha2::{Digest, Sha256};

use crate::Error;

/// Bytes fetched from the end of the file: the end record (at most 64 KiB of comment) and the
/// central directory of a jar with a few hundred entries.
const TAIL: u64 = 128 * 1024;
/// Size of a local file header without its name and extra field.
const LOCAL_HEADER: u64 = 30;
/// The largest extra field of a local header.
const MAX_EXTRA: u64 = 0xFFFF;

/// The uncompressed entry `name` of the zip file at `url`, checked against `sha256`.
pub(super) fn download_entry(url: &str, name: &str, sha256: &str) -> Result<Vec<u8>, Error> {
    let fail = |e: String| Error::Download(format!("{url}: {e}"));
    let tail = get_range(url, &format!("bytes=-{TAIL}"))?;
    let (offset, compressed) = find_entry(&tail.bytes, tail.start, name)
        .ok_or_else(|| fail(format!("{name} not found in the central directory")))?;
    let end = offset
        .saturating_add(LOCAL_HEADER + name.len() as u64 + MAX_EXTRA)
        .saturating_add(compressed)
        .min(tail.total);
    let body = get_range(url, &format!("bytes={offset}-{}", end.saturating_sub(1)))?;
    let total = tail.total;
    let file = Ranges {
        len: total,
        parts: vec![(body.start, body.bytes), (tail.start, tail.bytes)],
        pos: 0,
    };
    let jar_err = |e: zip::result::ZipError| fail(e.to_string());
    let mut zip = zip::ZipArchive::new(file).map_err(jar_err)?;
    let mut entry = zip.by_name(name).map_err(jar_err)?;
    let mut bytes = Vec::with_capacity(usize::try_from(entry.size()).unwrap_or(0));
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| fail(format!("{name}: {e}")))?;
    let actual = Sha256::digest(&bytes)
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
    if actual != sha256 {
        return Err(fail(format!(
            "{name}: SHA-256 is {actual}, expected {sha256}"
        )));
    }
    Ok(bytes)
}

/// Bytes of a file on a web server.
struct Range {
    /// Where they start in the file.
    start: u64,
    bytes: Vec<u8>,
    /// The size of the whole file.
    total: u64,
}

#[cfg(feature = "fetch")]
fn get_range(url: &str, range: &str) -> Result<Range, Error> {
    let fail = |e: String| Error::Download(format!("{url} ({range}): {e}"));
    let response = ureq::get(url)
        .header("Range", range)
        .call()
        .map_err(|e| fail(e.to_string()))?;
    if response.status() != 206 {
        return Err(fail(format!(
            "no range support (status {})",
            response.status()
        )));
    }
    // `bytes <first>-<last>/<total>`
    let content_range = response
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| fail("no Content-Range".into()))?;
    let (start, total) = content_range
        .strip_prefix("bytes ")
        .and_then(|r| r.split_once('/'))
        .and_then(|(span, total)| {
            let (first, _) = span.split_once('-')?;
            Some((first.parse::<u64>().ok()?, total.parse::<u64>().ok()?))
        })
        .ok_or_else(|| fail(format!("bad Content-Range {content_range:?}")))?;
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| fail(e.to_string()))?;
    Ok(Range {
        start,
        bytes,
        total,
    })
}

#[cfg(not(feature = "fetch"))]
fn get_range(url: &str, _range: &str) -> Result<Range, Error> {
    Err(Error::Download(format!(
        "built without the `fetch` feature; download {url} and pass it as a local jar"
    )))
}

/// The offset of the local header and the compressed size of the entry `name`, from the
/// central directory in `tail` (the end of the file from `tail_start` on). `None` if the
/// central directory is not all in `tail`, the entry is missing or needs ZIP64.
fn find_entry(tail: &[u8], tail_start: u64, name: &str) -> Option<(u64, u64)> {
    let u16_at = |b: &[u8], i: usize| -> Option<usize> {
        Some(usize::from(u16::from_le_bytes(
            b.get(i..i + 2)?.try_into().ok()?,
        )))
    };
    let u32_at = |b: &[u8], i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
    };
    // The end of central directory record: 22 bytes and a comment.
    let eocd = (0..=tail.len().checked_sub(22)?)
        .rev()
        .find(|&i| tail.get(i..i + 4) == Some(b"PK\x05\x06".as_slice()))?;
    let directory_size = usize::try_from(u32_at(tail, eocd + 12)?).ok()?;
    let directory = u64::from(u32_at(tail, eocd + 16)?);
    let mut at = usize::try_from(directory.checked_sub(tail_start)?).ok()?;
    let directory_end = at.checked_add(directory_size)?.min(eocd);
    while at < directory_end {
        if tail.get(at..at + 4) != Some(b"PK\x01\x02".as_slice()) {
            return None;
        }
        let compressed = u32_at(tail, at + 20)?;
        let name_len = u16_at(tail, at + 28)?;
        let extra_len = u16_at(tail, at + 30)?;
        let comment_len = u16_at(tail, at + 32)?;
        let offset = u32_at(tail, at + 42)?;
        if tail.get(at + 46..at + 46 + name_len)? == name.as_bytes() {
            return (compressed != u32::MAX && offset != u32::MAX)
                .then_some((u64::from(offset), u64::from(compressed)));
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    None
}

/// A file of which only some ranges are in memory; reading elsewhere fails.
struct Ranges {
    len: u64,
    /// The ranges: their start in the file and their bytes.
    parts: Vec<(u64, Vec<u8>)>,
    pos: u64,
}

impl Read for Ranges {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let pos = self.pos;
        let part = self.parts.iter().find_map(|(start, bytes)| {
            let from = usize::try_from(pos.checked_sub(*start)?).ok()?;
            bytes.get(from..).filter(|rest| !rest.is_empty())
        });
        let Some(rest) = part else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                format!("byte {pos} of the file was not downloaded"),
            ));
        };
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for Ranges {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(pos) => Some(pos),
            SeekFrom::End(delta) => self.len.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        let Some(pos) = pos else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "seek before the start of the file",
            ));
        };
        self.pos = pos;
        Ok(pos)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    #[test]
    fn reads_an_entry_from_the_downloaded_ranges_only() {
        let mut jar = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, len) in [("a.txt", 5000), ("inner.jar", 70_000), ("z.txt", 3000)] {
            jar.start_file(name, options).expect("start entry");
            let data: Vec<u8> = (0..len)
                .map(|i: u32| u8::try_from(i * 7 % 251).unwrap_or(0))
                .collect();
            jar.write_all(&data).expect("write entry");
        }
        let file = jar.finish().expect("finish jar").into_inner();
        let total = file.len() as u64;
        let tail_start = total.saturating_sub(400);
        let at = |pos: u64| usize::try_from(pos).expect("test jar fits in memory");
        let tail = file[at(tail_start)..].to_vec();
        let (offset, compressed) = find_entry(&tail, tail_start, "inner.jar").expect("entry");
        let end = (offset + LOCAL_HEADER + 9 + MAX_EXTRA + compressed).min(total);
        let ranges = Ranges {
            len: total,
            parts: vec![
                (offset, file[at(offset)..at(end)].to_vec()),
                (tail_start, tail),
            ],
            pos: 0,
        };
        let mut zip = zip::ZipArchive::new(ranges).expect("open from ranges");
        let mut bytes = Vec::new();
        zip.by_name("inner.jar")
            .expect("inner entry")
            .read_to_end(&mut bytes)
            .expect("read inner entry");
        let expected: Vec<u8> = (0..70_000u32)
            .map(|i| u8::try_from(i * 7 % 251).unwrap_or(0))
            .collect();
        assert_eq!(bytes, expected);
        assert!(
            zip.by_name("a.txt")
                .and_then(|mut e| {
                    let mut b = Vec::new();
                    e.read_to_end(&mut b).map_err(Into::into)
                })
                .is_err()
        );
    }
}
