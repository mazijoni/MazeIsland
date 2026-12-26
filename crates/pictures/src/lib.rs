//! Website icons come in kinds Android can't open itself: SVG drawings, and .ico files with old-style bitmaps inside.

use resvg::{tiny_skia, usvg};

/// Straight (not premultiplied) ARGB.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

pub enum Icon {
    Picture(Picture),
    /// An ordinary PNG that was wrapped in an .ico, as a range of the input. Android can open it.
    Png(std::ops::Range<usize>),
}

pub fn decode(data: &[u8], size: u32) -> Option<Icon> {
    if data.starts_with(&[0, 0, 1, 0]) {
        return ico(data);
    }
    // Looks like text with an <svg> in it.
    let head = &data[..data.len().min(4096)];
    let is_svg = head.windows(4).any(|w| w.eq_ignore_ascii_case(b"<svg"));
    if is_svg {
        svg(data, size).map(Icon::Picture)
    } else {
        None
    }
}

fn svg(data: &[u8], size: u32) -> Option<Picture> {
    // Pictures inside the drawing are left out, so it can't make the app read files from the phone.
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let tree = usvg::Tree::from_data(data, &usvg::Options::default(), &resolvers).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = size as f32 / w.max(h);
    let mut map = tiny_skia::Pixmap::new(size, size)?;
    let (dx, dy) = (
        (size as f32 - w * scale) / 2.0,
        (size as f32 - h * scale) / 2.0,
    );
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy),
        &mut map.as_mut(),
    );
    let pixels: Vec<u32> = map
        .pixels()
        .iter()
        .map(|p| {
            let c = p.demultiply();
            u32::from_be_bytes([c.alpha(), c.red(), c.green(), c.blue()])
        })
        .collect();
    // A drawing that came out empty is no icon.
    pixels.iter().any(|p| p >> 24 > 40).then_some(Picture {
        width: size as usize,
        height: size as usize,
        pixels,
    })
}

fn u16_at(d: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn u32_at(d: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize)
}

fn ico(data: &[u8]) -> Option<Icon> {
    let mut entries = Vec::new();
    for i in 0..u16_at(data, 4)?.min(64) {
        let e = 6 + i * 16;
        let width = match *data.get(e)? {
            0 => 256,
            w => w as usize,
        };
        entries.push((
            width,
            u16_at(data, e + 6)?,
            u32_at(data, e + 8)?,
            u32_at(data, e + 12)?,
        ));
    }
    // Largest first, then the most colours.
    entries.sort_by_key(|e| std::cmp::Reverse((e.0, e.1)));
    entries.into_iter().find_map(|(_, _, len, at)| {
        let end = at.checked_add(len)?.min(data.len());
        let part = data.get(at..end)?;
        if part.starts_with(b"\x89PNG") {
            return Some(Icon::Png(at..end));
        }
        bitmap(part).map(Icon::Picture)
    })
}

