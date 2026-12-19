//! qr-encode.js (CadCraft 0.14.0, MW.32): a QR code from text. CadCraft's own encoder, ported function for function.
//!
//! Byte mode (UTF-8), versions 1 to 10, error correction L, M, Q or H, the smallest version that fits, the mask with the
//! lowest penalty of the four standard rules, format bits and (from version 7) version bits. The block tables follow
//! the public description of ISO/IEC 18004; the tests check them by their total codewords per version, and the whole
//! encoder against the reference's grids.
//!
//! ```text
//! encode_qr(text, ecc, version)   → Code { size, modules (row by row, 1 = dark), version, ecc, mask, bytes }
//!                                 | Err(max): the most bytes that fit (version 10 at this level)
//! max_bytes(version, ecc) · format_bits(ecc, mask) · penalty(modules, size)
//! runs_of(modules, size)          → the dark runs per row
//! ```
//!
//! Bounds: a symbol is at most 57 × 57 squares (version 10) and holds at most 271 bytes of text (level L); a longer
//! text is refused before anything is built.

/// The largest version this encoder makes.
pub const MAX_VERSION: usize = 10;
/// Codewords of the whole symbol, per version (`QR_TOTAL`).
pub const QR_TOTAL: [usize; 11] = [0, 26, 44, 70, 100, 134, 172, 196, 242, 292, 346];

/// The error correction level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ecc {
    L,
    M,
    Q,
    H,
}

/// The levels in the order the reference lists them (`ECCS`).
pub const ECCS: [Ecc; 4] = [Ecc::L, Ecc::M, Ecc::Q, Ecc::H];

impl Ecc {
    /// The level's letter.
    pub fn letter(self) -> &'static str {
        match self {
            Ecc::L => "L",
            Ecc::M => "M",
            Ecc::Q => "Q",
            Ecc::H => "H",
        }
    }
    /// The level a letter names (upper case, as the reference stores it).
    pub fn from_letter(s: &str) -> Option<Ecc> {
        ECCS.into_iter().find(|e| e.letter() == s)
    }
    /// The two bits the format word carries for the level (`ECC_BITS`).
    fn bits(self) -> u32 {
        match self {
            Ecc::L => 1,
            Ecc::M => 0,
            Ecc::Q => 3,
            Ecc::H => 2,
        }
    }
    fn column(self) -> usize {
        match self {
            Ecc::L => 0,
            Ecc::M => 1,
            Ecc::Q => 2,
            Ecc::H => 3,
        }
    }
}

/// `[ec codewords per block, blocks of the first size, data codewords of each, blocks of the second size, data
/// codewords of each]` for versions 1 to 10, levels L M Q H (`QR_BLOCKS`).
const QR_BLOCKS: [[[usize; 5]; 4]; 10] = [
    [[7, 1, 19, 0, 0], [10, 1, 16, 0, 0], [13, 1, 13, 0, 0], [17, 1, 9, 0, 0]],
    [[10, 1, 34, 0, 0], [16, 1, 28, 0, 0], [22, 1, 22, 0, 0], [28, 1, 16, 0, 0]],
    [[15, 1, 55, 0, 0], [26, 1, 44, 0, 0], [18, 2, 17, 0, 0], [22, 2, 13, 0, 0]],
    [[20, 1, 80, 0, 0], [18, 2, 32, 0, 0], [26, 2, 24, 0, 0], [16, 4, 9, 0, 0]],
    [[26, 1, 108, 0, 0], [24, 2, 43, 0, 0], [18, 2, 15, 2, 16], [22, 2, 11, 2, 12]],
    [[18, 2, 68, 0, 0], [16, 4, 27, 0, 0], [24, 4, 19, 0, 0], [28, 4, 15, 0, 0]],
    [[20, 2, 78, 0, 0], [18, 4, 31, 0, 0], [18, 2, 14, 4, 15], [26, 4, 13, 1, 14]],
    [[24, 2, 97, 0, 0], [22, 2, 38, 2, 39], [22, 4, 18, 2, 19], [26, 4, 14, 2, 15]],
    [[30, 2, 116, 0, 0], [22, 3, 36, 2, 37], [20, 4, 16, 4, 17], [24, 4, 12, 4, 13]],
    [[18, 2, 68, 2, 69], [26, 4, 43, 1, 44], [24, 6, 19, 2, 20], [28, 6, 15, 2, 16]],
];

