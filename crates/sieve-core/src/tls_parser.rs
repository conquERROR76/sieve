use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const MAX_CLIENT_HELLO_BYTES: usize = 65536;

/// RFC 8446 §4.1.3 SHA-256("HelloRetryRequest") magic random bytes.
pub const HELLO_RETRY_REQUEST_RANDOM: [u8; 32] = [
    0xCF, 0x21, 0xAD, 0x74, 0xE5, 0x9A, 0x61, 0x11,
    0xBE, 0x1D, 0x8C, 0x02, 0x1E, 0x65, 0xB8, 0x91,
    0xC2, 0xA2, 0x11, 0x16, 0x7A, 0xBB, 0x8C, 0x5E,
    0x07, 0x9E, 0x09, 0xE2, 0xC8, 0xA8, 0x33, 0x9C,
];

/// Returns true if the server's first TLS reply begins with a TLS 1.3 HelloRetryRequest.
/// When that happens, the client sends a SECOND plaintext-SNI ClientHello which must also
/// be fragmented with the winning DPI strategy, otherwise ISP DPI sends TCP RST (10054).
pub fn is_hello_retry_request(server_reply: &[u8]) -> bool {
    // 5B record hdr (16 03 xx len) + 4B handshake hdr (02 len) + 2B legacy_version + 32B random = 43 bytes
    if server_reply.len() < 43 {
        return false;
    }
    server_reply[0] == 0x16
        && server_reply[5] == 0x02
        && server_reply[11..43] == HELLO_RETRY_REQUEST_RANDOM
}

pub enum PostHrrResult {
    SecondHello(Vec<u8>),
    PassThrough,
}

/// Reads optional ChangeCipherSpec + second ClientHello after a HelloRetryRequest
/// so the caller can re-apply the winning DPI strategy on the second ClientHello.
pub async fn read_post_hrr_client_hello<R, W>(
    client: &mut R,
    upstream: &mut W,
    max_bytes: usize,
) -> std::io::Result<PostHrrResult>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    for _ in 0..6 {
        let mut hdr = [0u8; 5];
        client.read_exact(&mut hdr).await?;
        let rtype = hdr[0];
        let rlen = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
        if rtype == 0x14 && rlen <= 64 {
            // Middlebox-compat ChangeCipherSpec — pass straight through
            let mut body = vec![0u8; rlen];
            client.read_exact(&mut body).await?;
            upstream.write_all(&hdr).await?;
            upstream.write_all(&body).await?;
            upstream.flush().await?;
            continue;
        }
        if rtype == 0x17 && rlen <= max_bytes {
            // TLS 1.3 0-RTT early data preceding the second ClientHello — pass through untouched
            let mut body = vec![0u8; rlen];
            client.read_exact(&mut body).await?;
            upstream.write_all(&hdr).await?;
            upstream.write_all(&body).await?;
            upstream.flush().await?;
            continue;
        }
        if rtype == 0x16 && rlen > 0 && rlen <= max_bytes {
            let mut payload = vec![0u8; rlen];
            client.read_exact(&mut payload).await?;
            let mut cont_records = 0usize;
            while payload.len() < 4 && cont_records < 32 {
                cont_records += 1;
                let mut nh = [0u8; 5];
                client.read_exact(&mut nh).await?;
                if nh[0] != 0x16 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "unexpected continuation record during HRR ClientHello header",
                    ));
                }
                let nl = u16::from_be_bytes([nh[3], nh[4]]) as usize;
                if nl == 0 || payload.len() + nl > max_bytes {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "invalid continuation length during HRR ClientHello header",
                    ));
                }
                let mut chunk = vec![0u8; nl];
                client.read_exact(&mut chunk).await?;
                payload.extend_from_slice(&chunk);
            }
            if payload.len() >= 4 && payload[0] == 0x01 {
                let hs_len = ((payload[1] as usize) << 16)
                    | ((payload[2] as usize) << 8)
                    | (payload[3] as usize);
                let needed = 4usize.saturating_add(hs_len);
                if needed > max_bytes {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "HRR ClientHello exceeds max size",
                    ));
                }
                while payload.len() < needed && cont_records < 64 {
                    cont_records += 1;
                    let mut nh = [0u8; 5];
                    client.read_exact(&mut nh).await?;
                    if nh[0] != 0x16 {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "unexpected continuation record during HRR ClientHello",
                        ));
                    }
                    let nl = u16::from_be_bytes([nh[3], nh[4]]) as usize;
                    if nl == 0 || payload.len() + nl > max_bytes {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "invalid continuation length during HRR ClientHello",
                        ));
                    }
                    let mut chunk = vec![0u8; nl];
                    client.read_exact(&mut chunk).await?;
                    payload.extend_from_slice(&chunk);
                }
            }
            let mut normalized = Vec::with_capacity(5 + payload.len());
            normalized.push(0x16);
            normalized.push(hdr[1]);
            normalized.push(hdr[2]);
            if payload.len() <= u16::MAX as usize {
                normalized.extend_from_slice(&(payload.len() as u16).to_be_bytes());
            } else {
                normalized.extend_from_slice(&(16384u16).to_be_bytes());
            }
            normalized.extend_from_slice(&payload);
            return Ok(PostHrrResult::SecondHello(normalized));
        }
        // Unexpected record type — forward untouched and let caller keep relaying!
        if rlen > max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "post-HRR record exceeds max size",
            ));
        }
        let mut body = vec![0u8; rlen];
        client.read_exact(&mut body).await?;
        upstream.write_all(&hdr).await?;
        upstream.write_all(&body).await?;
        upstream.flush().await?;
        return Ok(PostHrrResult::PassThrough);
    }
    Ok(PostHrrResult::PassThrough)
}

