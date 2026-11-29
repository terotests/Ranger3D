// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pictures read on the CPU, small: what a textured mesh looks like where the
//! host cannot sample its picture per pixel (the painter, a VR phone's
//! stereo picture, WebGL 1) and the 3D world's glTF models, whose corners
//! are coloured. The engine then colours each face (or corner) by the
//! picture under it, so a small picture is all it needs: a PNG is read whole
//! and shrunk, a JPEG only to its blocks' mean colours (an eighth of its
//! size, no inverse DCT), both to at most `MAX` pixels a side.
//!
//! PNG: grey, RGB, palette, grey + alpha, RGBA; 1–16 bits; not interlaced.
//! JPEG: baseline and extended Huffman (SOF0, SOF1), grey or YCbCr, any
//! sampling; progressive and arithmetic-coded files are not read (None).

/// The longest side kept.
pub const MAX: usize = 256;

/// RGB, 0..255, row by row from the top.
pub struct Pic {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

impl Pic {
    /// The colour (0..1) at u, v: 0, 0 the top left corner, 1, 1 the bottom
    /// right (glTF's), repeating past them; bilinear.
    pub fn sample(&self, u: f64, v: f64) -> [f64; 3] {
        if self.w == 0 || self.h == 0 {
            return [1.0; 3];
        }
        let x = u.rem_euclid(1.0) * self.w as f64 - 0.5;
        let y = v.rem_euclid(1.0) * self.h as f64 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (ax, ay) = (x - x0, y - y0);
        let wrap = |i: f64, n: usize| (i as i64).rem_euclid(n as i64) as usize;
        let (i0, i1, j0, j1) = (wrap(x0, self.w), wrap(x0 + 1.0, self.w), wrap(y0, self.h), wrap(y0 + 1.0, self.h));
        let g = |i: usize, j: usize, c: usize| self.px[j * self.w + i][c] as f64;
        let mut out = [0.0; 3];
        for (c, o) in out.iter_mut().enumerate() {
            let top = g(i0, j0, c) * (1.0 - ax) + g(i1, j0, c) * ax;
            let bot = g(i0, j1, c) * (1.0 - ax) + g(i1, j1, c) * ax;
            *o = (top * (1.0 - ay) + bot * ay) / 255.0;
        }
        out
    }

    /// Box-shrunk so that no side is over `MAX`.
    fn shrink(self) -> Pic {
        let k = (self.w.max(self.h) + MAX - 1) / MAX;
        if k <= 1 {
            return self;
        }
        let (w, h) = ((self.w + k - 1) / k, (self.h + k - 1) / k);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let (mut s, mut n) = ([0u32; 3], 0u32);
                for yy in y * k..((y + 1) * k).min(self.h) {
                    for xx in x * k..((x + 1) * k).min(self.w) {
                        let p = self.px[yy * self.w + xx];
                        s[0] += p[0] as u32;
                        s[1] += p[1] as u32;
                        s[2] += p[2] as u32;
                        n += 1;
                    }
                }
                let n = n.max(1);
                px.push([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]);
            }
        }
        Pic { w, h, px }
    }
}

/// A PNG or JPEG file; None when it is neither or not one this reads.
pub fn decode(b: &[u8]) -> Option<Pic> {
    let p = if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        png(b)?
    } else if b.starts_with(&[0xff, 0xd8]) {
        jpeg(b)?
    } else {
        return None;
    };
    if p.w == 0 || p.h == 0 || p.px.len() != p.w * p.h {
        return None;
    }
    Some(p.shrink())
}

