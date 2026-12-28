//! The display list: plain i32 words the Android view replays on a hardware canvas.
//!
//! Layout is `header | prep | draw`. Prep holds one-time work (new strings, new icon paths, actions to run);
//! draw can be replayed any number of times. Units are dp, floats are sent as raw bits.

use crate::icons::Icon;

pub const HEADER: usize = 20;

pub mod op {
    pub const SAVE: i32 = 1;
    pub const RESTORE: i32 = 2;
    pub const CLIP: i32 = 3; // l t r b radius
    pub const MOVE: i32 = 4; // dx dy scale pivot_x pivot_y
    pub const RECT: i32 = 5; // l t r b radius color
    pub const IMAGE: i32 = 6; // id l t r b radius alpha gray
    pub const ICON: i32 = 7; // icon x y size color
    pub const TEXT: i32 = 8; // slot x y max_width size weight align color
    pub const BLOCK: i32 = 9; // slot x y width max_lines size color
    pub const ARC: i32 = 10; // l t r b start sweep stroke color
    pub const GLOW: i32 = 11; // x y radius_x radius_y core alpha
    pub const WAVE: i32 = 12; // l r y height length phase stroke color
    pub const PLATE: i32 = 13; // l t r b radius tint shine: a sheet of acrylic
    pub const TEXT_DEF: i32 = 20; // slot utf16_len chars...
    pub const ICON_DEF: i32 = 21; // icon word_len words...
    pub const ACTION: i32 = 22; // code key value
    pub const BLUR: i32 = 23; // id, l t r b now, l t r b at rest, radius strength: what's behind here gets blurred
    pub const TOUCH: i32 = 24; // l t r b: this part of the window takes touches
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl Rect {
    pub fn new(l: f32, t: f32, w: f32, h: f32) -> Self {
        Rect {
            l,
            t,
            r: l + w,
            b: t + h,
        }
    }
    pub fn around(x: f32, y: f32, size: f32) -> Self {
        Rect::new(x - size / 2.0, y - size / 2.0, size, size)
    }
    pub fn w(&self) -> f32 {
        self.r - self.l
    }
    pub fn h(&self) -> f32 {
        self.b - self.t
    }
    pub fn cx(&self) -> f32 {
        (self.l + self.r) / 2.0
    }
    pub fn cy(&self) -> f32 {
        (self.t + self.b) / 2.0
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
    pub fn grow(&self, by: f32) -> Self {
        Rect {
            l: self.l - by,
            t: self.t - by,
            r: self.r + by,
            b: self.b + by,
        }
    }
}

/// Blends two rectangles.
pub fn mix(a: Rect, b: Rect, t: f32) -> Rect {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Rect {
        l: m(a.l, b.l),
        t: m(a.t, b.t),
        r: m(a.r, b.r),
        b: m(a.b, b.b),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left = 0,
    Center = 1,
    Right = 2,
}

pub struct Style {
    pub size: f32,
    pub weight: i32,
    pub color: u32,
}

struct Slot {
    text: String,
    used: u64,
}

const SLOTS: usize = 128;

pub struct List {
    prep: Vec<i32>,
    draw: Vec<i32>,
    slots: Vec<Slot>,
    icons: [bool; Icon::ALL.len()],
    frame: u64,
    /// Multiplied into every colour, so fading never needs an offscreen layer.
    pub alpha: f32,
}

fn f(v: f32) -> i32 {
    v.to_bits() as i32
}

impl List {
    pub fn new() -> Self {
        List {
            prep: Vec::new(),
            draw: Vec::new(),
            slots: Vec::new(),
            icons: [false; Icon::ALL.len()],
            frame: 0,
            alpha: 1.0,
        }
    }

    pub fn begin(&mut self) {
        self.prep.clear();
        self.draw.clear();
        self.frame += 1;
        self.alpha = 1.0;
    }

    pub fn finish(&self, header: [i32; HEADER], out: &mut Vec<i32>) {
        out.clear();
        out.extend_from_slice(&header);
        out[0] = (HEADER + self.prep.len()) as i32;
        out[1] = (HEADER + self.prep.len() + self.draw.len()) as i32;
        out.extend_from_slice(&self.prep);
        out.extend_from_slice(&self.draw);
    }

    pub fn action(&mut self, code: i32, key: i32, value: f32) {
        self.prep.extend([op::ACTION, code, key, f(value)]);
    }

    pub fn blur(&mut self, id: i32, now: Rect, rest: Rect, radius: f32, strength: f32) {
        self.prep.extend([op::BLUR, id]);
        for r in [now, rest] {
            self.prep.extend([f(r.l), f(r.t), f(r.r), f(r.b)]);
        }
        self.prep.extend([f(radius), f(strength)]);
    }

    pub fn touchable(&mut self, r: Rect) {
        self.prep
            .extend([op::TOUCH, f(r.l), f(r.t), f(r.r), f(r.b)]);
    }

    /// Tinted glass with a fine grain and a light edge.
    pub fn plate(&mut self, r: Rect, radius: f32, tint: u32) {
        let c = self.color(tint);
        let shine = f(self.alpha.clamp(0.0, 1.0));
        self.draw.extend([
            op::PLATE,
            f(r.l),
            f(r.t),
            f(r.r),
            f(r.b),
            f(radius),
            c,
            shine,
        ]);
    }

    fn color(&self, c: u32) -> i32 {
        let a = ((c >> 24) as f32 * self.alpha.clamp(0.0, 1.0)).round() as u32;
        (a << 24 | c & 0xFF_FFFF) as i32
    }

    pub fn save(&mut self) {
        self.draw.push(op::SAVE);
    }
    pub fn restore(&mut self) {
        self.draw.push(op::RESTORE);
    }
    pub fn clip(&mut self, r: Rect, radius: f32) {
        self.draw
            .extend([op::CLIP, f(r.l), f(r.t), f(r.r), f(r.b), f(radius)]);
    }
    pub fn transform(&mut self, dx: f32, dy: f32, scale: f32, px: f32, py: f32) {
        self.draw
            .extend([op::MOVE, f(dx), f(dy), f(scale), f(px), f(py)]);
    }
    pub fn rect(&mut self, r: Rect, radius: f32, color: u32) {
        let c = self.color(color);
        self.draw
            .extend([op::RECT, f(r.l), f(r.t), f(r.r), f(r.b), f(radius), c]);
    }
    pub fn image(&mut self, id: i32, r: Rect, radius: f32) {
        self.picture(id, r, radius, false);
    }
    pub fn picture(&mut self, id: i32, r: Rect, radius: f32, gray: bool) {
        let a = f(self.alpha.clamp(0.0, 1.0));
        self.draw.extend([
            op::IMAGE,
            id,
            f(r.l),
            f(r.t),
            f(r.r),
            f(r.b),
            f(radius),
            a,
            gray as i32,
        ]);
    }
    pub fn arc(&mut self, r: Rect, start: f32, sweep: f32, stroke: f32, color: u32) {
        let c = self.color(color);
        self.draw.extend([
            op::ARC,
            f(r.l),
            f(r.t),
            f(r.r),
            f(r.b),
            f(start),
            f(sweep),
            f(stroke),
            c,
        ]);
    }

    /// A sine line from `l` to `r`: `height` is how far it swings to each side, `phase` where in the wave it starts (0..1).
    #[allow(clippy::too_many_arguments)]
    pub fn wave(
        &mut self,
        l: f32,
        r: f32,
        y: f32,
        height: f32,
        length: f32,
        phase: f32,
        stroke: f32,
        color: u32,
    ) {
        let c = self.color(color);
        self.draw.extend([
            op::WAVE,
            f(l),
            f(r),
            f(y),
            f(height),
            f(length),
            f(phase),
            f(stroke),
            c,
        ]);
    }

    /// A black ellipse that's solid out to `core` (0..1) and then fades to nothing at its edge.
    pub fn glow(&mut self, x: f32, y: f32, rx: f32, ry: f32, core: f32) {
        let a = f(self.alpha.clamp(0.0, 1.0));
        self.draw
            .extend([op::GLOW, f(x), f(y), f(rx), f(ry), f(core), a]);
    }

    /// Centred on (x, y).
    pub fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, color: u32) {
        if !std::mem::replace(&mut self.icons[icon as usize], true) {
            let path = icon.path();
            self.prep
                .extend([op::ICON_DEF, icon as i32, path.len() as i32]);
            self.prep.extend(path);
        }
        let c = self.color(color);
        self.draw.extend([
            op::ICON,
            icon as i32,
            f(x - size / 2.0),
            f(y - size / 2.0),
            f(size),
            c,
        ]);
    }

    /// One line, vertically centred on `y`, cut with "…" when wider than `max`.
    pub fn text(&mut self, text: &str, x: f32, y: f32, max: f32, style: Style, align: Align) {
        if text.is_empty() || max <= 0.0 {
            return;
        }
        let slot = self.slot(text);
        let c = self.color(style.color);
        self.draw.extend([
            op::TEXT,
            slot,
            f(x),
            f(y),
            f(max),
            f(style.size),
            style.weight,
            align as i32,
            c,
        ]);
    }

    /// Wrapped text, top-left at (x, y).
    pub fn block(&mut self, text: &str, x: f32, y: f32, width: f32, lines: i32, style: Style) {
        if text.is_empty() || width <= 0.0 {
            return;
        }
        let slot = self.slot(text);
        let c = self.color(style.color);
        self.draw.extend([
            op::BLOCK,
            slot,
            f(x),
            f(y),
            f(width),
            lines,
            f(style.size),
            c,
        ]);
    }

    /// Strings cross to Java once and are reused by slot number after that.
    fn slot(&mut self, text: &str) -> i32 {
        if let Some(i) = self.slots.iter().position(|s| s.text == text) {
            self.slots[i].used = self.frame;
            return i as i32;
        }
        let i = if self.slots.len() < SLOTS {
            self.slots.push(Slot {
                text: String::new(),
                used: 0,
            });
            self.slots.len() - 1
        } else {
            (0..SLOTS).min_by_key(|&i| self.slots[i].used).unwrap()
        };
        let slot = &mut self.slots[i];
        slot.used = self.frame;
        slot.text.clear();
        slot.text.push_str(text);
        let at = self.prep.len();
        self.prep.extend([op::TEXT_DEF, i as i32, 0]);
        self.prep.extend(text.encode_utf16().map(i32::from));
        self.prep[at + 2] = (self.prep.len() - at - 3) as i32;
        i as i32
    }
}

impl Default for List {
    fn default() -> Self {
        Self::new()
    }
}