/// The alignment pattern centers per version (`ALIGN`).
const ALIGN: [&[usize]; 11] =
    [&[], &[], &[6, 18], &[6, 22], &[6, 26], &[6, 30], &[6, 34], &[6, 22, 38], &[6, 24, 42], &[6, 26, 46], &[6, 28, 50]];

/// The block table's row for a version and a level; None outside versions 1 to 10.
pub fn blocks(v: usize, ecc: Ecc) -> Option<[usize; 5]> {
    QR_BLOCKS.get(v.checked_sub(1)?)?.get(ecc.column()).copied()
}

/// Squares per side of a version (`sizeOf`).
pub fn size_of(v: usize) -> usize {
    17 + 4 * v
}

fn data_words(v: usize, ecc: Ecc) -> usize {
    blocks(v, ecc).map_or(0, |[_, a, da, b, db]| a * da + b * db)
}

/// Bytes of text that fit (byte mode: 4 mode bits + 8 or 16 count bits, then the bytes): `maxBytes`. 0 outside
/// versions 1 to 10.
pub fn max_bytes(v: usize, ecc: Ecc) -> usize {
    (data_words(v, ecc) * 8).saturating_sub(4 + if v >= 10 { 16 } else { 8 }) / 8
}

/// Reed–Solomon over GF(256), polynomial 0x11d: the power and logarithm tables.
struct Gf {
    exp: Vec<u8>,
    log: Vec<u8>,
}

impl Gf {
    fn new() -> Gf {
        let mut exp = vec![0u8; 512];
        let mut log = vec![0u8; 256];
        let mut x: usize = 1;
        for i in 0..255usize {
            if let Some(e) = exp.get_mut(i) {
                *e = u8::try_from(x).unwrap_or(0);
            }
            if let Some(l) = log.get_mut(x) {
                *l = u8::try_from(i).unwrap_or(0);
            }
            x <<= 1;
            if x & 0x100 != 0 {
                x ^= 0x11d;
            }
        }
        for i in 255..512usize {
            let v = exp.get(i - 255).copied().unwrap_or(0);
            if let Some(e) = exp.get_mut(i) {
                *e = v;
            }
        }
        Gf { exp, log }
    }
    fn exp(&self, i: usize) -> u8 {
        self.exp.get(i).copied().unwrap_or(0)
    }
    fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            return 0;
        }
        let la = usize::from(self.log.get(usize::from(a)).copied().unwrap_or(0));
        let lb = usize::from(self.log.get(usize::from(b)).copied().unwrap_or(0));
        self.exp(la + lb)
    }
    /// The generator polynomial of `n` error correction codewords (`generator`).
    fn generator(&self, n: usize) -> Vec<u8> {
        let mut g: Vec<u8> = vec![1];
        for i in 0..n {
            let mut next = vec![0u8; g.len() + 1];
            for (j, gj) in g.iter().enumerate() {
                if let Some(s) = next.get_mut(j) {
                    *s ^= *gj;
                }
                if let Some(s) = next.get_mut(j + 1) {
                    *s ^= self.mul(*gj, self.exp(i));
                }
            }
            g = next;
        }
        g
    }
    /// The `nsym` error correction codewords of a block (`rsEncode`).
    fn rs_encode(&self, data: &[u8], nsym: usize) -> Vec<u8> {
        let g = self.generator(nsym);
        let mut res = vec![0u8; nsym];
        for d in data {
            let f = d ^ res.first().copied().unwrap_or(0);
            if !res.is_empty() {
                res.remove(0);
                res.push(0);
            }
            if f != 0 {
                for (j, r) in res.iter_mut().enumerate() {
                    *r ^= self.mul(g.get(j + 1).copied().unwrap_or(0), f);
                }
            }
        }
        res
    }
}

/// BCH(15,5) format word for a level and mask (0 to 7), already xor 0x5412 (`formatBits`).
pub fn format_bits(ecc: Ecc, mask: u32) -> u32 {
    let data = (ecc.bits() << 3) | (mask & 7);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    (((data << 10) | (rem & 0x3ff)) ^ 0x5412) & 0x7fff
}

/// BCH(18,6) version word (versions 7 and up; the version is read as its low 6 bits): `versionBits`.
pub fn version_bits(v: u32) -> u32 {
    let v = v & 0x3f;
    let mut rem = v;
    for _ in 0..12 {
        rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
    }
    (v << 12) | (rem & 0xfff)
}

