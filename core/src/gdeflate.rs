//! Decompression of GDeflate, the variant of Deflate for graphics cards the game packs its textures with.
//! Its symbols are dealt out to 32 bit streams in turns, the streams take their input by 32 bits as they run low.

const LANES: usize = 32;
const TILE: usize = 65536;
const STREAM_HEADER: usize = 8;
const PRECODE_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

type Res<T> = Result<T, &'static str>;

struct Input<'a> {
    words: std::slice::ChunksExact<'a, u8>,
    bits: [u64; LANES],
    left: [u32; LANES],
    lane: usize,
}

impl<'a> Input<'a> {
    fn new(data: &'a [u8]) -> Res<Self> {
        let mut input = Input { words: data.chunks_exact(4), bits: [0; LANES], left: [0; LANES], lane: 0 };
        for lane in 0..LANES {
            input.lane = lane;
            input.refill()?;
        }
        Ok(input)
    }

    fn refill(&mut self) -> Res<()> {
        if self.left[self.lane] < 32 {
            let word = self.words.next().ok_or("data končí předčasně")?;
            self.bits[self.lane] |= u64::from(u32::from_le_bytes(word.try_into().unwrap())) << self.left[self.lane];
            self.left[self.lane] += 32;
        }
        Ok(())
    }

    /// At most 32 bits.
    fn take(&mut self, count: u32) -> Res<usize> {
        let value = self.bits[self.lane] & ((1 << count) - 1);
        self.bits[self.lane] >>= count;
        self.left[self.lane] -= count;
        self.refill()?;
        Ok(value as usize)
    }

    fn next_lane(&mut self) {
        self.lane = (self.lane + 1) % LANES;
    }
}

struct Huffman {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Huffman {
    fn new(lengths: &[usize]) -> Self {
        let mut counts = [0; 16];
        for &length in lengths {
            counts[length] += 1;
        }
        counts[0] = 0;
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|&s| lengths[s] > 0).collect();
        symbols.sort_by_key(|&s| lengths[s]);
        Huffman { counts, symbols }
    }

    fn read(&self, input: &mut Input) -> Res<usize> {
        let bits = input.bits[input.lane];
        let (mut code, mut first, mut index) = (0, 0, 0);
        for length in 1..16 {
            code = code << 1 | (bits >> (length - 1) & 1) as usize;
            let count = self.counts[length];
            if code < first + count {
                input.take(length as u32)?;
                return Ok(self.symbols[index + code - first]);
            }
            index += count;
            first = (first + count) << 1;
        }
        Err("neznámý kód")
    }
}

fn dynamic_codes(input: &mut Input) -> Res<(Huffman, Huffman)> {
    let (literals, offsets, explicit) = (input.take(5)? + 257, input.take(5)? + 1, input.take(4)? + 4);
    let mut precode = [0; 19];
    for &symbol in &PRECODE_ORDER[..explicit] {
        precode[symbol] = input.take(3)?;
        input.next_lane();
    }
    let precode = Huffman::new(&precode);
    let mut lengths = Vec::with_capacity(literals + offsets);
    input.lane = 0;
    while lengths.len() < literals + offsets {
        let (length, repeat) = match precode.read(input)? {
            16 => (*lengths.last().ok_or("opakuje se nic")?, 3 + input.take(2)?),
            17 => (0, 3 + input.take(3)?),
            18 => (0, 11 + input.take(7)?),
            length => (length, 1),
        };
        lengths.resize(lengths.len() + repeat, length);
        input.next_lane();
    }
    if lengths.len() > literals + offsets {
        return Err("délky kódů přetekly");
    }
    Ok((Huffman::new(&lengths[..literals]), Huffman::new(&lengths[literals..])))
}

fn static_codes() -> (Huffman, Huffman) {
    let literals: Vec<usize> = (0..288).map(|s| if s < 144 { 8 } else if s < 256 { 9 } else if s < 280 { 7 } else { 8 }).collect();
    (Huffman::new(&literals), Huffman::new(&[5; 32]))
}

fn match_length(symbol: usize, input: &mut Input) -> Res<usize> {
    Ok(match symbol {
        257..=264 => symbol - 254,
        265..=284 => {
            let extra = (symbol - 261) / 4;
            3 + ((4 + (symbol - 265) % 4) << extra) + input.take(extra as u32)?
        }
        // Deflate has a fixed length of 258 here.
        285 => 3 + input.take(16)?,
        _ => return Err("neznámá délka"),
    })
}

