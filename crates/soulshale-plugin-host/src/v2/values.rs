//! Persistent data values ([`soulshale_abi::v2::DataValue`]) of entities, items and blocks, as
//! Paper stores them: NBT tags under namespaced keys.

use soulshale_abi::v2::{data_limits, data_type as t};
use soulshale_nbt::Tag;

/// The full key of a plugin's persistent data key: `namespace:path` as given, or `namespace`
/// (the plugin's id) as its namespace. `None` for keys that are no resource location or too
/// long.
pub fn data_key(namespace: &str, key: &str) -> Option<String> {
    let (namespace, path) = key.split_once(':').unwrap_or((namespace, key));
    let valid = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'-' | b'.')
                    || (slash && b == b'/')
            })
    };
    let full = format!("{namespace}:{path}");
    (valid(namespace, false) && valid(path, true) && full.len() <= data_limits::MAX_KEY as usize)
        .then_some(full)
}

/// A persistent data value from its type ([`t`]) and bytes (little-endian numbers, UTF-8
/// strings, lists and compounds as SNBT).
pub fn data_tag(kind: u32, bytes: &[u8]) -> Option<Tag> {
    fn array<const N: usize, T>(bytes: &[u8], f: fn([u8; N]) -> T) -> Option<Vec<T>> {
        let (chunks, rest) = bytes.as_chunks::<N>();
        rest.is_empty()
            .then(|| chunks.iter().map(|c| f(*c)).collect())
    }
    Some(match kind {
        t::BYTE => Tag::Byte(i8::from_le_bytes(bytes.try_into().ok()?)),
        t::SHORT => Tag::Short(i16::from_le_bytes(bytes.try_into().ok()?)),
        t::INT => Tag::Int(i32::from_le_bytes(bytes.try_into().ok()?)),
        t::LONG => Tag::Long(i64::from_le_bytes(bytes.try_into().ok()?)),
        t::FLOAT => Tag::Float(f32::from_le_bytes(bytes.try_into().ok()?)),
        t::DOUBLE => Tag::Double(f64::from_le_bytes(bytes.try_into().ok()?)),
        t::BYTE_ARRAY => Tag::ByteArray(array(bytes, i8::from_le_bytes)?),
        t::STRING => Tag::String(std::str::from_utf8(bytes).ok()?.to_owned()),
        t::INT_ARRAY => Tag::IntArray(array(bytes, i32::from_le_bytes)?),
        t::LONG_ARRAY => Tag::LongArray(array(bytes, i64::from_le_bytes)?),
        t::LIST | t::COMPOUND => {
            let tag = soulshale_nbt::snbt::parse(std::str::from_utf8(bytes).ok()?).ok()?;
            match (&tag, kind) {
                (Tag::List(_), t::LIST) | (Tag::Compound(_), t::COMPOUND) => tag,
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// The type ([`t`]) and bytes of a persistent data value.
pub fn tag_data(tag: &Tag) -> Option<(u32, Vec<u8>)> {
    Some(match tag {
        Tag::Byte(v) => (t::BYTE, v.to_le_bytes().to_vec()),
        Tag::Short(v) => (t::SHORT, v.to_le_bytes().to_vec()),
        Tag::Int(v) => (t::INT, v.to_le_bytes().to_vec()),
        Tag::Long(v) => (t::LONG, v.to_le_bytes().to_vec()),
        Tag::Float(v) => (t::FLOAT, v.to_le_bytes().to_vec()),
        Tag::Double(v) => (t::DOUBLE, v.to_le_bytes().to_vec()),
        Tag::ByteArray(v) => (
            t::BYTE_ARRAY,
            v.iter().flat_map(|b| b.to_le_bytes()).collect(),
        ),
        Tag::String(v) => (t::STRING, v.as_bytes().to_vec()),
        Tag::IntArray(v) => (
            t::INT_ARRAY,
            v.iter().flat_map(|b| b.to_le_bytes()).collect(),
        ),
        Tag::LongArray(v) => (
            t::LONG_ARRAY,
            v.iter().flat_map(|b| b.to_le_bytes()).collect(),
        ),
        Tag::List(_) | Tag::Compound(_) => {
            let kind = if matches!(tag, Tag::List(_)) {
                t::LIST
            } else {
                t::COMPOUND
            };
            (kind, soulshale_nbt::snbt::to_string(tag).into_bytes())
        }
    })
}
