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

/// Text of a `.sii` file, decrypting `ScsC` files the game writes.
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
    if plain.starts_with(b"BSII") {
        return Err("Save je v binárním formátu. Nastav v config.cfg uset g_save_format \"2\" a ulož hru znovu.".into());
    }
    if !plain.starts_with(b"SiiNunit") {
        return Err("Soubor není save hry (chybí SiiNunit).".into());
    }
    Ok(String::from_utf8_lossy(&plain).into_owned())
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

    pub fn encrypt(text: &str) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(text.as_bytes()).unwrap();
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
        assert_eq!(decode(&encrypt(text)).unwrap(), text);
        assert_eq!(decode(text.as_bytes()).unwrap(), text);
    }

    #[test]
    fn rejects_binary_and_foreign_files() {
        assert!(decode(b"BSII....").unwrap_err().contains("g_save_format"));
        assert!(decode(b"hello").is_err());
    }

    #[test]
    fn quotes_like_the_game() {
        assert_eq!(quote("Poznaň \"A\""), "\"Pozna\\xc5\\x88 \\\"A\\\"\"");
        let inner = quote("Praha → Berlín \\ \"x\"");
        assert_eq!(unquote(&inner[1..inner.len() - 1]), "Praha → Berlín \\ \"x\"");
    }
}
