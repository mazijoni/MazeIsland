//! The side bar: a small handle on the edge of the screen that opens into quick buttons and shortcuts. It lives in a
//! window of its own and speaks the same language as the island: the same events in, the same display list out.

use crate::anim::{Spring, Tune, lerp};
use crate::draw::{BLACK, FAINT, INK, SMOKE};
use crate::icons::Icon;
use crate::list::{HEADER, List, Rect};
use crate::model::{act, ev, state};
use crate::settings::{Set, Settings};
use crate::touch::{CANCEL, DOWN, MOVE, OUTSIDE, UP};

/// Keys of `act::BAR`. The flashlight and the sound have actions of their own.
pub mod button {
    pub const SCREENSHOT: i32 = 0;
    pub const WIFI: i32 = 1;
    pub const DATA: i32 = 2;
    pub const LOCK: i32 = 3;
    pub const POWER: i32 = 4;
    pub const SETTINGS: i32 = 5;
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Torch,
    Ringer,
    Do(i32, Icon),
    App(usize),
}

const CELL: f32 = 48.0;
const BUTTON: f32 = 42.0;
const EDGE: f32 = 8.0;
/// Wide enough for a thumb, though the handle looks thinner.
const GRIP: f32 = 20.0;
const CLOSE_MS: f64 = 6000.0;
const BLUR_ID: i32 = 2;

pub struct Bar {
    settings: Settings,
    state: [f32; state::COUNT],
    screen: (f32, f32),
    apps: Vec<i32>,
    open: bool,
    t: Spring,
    shown: Spring,
    touched_at: f64,
    down: Option<(f32, f32, Option<What>)>,
    moved: bool,
    now: f64,
    frame_at: f64,
    animating: bool,
    pending: Vec<(i32, i32, f32)>,
    list: List,
    out: Vec<i32>,
    last_draw: Vec<i32>,
}

impl Default for Bar {
    fn default() -> Self {
        Self::new()
    }
}

impl Bar {
    pub fn new() -> Self {
        let mut state = [0.0; state::COUNT];
        (state[state::SCREEN_ON], state[state::RINGER]) = (1.0, 2.0);
        Bar {
            settings: Settings::default(),
            state,
            screen: (400.0, 900.0),
            apps: Vec::new(),
            open: false,
            t: Spring::at(0.0),
            shown: Spring::at(0.0),
            touched_at: 0.0,
            down: None,
            moved: false,
            now: 0.0,
            frame_at: 0.0,
            animating: false,
            pending: Vec::new(),
            list: List::new(),
            out: Vec::new(),
            last_draw: Vec::new(),
        }
    }

    pub fn event(&mut self, now: f64, kind: i32, _text: &str, nums: &[f64]) {
        self.now = self.now.max(now);
        let n = |i: usize| {
            nums.get(i)
                .copied()
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        };
        match kind {
            ev::SCREEN => {
                self.screen.0 = (n(0) as f32).clamp(200.0, 4000.0);
                if n(1) > 0.0 {
                    self.screen.1 = (n(1) as f32).clamp(300.0, 6000.0);
                }
            }
            ev::SETTING => self.settings.set(n(0) as usize, n(1) as f32),
            ev::STATE => {
                if let Some(s) = self.state.get_mut(n(0) as usize) {
                    *s = n(1) as f32;
                }
                if !self.visible() {
                    self.open = false;
                }
            }
            ev::APPS => self.apps = nums.iter().take(10).map(|&n| n as i32).collect(),
            _ => {}
        }
    }

    fn visible(&self) -> bool {
        self.settings.on(Set::bar)
            && self.state[state::SCREEN_ON] != 0.0
            && self.state[state::LOCKED] == 0.0
            && (self.settings.on(Set::landscape) || self.state[state::LANDSCAPE] == 0.0)
    }

    fn buttons(&self) -> Vec<What> {
        use button::*;
        let mut all = vec![What::Torch, What::Ringer];
        all.extend(
            [
                (SCREENSHOT, Icon::Screenshot),
                (WIFI, Icon::Wifi),
                (DATA, Icon::Signal),
                (LOCK, Icon::Lock),
                (POWER, Icon::Power),
                (SETTINGS, Icon::Settings),
            ]
            .map(|(k, i)| What::Do(k, i)),
        );
        all.extend((0..self.apps.len()).map(What::App));
        all
    }