fn match_offset(symbol: usize, input: &mut Input) -> Res<usize> {
    if symbol < 4 {
        return Ok(symbol + 1);
    }
    let extra = symbol / 2 - 1;
    Ok(1 + ((2 + symbol % 2) << extra) + input.take(extra as u32)?)
}

/// A match has its length and offset in two turns of its stream, the others go on in between.
#[derive(Clone, Copy)]
struct Match {
    at: usize,
    length: usize,
}

fn copy(out: &mut [u8], m: Match, offsets: &Huffman, input: &mut Input) -> Res<()> {
    let symbol = offsets.read(input)?;
    let from = m.at.checked_sub(match_offset(symbol, input)?).ok_or("odkaz před začátek")?;
    for i in 0..m.length {
        out[m.at + i] = out[from + i];
    }
    Ok(())
}

fn block(input: &mut Input, out: &mut [u8], mut at: usize, literals: &Huffman, offsets: &Huffman) -> Res<usize> {
    let mut pending = [None; LANES];
    input.lane = 0;
    loop {
        if let Some(m) = pending[input.lane].take() {
            copy(out, m, offsets, input)?;
        } else {
            match literals.read(input)? {
                256 => break,
                symbol @ 0..=255 => {
                    *out.get_mut(at).ok_or("výstup přetekl")? = symbol as u8;
                    at += 1;
                }
                symbol => {
                    let length = match_length(symbol, input)?;
                    if length > out.len() - at {
                        return Err("výstup přetekl");
                    }
                    pending[input.lane] = Some(Match { at, length });
                    at += length;
                }
            }
        }
        input.next_lane();
    }
    for _ in 1..LANES {
        input.next_lane();
        if let Some(m) = pending[input.lane].take() {
            copy(out, m, offsets, input)?;
        }
    }
    Ok(at)
}

fn stored(input: &mut Input, out: &mut [u8], at: usize) -> Res<usize> {
    let length = input.take(16)?;
    let target = out.get_mut(at..at + length).ok_or("výstup přetekl")?;
    for byte in target {
        *byte = input.take(8)? as u8;
        input.next_lane();
    }
    Ok(at + length)
}

fn tile(data: &[u8], size: usize) -> Res<Vec<u8>> {
    let mut input = Input::new(data)?;
    let mut out = vec![0; size];
    let mut at = 0;
    loop {
        input.lane = 0;
        let last = input.take(1)? == 1;
        at = match input.take(2)? {
            0 => stored(&mut input, &mut out, at)?,
            1 => {
                let (literals, offsets) = static_codes();
                block(&mut input, &mut out, at, &literals, &offsets)?
            }
            2 => {
                let (literals, offsets) = dynamic_codes(&mut input)?;
                block(&mut input, &mut out, at, &literals, &offsets)?
            }
            _ => return Err("neznámý typ bloku"),
        };
        if last {
            return if at == size { Ok(out) } else { Err("výstup není celý") };
        }
    }
}

