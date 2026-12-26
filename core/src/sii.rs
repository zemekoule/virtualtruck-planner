use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use std::io::Read;

const KEY_HEX: &str = "2a5fcb1791d22fb60245b3d8369ed0b2c27371563fbf1f3c9edf6b11825a5d0a";

fn key() -> [u8; 32] {
    let mut key = [0u8; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&KEY_HEX[i * 2..i * 2 + 2], 16).unwrap();
    }
    key
}

/// Text of a `.sii` file, decrypting `ScsC` files and converting the binary `BSII` format the game writes.
pub fn decode(raw: &[u8]) -> Result<String, String> {
    let plain = if raw.starts_with(b"ScsC") {
        if raw.len() < 56 {
            return Err("Soubor je zkrácený.".into());
        }
        let mut buf = raw[56..].to_vec();
        let decrypted = cbc::Decryptor::<aes::Aes256>::new(&key().into(), raw[36..52].into())
            .decrypt_padded_mut::<Pkcs7>(&mut buf)
            .map_err(|_| "Soubor nejde dešifrovat.".to_string())?;
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(decrypted)
            .read_to_end(&mut out)
            .map_err(|e| format!("Soubor nejde rozbalit: {e}"))?;
        out
    } else {
        raw.to_vec()
    };
    let plain = if plain.starts_with(b"BSII") {
        // The decoder indexes without bounds checks and panics on a truncated file.
        let text = std::panic::catch_unwind(|| decrypt_truck::decrypt_bin_file(&plain))
            .unwrap_or_else(|_| Err("soubor je poškozený nebo zkrácený".into()))
            .map_err(|e| format!("Binární save nejde převést na text: {e}"))?;
        escape_non_ascii(&text)
    } else {
        plain
    };
    if !plain.starts_with(b"SiiNunit") {
        return Err("Soubor není save hry (chybí SiiNunit).".into());
    }
    // Some tools and the game on Windows end lines with CRLF.
    Ok(String::from_utf8_lossy(&plain).replace("\r\n", "\n"))
}

/// The decoder writes strings as raw UTF-8, the game writes non-ASCII bytes as `\xNN`; they only occur inside quoted strings.
fn escape_non_ascii(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &byte in text {
        if byte.is_ascii() {
            out.push(byte);
        } else {
            out.extend(format!("\\x{byte:02x}").bytes());
        }
    }
    out
}

/// SII string literal; the game itself writes non-ASCII bytes as `\xNN`.
pub fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for byte in value.bytes() {
        match byte {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(byte as char),
            _ => out.push_str(&format!("\\x{byte:02x}")),
        }
    }
    out.push('"');
    out
}

/// Inverse of [`quote`] for the content between the quotes.
pub fn unquote(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'x' {
                if let Some(byte) = value.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(byte);
                    i += 4;
                    continue;
                }
            }
            out.push(bytes[i + 1]);
            i += 2;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;
    use std::io::Write;

    pub fn encrypt(plain: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(plain).unwrap();
        let iv = [7u8; 16];
        let body = cbc::Encryptor::<aes::Aes256>::new(&key().into(), &iv.into())
            .encrypt_padded_vec_mut::<Pkcs7>(&z.finish().unwrap());
        let mut raw = b"ScsC".to_vec();
        raw.resize(36, 0);
        raw.extend_from_slice(&iv);
        raw.resize(56, 0);
        raw.extend(body);
        raw
    }

    #[test]
    fn decodes_encrypted_and_plain() {
        let text = "SiiNunit\n{\n}\n";
        assert_eq!(decode(&encrypt(text.as_bytes())).unwrap(), text);
        assert_eq!(decode(text.as_bytes()).unwrap(), text);
    }

    /// `economy : _nameless.<address> { game_time: 100 plate: "MHÄ-309" }` in the binary format (version 3).
    fn binary() -> Vec<u8> {
        fn string(out: &mut Vec<u8>, s: &str) {
            out.extend((s.len() as u32).to_le_bytes());
            out.extend(s.as_bytes());
        }
        let mut raw = b"BSII".to_vec();
        raw.extend(3u32.to_le_bytes());
        // Structure block: type 0, valid, id 1, name, one u32 field, end of fields.
        raw.extend(0u32.to_le_bytes());
        raw.push(1);
        raw.extend(1u32.to_le_bytes());
        string(&mut raw, "economy");
        raw.extend(0x27u32.to_le_bytes());
        string(&mut raw, "game_time");
        raw.extend(0x01u32.to_le_bytes());
        string(&mut raw, "plate");
        raw.extend(0u32.to_le_bytes());
        // Data block of structure 1: nameless id, then the value.
        raw.extend(1u32.to_le_bytes());
        raw.push(0xFF);
        raw.extend(0x1234_5678u64.to_le_bytes());
        raw.extend(100u32.to_le_bytes());
        string(&mut raw, "MHÄ-309");
        // End: structure block that is not valid.
        raw.extend(0u32.to_le_bytes());
        raw.push(0);
        raw
    }

    #[test]
    fn decodes_binary_plain_and_encrypted() {
        for raw in [binary(), encrypt(&binary())] {
            let text = decode(&raw).unwrap();
            assert!(text.starts_with("SiiNunit"), "{text}");
            assert!(text.contains("economy : _nameless."), "{text}");
            assert!(text.contains(" game_time: 100\n"), "{text}");
            assert!(text.contains(" plate: \"MH\\xc3\\x84-309\"\n"), "{text}");
        }
    }

    #[test]
    fn rejects_broken_and_foreign_files() {
        assert!(decode(b"BSII....").unwrap_err().contains("Binární save"));
        let truncated = binary();
        assert!(decode(&truncated[..truncated.len() - 7]).unwrap_err().contains("Binární save"));
        assert!(decode(b"hello").is_err());
    }

    #[test]
    fn unifies_line_endings() {
        assert_eq!(decode(b"SiiNunit\r\n{\r\n}\r\n").unwrap(), "SiiNunit\n{\n}\n");
    }

    #[test]
    fn quotes_like_the_game() {
        assert_eq!(quote("Poznaň \"A\""), "\"Pozna\\xc5\\x88 \\\"A\\\"\"");
        let inner = quote("Praha → Berlín \\ \"x\"");
        assert_eq!(unquote(&inner[1..inner.len() - 1]), "Praha → Berlín \\ \"x\"");
    }
}