    /// The open bar, and where each button is.
    fn panel(&self) -> (Rect, Vec<(Rect, What)>) {
        let all = self.buttons();
        let fits = ((self.screen.1 * 0.62 - 12.0) / CELL).max(2.0) as usize;
        let columns = all.len().div_ceil(fits).max(1);
        let rows = all.len().div_ceil(columns);
        let (w, h) = (columns as f32 * CELL + 10.0, rows as f32 * CELL + 10.0);
        let room = (self.screen.1 - h - 60.0).max(50.0);
        let y = (self.middle() - h / 2.0).clamp(50.0, room);
        let x = if self.left() {
            EDGE
        } else {
            self.screen.0 - EDGE - w
        };
        let places = all.into_iter().enumerate().map(|(i, what)| {
            let (row, column) = (i % rows, i / rows);
            // The first column is always the one at the edge, close to the thumb.
            let column = if self.left() {
                column
            } else {
                columns - 1 - column
            };
            let cx = x + 5.0 + (column as f32 + 0.5) * CELL;
            let cy = y + 5.0 + (row as f32 + 0.5) * CELL;
            (Rect::around(cx, cy, BUTTON), what)
        });
        (Rect::new(x, y, w, h), places.collect())
    }

    fn left(&self) -> bool {
        self.settings.get(Set::bar) == 2.0
    }

    fn middle(&self) -> f32 {
        self.screen.1 * self.settings.get(Set::bar_place) / 100.0
    }

    /// The part of the edge that listens.
    fn grip(&self) -> Rect {
        let h = self.settings.get(Set::bar_size) + 20.0;
        let x = if self.left() {
            0.0
        } else {
            self.screen.0 - GRIP
        };
        Rect::new(x, self.middle() - h / 2.0, GRIP, h)
    }

    fn haptic(&mut self) {
        if self.settings.on(Set::haptics) {
            self.pending.push((act::HAPTIC, 0, 0.0));
        }
    }

    pub fn touch(&mut self, now: f64, action: i32, x: f32, y: f32) {
        self.now = self.now.max(now);
        self.touched_at = self.now;
        match action {
            DOWN => {
                let hit = self.open.then(|| self.panel().1).and_then(|all| {
                    all.into_iter()
                        .find(|(r, _)| r.grow(3.0).has(x, y))
                        .map(|b| b.1)
                });
                self.down = Some((x, y, hit));
                self.moved = false;
            }
            MOVE => {
                let Some((sx, sy, _)) = self.down else { return };
                let (dx, dy) = (x - sx, y - sy);
                if self.moved || dx.hypot(dy) < 10.0 {
                    return;
                }
                self.moved = true;
                let inward = if self.left() { dx } else { -dx };
                if !self.open && inward > 0.0 {
                    self.open = true;
                    self.haptic();
                } else if self.open && inward < 0.0 && dx.abs() > dy.abs() {
                    self.open = false;
                }
            }
            UP => {
                let Some((_, _, hit)) = self.down.take() else {
                    return;
                };
                if self.moved {
                    return;
                }
                self.haptic();
                match hit {
                    Some(what) => self.press(what),
                    None if !self.open => self.open = true,
                    None => {}
                }
            }
            CANCEL => self.down = None,
            OUTSIDE => self.open = false,
            _ => {}
        }
    }

    fn press(&mut self, what: What) {
        let (code, key, value) = match what {
            What::Torch => {
                let v = (self.state[state::TORCH] == 0.0) as i32 as f32;
                self.state[state::TORCH] = v;
                (act::TORCH, 0, v)
            }
            What::Ringer => (act::RINGER, 0, (self.state[state::RINGER] + 2.0) % 3.0),
            What::Do(key, _) => {
                self.open = false;
                (act::BAR, key, 0.0)
            }
            What::App(i) => {
                self.open = false;
                (act::APP, i as i32, 0.0)
            }
        };
        self.pending.push((code, key, value));
    }