/// The grid of a version with the function patterns drawn; `func` marks those cells (finders, separators, timing,
/// alignment, format and version areas, dark module).
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub n: usize,
    pub m: Vec<u8>,
    pub func: Vec<u8>,
}

impl Frame {
    /// `set(x, y, d)`: outside the grid nothing happens.
    fn set(&mut self, x: i64, y: i64, dark: bool) {
        let n = i64::try_from(self.n).unwrap_or(0);
        if x < 0 || y < 0 || x >= n || y >= n {
            return;
        }
        let Ok(i) = usize::try_from(y * n + x) else { return };
        if let Some(c) = self.m.get_mut(i) {
            *c = u8::from(dark);
        }
        if let Some(c) = self.func.get_mut(i) {
            *c = 1;
        }
    }
}

/// `frame(v)` for a version 1 to 10 (any other version gives an empty grid).
pub fn frame(v: usize) -> Frame {
    if !(1..=MAX_VERSION).contains(&v) {
        return Frame { n: 0, m: Vec::new(), func: Vec::new() };
    }
    let n = size_of(v);
    let mut f = Frame { n, m: vec![0; n * n], func: vec![0; n * n] };
    let ni = i64::try_from(n).unwrap_or(0);
    for i in 0..ni {
        f.set(6, i, i % 2 == 0);
        f.set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3, 3), (ni - 4, 3), (3, ni - 4)] {
        for dy in -4i64..=4 {
            for dx in -4i64..=4 {
                let d = dx.abs().max(dy.abs());
                f.set(cx + dx, cy + dy, d != 2 && d != 4);
            }
        }
    }
    let pos: &[usize] = ALIGN.get(v).copied().unwrap_or(&[]);
    let last = pos.last().copied().unwrap_or(0);
    for cy in pos {
        for cx in pos {
            // the three finder corners
            if (*cx == 6 && *cy == 6) || (*cx == 6 && *cy == last) || (*cy == 6 && *cx == last) {
                continue;
            }
            let (cxi, cyi) = (i64::try_from(*cx).unwrap_or(0), i64::try_from(*cy).unwrap_or(0));
            for dy in -2i64..=2 {
                for dx in -2i64..=2 {
                    f.set(cxi + dx, cyi + dy, dx.abs().max(dy.abs()) != 1);
                }
            }
        }
    }
    // (8, 6) and (6, 8) belong to the timing patterns and stay as drawn there
    for i in (0..9).filter(|i| *i != 6) {
        f.set(8, i, false);
        f.set(i, 8, false);
    }
    for i in 0..8 {
        f.set(ni - 1 - i, 8, false);
        f.set(8, ni - 1 - i, false);
    }
    f.set(8, ni - 8, true);
    if v >= 7 {
        for i in 0..18i64 {
            let (a, b) = (i / 3, (i % 3) + ni - 11);
            f.set(b, a, false);
            f.set(a, b, false);
        }
    }
    f
}

/// Mask `k` (0 to 7) at row `i`, column `j` (`MASKS[k](i, j)`); any other `k` masks nothing.
pub fn mask_fn(k: u32, i: usize, j: usize) -> bool {
    match k {
        0 => (i + j).is_multiple_of(2),
        1 => i.is_multiple_of(2),
        2 => j.is_multiple_of(3),
        3 => (i + j).is_multiple_of(3),
        4 => (i / 2 + j / 3).is_multiple_of(2),
        5 => ((i * j) % 2) + ((i * j) % 3) == 0,
        6 => (((i * j) % 2) + ((i * j) % 3)).is_multiple_of(2),
        7 => (((i + j) % 2) + ((i * j) % 3)).is_multiple_of(2),
        _ => false,
    }
}

fn put(m: &mut [u8], n: usize, x: usize, y: usize, bit: u32) {
    if let Some(c) = m.get_mut(y * n + x) {
        *c = u8::from(bit & 1 == 1);
    }
}