#[derive(Debug, Clone)]
pub struct SniInfo {
    pub host: String,
    pub offset: usize,
    pub length: usize,
}

/// Reads a complete TLS 1.2/1.3 ClientHello, transparently reassembling multi-record
/// post-quantum (ML-KEM/Kyber) ClientHellos into a single normalized TLS record buffer.
pub async fn read_full_client_hello<R: AsyncRead + Unpin>(
    reader: &mut R,
    max_bytes: usize,
) -> std::io::Result<Vec<u8>> {
    let mut header = [0u8; 5];
    reader.read_exact(&mut header).await?;
    if header[0] != 0x16 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "not a TLS handshake record",
        ));
    }

    let ver_major = header[1];
    let ver_minor = header[2];
    let first_len = u16::from_be_bytes([header[3], header[4]]) as usize;
    if first_len == 0 || first_len > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid TLS record length",
        ));
    }

    let mut payload = vec![0u8; first_len];
    reader.read_exact(&mut payload).await?;

    let mut cont_records = 0usize;
    while payload.len() < 4 && cont_records < 32 {
        cont_records += 1;
        let mut next_hdr = [0u8; 5];
        reader.read_exact(&mut next_hdr).await?;
        if next_hdr[0] != 0x16 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unexpected record type during fragmented ClientHello header",
            ));
        }
        let rlen = u16::from_be_bytes([next_hdr[3], next_hdr[4]]) as usize;
        if rlen == 0 || payload.len() + rlen > max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid continuation record length",
            ));
        }
        let mut chunk = vec![0u8; rlen];
        reader.read_exact(&mut chunk).await?;
        payload.extend_from_slice(&chunk);
    }

    if payload.len() >= 4 && payload[0] == 0x01 {
        let hs_len = ((payload[1] as usize) << 16)
            | ((payload[2] as usize) << 8)
            | (payload[3] as usize);
        let needed = 4usize.saturating_add(hs_len);
        if needed > max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "ClientHello exceeds max size",
            ));
        }

        // Reassemble fragmented multi-record ClientHello (fixes ML-KEM/large ticket bug)
        while payload.len() < needed && cont_records < 64 {
            cont_records += 1;
            let mut next_hdr = [0u8; 5];
            reader.read_exact(&mut next_hdr).await?;
            if next_hdr[0] != 0x16 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "unexpected record type during fragmented ClientHello",
                ));
            }
            let rlen = u16::from_be_bytes([next_hdr[3], next_hdr[4]]) as usize;
            if rlen == 0 || payload.len() + rlen > max_bytes {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid continuation record length",
                ));
            }
            let mut chunk = vec![0u8; rlen];
            reader.read_exact(&mut chunk).await?;
            payload.extend_from_slice(&chunk);
        }
    }

    let mut normalized = Vec::with_capacity(5 + payload.len());
    normalized.push(0x16);
    normalized.push(ver_major);
    normalized.push(ver_minor);
    if payload.len() <= u16::MAX as usize {
        normalized.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        // Fallback header stores capped length; wrap helpers re-segment safely into <=16KB TLS records
        normalized.extend_from_slice(&(16384u16).to_be_bytes());
    }
    normalized.extend_from_slice(&payload);
    Ok(normalized)
}