fn png(b: &[u8]) -> Option<Pic> {
    if b.len() < 33 {
        return None;
    }
    let be32 = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let (mut w, mut h, mut depth, mut color) = (0usize, 0usize, 0usize, 0u8);
    let mut pal: Vec<[u8; 3]> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut i = 8;
    while i + 8 <= b.len() {
        let len = be32(i);
        let kind = &b[i + 4..i + 8];
        let d = i + 8;
        if d + len > b.len() {
            break;
        }
        match kind {
            b"IHDR" if len >= 13 => {
                w = be32(d);
                h = be32(d + 4);
                depth = b[d + 8] as usize;
                color = b[d + 9];
                if b[d + 12] != 0 {
                    return None;
                }
            }
            b"PLTE" => pal = b[d..d + len].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            b"IDAT" => idat.extend_from_slice(&b[d..d + len]),
            b"IEND" => break,
            _ => {}
        }
        i = d + len + 4;
    }
    let ch = match color {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    if w == 0 || h == 0 || w.saturating_mul(h) > 1 << 26 || ![1, 2, 4, 8, 16].contains(&depth) || idat.len() < 2 || (color == 3 && pal.is_empty()) {
        return None;
    }
    let bits = ch * depth;
    let stride = (w * bits + 7) / 8;
    let bpp = (bits / 8).max(1);
    let raw = crate::heights::inflate(&idat[2..], (stride + 1) * h)?;
    if raw.len() < (stride + 1) * h {
        return None;
    }
    let mut rows = vec![0u8; stride * h];
    for y in 0..h {
        let f = raw[y * (stride + 1)];
        for x in 0..stride {
            let s = raw[y * (stride + 1) + 1 + x] as i32;
            let a = if x >= bpp { rows[y * stride + x - bpp] as i32 } else { 0 };
            let up = if y > 0 { rows[(y - 1) * stride + x] as i32 } else { 0 };
            let c = if x >= bpp && y > 0 { rows[(y - 1) * stride + x - bpp] as i32 } else { 0 };
            let pred = match f {
                0 => 0,
                1 => a,
                2 => up,
                3 => (a + up) / 2,
                4 => {
                    let p = a + up - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - up).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { up } else { c }
                }
                _ => return None,
            };
            rows[y * stride + x] = (s + pred) as u8;
        }
    }
    // sample k of row y, scaled to 0..255 (a palette index as it is)
    let sample = |y: usize, k: usize| -> u8 {
        let r = &rows[y * stride..(y + 1) * stride];
        match depth {
            8 => r[k],
            16 => r[k * 2],
            _ => {
                let bit = k * depth;
                let v = (r[bit / 8] >> (8 - depth - bit % 8)) & ((1 << depth) - 1) as u8;
                if color == 3 { v } else { (v as u32 * 255 / ((1 << depth) - 1)) as u8 }
            }
        }
    };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let k = x * ch;
            px.push(match color {
                0 | 4 => { let g = sample(y, k); [g, g, g] }
                3 => *pal.get(sample(y, k) as usize).unwrap_or(&[0, 0, 0]),
                _ => [sample(y, k), sample(y, k + 1), sample(y, k + 2)],
            });
        }
    }
    Some(Pic { w, h, px })
}

/// A Huffman table: codes by length (JPEG's canonical order).
#[derive(Clone, Default)]
struct Huff {
    maxcode: [i32; 18],
    valptr: [i32; 17],
    mincode: [i32; 17],
    vals: Vec<u8>,
}

impl Huff {
    fn new(counts: &[u8], vals: &[u8]) -> Huff {
        let mut h = Huff { maxcode: [-1; 18], vals: vals.to_vec(), ..Default::default() };
        let (mut code, mut k) = (0i32, 0i32);
        for l in 1..=16 {
            let n = counts[l - 1] as i32;
            h.valptr[l] = k;
            h.mincode[l] = code;
            code += n;
            k += n;
            h.maxcode[l] = if n > 0 { code - 1 } else { -1 };
            code <<= 1;
        }
        h.maxcode[17] = i32::MAX;
        h
    }
}

struct BitIn<'a> {
    b: &'a [u8],
    at: usize,
    acc: u32,
    n: u32,
}

impl<'a> BitIn<'a> {
    fn bit(&mut self) -> u32 {
        if self.n == 0 {
            let mut byte = 0u32;
            if self.at < self.b.len() {
                let c = self.b[self.at];
                if c == 0xff {
                    let next = self.b.get(self.at + 1).copied().unwrap_or(0);
                    if next == 0 {
                        self.at += 2;
                        byte = 0xff;
                    }
                    // a marker: zeros from here (the scan has ended)
                } else {
                    self.at += 1;
                    byte = c as u32;
                }
            }
            self.acc = byte;
            self.n = 8;
        }
        self.n -= 1;
        (self.acc >> self.n) & 1
    }
    fn bits(&mut self, n: u32) -> i32 {
        let mut v = 0i32;
        for _ in 0..n {
            v = (v << 1) | self.bit() as i32;
        }
        v
    }
    fn decode(&mut self, h: &Huff) -> Option<u8> {
        let mut code = self.bit() as i32;
        for l in 1..=16 {
            if h.maxcode[l] >= 0 && code <= h.maxcode[l] {
                return h.vals.get((h.valptr[l] + code - h.mincode[l]) as usize).copied();
            }
            code = (code << 1) | self.bit() as i32;
        }
        None
    }
    /// past a restart marker
    fn restart(&mut self) {
        self.n = 0;
        while self.at + 1 < self.b.len() && !(self.b[self.at] == 0xff && (0xd0..=0xd7).contains(&self.b[self.at + 1])) {
            self.at += 1;
        }
        self.at = (self.at + 2).min(self.b.len());
    }
}

