//! The HAProxy PROXY protocol (versions 1 and 2): a load balancer in front of the proxy sends
//! the player's address in a header before the Minecraft data. Only the source address is
//! used; a v2 `LOCAL` header (the balancer's own health check) or an `UNKNOWN` family keeps the
//! connection's address.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

/// Version 2 signature.
const V2: [u8; 12] = *b"\r\n\r\n\0\r\nQUIT\n";
/// Longest version 1 line, CRLF included.
const V1_MAX: usize = 107;
/// Longest version 2 header accepted (addresses and TLVs).
const V2_MAX: usize = 1024;

/// Reads the header; the source address (`None`: use the connection's) and the bytes read
/// after it.
pub(crate) async fn read(
    socket: &mut TcpStream,
) -> Result<(Option<SocketAddr>, Vec<u8>), &'static str> {
    let mut buf = Vec::with_capacity(256);
    let mut chunk = [0u8; 256];
    loop {
        if let Some((source, len)) = parse(&buf)? {
            return Ok((source, buf.get(len..).unwrap_or_default().to_vec()));
        }
        let n = socket.read(&mut chunk).await.map_err(|_| "read failed")?;
        if n == 0 {
            return Err("closed");
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
    }
}

/// A complete header at the start of `buf`: the source and the header's length; `None` if
/// more bytes are needed.
fn parse(buf: &[u8]) -> Result<Option<(Option<SocketAddr>, usize)>, &'static str> {
    let prefix = buf.len().min(V2.len());
    if buf.get(..prefix) == V2.get(..prefix) {
        return v2(buf);
    }
    let prefix = buf.len().min(6);
    if buf.get(..prefix) == b"PROXY ".get(..prefix) {
        return v1(buf);
    }
    Err("not a PROXY protocol header")
}

fn v1(buf: &[u8]) -> Result<Option<(Option<SocketAddr>, usize)>, &'static str> {
    let Some(end) = buf.windows(2).position(|w| w == b"\r\n") else {
        return if buf.len() >= V1_MAX {
            Err("v1 header too long")
        } else {
            Ok(None)
        };
    };
    if end.saturating_add(2) > V1_MAX {
        return Err("v1 header too long");
    }
    let line = std::str::from_utf8(buf.get(..end).unwrap_or_default()).map_err(|_| "v1 text")?;
    let mut words = line.split(' ').skip(1);
    let source = match words.next() {
        Some("UNKNOWN") => None,
        Some(family @ ("TCP4" | "TCP6")) => {
            let ip: IpAddr = words
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or("v1 address")?;
            let _destination = words.next().ok_or("v1 address")?;
            let port: u16 = words.next().and_then(|s| s.parse().ok()).ok_or("v1 port")?;
            if ip.is_ipv4() != (family == "TCP4") {
                return Err("v1 family");
            }
            Some(SocketAddr::new(ip, port))
        }
        _ => return Err("v1 family"),
    };
    Ok(Some((source, end.saturating_add(2))))
}

fn v2(buf: &[u8]) -> Result<Option<(Option<SocketAddr>, usize)>, &'static str> {
    let Some(head) = buf.get(..16) else {
        return Ok(None);
    };
    let byte = |i: usize| head.get(i).copied().unwrap_or(0);
    let version_command = byte(12);
    let family = byte(13);
    let len = usize::from(u16::from_be_bytes([byte(14), byte(15)]));
    if version_command >> 4 != 2 {
        return Err("v2 version");
    }
    if len > V2_MAX {
        return Err("v2 header too long");
    }
    let total = len.saturating_add(16);
    let Some(body) = buf.get(16..total) else {
        return Ok(None);
    };
    let source = match (version_command & 0x0F, family) {
        // LOCAL: the balancer's own connection.
        (0, _) => None,
        // PROXY over TCP or UDP, IPv4.
        (1, 0x11 | 0x12) => {
            let a = body.get(..12).ok_or("v2 address")?;
            let ip = Ipv4Addr::new(
                a.first().copied().unwrap_or(0),
                a.get(1).copied().unwrap_or(0),
                a.get(2).copied().unwrap_or(0),
                a.get(3).copied().unwrap_or(0),
            );
            let port = u16::from_be_bytes([
                a.get(8).copied().unwrap_or(0),
                a.get(9).copied().unwrap_or(0),
            ]);
            Some(SocketAddr::new(IpAddr::V4(ip), port))
        }
        // IPv6.
        (1, 0x21 | 0x22) => {
            let a = body.get(..36).ok_or("v2 address")?;
            let mut octets = [0u8; 16];
            octets.copy_from_slice(a.get(..16).ok_or("v2 address")?);
            let port = u16::from_be_bytes([
                a.get(32).copied().unwrap_or(0),
                a.get(33).copied().unwrap_or(0),
            ]);
            Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(octets)), port))
        }
        // UNSPEC or a UNIX socket: no usable address.
        (1, _) => None,
        _ => return Err("v2 command"),
    };
    Ok(Some((source, total)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn version_1() {
        let h = b"PROXY TCP4 203.0.113.7 10.0.0.1 51234 25577\r\nrest";
        let (source, len) = parse(h).unwrap().unwrap();
        assert_eq!(source, Some("203.0.113.7:51234".parse().unwrap()));
        assert_eq!(h.get(len..).unwrap(), b"rest");
        let h = b"PROXY TCP6 2001:db8::1 ::1 4000 25577\r\n";
        assert_eq!(
            parse(h).unwrap().unwrap().0,
            Some("[2001:db8::1]:4000".parse().unwrap())
        );
        assert_eq!(parse(b"PROXY UNKNOWN\r\n").unwrap().unwrap(), (None, 15));
        assert_eq!(parse(b"PROXY TCP4 1.2.3.4").unwrap(), None);
        assert_eq!(parse(b"PRO").unwrap(), None);
        assert!(parse(b"PROXY TCP4 ::1 ::1 1 2\r\n").is_err());
        assert!(parse(b"\x10\x00\x0blocalhost").is_err());
        assert!(parse(&b"PROXY x".repeat(20)).is_err());
    }

    #[test]
    fn version_2() {
        let mut h = V2.to_vec();
        h.extend_from_slice(&[0x21, 0x11, 0, 12, 198, 51, 100, 9, 10, 0, 0, 1, 0x1F, 0x90]);
        h.extend_from_slice(&25577u16.to_be_bytes());
        assert_eq!(parse(h.get(..20).unwrap()).unwrap(), None);
        h.push(0x10);
        let (source, len) = parse(&h).unwrap().unwrap();
        assert_eq!(source, Some("198.51.100.9:8080".parse().unwrap()));
        assert_eq!(len, 28);
        // LOCAL keeps the connection's address.
        let mut local = V2.to_vec();
        local.extend_from_slice(&[0x20, 0x00, 0, 0]);
        assert_eq!(parse(&local).unwrap(), Some((None, 16)));
        let mut wrong = V2.to_vec();
        wrong.extend_from_slice(&[0x11, 0x11, 0, 0]);
        assert!(parse(&wrong).is_err());
    }
}