/// Parses SNI from a normalized ClientHello buffer starting with the 5-byte TLS record header.
pub fn parse_client_hello_sni(raw: &[u8]) -> Option<SniInfo> {
    if raw.len() < 44 || raw[0] != 0x16 {
        return None;
    }
    let mut pos = 5usize;
    if raw[pos] != 0x01 {
        return None;
    }
    let hs_len = ((raw[pos + 1] as usize) << 16)
        | ((raw[pos + 2] as usize) << 8)
        | (raw[pos + 3] as usize);
    pos += 4;
    let hs_end = raw.len().min(pos + hs_len);

    if pos + 35 > hs_end {
        return None;
    }
    pos += 2 + 32; // legacy_version + random

    let session_len = raw[pos] as usize;
    pos += 1 + session_len;
    if pos + 2 > hs_end {
        return None;
    }

    let cipher_len = u16::from_be_bytes([raw[pos], raw[pos + 1]]) as usize;
    pos += 2 + cipher_len;
    if pos + 1 > hs_end {
        return None;
    }

    let comp_len = raw[pos] as usize;
    pos += 1 + comp_len;
    if pos + 2 > hs_end {
        return None;
    }

    let ext_total_len = u16::from_be_bytes([raw[pos], raw[pos + 1]]) as usize;
    pos += 2;
    let ext_end = hs_end.min(pos + ext_total_len);

    while pos + 4 <= ext_end {
        let ext_type = u16::from_be_bytes([raw[pos], raw[pos + 1]]);
        let ext_len = u16::from_be_bytes([raw[pos + 2], raw[pos + 3]]) as usize;
        pos += 4;
        if pos + ext_len > ext_end {
            break;
        }
        if ext_type == 0x0000 && ext_len >= 5 {
            let list_len = u16::from_be_bytes([raw[pos], raw[pos + 1]]) as usize;
            let mut p = pos + 2;
            let list_end = (pos + ext_len).min(p + list_len);
            while p + 3 <= list_end {
                let name_type = raw[p];
                let name_len = u16::from_be_bytes([raw[p + 1], raw[p + 2]]) as usize;
                p += 3;
                if p + name_len > list_end {
                    break;
                }
                if name_type == 0x00 && name_len > 0 {
                    let sni_bytes = &raw[p..p + name_len];
                    if !sni_bytes
                        .iter()
                        .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'.')
                    {
                        return None;
                    }
                    let host = String::from_utf8_lossy(sni_bytes).to_ascii_lowercase();
                    return Some(SniInfo {
                        host,
                        offset: p,
                        length: name_len,
                    });
                }
                p += name_len;
            }
        }
        pos += ext_len;
    }
    None
}

/// Builds a realistic TLS 1.2 ClientHello probe for live diagnostics.
pub fn build_tls12_client_hello(host: &str) -> (Vec<u8>, usize, usize) {
    let host_bytes = host.as_bytes();
    let sni_len = host_bytes.len();

    let mut exts = Vec::new();
    // 1. server_name (0x0000)
    exts.extend_from_slice(&[0x00, 0x00]);
    push_u16(&mut exts, (host_bytes.len() + 5) as u16);
    push_u16(&mut exts, (host_bytes.len() + 3) as u16);
    exts.push(0x00);
    push_u16(&mut exts, host_bytes.len() as u16);
    let host_offset_in_exts = exts.len();
    exts.extend_from_slice(host_bytes);

    // 2. ec_point_formats (0x000b)
    exts.extend_from_slice(&[0x00, 0x0b, 0x00, 0x02, 0x01, 0x00]);

    // 3. supported_groups (0x000a) -> x25519, secp256r1, secp384r1
    exts.extend_from_slice(&[0x00, 0x0a, 0x00, 0x08, 0x00, 0x06]);
    push_u16(&mut exts, 0x001d);
    push_u16(&mut exts, 0x0017);
    push_u16(&mut exts, 0x0018);

    // 4. signature_algorithms (0x000d)
    exts.extend_from_slice(&[0x00, 0x0d, 0x00, 0x0e, 0x00, 0x0c]);
    for alg in [0x0403u16, 0x0804, 0x0401, 0x0503, 0x0805, 0x0501] {
        push_u16(&mut exts, alg);
    }

    let mut body = Vec::new();
    body.extend_from_slice(&[0x03, 0x03]); // TLS 1.2
    let mut random_bytes = [0u8; 32];
    let _ = getrandom::getrandom(&mut random_bytes);
    body.extend_from_slice(&random_bytes);
    body.push(0x00); // session_id len = 0

    let ciphers: [u16; 8] = [
        0xC02F, 0xC02B, 0xC030, 0xC02C, 0xCCA8, 0xCCA9, 0x009C, 0x009D,
    ];
    push_u16(&mut body, (ciphers.len() * 2) as u16);
    for c in ciphers {
        push_u16(&mut body, c);
    }

    body.extend_from_slice(&[0x01, 0x00]); // compression: null
    push_u16(&mut body, exts.len() as u16);
    let exts_start_in_body = body.len();
    body.extend_from_slice(&exts);

    let mut record = Vec::with_capacity(9 + body.len());
    record.push(0x16);
    record.extend_from_slice(&[0x03, 0x01]); // legacy record version
    push_u16(&mut record, (body.len() + 4) as u16);
    record.push(0x01); // ClientHello
    record.push(((body.len() >> 16) & 0xFF) as u8);
    record.push(((body.len() >> 8) & 0xFF) as u8);
    record.push((body.len() & 0xFF) as u8);
    let body_start_in_record = record.len();
    record.extend_from_slice(&body);

    let sni_offset = body_start_in_record + exts_start_in_body + host_offset_in_exts;
    (record, sni_offset, sni_len)
}