/// The format bits (and from version 7 the version bits) written into a grid (`placeInfo`).
fn place_info(m: &mut [u8], n: usize, v: usize, ecc: Ecc, mask: u32) {
    if n < 21 {
        return;
    }
    let bits = format_bits(ecc, mask);
    let bit = |b: usize| (bits >> b) & 1;
    for i in 0..=5usize {
        put(m, n, 8, i, bit(i));
    }
    put(m, n, 8, 7, bit(6));
    put(m, n, 8, 8, bit(7));
    put(m, n, 7, 8, bit(8));
    for i in 9..15usize {
        put(m, n, 14 - i, 8, bit(i));
    }
    for i in 0..8usize {
        put(m, n, n - 1 - i, 8, bit(i));
    }
    for i in 8..15usize {
        put(m, n, 8, n - 15 + i, bit(i));
    }
    put(m, n, 8, n - 8, 1);
    if v >= 7 {
        let vb = version_bits(u32::try_from(v).unwrap_or(0));
        for i in 0..18usize {
            let (a, b) = (i / 3, (i % 3) + n - 11);
            let bit = (vb >> i) & 1;
            put(m, n, b, a, bit);
            put(m, n, a, b, bit);
        }
    }
}

/// The cells the codeword bits fill, in order (x, y): `dataOrder`.
pub fn data_order(n: usize, func: &[u8]) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    if n < 2 {
        return cells;
    }
    let mut right = n - 1;
    let mut up = true;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for k in 0..n {
            let y = if up { n - 1 - k } else { k };
            for j in 0..2usize {
                let x = right - j;
                if func.get(y * n + x).copied().unwrap_or(1) == 0 {
                    cells.push((x, y));
                }
            }
        }
        up = !up;
        if right < 2 {
            break;
        }
        right -= 2;
    }
    cells
}

/// The four penalty rules of the standard for a finished grid (runs of 5+, 2×2 blocks, finder-like 1:1:3:1:1 with 4
/// light, dark share): `penalty`.
pub fn penalty(m: &[u8], n: usize) -> u32 {
    let at = |x: usize, y: usize| m.get(y * n + x).copied().unwrap_or(0);
    let mut p: u32 = 0;
    let run_cost = |run: u32| if run >= 5 { 3 + (run - 5) } else { 0 };
    for y in 0..n {
        let mut run = 1u32;
        for x in 1..=n {
            if x < n && at(x, y) == at(x - 1, y) {
                run += 1;
            } else {
                p += run_cost(run);
                run = 1;
            }
        }
    }
    for x in 0..n {
        let mut run = 1u32;
        for y in 1..=n {
            if y < n && at(x, y) == at(x, y - 1) {
                run += 1;
            } else {
                p += run_cost(run);
                run = 1;
            }
        }
    }
    for y in 0..n.saturating_sub(1) {
        for x in 0..n.saturating_sub(1) {
            let c = at(x, y);
            if c == at(x + 1, y) && c == at(x, y + 1) && c == at(x + 1, y + 1) {
                p += 3;
            }
        }
    }
    const PAT: [u8; 7] = [1, 0, 1, 1, 1, 0, 1];
    // `get(a, b)`: row a, place b along it (rows first, then columns)
    for rows in [true, false] {
        let get = |a: usize, b: usize| if rows { at(b, a) } else { at(a, b) };
        for a in 0..n {
            for b in 0..n.saturating_sub(6) {
                if !PAT.iter().enumerate().all(|(k, want)| get(a, b + k) == *want) {
                    continue;
                }
                let before = b >= 4 && (1..=4usize).all(|k| get(a, b - k) == 0);
                let after = b + 10 < n && (7..=10usize).all(|k| get(a, b + k) == 0);
                if before {
                    p += 40;
                }
                if after {
                    p += 40;
                }
            }
        }
    }
    let dark: u32 = m.iter().take(n * n).map(|c| u32::from(*c)).sum();
    if n > 0 {
        let cells = n * n;
        // 10 · floor(|dark · 100 / n² − 50| / 5), in exact halves of a percent of a cell
        let share = (f64::from(dark) * 100.0 / (cells as f64) - 50.0).abs() / 5.0;
        // at most 10 (the whole grid dark or light): the cast is exact
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = share.floor() as u32;
        p += 10 * steps;
    }
    p
}

/// One run of dark squares: `w` squares from column `x` in row `y` (`y` = 0 is the top row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub x: usize,
    pub y: usize,
    pub w: usize,
}

/// Dark runs, row by row (`runsOf`). Joining the runs of one row gives the same cells as the grid.
pub fn runs_of(m: &[u8], n: usize) -> Vec<Run> {
    let at = |x: usize, y: usize| m.get(y * n + x).copied().unwrap_or(0) != 0;
    let mut out = Vec::new();
    for y in 0..n {
        let mut x = 0;
        while x < n {
            if !at(x, y) {
                x += 1;
                continue;
            }
            let mut e = x;
            while e < n && at(e, y) {
                e += 1;
            }
            out.push(Run { x, y, w: e - x });
            x = e;
        }
    }
    out
}

