//! Icons from Material Symbols (Apache-2.0, see icons/LICENSE), parsed once on first use.

macro_rules! icons {
    ($($name:ident $file:literal)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Icon { $($name),* }
        impl Icon {
            pub const ALL: &'static [Icon] = &[$(Icon::$name),*];
            fn svg(self) -> &'static str {
                match self { $(Icon::$name => include_str!(concat!("../icons/", $file, ".svg"))),* }
            }
        }
    };
}

icons! {
    Play "play" Pause "pause" Next "next" Prev "prev" Note "note"
    Call "call" HangUp "hangup" Timer "timer" Nav "nav" Bell "bell"
    Torch "torch" Bolt "bolt" BatteryLow "battery_low" Headphones "headphones"
    Volume "volume" Mute "mute" Vibrate "vibrate" Dnd "dnd" Sun "sun" Rotate "rotate"
    Apps "apps" Settings "settings" Leaf "leaf" Add "add" Check "check" Trash "trash" Full "full" Left "left" Right "right" Globe "globe" Send "send" Download "download"
    Partly "partly" Cloud "cloud" Rain "rain" Snow "snow" Thunder "thunder" Fog "fog" Moon "moon"
    Wifi "wifi" Signal "signal" Memory "memory" Alarm "alarm" Lock "lock" Power "power" Screenshot "screenshot"
    Plane "plane" Down "down" Up "up"
}

/// Verbs in the encoded path. Coordinates follow as f32 bits, scaled to a 1x1 box.
pub const MOVE: i32 = 0;
pub const LINE: i32 = 1;
pub const QUAD: i32 = 2;
pub const CUBIC: i32 = 3;
pub const CLOSE: i32 = 4;

impl Icon {
    pub fn path(self) -> Vec<i32> {
        let svg = self.svg();
        let start = svg.find(" d=\"").expect("icon has a path") + 4;
        let end = start + svg[start..].find('"').expect("path is closed");
        parse(&svg[start..end])
    }
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b',' | b'\n') {
            self.i += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        c.is_ascii_alphabetic().then(|| self.i += 1).map(|_| c)
    }

    fn done(&mut self) -> bool {
        self.skip();
        self.i >= self.s.len()
    }

    fn num(&mut self) -> f32 {
        self.skip();
        let start = self.i;
        let mut dot = false;
        while let Some(&c) = self.s.get(self.i) {
            match c {
                b'-' | b'+' if self.i == start => {}
                b'.' if !dot => dot = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i])
            .unwrap()
            .parse()
            .expect("number in icon path")
    }
}

fn parse(d: &str) -> Vec<i32> {
    let mut r = Reader {
        s: d.as_bytes(),
        i: 0,
    };
    let mut out = Vec::with_capacity(d.len());
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0, 0.0, 0.0);
    // Last control point, for the smooth T command.
    let mut ctrl: Option<(f32, f32)> = None;
    let mut cmd = b'M';
    let push = |out: &mut Vec<i32>, verb: i32, pts: &[(f32, f32)]| {
        out.push(verb);
        for &(px, py) in pts {
            out.push((px / 960.0).to_bits() as i32);
            out.push((py / 960.0 + 1.0).to_bits() as i32);
        }
    };
    while !r.done() {
        if let Some(c) = r.command() {
            cmd = c;
        }
        let (ox, oy) = if cmd.is_ascii_lowercase() {
            (x, y)
        } else {
            (0.0, 0.0)
        };
        let mut next_ctrl = None;
        match cmd.to_ascii_uppercase() {
            b'M' => {
                (x, y) = (ox + r.num(), oy + r.num());
                (sx, sy) = (x, y);
                push(&mut out, MOVE, &[(x, y)]);
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' => {
                (x, y) = (ox + r.num(), oy + r.num());
                push(&mut out, LINE, &[(x, y)]);
            }
            b'H' => {
                x = ox + r.num();
                push(&mut out, LINE, &[(x, y)]);
            }
            b'V' => {
                y = oy + r.num();
                push(&mut out, LINE, &[(x, y)]);
            }
            b'Q' => {
                let c = (ox + r.num(), oy + r.num());
                (x, y) = (ox + r.num(), oy + r.num());
                push(&mut out, QUAD, &[c, (x, y)]);
                next_ctrl = Some(c);
            }
            b'T' => {
                let c = ctrl.map_or((x, y), |(cx, cy)| (2.0 * x - cx, 2.0 * y - cy));
                (x, y) = (ox + r.num(), oy + r.num());
                push(&mut out, QUAD, &[c, (x, y)]);
                next_ctrl = Some(c);
            }
            b'C' => {
                let a = (ox + r.num(), oy + r.num());
                let b = (ox + r.num(), oy + r.num());
                (x, y) = (ox + r.num(), oy + r.num());
                push(&mut out, CUBIC, &[a, b, (x, y)]);
            }
            b'Z' => {
                (x, y) = (sx, sy);
                push(&mut out, CLOSE, &[]);
            }
            other => panic!("unsupported path command {}", other as char),
        }
        ctrl = next_ctrl;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses_inside_its_box() {
        for &icon in Icon::ALL {
            let p = icon.path();
            assert_eq!(p[0], MOVE);
            let mut i = 0;
            while i < p.len() {
                let coords = [2, 2, 4, 6, 0][p[i] as usize];
                for &v in &p[i + 1..i + 1 + coords] {
                    let v = f32::from_bits(v as u32);
                    assert!((-0.1..=1.1).contains(&v), "{icon:?} leaves its box: {v}");
                }
                i += 1 + coords;
            }
        }
    }
}