/// A Windows bitmap without its file header: colours bottom-up, followed by a one-bit mask of what's see-through.
fn bitmap(d: &[u8]) -> Option<Picture> {
    let header = u32_at(d, 0)?;
    let width = u32_at(d, 4)?;
    let height = u32_at(d, 8)? / 2;
    let bits = u16_at(d, 14)?;
    if header < 40
        || width == 0
        || height == 0
        || width > 1024
        || height > 1024
        || u32_at(d, 16)? != 0
    {
        return None;
    }
    let colors = match (bits, u32_at(d, 32)?) {
        (1 | 4 | 8, 0) => 1 << bits,
        (1 | 4 | 8, n) => n.min(256),
        (24 | 32, _) => 0,
        _ => return None,
    };
    let palette = header;
    let rows = palette + colors * 4;
    let stride = (width * bits).div_ceil(32) * 4;
    let mask = rows + stride * height;
    let mask_stride = width.div_ceil(32) * 4;
    let mut pixels = vec![0u32; width * height];
    for y in 0..height {
        let row = d.get(rows + (height - 1 - y) * stride..)?.get(..stride)?;
        for x in 0..width {
            let (color, alpha) = match bits {
                32 => {
                    let p = &row[x * 4..x * 4 + 4];
                    (u32::from_be_bytes([0, p[2], p[1], p[0]]), p[3])
                }
                24 => {
                    let p = &row[x * 3..x * 3 + 3];
                    (u32::from_be_bytes([0, p[2], p[1], p[0]]), 255)
                }
                _ => {
                    let per_byte = 8 / bits;
                    let shift = 8 - bits * (x % per_byte + 1);
                    let index = (row[x / per_byte] as usize >> shift) & ((1 << bits) - 1);
                    let p = d.get(palette + index * 4..palette + index * 4 + 4)?;
                    (u32::from_be_bytes([0, p[2], p[1], p[0]]), 255)
                }
            };
            pixels[y * width + x] = (alpha as u32) << 24 | color;
        }
    }
    // Old 32-bit icons leave the alpha at zero everywhere and only use the mask.
    let use_mask = bits != 32 || pixels.iter().all(|p| p >> 24 == 0);
    if use_mask {
        for y in 0..height {
            for x in 0..width {
                let byte = d
                    .get(mask + (height - 1 - y) * mask_stride + x / 8)
                    .copied()
                    .unwrap_or(0);
                let clear = byte >> (7 - x % 8) & 1 == 1;
                let p = &mut pixels[y * width + x];
                *p = if clear { 0 } else { *p | 0xFF00_0000 };
            }
        }
    }
    Some(Picture {
        width,
        height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_svg() {
        let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 20"><rect width="10" height="20" fill="#f00"/></svg>"##;
        let Some(Icon::Picture(p)) = decode(svg, 64) else {
            panic!()
        };
        assert_eq!((p.width, p.height), (64, 64));
        assert_eq!(p.pixels[32 * 64 + 32], 0xFFFF_0000);
        assert_eq!(p.pixels[32 * 64 + 2] >> 24, 0, "kept its shape");
        assert!(
            decode(
                b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/>",
                64
            )
            .is_none()
        );
        assert!(decode(b"<html><svg><broken", 64).is_none());
    }

    fn ico_file(parts: &[(u8, u16, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0, parts.len() as u8, 0];
        let mut at = 6 + 16 * parts.len();
        for (w, bits, data) in parts {
            out.extend([*w, *w, 0, 0, 1, 0]);
            out.extend(bits.to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((at as u32).to_le_bytes());
            at += data.len();
        }
        parts.iter().for_each(|p| out.extend(&p.2));
        out
    }

    fn header(w: u32, bits: u16) -> Vec<u8> {
        let mut h = Vec::new();
        h.extend(40u32.to_le_bytes());
        h.extend(w.to_le_bytes());
        h.extend((w * 2).to_le_bytes());
        h.extend(1u16.to_le_bytes());
        h.extend(bits.to_le_bytes());
        h.extend([0; 24]);
        h
    }

    #[test]
    fn reads_old_icons() {
        // 2x2, 24 bits: bottom row blue and green, top row red and see-through.
        let mut b = header(2, 24);
        b.extend([255, 0, 0, 0, 255, 0, 0, 0]);
        b.extend([0, 0, 255, 9, 9, 9, 0, 0]);
        b.extend([0, 0, 0, 0, 0b0100_0000, 0, 0, 0]);
        let Some(Icon::Picture(p)) = decode(&ico_file(&[(2, 24, b)]), 64) else {
            panic!()
        };
        assert_eq!(p.pixels, [0xFFFF_0000, 0, 0xFF00_00FF, 0xFF00_FF00]);

        // 8 columns, one bit each, two colours.
        let mut b = header(8, 1);
        b.extend([0, 0, 0, 0, 255, 255, 255, 0]);
        b.extend([0b1010_0000, 0, 0, 0].repeat(8));
        b.extend([0; 32]);
        let Some(Icon::Picture(p)) = decode(&ico_file(&[(8, 1, b)]), 64) else {
            panic!()
        };
        assert_eq!(
            p.pixels[..4],
            [0xFFFF_FFFF, 0xFF00_0000, 0xFFFF_FFFF, 0xFF00_0000]
        );
    }

    #[test]
    fn prefers_the_big_png_inside() {
        let file = ico_file(&[(16, 32, header(16, 32)), (0, 32, b"\x89PNG....".to_vec())]);
        let Some(Icon::Png(r)) = decode(&file, 64) else {
            panic!()
        };
        assert_eq!(&file[r], b"\x89PNG....");
    }

    #[test]
    fn nonsense_is_refused_quietly() {
        let mut seed = 7u32;
        for n in 0..4000 {
            let mut data: Vec<u8> = (0..n % 300)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 24) as u8
                })
                .collect();
            if data.len() > 8 {
                data[..6].copy_from_slice(&[0, 0, 1, 0, 2, 0]);
            }
            decode(&data, 32);
        }
    }
}