/// A finished symbol.
#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    /// squares per side
    pub size: usize,
    /// row by row, 1 = dark
    pub modules: Vec<u8>,
    pub version: usize,
    pub ecc: Ecc,
    pub mask: u32,
    /// the text's length in UTF-8 bytes
    pub bytes: usize,
}

/// `encodeQr(text, { ecc, version })`: `version` 0 picks the smallest that fits. `Err(max)` when the text does not fit:
/// `max` is the most bytes that fit at this level (version 10).
pub fn encode_qr(text: &str, ecc: Ecc, version: usize) -> Result<Code, usize> {
    let bytes = text.as_bytes();
    let max = max_bytes(MAX_VERSION, ecc);
    let mut v = version;
    if v == 0 {
        v = (1..=MAX_VERSION).find(|k| bytes.len() <= max_bytes(*k, ecc)).unwrap_or(MAX_VERSION + 1);
    }
    if !(1..=MAX_VERSION).contains(&v) || bytes.len() > max_bytes(v, ecc) {
        return Err(max);
    }
    let Some([ec_per, n_a, d_a, n_b, d_b]) = blocks(v, ecc) else { return Err(max) };
    let data_cw = n_a * d_a + n_b * d_b;
    let cb = if v >= 10 { 16 } else { 8 };
    // the bit string: mode 0100, the count, the bytes, the terminator, zeros to a whole byte
    let mut bits: Vec<u8> = Vec::with_capacity(data_cw * 8);
    bits.extend([0, 1, 0, 0]);
    for k in (0..cb).rev() {
        bits.push(u8::from((bytes.len() >> k) & 1 == 1));
    }
    for b in bytes {
        for k in (0..8).rev() {
            bits.push((b >> k) & 1);
        }
    }
    let room = (data_cw * 8).saturating_sub(bits.len());
    bits.extend(std::iter::repeat_n(0, room.min(4)));
    bits.extend(std::iter::repeat_n(0, (8 - (bits.len() % 8)) % 8));
    let mut cw: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0u8, |acc, b| (acc << 1) | (b & 1))).collect();
    let mut pad = 0xecu8;
    while cw.len() < data_cw {
        cw.push(pad);
        pad ^= 0xec ^ 0x11;
    }
    let gf = Gf::new();
    let mut blocks_d: Vec<&[u8]> = Vec::with_capacity(n_a + n_b);
    let mut blocks_e: Vec<Vec<u8>> = Vec::with_capacity(n_a + n_b);
    let mut at = 0usize;
    for b in 0..n_a + n_b {
        let len = if b < n_a { d_a } else { d_b };
        let d = cw.get(at..at + len).unwrap_or(&[]);
        at += len;
        blocks_d.push(d);
        blocks_e.push(gf.rs_encode(d, ec_per));
    }
    let mut all: Vec<u8> = Vec::with_capacity(QR_TOTAL.get(v).copied().unwrap_or(0));
    for i in 0..d_a.max(d_b) {
        for d in &blocks_d {
            if let Some(x) = d.get(i) {
                all.push(*x);
            }
        }
    }
    for i in 0..ec_per {
        for e in &blocks_e {
            all.push(e.get(i).copied().unwrap_or(0));
        }
    }
    let Frame { n, mut m, func } = frame(v);
    let cells = data_order(n, &func);
    for (bi, (x, y)) in cells.iter().enumerate() {
        let bit = all.get(bi >> 3).map_or(0, |byte| (byte >> (7 - (bi & 7))) & 1);
        if let Some(c) = m.get_mut(y * n + x) {
            *c = bit;
        }
    }
    let mut best: Option<(u32, u32, Vec<u8>)> = None;
    for k in 0..8u32 {
        let mut c = m.clone();
        for (x, y) in &cells {
            if mask_fn(k, *y, *x)
                && let Some(cell) = c.get_mut(y * n + x)
            {
                *cell ^= 1;
            }
        }
        place_info(&mut c, n, v, ecc, k);
        let p = penalty(&c, n);
        if best.as_ref().is_none_or(|(bp, _, _)| p < *bp) {
            best = Some((p, k, c));
        }
    }
    let Some((_, mask, modules)) = best else { return Err(max) };
    Ok(Code { size: n, modules, version: v, ecc, mask, bytes: bytes.len() })
}

