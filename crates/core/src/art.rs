//! Turns album covers into an accent colour and a small blurred backdrop.

/// Picks the most colourful common tone, lifted until it reads well on black.
pub fn accent(pixels: &[u32]) -> u32 {
    // 12 hue buckets, weighted by saturation and brightness.
    let mut bins = [[0f32; 4]; 12];
    for &p in pixels {
        let (r, g, b) = (
            (p >> 16 & 255) as f32,
            (p >> 8 & 255) as f32,
            (p & 255) as f32,
        );
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let chroma = max - min;
        if chroma < 24.0 {
            continue;
        }
        let hue = if max == r {
            ((g - b) / chroma).rem_euclid(6.0)
        } else if max == g {
            (b - r) / chroma + 2.0
        } else {
            (r - g) / chroma + 4.0
        };
        let weight = (chroma / max) * (max / 255.0);
        let bin = &mut bins[(hue * 2.0) as usize % 12];
        for (sum, v) in bin.iter_mut().zip([r, g, b, 1.0]) {
            *sum += v * weight;
        }
    }
    let best = bins.iter().max_by(|a, b| a[3].total_cmp(&b[3])).unwrap();
    if best[3] <= pixels.len() as f32 * 0.02 {
        return 0xFFEC_E8DF; // Black-and-white cover.
    }
    let mut c = [best[0] / best[3], best[1] / best[3], best[2] / best[3]];
    let peak = c.iter().cloned().fold(1.0, f32::max);
    c = c.map(|v| v * 235.0 / peak);
    let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    if luma < 120.0 {
        let t = (120.0 - luma) / (255.0 - luma);
        c = c.map(|v| v + (255.0 - v) * t);
    }
    0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// Three box blurs (close to a gaussian), in place.
pub fn blur(pixels: &mut [u32], width: usize, height: usize, radius: usize) {
    if width == 0 || height == 0 || pixels.len() < width * height {
        return;
    }
    let mut line = vec![0u32; width.max(height)];
    for _ in 0..3 {
        for y in 0..height {
            blur_line(pixels, y * width, 1, width, radius, &mut line);
        }
        for x in 0..width {
            blur_line(pixels, x, width, height, radius, &mut line);
        }
    }
}

fn blur_line(
    px: &mut [u32],
    start: usize,
    stride: usize,
    len: usize,
    radius: usize,
    out: &mut [u32],
) {
    let at = |px: &[u32], i: isize| px[start + i.clamp(0, len as isize - 1) as usize * stride];
    let r = radius as isize;
    let n = 2 * radius as u32 + 1;
    let mut sum = [0u32; 3];
    let add = |sum: &mut [u32; 3], p: u32, sign: i32| {
        for (s, shift) in sum.iter_mut().zip([16, 8, 0]) {
            *s = s.wrapping_add_signed(sign * (p >> shift & 255) as i32);
        }
    };
    for i in -r..=r {
        add(&mut sum, at(px, i), 1);
    }
    for i in 0..len as isize {
        out[i as usize] = 0xFF00_0000 | (sum[0] / n) << 16 | (sum[1] / n) << 8 | (sum[2] / n);
        add(&mut sum, at(px, i + r + 1), 1);
        add(&mut sum, at(px, i - r), -1);
    }
    for (i, &p) in out[..len].iter().enumerate() {
        px[start + i * stride] = p;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_follows_the_cover() {
        let red = accent(&[0xFFC0_2010; 64]);
        assert!(red >> 16 & 255 > (red & 255) + 60);
        assert_eq!(accent(&[0xFF80_8080; 64]), 0xFFEC_E8DF);
        assert_eq!(accent(&[]), 0xFFEC_E8DF);
    }

    #[test]
    fn blur_keeps_flat_colours_and_spreads_edges() {
        let mut flat = vec![0xFF33_6699; 64];
        blur(&mut flat, 8, 8, 3);
        assert!(flat.iter().all(|&p| p == 0xFF33_6699));
        let mut edge: Vec<u32> = (0..64)
            .map(|i| if i % 8 < 4 { 0xFF00_0000 } else { 0xFFFF_FFFF })
            .collect();
        blur(&mut edge, 8, 8, 2);
        let mid = edge[3] & 255;
        assert!(mid > 40 && mid < 215);
    }
}