/// Unpacks a stream of a single tile, which is all an image of up to 64 kB takes.
pub fn unpack(stream: &[u8], size: usize) -> Res<Vec<u8>> {
    let tiles = stream.get(2..4).ok_or("data končí předčasně")?;
    if stream[0] != 4 || stream[1] != !4 {
        return Err("není to GDeflate");
    }
    if tiles != [1, 0] || size > TILE {
        return Err("obrázek je příliš velký");
    }
    // The only tile is preceded by its packed size.
    tile(stream.get(STREAM_HEADER + 4..).ok_or("data končí předčasně")?, size)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What the decoder is to read, in its order: the stream, the bits and their count.
    #[derive(Default)]
    struct Output(Vec<(usize, u64, u32)>, usize);

    impl Output {
        fn put(&mut self, value: usize, count: u32) {
            self.0.push((self.1, value as u64, count));
        }

        fn put_code(&mut self, lengths: &[usize], symbol: usize) {
            let mut code = 0;
            for length in 1..=lengths[symbol] {
                code = (code + if length > 1 { lengths.iter().filter(|&&l| l == length - 1).count() } else { 0 }) << 1;
            }
            code += lengths[..symbol].iter().filter(|&&l| l == lengths[symbol]).count();
            let length = lengths[symbol] as u32;
            self.put(code.reverse_bits() >> (usize::BITS - length), length);
        }

        fn next(&mut self) {
            self.1 = (self.1 + 1) % LANES;
        }

        fn pack(&self, size: usize) -> Vec<u8> {
            let mut lanes = vec![Vec::new(); LANES];
            for &(lane, value, count) in &self.0 {
                lanes[lane].extend((0..count).map(|i| value >> i & 1 == 1));
            }
            let mut taken = [0; LANES];
            let mut words = Vec::new();
            let mut word = |lane: usize| {
                let bits = lanes[lane].iter().skip(taken[lane] * 32).take(32).enumerate();
                words.push(bits.fold(0u32, |w, (i, &bit)| w | u32::from(bit) << i));
                taken[lane] += 1;
            };
            (0..LANES).for_each(&mut word);
            let mut left = [32; LANES];
            for &(lane, _, count) in &self.0 {
                left[lane] -= count;
                if left[lane] < 32 {
                    word(lane);
                    left[lane] += 32;
                }
            }
            let mut stream = vec![4, !4, 1, 0];
            stream.extend((1 | (size as u32) << 2).to_le_bytes());
            stream.extend((words.len() as u32 * 4).to_le_bytes());
            stream.extend(words.iter().flat_map(|w| w.to_le_bytes()));
            stream
        }
    }

    pub(crate) fn pack_stored(data: &[u8]) -> Vec<u8> {
        let mut out = Output::default();
        out.put(1, 3);
        out.put(data.len(), 16);
        for &byte in data {
            out.put(byte.into(), 8);
            out.next();
        }
        out.pack(data.len())
    }

    /// "ab", then a match of 5 bytes 2 back, a "c" and a match of 300 bytes 1 back.
    fn put_text(out: &mut Output, literals: &[usize], offsets: &[usize]) {
        out.1 = 0;
        for symbol in [b'a', b'b'] {
            out.put_code(literals, symbol.into());
            out.next();
        }
        out.put_code(literals, 259);
        out.next();
        out.put_code(literals, b'c'.into());
        out.next();
        out.put_code(literals, 285);
        out.put(297, 16);
        out.next();
        out.put_code(literals, 256);
        out.1 = 2;
        out.put_code(offsets, 1);
        out.1 = 4;
        out.put_code(offsets, 0);
    }

    fn text() -> Vec<u8> {
        [&b"abababac"[..], &[b'c'; 300]].concat()
    }

    #[test]
    fn unpacks_every_block_type() {
        let data: Vec<u8> = (0..1000).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(unpack(&pack_stored(&data), 1000).unwrap(), data);

        let mut out = Output::default();
        out.put(1 | 1 << 1, 3);
        let literals: Vec<usize> = (0..288).map(|s| if s < 144 { 8 } else if s < 256 { 9 } else if s < 280 { 7 } else { 8 }).collect();
        put_text(&mut out, &literals, &[5; 32]);
        assert_eq!(unpack(&out.pack(308), 308).unwrap(), text());

        let mut out = Output::default();
        let literals: Vec<usize> = (0..286).map(|s| if s < 226 { 8 } else { 9 }).collect();
        let mut precode = [0; 19];
        [5, 8, 9, 16].iter().for_each(|&s| precode[s] = 2);
        out.put(1 | 2 << 1, 3);
        out.put(286 - 257, 5);
        out.put(32 - 1, 5);
        out.put(19 - 4, 4);
        for symbol in PRECODE_ORDER {
            out.put(precode[symbol], 3);
            out.next();
        }
        out.1 = 0;
        for &length in &literals {
            out.put_code(&precode, length);
            out.next();
        }
        out.put_code(&precode, 5);
        out.next();
        for _ in 0..5 {
            out.put_code(&precode, 16);
            out.put(3, 2);
            out.next();
        }
        out.put_code(&precode, 5);
        put_text(&mut out, &literals, &[5; 32]);
        assert_eq!(unpack(&out.pack(308), 308).unwrap(), text());
    }

    #[test]
    fn damaged_data_is_an_error() {
        let data = [1; 1000];
        let stream = pack_stored(&data);
        for end in 0..stream.len() {
            assert!(unpack(&stream[..end], data.len()).is_err(), "{end}");
        }
        assert!(unpack(&stream, 999).is_err());
        assert!(unpack(&stream, 1001).is_err());
        assert!(unpack(&stream, TILE + 1).is_err());
        for i in 0..stream.len() {
            for value in [0, 0x55, 0xff] {
                let mut damaged = stream.clone();
                damaged[i] = value;
                let _ = unpack(&damaged, data.len());
            }
        }
    }
}
