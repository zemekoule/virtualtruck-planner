//! Reads files of the game archives (.scs, HashFS v2) by their path, see also tools/scs_archive.py.
use crate::gdeflate;
use flate2::read::ZlibDecoder;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const K0: u64 = 0xc3a5_c85c_97cb_3127;
const K1: u64 = 0xb492_b66f_be98_f273;
const K2: u64 = 0x9ae1_6a3b_2f90_404f;
const K3: u64 = 0xc949_d7c7_509e_6557;

const IMAGE: u32 = 1;
const PLAIN: u32 = 128;
const IMAGE_DATA: u32 = 132;
const BGRA: u32 = 91;
const ZLIB: u32 = 1;
const GDEFLATE: u32 = 3;

fn mix(v: u64) -> u64 {
    v ^ v >> 47
}

fn hash16(u: u64, v: u64) -> u64 {
    const MUL: u64 = 0x9ddf_ea08_eb38_2d69;
    let a = mix((u ^ v).wrapping_mul(MUL));
    mix((v ^ a).wrapping_mul(MUL)).wrapping_mul(MUL)
}

/// CityHash64 (version 1.0), the key of an archive entry. Only for the 17 to 64 bytes the paths of the icons have.
fn city64(s: &[u8]) -> Option<u64> {
    let n = s.len();
    let len = n as u64;
    let at = |i: usize| u64::from_le_bytes(s[i..i + 8].try_into().unwrap());
    match n {
        17..=32 => {
            let (a, b) = (at(0).wrapping_mul(K1), at(8));
            let (c, d) = (at(n - 8).wrapping_mul(K2), at(n - 16).wrapping_mul(K0));
            Some(hash16(
                a.wrapping_sub(b).rotate_right(43).wrapping_add(c.rotate_right(30)).wrapping_add(d),
                a.wrapping_add((b ^ K3).rotate_right(20)).wrapping_sub(c).wrapping_add(len),
            ))
        }
        33..=64 => {
            let half = |a: u64, z: u64, second: u64, third: u64| {
                let (b, c) = (a.wrapping_add(z).rotate_right(52), a.rotate_right(37));
                let a = a.wrapping_add(second);
                let c = c.wrapping_add(a.rotate_right(7));
                let a = a.wrapping_add(third);
                (a.wrapping_add(z), b.wrapping_add(a.rotate_right(31)).wrapping_add(c))
            };
            let (vf, vs) = half(at(0).wrapping_add(at(n - 16).wrapping_add(len).wrapping_mul(K0)), at(24), at(8), at(16));
            let (wf, ws) = half(at(16).wrapping_add(at(n - 32)), at(n - 8), at(n - 24), at(n - 16));
            let r = mix(vf.wrapping_add(ws).wrapping_mul(K2).wrapping_add(wf.wrapping_add(vs).wrapping_mul(K0)));
            Some(mix(r.wrapping_mul(K0).wrapping_add(vs)).wrapping_mul(K2))
        }
        _ => None,
    }
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct Archive<R> {
    file: R,
    entries: HashMap<u64, usize>,
    meta: Vec<u8>,
}

impl Archive<File> {
    pub fn open(path: &Path) -> Option<Self> {
        Self::read_from(File::open(path).ok()?)
    }
}

impl<R: Read + Seek> Archive<R> {
    fn read_from(mut file: R) -> Option<Self> {
        let header = read_at(&mut file, 0, 44)?;
        if header[..6] != *b"SCS#\x02\0" || header[8..12] != *b"CITY" {
            return None;
        }
        let place = |at: usize| u64::from_le_bytes(header[at..at + 8].try_into().unwrap());
        let mut table = |size: usize, at: usize| inflate(&read_at(&mut file, place(at), u32_at(&header, size)?)?);
        let (entries, meta) = (table(16, 28)?, table(24, 36)?);
        let entries = entries.chunks_exact(16).map(|e| (u64::from_le_bytes(e[..8].try_into().unwrap()), u32_at(e, 8).unwrap() as usize)).collect();
        Some(Archive { file, entries, meta })
    }

    pub fn has(&self, path: &str) -> bool {
        self.entry(path).is_some()
    }

    fn entry(&self, path: &str) -> Option<usize> {
        self.entries.get(&city64(path.as_bytes())?).copied()
    }

    /// Where the metadata of the `nth` part of an entry are.
    fn part(&self, entry: usize, nth: usize, kind: u32) -> Option<usize> {
        let head = u32_at(&self.meta, (entry + nth) * 4)?;
        (head >> 24 == kind).then_some((head & 0xff_ffff) as usize * 4)
    }

    /// The packed content, its compression and its unpacked size.
    fn content(&mut self, at: usize) -> Option<(Vec<u8>, u32, usize)> {
        let (packed, size, place) = (u32_at(&self.meta, at)?, u32_at(&self.meta, at + 4)?, u32_at(&self.meta, at + 12)?);
        let data = read_at(&mut self.file, u64::from(place) * 16, packed & 0xfff_ffff)?;
        Some((data, packed >> 28, (size & 0xfff_ffff) as usize))
    }

    pub fn text(&mut self, path: &str) -> Option<String> {
        let at = self.part(self.entry(path)?, 0, PLAIN)?;
        let (data, compression, _) = self.content(at)?;
        String::from_utf8(if compression == ZLIB { inflate(&data)? } else { data }).ok()
    }

    /// An uncompressed BGRA image, the format of the icons.
    pub fn image(&mut self, path: &str) -> Option<Image> {
        let entry = self.entry(path)?;
        let (info, data) = (self.part(entry, 0, IMAGE)?, self.part(entry, 2, IMAGE_DATA)?);
        let (dimensions, format) = (u32_at(&self.meta, info)?, u32_at(&self.meta, info + 4)?);
        if format >> 4 & 0xff != BGRA {
            return None;
        }
        let (width, height) = ((dimensions & 0xffff) as usize + 1, (dimensions >> 16) as usize + 1);
        let pitch = (width * 4).next_multiple_of(1 << (format >> 20 & 0xf));
        let (data, compression, size) = self.content(data)?;
        let pixels = if compression == GDEFLATE { gdeflate::unpack(&data, size).ok()? } else { return None };
        let mut rgba = Vec::with_capacity(pixels.len());
        for row in 0..height {
            for p in pixels.get(row * pitch..row * pitch + width * 4)?.chunks_exact(4) {
                rgba.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        Some(Image { width: width as u32, height: height as u32, rgba })
    }
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().unwrap()))
}

fn read_at(file: &mut (impl Read + Seek), at: u64, size: u32) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut data = Vec::new();
    file.take(size.into()).read_to_end(&mut data).ok()?;
    (data.len() == size as usize).then_some(data)
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(data).read_to_end(&mut out).ok()?;
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::{Cursor, Write};

    const HASHES: [(&str, u64); 2] = [
        ("material/ui/cargo_icons", 0xcabaa0ddb4acedec),
        ("material/ui/cargo_icons/aircon.tobj", 0x45ced57b4de05e09),
    ];

    fn deflate(data: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    /// An archive with a directory, a compressed text and a BGRA image of 2 × 2 points.
    pub(crate) fn sample(dir: &str, text: (&str, &str), image: (&str, [u8; 16])) -> Vec<u8> {
        let mut file = vec![0; 48];
        let mut put = |data: &[u8]| {
            let at = file.len() as u32 / 16;
            file.extend(data);
            file.resize(file.len().next_multiple_of(16), 0);
            (at, data.len() as u32)
        };
        let (text_at, text_size) = put(&deflate(text.1.as_bytes()));
        // Rows of 256 bytes.
        let pixels = [&image.1[..8], &[0; 248], &image.1[8..]].concat();
        let (image_at, image_size) = put(&gdeflate::tests::pack_stored(&pixels));
        let meta: Vec<u8> = [
            PLAIN << 24 | 5,
            IMAGE << 24 | 9,
            2 << 24 | 11,
            IMAGE_DATA << 24 | 12,
            0,
            text_size | ZLIB << 28,
            text.1.len() as u32,
            0,
            text_at,
            1 | 1 << 16,
            8 << 20 | BGRA << 4,
            0,
            image_size | GDEFLATE << 28,
            pixels.len() as u32,
            0,
            image_at,
        ]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
        let entries: Vec<u8> = [(dir, 0u32), (text.0, 0), (image.0, 1)]
            .iter()
            .flat_map(|(path, index)| [&city64(path.as_bytes()).unwrap().to_le_bytes()[..], &index.to_le_bytes(), &[0; 4]].concat())
            .collect();
        let (entries, meta) = (deflate(&entries), deflate(&meta));
        let ((entries_at, entries_size), (meta_at, meta_size)) = (put(&entries), put(&meta));
        let header = [
            &b"SCS#\x02\0\0\0CITY"[..],
            &[0; 4],
            &entries_size.to_le_bytes(),
            &[0; 4],
            &meta_size.to_le_bytes(),
            &(u64::from(entries_at) * 16).to_le_bytes(),
            &(u64::from(meta_at) * 16).to_le_bytes(),
        ]
        .concat();
        file[..44].copy_from_slice(&header);
        file
    }

    #[test]
    fn paths_have_the_hash_of_the_game() {
        for (path, hash) in HASHES {
            assert_eq!(city64(path.as_bytes()), Some(hash), "{path}");
        }
        assert_eq!(city64(b"def"), None);
    }

    #[test]
    fn reads_texts_and_images() {
        let (text, image) = ("material/ui/cargo_icons/a.mat", "material/ui/cargo_icons/a.tobj");
        let pixels = [1, 2, 3, 255, 4, 5, 6, 128, 7, 8, 9, 0, 10, 11, 12, 255];
        let file = sample("material/ui/cargo_icons", (text, "effect"), (image, pixels));
        let mut archive = Archive::read_from(Cursor::new(&file)).unwrap();
        assert!(archive.has("material/ui/cargo_icons") && !archive.has("material/ui/cargo_icons/b.mat"));
        assert_eq!(archive.text(text).unwrap(), "effect");
        let i = archive.image(image).unwrap();
        assert_eq!((i.width, i.height), (2, 2));
        assert_eq!(i.rgba, [3, 2, 1, 255, 6, 5, 4, 128, 9, 8, 7, 0, 12, 11, 10, 255]);
        assert!(archive.image(text).is_none() && archive.text(image).is_none());
        for end in 0..file.len() - 16 {
            assert!(Archive::read_from(Cursor::new(&file[..end])).is_none(), "{end}");
        }
    }
}