/// Use the same TLS stack as the HTTPS check. A hand-assembled hello can get
/// different network treatment from an actual client connection.
pub fn build_tls13_client_hello(host: &str) -> (Vec<u8>, usize, usize) {
    use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore};
    use std::sync::Arc;
    let generate = || {
        #[allow(deprecated)] // Keep the project's explicit ring provider.
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions().ok()?
            .with_root_certificates(RootCertStore::empty())
            .with_no_client_auth();
        config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        let name = ServerName::try_from(host.to_owned()).ok()?;
        let mut connection = ClientConnection::new(Arc::new(config), name).ok()?;
        let mut record = Vec::new();
        connection.write_tls(&mut record).ok()?;
        let sni = parse_client_hello_sni(&record)?;
        Some((record, sni.offset, sni.length))
    };
    generate().unwrap_or_else(|| build_tls12_client_hello(host))
}

pub fn wrap_tls_record(ver_major: u8, ver_minor: u8, src: &[u8]) -> Vec<u8> {
    // Respect RFC max plaintext fragment size (16384 bytes)
    let mut out = Vec::with_capacity(src.len() + 5 * ((src.len() / 16384) + 1));
    for chunk in src.chunks(16384) {
        out.push(0x16);
        out.push(ver_major);
        out.push(ver_minor);
        out.extend_from_slice(&(chunk.len() as u16).to_be_bytes());
        out.extend_from_slice(chunk);
    }
    out
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn diagnostic_hello_has_parseable_sni_and_tls13() {
        let (hello, off, len) = build_tls13_client_hello("example.com");
        assert_eq!(&hello[off..off+len], b"example.com");
        assert!(hello.windows(4).any(|v| v == [3, 4, 3, 3]));
    }

    #[tokio::test]
    async fn reassembles_multi_record_client_hello() {
        let (full, _off, _len) = build_tls12_client_hello("api.gofile.io");
        let payload = &full[5..];
        let mid = payload.len() / 2;

        // Split into 2 separate TLS handshake records
        let mut fragmented = Vec::new();
        fragmented.extend_from_slice(&wrap_tls_record(0x03, 0x01, &payload[..mid]));
        fragmented.extend_from_slice(&wrap_tls_record(0x03, 0x01, &payload[mid..]));

        let mut cursor = Cursor::new(fragmented);
        let reassembled = read_full_client_hello(&mut cursor, MAX_CLIENT_HELLO_BYTES)
            .await
            .unwrap();
        let sni = parse_client_hello_sni(&reassembled).unwrap();
        assert_eq!(sni.host, "api.gofile.io");
        assert_eq!(&reassembled[sni.offset..sni.offset + sni.length], b"api.gofile.io");
    }

    #[tokio::test]
    async fn reassembles_sub_4byte_first_handshake_record() {
        let (full, _off, _len) = build_tls12_client_hello("cdn.example.com");
        let payload = &full[5..];
        let mut fragmented = Vec::new();
        fragmented.extend_from_slice(&wrap_tls_record(0x03, 0x01, &payload[..3]));
        fragmented.extend_from_slice(&wrap_tls_record(0x03, 0x01, &payload[3..]));

        let mut cursor = Cursor::new(fragmented);
        let reassembled = read_full_client_hello(&mut cursor, MAX_CLIENT_HELLO_BYTES)
            .await
            .unwrap();
        let sni = parse_client_hello_sni(&reassembled).unwrap();
        assert_eq!(sni.host, "cdn.example.com");
    }
}
