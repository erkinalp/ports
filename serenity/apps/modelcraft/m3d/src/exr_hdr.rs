//! `exr/hdr.js` writer side: `isHdr` and `writeHdr` (Radiance RGBE, top-down `-Y h +X w`, flat or per-channel RLE
//! rows), ported from `modelcraft-v0.14.0/app/exr/hdr.js`. The reader is the other half and stays open.

use crate::exr_write::{ExrWriteError, bad};
use crate::js::{max, num_str};

/// `isHdr(bytes)`: a Radiance file starts with `#?`.
pub fn is_hdr(b: &[u8]) -> bool {
    b.len() > 2 && b[0] == 0x23 && b[1] == 0x3f
}

/// `writeHdr(img, {rle})` input: width, height, RGB (or RGBA) samples top row first, and `channels` 3 or 4.
pub struct HdrWriteInput<'a> {
    pub width: f64,
    pub height: f64,
    pub data: &'a [f64],
    pub channels: Option<f64>,
}

/// Radiance's float → RGBE: the largest component sets the exponent; mantissas truncate (decode adds 0.5).
fn to_rgbe(r: f64, g: f64, b: f64) -> [u8; 4] {
    let v = max(max(r, g), b);
    if !(v > 1e-32) {
        return [0, 0, 0, 0];
    }
    if !v.is_finite() {
        return [255, 255, 255, 255];
    }
    let mut e = v.log2().ceil() as i32;
    if 2f64.powi(e) <= v {
        e += 1;
    }
    if 2f64.powi(e - 1) > v {
        e -= 1;
    }
    if e > 127 {
        e = 127;
    }
    let d = 256.0 / 2f64.powi(e);
    let f = |x: f64| -> u8 {
        let y = (x * d).floor();
        if y < 0.0 {
            0
        } else if y > 255.0 {
            255
        } else {
            y as u8
        }
    };
    [f(r), f(g), f(b), (e + 128) as u8]
}

/// `writeHdr(img, {rle = true})`: the Radiance RGBE bytes.
pub fn write_hdr(img: &HdrWriteInput, rle: bool) -> Result<Vec<u8>, ExrWriteError> {
    let ch = img.channels.unwrap_or(3.0);
    let need = img.width * img.height * ch;
    if !(img.width >= 1.0 && img.height >= 1.0) || !(ch == 3.0 || ch == 4.0) || (img.data.len() as f64) < need {
        return Err(bad("size or data"));
    }
    let head = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\nSOFTWARE=CadCraft\n\n-Y {} +X {}\n", num_str(img.height), num_str(img.width));
    let mut out: Vec<u8> = head.into_bytes();
    let w = img.width.ceil() as usize;
    let h = img.height.ceil() as usize;
    let chu = ch as usize;
    let mut px = vec![0u8; w * 4];
    for y in 0..h {
        for x in 0..w {
            let s = (y * w + x) * chu;
            let rgb = to_rgbe(
                img.data.get(s).copied().unwrap_or(f64::NAN),
                img.data.get(s + 1).copied().unwrap_or(f64::NAN),
                img.data.get(s + 2).copied().unwrap_or(f64::NAN),
            );
            px[x * 4..x * 4 + 4].copy_from_slice(&rgb);
        }
        if !rle || w < 8 || w >= 0x8000 {
            out.extend_from_slice(&px);
            continue;
        }
        let mut row: Vec<u8> = vec![2, 2, ((w >> 8) & 255) as u8, (w & 255) as u8];
        for k in 0..4 {
            let mut i = 0usize;
            while i < w {
                let mut run = 1usize;
                while i + run < w && run < 127 && px[(i + run) * 4 + k] == px[i * 4 + k] {
                    run += 1;
                }
                if run >= 3 {
                    row.push((128 + run) as u8);
                    row.push(px[i * 4 + k]);
                    i += run;
                    continue;
                }
                let mut n = 0usize;
                while i + n < w && n < 128 {
                    let j = i + n;
                    if j + 2 < w && px[j * 4 + k] == px[(j + 1) * 4 + k] && px[j * 4 + k] == px[(j + 2) * 4 + k] {
                        break;
                    }
                    n += 1;
                }
                row.push(n as u8);
                for q in 0..n {
                    row.push(px[(i + q) * 4 + k]);
                }
                i += n;
            }
        }
        out.extend_from_slice(&row);
    }
    Ok(out)
}