#[cfg(test)]
mod tests {
    //! Expected values: the reference's `qr-encode.js` run under Node (CadCraft 0.15.0); the grids are its `modules`
    //! packed four squares to a hex digit, row by row. The reference's `bin/test-qr-encode.mjs` is not in the release.
    use super::*;

    fn hex(m: &[u8]) -> String {
        m.chunks(4).map(|c| format!("{:x}", (0..4).fold(0u8, |v, k| (v << 1) | c.get(k).copied().unwrap_or(0)))).collect()
    }

    #[test]
    fn the_block_table_adds_up_to_each_versions_codewords() {
        for (v, total) in QR_TOTAL.iter().enumerate().skip(1) {
            for e in ECCS {
                let [ec, a, da, b, db] = blocks(v, e).expect("a row");
                assert_eq!((a + b) * ec + a * da + b * db, *total, "version {v} level {}", e.letter());
            }
        }
        assert_eq!(QR_TOTAL.len(), MAX_VERSION + 1);
        assert_eq!(blocks(0, Ecc::M), None);
        assert_eq!(blocks(11, Ecc::M), None);
        assert_eq!((size_of(1), size_of(10)), (21, 57));
    }

    #[test]
    fn the_bytes_that_fit_per_version_and_level() {
        let want: [[usize; 4]; 10] = [
            [17, 14, 11, 7],
            [32, 26, 20, 14],
            [53, 42, 32, 24],
            [78, 62, 46, 34],
            [106, 84, 60, 44],
            [134, 106, 74, 58],
            [154, 122, 86, 64],
            [192, 152, 108, 84],
            [230, 180, 130, 98],
            [271, 213, 151, 119],
        ];
        for (i, row) in want.iter().enumerate() {
            for (j, e) in ECCS.into_iter().enumerate() {
                assert_eq!(max_bytes(i + 1, e), row[j], "version {} level {}", i + 1, e.letter());
            }
        }
        assert_eq!(max_bytes(0, Ecc::L), 0);
        assert_eq!(max_bytes(11, Ecc::L), 0);
    }

    #[test]
    fn the_format_and_version_words() {
        let want: [[u32; 8]; 4] = [
            [30660, 29427, 32170, 30877, 26159, 25368, 27713, 26998],
            [21522, 20773, 24188, 23371, 17913, 16590, 20375, 19104],
            [13663, 12392, 16177, 14854, 9396, 8579, 11994, 11245],
            [5769, 5054, 7399, 6608, 1890, 597, 3340, 2107],
        ];
        for (i, e) in ECCS.into_iter().enumerate() {
            for mask in 0..8u32 {
                assert_eq!(format_bits(e, mask), want[i][mask as usize], "level {} mask {mask}", e.letter());
            }
        }
        assert_eq!([7, 8, 9, 10].map(version_bits), [31892, 34236, 39577, 42195]);
        assert_eq!(Ecc::from_letter("Q"), Some(Ecc::Q));
        assert_eq!(Ecc::from_letter("q"), None);
        assert_eq!(Ecc::from_letter(""), None);
    }

    #[test]
    fn the_function_patterns_and_the_order_the_data_fills() {
        // frame(v): n, dark function squares, function squares, data cells, the first data cells
        let f = frame(7);
        assert_eq!(
            (f.n, f.m.iter().map(|c| usize::from(*c)).sum::<usize>(), f.func.iter().map(|c| usize::from(*c)).sum::<usize>()),
            (45, 226, 457)
        );
        let cells = data_order(f.n, &f.func);
        assert_eq!(cells.len(), 1568, "196 codewords of 8 bits");
        assert_eq!(&cells[..6], &[(44, 44), (43, 44), (44, 43), (43, 43), (44, 42), (43, 42)]);
        let f1 = frame(1);
        assert_eq!(
            (f1.n, f1.m.iter().map(|c| usize::from(*c)).sum::<usize>(), f1.func.iter().map(|c| usize::from(*c)).sum::<usize>()),
            (21, 106, 233)
        );
        assert_eq!(data_order(f1.n, &f1.func).len(), 208);
        assert_eq!(frame(0).n, 0);
        assert_eq!(frame(11).n, 0);
        assert!(data_order(0, &[]).is_empty());
    }