fn extend(v: i32, n: u32) -> i32 {
    if n == 0 { 0 } else if v < 1 << (n - 1) { v - (1 << n) + 1 } else { v }
}

struct Comp {
    id: u8,
    h: usize,
    v: usize,
    tq: usize,
    /// the mean of each 8×8 block, its plane `bw` blocks wide
    plane: Vec<f32>,
    bw: usize,
    bh: usize,
}

fn jpeg(b: &[u8]) -> Option<Pic> {
    let mut q = vec![[1u16; 64]; 4];
    let mut dc = vec![Huff::default(); 4];
    let mut ac = vec![Huff::default(); 4];
    let mut comps: Vec<Comp> = Vec::new();
    let (mut w, mut h, mut ri) = (0usize, 0usize, 0usize);
    let (mut hmax, mut vmax) = (1usize, 1usize);
    let mut i = 2;
    let be16 = |i: usize| ((b[i] as usize) << 8) | b[i + 1] as usize;
    while i + 4 <= b.len() {
        if b[i] != 0xff {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        if m == 0xff || m == 0x01 || (0xd0..=0xd7).contains(&m) {
            i += if m == 0xff { 1 } else { 2 };
            continue;
        }
        if m == 0xd9 {
            break;
        }
        let len = be16(i + 2);
        let d = i + 4;
        let end = (i + 2 + len).min(b.len());
        if len < 2 || d > end {
            return None;
        }
        match m {
            0xdb => {
                let mut k = d;
                while k < end {
                    let (pq, tq) = ((b[k] >> 4) as usize, (b[k] & 15) as usize & 3);
                    k += 1;
                    for z in 0..64 {
                        let v = if pq == 0 { b.get(k + z).copied().unwrap_or(1) as u16 } else { ((b.get(k + z * 2).copied().unwrap_or(0) as u16) << 8) | b.get(k + z * 2 + 1).copied().unwrap_or(1) as u16 };
                        q[tq][z] = v;
                    }
                    k += if pq == 0 { 64 } else { 128 };
                }
            }
            0xc0 | 0xc1 => {
                if d + 6 > end {
                    return None;
                }
                h = be16(d + 1);
                w = be16(d + 3);
                let nf = b[d + 5] as usize;
                if nf != 1 && nf != 3 || d + 6 + nf * 3 > end {
                    return None;
                }
                for c in 0..nf {
                    let k = d + 6 + c * 3;
                    let (hh, vv) = (((b[k + 1] >> 4) as usize).clamp(1, 4), ((b[k + 1] & 15) as usize).clamp(1, 4));
                    comps.push(Comp { id: b[k], h: hh, v: vv, tq: (b[k + 2] & 3) as usize, plane: Vec::new(), bw: 0, bh: 0 });
                }
                hmax = comps.iter().map(|c| c.h).max().unwrap_or(1);
                vmax = comps.iter().map(|c| c.v).max().unwrap_or(1);
                if w == 0 || h == 0 || w * h > 1 << 26 {
                    return None;
                }
                let (mx, my) = ((w + 8 * hmax - 1) / (8 * hmax), (h + 8 * vmax - 1) / (8 * vmax));
                for c in comps.iter_mut() {
                    c.bw = mx * c.h;
                    c.bh = my * c.v;
                    c.plane = vec![0.0; c.bw * c.bh];
                }
            }
            0xc2 | 0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return None,
            0xc4 => {
                let mut k = d;
                while k + 17 <= end {
                    let (tc, th) = (b[k] >> 4, (b[k] & 15) as usize & 3);
                    let counts = &b[k + 1..k + 17];
                    let n: usize = counts.iter().map(|&c| c as usize).sum();
                    if k + 17 + n > end {
                        return None;
                    }
                    let t = Huff::new(counts, &b[k + 17..k + 17 + n]);
                    if tc == 0 { dc[th] = t } else { ac[th] = t }
                    k += 17 + n;
                }
            }
            0xdd => ri = be16(d),
            0xda => {
                if comps.is_empty() {
                    return None;
                }
                let ns = b[d] as usize;
                let mut scan: Vec<(usize, usize, usize)> = Vec::new();
                for s in 0..ns {
                    let k = d + 1 + s * 2;
                    let ci = comps.iter().position(|c| c.id == b[k])?;
                    scan.push((ci, (b[k + 1] >> 4) as usize & 3, (b[k + 1] & 15) as usize & 3));
                }
                let mut bits = BitIn { b, at: end, acc: 0, n: 0 };
                let mut pred = vec![0i32; comps.len()];
                let (mx, my) = ((w + 8 * hmax - 1) / (8 * hmax), (h + 8 * vmax - 1) / (8 * vmax));
                // one component alone: its own blocks, one an MCU
                let units: Vec<(usize, usize, usize)> = if scan.len() == 1 {
                    let c = &comps[scan[0].0];
                    let (cw, chh) = ((w * c.h + hmax - 1) / hmax, (h * c.v + vmax - 1) / vmax);
                    let (nx, ny) = ((cw + 7) / 8, (chh + 7) / 8);
                    (0..ny).flat_map(|y| (0..nx).map(move |x| (0usize, x, y))).collect()
                } else {
                    (0..my).flat_map(|y| (0..mx).map(move |x| (1usize, x, y))).collect()
                };
                for (n, &(kind, ux, uy)) in units.iter().enumerate() {
                    if ri > 0 && n > 0 && n % ri == 0 {
                        bits.restart();
                        pred.iter_mut().for_each(|p| *p = 0);
                    }
                    for &(ci, td, ta) in scan.iter() {
                        let (ch, cv) = if kind == 0 { (1, 1) } else { (comps[ci].h, comps[ci].v) };
                        for by in 0..cv {
                            for bx in 0..ch {
                                let t = bits.decode(&dc[td])? as u32;
                                let diff = extend(bits.bits(t), t);
                                pred[ci] += diff;
                                // the AC terms are read past, not used
                                let mut k = 1;
                                while k < 64 {
                                    let rs = bits.decode(&ac[ta])?;
                                    let (r, s) = ((rs >> 4) as usize, (rs & 15) as u32);
                                    if s == 0 {
                                        if r != 15 {
                                            break;
                                        }
                                        k += 16;
                                        continue;
                                    }
                                    k += r;
                                    bits.bits(s);
                                    k += 1;
                                }
                                let c = &mut comps[ci];
                                let (x, y) = if kind == 0 { (ux, uy) } else { (ux * ch + bx, uy * cv + by) };
                                if x < c.bw && y < c.bh {
                                    c.plane[y * c.bw + x] = pred[ci] as f32 * q[c.tq][0] as f32 / 8.0 + 128.0;
                                }
                            }
                        }
                    }
                }
                i = bits.at;
                continue;
            }
            _ => {}
        }
        i = end;
    }
    if comps.is_empty() || w == 0 {
        return None;
    }
    // the picture at a block a pixel (Y's blocks)
    let (pw, ph) = (((w + 7) / 8).max(1), ((h + 7) / 8).max(1));
    let at = |c: &Comp, x: usize, y: usize| -> f32 {
        let (cx, cy) = ((x * c.h / hmax).min(c.bw - 1), (y * c.v / vmax).min(c.bh - 1));
        c.plane[cy * c.bw + cx]
    };
    let mut px = Vec::with_capacity(pw * ph);
    for y in 0..ph {
        for x in 0..pw {
            let cl = |v: f32| v.round().clamp(0.0, 255.0) as u8;
            if comps.len() == 1 {
                let g = cl(at(&comps[0], x, y));
                px.push([g, g, g]);
            } else {
                let (yy, cb, cr) = (at(&comps[0], x, y), at(&comps[1], x, y) - 128.0, at(&comps[2], x, y) - 128.0);
                px.push([cl(yy + 1.402 * cr), cl(yy - 0.344136 * cb - 0.714136 * cr), cl(yy + 1.772 * cb)]);
            }
        }
    }
    Some(Pic { w: pw, h: ph, px })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A stored (uncompressed) zlib stream.
    fn zlib_stored(data: &[u8]) -> Vec<u8> {
        let mut z = vec![0x78, 0x01, 1];
        let n = data.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(data);
        z.extend_from_slice(&[0, 0, 0, 0]);
        z
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8], d: &[u8]) {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(d);
        out.extend_from_slice(&[0, 0, 0, 0]);
    }

    pub fn png_rgb(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..h {
            raw.push(0);
            for x in 0..w {
                raw.extend_from_slice(&f(x, y));
            }
        }
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut ih = Vec::new();
        ih.extend_from_slice(&(w as u32).to_be_bytes());
        ih.extend_from_slice(&(h as u32).to_be_bytes());
        ih.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(&mut b, b"IHDR", &ih);
        chunk(&mut b, b"IDAT", &zlib_stored(&raw));
        chunk(&mut b, b"IEND", &[]);
        b
    }

    #[test]
    fn reads_a_png_and_samples_it() {
        // left half red, right half blue
        let b = png_rgb(4, 2, |x, _| if x < 2 { [255, 0, 0] } else { [0, 0, 255] });
        let p = decode(&b).unwrap();
        assert_eq!((p.w, p.h), (4, 2));
        let l = p.sample(0.25, 0.5);
        let r = p.sample(0.75, 0.5);
        assert!(l[0] > 0.9 && l[2] < 0.1, "{:?}", l);
        assert!(r[2] > 0.9 && r[0] < 0.1, "{:?}", r);
        // a palette picture, 2 bits a pixel
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut ih = Vec::new();
        ih.extend_from_slice(&4u32.to_be_bytes());
        ih.extend_from_slice(&1u32.to_be_bytes());
        ih.extend_from_slice(&[2, 3, 0, 0, 0]);
        chunk(&mut b, b"IHDR", &ih);
        chunk(&mut b, b"PLTE", &[0, 0, 0, 255, 255, 255, 0, 255, 0, 9, 9, 9]);
        chunk(&mut b, b"IDAT", &zlib_stored(&[0, 0b00_01_10_11]));
        chunk(&mut b, b"IEND", &[]);
        let p = decode(&b).unwrap();
        assert_eq!(p.px, vec![[0, 0, 0], [255, 255, 255], [0, 255, 0], [9, 9, 9]]);
    }

    #[test]
    fn shrinks_big_pictures() {
        let b = png_rgb(600, 10, |_, _| [10, 20, 30]);
        let p = decode(&b).unwrap();
        assert!(p.w <= MAX && p.h >= 1, "{}x{}", p.w, p.h);
        assert_eq!(p.px[0], [10, 20, 30]);
    }

    /// A one-block grey baseline JPEG whose only coefficient is DC = `dc`
    /// (quantiser 1): its mean is dc / 8 + 128.
    fn jpeg_grey(dc: i32) -> Vec<u8> {
        let mut b = vec![0xff, 0xd8];
        // quantisers all 1
        b.extend_from_slice(&[0xff, 0xdb, 0, 67, 0]);
        b.extend_from_slice(&[1; 64]);
        b.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 8, 0, 8, 1, 1, 0x11, 0]);
        // DC table: one code of length 1 ("0") for category 8; AC table: "0" for EOB
        let mut counts = [0u8; 16];
        counts[0] = 1;
        b.extend_from_slice(&[0xff, 0xc4, 0, 20, 0x00]);
        b.extend_from_slice(&counts);
        b.push(8);
        b.extend_from_slice(&[0xff, 0xc4, 0, 20, 0x10]);
        b.extend_from_slice(&counts);
        b.push(0);
        b.extend_from_slice(&[0xff, 0xda, 0, 8, 1, 1, 0x00, 0, 63, 0]);
        // bits: DC code "0", 8 bits of the value, AC "0" (EOB), padded with 1s
        let v = if dc >= 0 { dc as u32 } else { (dc + 255) as u32 };
        let bits: u32 = (0 << 9) | (v << 1) | 0;
        let word = (bits << (16 - 10)) | ((1 << 6) - 1);
        for byte in [(word >> 8) as u8, word as u8] {
            b.push(byte);
            if byte == 0xff {
                b.push(0);
            }
        }
        b.extend_from_slice(&[0xff, 0xd9]);
        b
    }

    #[test]
    fn reads_a_jpeg_to_its_block_means() {
        let p = decode(&jpeg_grey(200)).unwrap();
        assert_eq!((p.w, p.h), (1, 1));
        assert_eq!(p.px[0], [153, 153, 153]);
        let p = decode(&jpeg_grey(-200)).unwrap();
        assert_eq!(p.px[0], [103, 103, 103]);
        // progressive: not read
        let mut prog = jpeg_grey(0);
        let at = prog.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        prog[at + 1] = 0xc2;
        assert!(decode(&prog).is_none());
        assert!(decode(b"not a picture").is_none());
    }
}