    pub fn frame(&mut self, now: f64) -> &[i32] {
        let elapsed = (now - self.frame_at).max(0.0);
        self.frame_at = now;
        let dt = if self.animating {
            (elapsed / 1000.0).min(0.1) as f32
        } else {
            1.0 / 120.0
        };
        self.now = self.now.max(now);
        if self.down.is_some() {
            self.touched_at = self.now;
        }
        if self.open && self.now >= self.touched_at + CLOSE_MS {
            self.open = false;
        }
        let visible = self.visible();
        self.shown.target = if visible { 100.0 } else { 0.0 };
        self.t.target = if self.open { 100.0 } else { 0.0 };
        let bounce = self.settings.get(Set::bounce) / 100.0;
        self.t.step(dt, Tune::new(0.34, 1.0 - 0.3 * bounce));
        self.shown.step(dt, Tune::new(0.3, 1.0));
        self.animating =
            self.state[state::SCREEN_ON] != 0.0 && (self.t.moving() || self.shown.moving());

        self.list.begin();
        let t = (self.t.value / 100.0).max(0.0);
        let shown = self.shown.value / 100.0;
        let grip = self.grip();
        let (panel, places) = self.panel();
        let mut touch = grip;
        // The window is only as large as what's showing.
        let mut window = grip;
        if shown > 0.01 && t < 1.0 {
            self.draw_handle(grip, shown * (1.0 - t));
        }
        if t > 0.0 || self.open {
            let out = if self.left() { -1.0 } else { 1.0 };
            let dx = out * 36.0 * (1.0 - t);
            self.draw_panel(panel, places, dx, t.min(1.0) * shown);
            window = panel.grow(8.0);
            // From edge to edge, so the handle still has a place in it.
            (window.l, window.r) = (window.l.min(grip.l), window.r.max(grip.r));
            (window.t, window.b) = (window.t.min(grip.t), window.b.max(grip.b));
            if self.open {
                touch = panel;
            }
        }
        if visible {
            self.list.touchable(touch);
        } else {
            touch = Rect::default();
        }

        let f = |v: f32| v.to_bits() as i32;
        let mut h = [0; HEADER];
        h[2] = if self.state[state::SCREEN_ON] == 0.0 {
            -1
        } else if self.animating {
            0
        } else if self.open {
            (self.touched_at + CLOSE_MS - self.now).max(1.0) as i32
        } else {
            -1
        };
        [h[3], h[4], h[5], h[6]] = [f(touch.l), f(touch.t), f(touch.r), f(touch.b)];
        h[7] = f(window.h());
        h[12] = self.open as i32 * 2;
        [h[16], h[17], h[18], h[19]] = [f(window.l), f(window.t), f(window.r), f(window.b)];
        for (code, key, value) in self.pending.drain(..) {
            self.list.action(code, key, value);
        }
        self.list.finish(h, &mut self.out);
        let draw = &self.out[self.out[0] as usize..];
        if draw != self.last_draw {
            self.last_draw.clear();
            self.last_draw.extend_from_slice(draw);
            self.out[12] |= 4;
        }
        &self.out
    }

    pub fn last_frame(&self) -> &[i32] {
        &self.out
    }

    fn draw_handle(&mut self, grip: Rect, alpha: f32) {
        self.list.alpha = alpha;
        let h = self.settings.get(Set::bar_size);
        let x = if self.left() { 3.0 } else { grip.r - 8.0 };
        let r = Rect::new(x, grip.cy() - h / 2.0, 5.0, h);
        // Dark around light, so it's visible on anything.
        self.list.rect(r.grow(1.0), 3.5, 0x5000_0000);
        self.list.rect(r, 2.5, 0xB0FF_FFFF);
    }

    fn draw_panel(&mut self, panel: Rect, places: Vec<(Rect, What)>, dx: f32, t: f32) {
        self.list.alpha = t;
        let radius = 24.0;
        let blurs = self.state[state::BLUR] != 0.0 && self.settings.get(Set::blur) > 0.0;
        let now = Rect {
            l: panel.l + dx,
            r: panel.r + dx,
            ..panel
        };
        self.list.save();
        self.list.transform(dx, 0.0, 1.0, 0.0, 0.0);
        if self.settings.get(Set::style) == 0.0 {
            let mut a = self.settings.get(Set::darkness) / 100.0;
            if blurs {
                let strength = t * self.settings.get(Set::blur) / 100.0;
                self.list
                    .blur(BLUR_ID, now, panel.grow(14.0), radius, strength);
            } else {
                a = a.max(0.8);
            }
            self.list
                .plate(panel, radius, ((a * 255.0) as u32) << 24 | SMOKE);
        } else {
            self.list.rect(panel, radius, BLACK);
        }
        for (r, what) in places {
            let grow = lerp(0.8, 1.0, t);
            let r = Rect::around(r.cx(), r.cy(), r.w() * grow);
            let ringer = self.state[state::RINGER].clamp(0.0, 2.0);
            let (icon, on) = match what {
                What::App(i) => {
                    let gray = self.settings.on(Set::gray_apps);
                    self.list.picture(self.apps[i], r, r.w() / 2.0, gray);
                    continue;
                }
                What::Torch => (Icon::Torch, self.state[state::TORCH] != 0.0),
                What::Ringer => (
                    [Icon::Mute, Icon::Vibrate, Icon::Volume][ringer as usize],
                    ringer < 2.0,
                ),
                What::Do(_, icon) => (icon, false),
            };
            self.list.rect(r, r.w() / 2.0, if on { INK } else { FAINT });
            let ink = if on { BLACK } else { INK };
            self.list.icon(icon, r.cx(), r.cy(), r.w() * 0.52, ink);
        }
        self.list.restore();
    }
}