    /// text, level → version, size, mask, bytes, penalty, runs, grid
    fn check(text: &str, ecc: Ecc, want: (usize, usize, u32, usize, u32, usize), grid: &str) {
        let c = encode_qr(text, ecc, 0).expect("fits");
        assert_eq!((c.version, c.size, c.mask, c.bytes), (want.0, want.1, want.2, want.3), "{text:?}");
        assert_eq!(hex(&c.modules), grid, "{text:?}");
        assert_eq!(penalty(&c.modules, c.size), want.4, "{text:?}");
        assert_eq!(runs_of(&c.modules, c.size).len(), want.5, "{text:?}");
        assert_eq!(c.ecc, ecc);
    }

    #[test]
    fn the_grids_are_the_references_square_for_square() {
        check(
            "HELLO",
            Ecc::M,
            (1, 21, 4, 5, 332, 114),
            "fed3fc13506e9ebb7525dba8aec15907faafe01f008bf7c8e5cbecace5c88d02e4e300772ffb31504322ba93add0c2ee9cf1048c0fe8fa8",
        );
        check(
            "https://getcadcraft.com",
            Ecc::M,
            (2, 25, 2, 23, 453, 164),
            "fe10bfc117d06eae4bb75ee5dbab2aec179907faaafe010000be0dbe6e5a48afc9ff7c880e14eef6bc8b06aaad75f763a7718b57fa0056c63f91aaf05d51abacffbdd6237eeaec1b046779feb85f8",
        );
        check(
            "https://getcadcraft.com",
            Ecc::H,
            (3, 29, 6, 23, 514, 220),
            "fe7cfbfc12dc906eb2aebb7526a5dba5032ec12d0507faaaafe00f4e001b0990612583af8fa739c84833b19bfb66e50c2351569eebed2a862a5f63344d55a575c436f07423f8b01d7c652dfa804b2473fb9f6a904b5f1aba951f9dd7260bae8ad37f047989dfe0fff80",
        );
        // text that is not ASCII goes in as UTF-8 (22 bytes here)
        check(
            "ünïcödé ✓ 日本",
            Ecc::H,
            (3, 29, 3, 22, 581, 207),
            "fe2febfc13ced06e8d2abb74efe5dbacd5aec10d8507faaaafe0193f0033ce968720a033429ada2b80c07aeaba7d257a7ff02ab8521f08b8112b13e88e034c830667fb0d1a72eecc57f00eff8060f47ffa8b6a70491d15ba4d0f95d69f1daebc8133046022efe7ce310",
        );
        check(
            "",
            Ecc::M,
            (1, 21, 3, 0, 316, 116),
            "feebfc17d06e88bb7515dba22ec10107faafe01800b7625d0249369be5d91838e14f806297fb9ad05bc8ba324dd724aebd3904359fe9940",
        );
        // two block sizes and interleaving (version 6, level L)
        check(
            &"0123456789".repeat(12),
            Ecc::L,
            (6, 41, 2, 120, 897, 436),
            "fe4217a13fc168c71c506e9aa7ca6bb7502d0bd5dba57d3e52ec16c1249107faaaaaaafe0001583500fbece85ed55a1b0bd09470c5d0bd06d59897a17407f73e85ed7ccf6a9f2946f806b06b0468962f42b09605e85ed7644d0bd0946198729f3bcf0871c71824309685ed7eef1cbd0944ff6092497418216b06323e34e85ed70a1f29f29647fbc9249c5d34b5835312e83e85ed644a48bd0946ed06b06b2d72160d60f28385e85eff807d29f2c67fa06b06eb504b42f4113ba89285efe5d41dbd0e86ea718358b90521492782feb4e85e5e0",
        );
        // version bits (from version 7) and mixed blocks: 100 bytes at level Q is version 8
        check(
            &"x".repeat(100),
            Ecc::Q,
            (8, 49, 0, 100, 1241, 635),
            "fe92c1b6e8bfc176a061dfd06eb0bb08446bb757ad688825dba92c3f6ec2ec104b11ddd107faaaaaaaaafe01b6647cef006b17f7faab2fca70bc88080b7f8d70d13130edb5e1f7ddfd2bafc809bbb3c605a0898880b7587d2511130f0bef4f755fd232fa8e999b3c62766c99980b46856a508930f0a56af7ddfd2b2fd8e13bb3c06ded8d4880b47e529fd113ef11549c4ddf128afd8eabbaad845edb1088474fe528fb117ef2254975ddd728e7d8b7bba94185ed88888a35584b1a9115af7bd09b2edd722ea5c3f33a9468f636bcc8a34d9485ad515af98d6c09ddd728e9f5a3bba94103cdeb888a351cdf391115aee1a64d999d72e2e1ebfffafc0048911aa8c77fb287a9992af0478a45ddf12bafb0ffbbbfc5d28d6d88877eeb2a4a1116ef056ba79dde22fe7b0d1bba458",
        );
        // the most this encoder holds: 271 bytes at level L, version 10 (a 16-bit count)
        check(
            &"a".repeat(271),
            Ecc::L,
            (10, 57, 1, 271, 1313, 977),
            "fe8cccaaaaaf3fc17888911112906e8eeefdddddcbb741999aaaaaa5dbac4ccfeaaa92ec15488b11111107faaaaaaaaaaafe01e888c5111000e6c3337eaaab79bacd998aaaaaa86ecfbbaf777736b1368889111101aaaab334aaaab2dc835998aaaaaa87399bbaf777736aea28889111101a269b334aaaab2dd891998aaaaaa841f5bbaf777736ae948889111101a1e27334aaaab2db8dc998aaaaaa865c1bbaf777736b4100889111101b9bfb334aaaab2c7c94998aaaaaa857ffbbbff7773ebb13088c511111a7ab1336aaaabade47499b1aaaa444fff3baff7777eb3bc8880511134a0e2f3376aaab75f071999aaaaa2868803ba2f7776aac0c0880511134ac3053376aaab75f079999aaaaa2835d13ba2f7776ae1280880511134abbcd3376aaab758667999aaaaa2852b3bba2f7776aa2104880511134af6e13376aaab75e83c999aaaaa2869a13ba2f7776abf214880511134a03b1337eaaabfd80479991aaaac47f853baaf7776ab0580884511111aba19333eaaabfddd1b9994aaaa442eb6bbbaf7772af053488a91112a8febd333caaabdc8",
        );
    }

