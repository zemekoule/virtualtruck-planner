use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use std::collections::HashMap;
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
        let (plain, enums) = take_enums(&plain).unwrap_or((plain, Enums::new()));
        // The decoder indexes without bounds checks and panics on a truncated file.
        let text = std::panic::catch_unwind(|| decrypt_truck::decrypt_bin_file(&plain))
            .unwrap_or_else(|_| Err("soubor je poškozený nebo zkrácený".into()))
            .map_err(|e| format!("Binární save nejde převést na text: {e}"))?;
        name_enums(&String::from_utf8_lossy(&escape_non_ascii(&text)), &enums).into_bytes()
    } else {
        plain
    };
    if !plain.starts_with(b"SiiNunit") {
        return Err("Soubor není save hry (chybí SiiNunit).".into());
    }
    // Some tools and the game on Windows end lines with CRLF.
    Ok(String::from_utf8_lossy(&plain).replace("\r\n", "\n"))
}

/// Names of the values by structure and field.
type Enums = HashMap<String, HashMap<String, HashMap<u32, String>>>;

const ENUM: u32 = 0x37;
const UINT32: u32 = 0x27;

fn read_u32(raw: &[u8], at: &mut usize) -> Option<u32> {
    let bytes = raw.get(*at..*at + 4)?;
    *at += 4;
    Some(u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn read_string(raw: &[u8], at: &mut usize) -> Option<String> {
    let length = read_u32(raw, at)? as usize;
    let bytes = raw.get(*at..at.checked_add(length)?)?;
    *at += length;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// `decrypt_truck` names the values of all enums in a structure by the first one and the game then rejects the save.
/// So it gets them as plain numbers, which take the same space in the data, and [`name_enums`] puts the names back.
fn take_enums(raw: &[u8]) -> Option<(Vec<u8>, Enums)> {
    let mut out = raw.get(..8)?.to_vec();
    let mut enums = Enums::new();
    let mut at = out.len();
    loop {
        let start = at;
        // The structures end with the first data block.
        if read_u32(raw, &mut at)? != 0 || *raw.get(at)? == 0 {
            out.extend(&raw[start..]);
            return Some((out, enums));
        }
        at += 5;
        let structure = read_string(raw, &mut at)?;
        out.extend(&raw[start..at]);
        loop {
            let start = at;
            let kind = read_u32(raw, &mut at)?;
            if kind == 0 {
                out.extend(&raw[start..at]);
                break;
            }
            let field = read_string(raw, &mut at)?;
            if kind != ENUM {
                out.extend(&raw[start..at]);
                continue;
            }
            out.extend(UINT32.to_le_bytes());
            out.extend(&raw[start + 4..at]);
            let mut names = HashMap::new();
            for _ in 0..read_u32(raw, &mut at)? {
                names.insert(read_u32(raw, &mut at)?, read_string(raw, &mut at)?);
            }
            enums.entry(structure.clone()).or_default().insert(field, names);
        }
    }
}

fn name_enums(text: &str, enums: &Enums) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fields = None;
    for line in text.split_inclusive('\n') {
        if !line.starts_with(' ') {
            fields = line.split_once(" : ").and_then(|(structure, _)| enums.get(structure));
        }
        let named = fields.zip(line.trim().split_once(": ")).and_then(|(fields, (field, value))| {
            let name = fields.get(field)?.get(&value.parse().ok()?)?;
            Some(format!(" {field}: {name}\n"))
        });
        out.push_str(named.as_deref().unwrap_or(line));
    }
    out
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
    fn names_every_enum_of_a_structure_by_its_own_list() {
        fn string(out: &mut Vec<u8>, s: &str) {
            out.extend((s.len() as u32).to_le_bytes());
            out.extend(s.as_bytes());
        }
        let mut raw = b"BSII".to_vec();
        raw.extend(3u32.to_le_bytes());
        for (id, structure) in [(1u32, "accessory"), (2, "other")] {
            raw.extend(0u32.to_le_bytes());
            raw.push(1);
            raw.extend(id.to_le_bytes());
            string(&mut raw, structure);
            for (field, names) in [("loading", ["area", "bulk", "none"]), ("lashing", ["direct", "top_over", "none"])] {
                raw.extend(if id == 1 { ENUM } else { UINT32 }.to_le_bytes());
                string(&mut raw, field);
                for (i, name) in names.iter().enumerate().filter(|_| id == 1) {
                    if i == 0 {
                        raw.extend(3u32.to_le_bytes());
                    }
                    raw.extend((i as u32).to_le_bytes());
                    string(&mut raw, name);
                }
            }
            raw.extend(0u32.to_le_bytes());
        }
        for (id, address, values) in [(1u32, 1u64, [0u32, 1]), (1, 2, [2, 0]), (2, 3, [0, 1])] {
            raw.extend(id.to_le_bytes());
            raw.push(0xFF);
            raw.extend(address.to_le_bytes());
            values.iter().for_each(|v| raw.extend(v.to_le_bytes()));
        }
        raw.extend(0u32.to_le_bytes());
        raw.push(0);
        let text = decode(&raw).unwrap();
        let bodies: Vec<&str> = text.split(" {\n").skip(1).map(|b| b.split("}").next().unwrap()).collect();
        assert_eq!(bodies, [" loading: area\n lashing: top_over\n", " loading: none\n lashing: direct\n", " loading: 0\n lashing: 1\n"]);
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
