// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture of a report: the game's PNG made small enough to travel in an issue comment, as a baseline JPEG (4:4:4, the standard's own
//! Huffman tables). Written here because no crate of the launcher writes JPEG.

/// The most the picture may take of a report (report.rs ROOM).
const MOST: usize = 72_000;
/// Width and quality, tried in turn until it is small enough.
const STEPS: [(usize, u32); 5] = [(960, 60), (960, 40), (800, 35), (640, 30), (480, 25)];

/// None: not a picture, or it cannot be made small enough.
pub fn small(png: &[u8]) -> Option<Vec<u8>> {
    let image = tauri::image::Image::from_bytes(png).ok()?;
    let (w, h) = (image.width() as usize, image.height() as usize);
    if w == 0 || h == 0 || image.rgba().len() < w * h * 4 {
        return None;
    }
    STEPS.iter().map(|(width, quality)| {
        let (rgb, w, h) = shrink(image.rgba(), w, h, *width);
        jpeg(&rgb, w, h, *quality)
    }).find(|j| j.len() <= MOST)
}

/// RGB of the picture at most `width` wide, each pixel the mean of those it covers.
fn shrink(rgba: &[u8], w: usize, h: usize, width: usize) -> (Vec<u8>, usize, usize) {
    let nw = w.min(width);
    let nh = (h * nw / w).max(1);
    let mut out = Vec::with_capacity(nw * nh * 3);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            let mut sum = [0u32; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = &rgba[(sy * w + sx) * 4..];
                    (0..3).for_each(|c| sum[c] += p[c] as u32);
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    (out, nw, nh)
}

// ITU-T T.81 annex K: the example tables every decoder knows
const Q_LUMA: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109,
    103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const Q_CHROMA: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29,
    22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
const DC_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_VALUES: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const AC_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
const AC_VALUES: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42,
    0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35,
    0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67,
    0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98,
    0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
    0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4,
    0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
];

/// (code, length) of each symbol.
fn codes(bits: &[u8; 16], values: &[u8]) -> [(u16, u8); 256] {
    let mut out = [(0, 0); 256];
    let (mut code, mut k) = (0u16, 0);
    for (len, n) in bits.iter().enumerate() {
        for _ in 0..*n {
            out[values[k] as usize] = (code, len as u8 + 1);
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    out
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u8,
}

impl Bits {
    fn put(&mut self, code: u16, len: u8) {
        self.acc = (self.acc << len) | code as u32;
        self.n += len;
        while self.n >= 8 {
            let b = (self.acc >> (self.n - 8)) as u8;
            self.out.push(b);
            if b == 0xff {
                self.out.push(0);
            }
            self.n -= 8;
        }
    }

    /// A value in the way T.81 F.1.2.1 writes it: `size` bits, negative ones less one.
    fn value(&mut self, v: i32, size: u8) {
        let v = if v < 0 { v - 1 } else { v };
        self.put((v & ((1 << size) - 1)) as u16, size);
    }
}

fn size_of(v: i32) -> u8 {
    (32 - v.unsigned_abs().leading_zeros()) as u8
}

fn jpeg(rgb: &[u8], w: usize, h: usize, quality: u32) -> Vec<u8> {
    let scale = if quality < 50 { 5000 / quality } else { 200 - quality * 2 };
    let table = |q: &[u8; 64]| q.map(|v| ((v as u32 * scale + 50) / 100).clamp(1, 255) as u8);
    let quant = [table(&Q_LUMA), table(&Q_CHROMA)];
    let mut out = vec![0xff, 0xd8];
    for (i, q) in quant.iter().enumerate() {
        out.extend([0xff, 0xdb, 0, 67, i as u8]);
        out.extend(ZIGZAG.map(|z| q[z]));
    }
    let [w8, h8] = [w as u16, h as u16].map(u16::to_be_bytes);
    out.extend([0xff, 0xc0, 0, 17, 8, h8[0], h8[1], w8[0], w8[1], 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]);
    for (class, bits, values) in [(0x00, &DC_BITS, &DC_VALUES[..]), (0x10, &AC_BITS, &AC_VALUES[..])] {
        out.extend([0xff, 0xc4, 0, (19 + values.len()) as u8, class]);
        out.extend(bits);
        out.extend(values);
    }
    out.extend([0xff, 0xda, 0, 12, 3, 1, 0, 2, 0, 3, 0, 0, 63, 0]);

    let (dc, ac) = (codes(&DC_BITS, &DC_VALUES), codes(&AC_BITS, &AC_VALUES));
    let cos: [[f32; 8]; 8] = std::array::from_fn(|u| {
        std::array::from_fn(|x| {
            let c = if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
            c / 2.0 * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()
        })
    });
    let mut bits = Bits::default();
    let mut before = [0i32; 3];
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            // the block's pixels, the picture's edge repeated outside it
            let px: [[f32; 3]; 64] = std::array::from_fn(|i| {
                let p = &rgb[((by + i / 8).min(h - 1) * w + (bx + i % 8).min(w - 1)) * 3..];
                let [r, g, b] = [p[0] as f32, p[1] as f32, p[2] as f32];
                [0.299 * r + 0.587 * g + 0.114 * b - 128.0, -0.168736 * r - 0.331264 * g + 0.5 * b, 0.5 * r - 0.418688 * g - 0.081312 * b]
            });
            for c in 0..3 {
                let rows: [f32; 64] = std::array::from_fn(|i| (0..8).map(|x| cos[i % 8][x] * px[i / 8 * 8 + x][c]).sum());
                let q = &quant[c.min(1)];
                let coef: [i32; 64] = std::array::from_fn(|i| {
                    let v: f32 = (0..8).map(|y| cos[i / 8][y] * rows[y * 8 + i % 8]).sum();
                    (v / q[i] as f32).round() as i32
                });
                let diff = coef[0] - before[c];
                before[c] = coef[0];
                let size = size_of(diff);
                bits.put(dc[size as usize].0, dc[size as usize].1);
                bits.value(diff, size);
                let mut zeros = 0;
                for z in &ZIGZAG[1..] {
                    let v = coef[*z];
                    if v == 0 {
                        zeros += 1;
                        continue;
                    }
                    while zeros > 15 {
                        bits.put(ac[0xf0].0, ac[0xf0].1);
                        zeros -= 16;
                    }
                    let size = size_of(v);
                    let (code, len) = ac[(zeros << 4) | size as usize];
                    bits.put(code, len);
                    bits.value(v, size);
                    zeros = 0;
                }
                if zeros > 0 {
                    bits.put(ac[0].0, ac[0].1);
                }
            }
        }
    }
    bits.put(0x7f, 7);
    out.extend(bits.out);
    out.extend([0xff, 0xd9]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_a_small_jpeg() {
        let (w, h) = (200usize, 120usize);
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i % w) as u8, (i / w * 2) as u8, 90, 255]).collect();
        let (rgb, nw, nh) = shrink(&rgba, w, h, 100);
        assert_eq!((nw, nh, rgb.len()), (100, 60, 18_000));
        let j = jpeg(&rgb, nw, nh, 60);
        assert!(j.starts_with(&[0xff, 0xd8]) && j.ends_with(&[0xff, 0xd9]) && j.len() < 6_000, "{}", j.len());
        if let Some(out) = std::env::var_os("REPORT_PICTURE_OUT") {
            std::fs::write(out, &j).unwrap(); // to look at with another decoder
        }
        assert!(small(b"not a picture").is_none());
    }
}