    #[test]
    fn a_text_that_does_not_fit_is_refused_with_the_most_that_does() {
        assert_eq!(encode_qr(&"a".repeat(272), Ecc::L, 0), Err(271));
        assert_eq!(encode_qr(&"a".repeat(120), Ecc::H, 0), Err(119));
        // a megabyte is refused as fast: nothing is built first
        assert_eq!(encode_qr(&"a".repeat(1 << 20), Ecc::M, 0), Err(213));
        // a version asked for: out of range, or too small for the text
        assert_eq!(encode_qr("abc", Ecc::M, 11), Err(213));
        assert_eq!(encode_qr(&"a".repeat(30), Ecc::M, 1), Err(213));
        let c = encode_qr("abc", Ecc::M, 3).expect("version 3 holds it");
        assert_eq!((c.version, c.size, c.mask), (3, 29, 6));
        assert_eq!(
            hex(&c.modules),
            "fea773fc15f9506eb382bb746665dbac50aec1170507faaaafe0004f009f8f94bf84911a73a49f45b956bce87de66fca142e75782d663494dd1436f94bf462c35337dbbbd3f2cb0a2c2bc2fd807a6c53fb362b90539512baa5dfbdd4554c2e8c2cbf04d21b9fedef7a0"
        );
    }

    #[test]
    fn the_dark_runs_of_a_grid_row_by_row() {
        let c = encode_qr("HELLO", Ecc::M, 0).expect("fits");
        let r = runs_of(&c.modules, c.size);
        let first: Vec<(usize, usize, usize)> = r.iter().take(8).map(|r| (r.x, r.y, r.w)).collect();
        assert_eq!(first, [(0, 0, 7), (8, 0, 2), (11, 0, 1), (14, 0, 7), (0, 1, 1), (6, 1, 1), (9, 1, 2), (12, 1, 1)]);
        // the runs cover exactly the dark squares
        let dark: usize = c.modules.iter().map(|m| usize::from(*m)).sum();
        assert_eq!(r.iter().map(|r| r.w).sum::<usize>(), dark);
        assert!(runs_of(&[], 0).is_empty());
        assert_eq!(runs_of(&[1, 1, 0, 1], 2), [Run { x: 0, y: 0, w: 2 }, Run { x: 1, y: 1, w: 1 }]);
    }
}
