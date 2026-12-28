//! Gestures: taps, double taps, long presses, swipes and sliders.

use crate::anim::unlerp;
use crate::island::{Island, Scene};
use crate::list::Rect;
use crate::model::{Edit, act, info, state};
use crate::settings::Set;
use crate::stack::Part;

/// What sits under a finger. Drawing records these with their areas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Bubble,
    PlayPause(i32),
    Next(i32),
    Prev(i32),
    Seek(i32),
    OpenApp(Part),
    Like(i32),
    Info(Part),
    ActivityButton(i32, usize),
    NoteButton(i32, usize),
    Reply,
    Send(i32),
    Brightness,
    Volume,
    TorchLevel,
    Torch,
    Dnd,
    Ringer,
    Rotate,
    Settings,
    Saver,
    PadTab(bool),
    PadNew,
    PadFull,
    PadPrev,
    PadNext,
    PadDelete,
    PadText,
    PadDone,
    SiteRow(usize),
    App(usize),
}

const SLOP: f32 = 9.0;
/// The closed island is at the very top, where a thumb rolls more than it does further down.
const PILL_SLOP: f32 = 16.0;
/// Further than this was no tap.
const PILL_TAP: f32 = 40.0;
const LONG_MS: f64 = 500.0;
/// From letting go to touching again.
const DOUBLE_MS: f64 = 180.0;
/// A finger that stays put this long is no swipe.
const STILL_MS: f64 = 45.0;

#[derive(Default)]
pub struct Touch {
    pub down: bool,
    start: (f32, f32),
    at: (f32, f32),
    since: f64,
    moved: bool,
    long_done: bool,
    /// Decided once, when the finger starts moving, so a slanted swipe doesn't flicker between two directions.
    sideways: bool,
    /// The blob under the finger, None for the small island.
    pub blob: Option<Part>,
    /// Where the stack was when the finger started scrolling it.
    pub scroll: Option<f32>,
    /// Speed up or down, per second.
    speed: f32,
    moved_at: f64,
    hit: Option<(Rect, Hit)>,
    drag: Option<(Rect, Hit, f32)>,
    /// A single tap waiting to see whether a second one follows.
    tap: Option<f64>,
    /// Where the finger holds the progress bar, 0..1.
    pub seek: Option<f32>,
}

impl Touch {
    fn travelled(&self) -> (f32, f32) {
        (self.at.0 - self.start.0, self.at.1 - self.start.1)
    }

    pub fn dragging(&self, hit: Hit) -> bool {
        self.drag.is_some_and(|d| d.1 == hit)
    }

    /// On the way to opening the stack.
    pub fn pulling(&self, now: f64) -> bool {
        let still = !self.moved && !self.long_done && now >= self.since + STILL_MS;
        let finger = self.moved && !self.sideways || still;
        self.tap.is_some() && !self.down || self.down && self.blob.is_none() && finger
    }

    pub fn wake(&self, now: f64) -> f64 {
        let long = if self.down && !self.moved && !self.long_done {
            self.since + LONG_MS
        } else {
            f64::INFINITY
        };
        let still = self.since + STILL_MS;
        let soon = if self.down && !self.moved && self.blob.is_none() && now < still {
            still
        } else {
            long
        };
        let tap = self.tap.filter(|_| !self.down);
        tap.map_or(soon, |t| soon.min(t + DOUBLE_MS))
    }
}

pub const DOWN: i32 = 0;
pub const UP: i32 = 1;
pub const MOVE: i32 = 2;
pub const CANCEL: i32 = 3;
pub const OUTSIDE: i32 = 4;

impl Island {
    pub fn touch(&mut self, now: f64, action: i32, x: f32, y: f32) {
        self.now = self.now.max(now);
        match action {
            DOWN => {
                let hit = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).copied();
                let tap = self.touch.tap;
                self.touch = Touch {
                    down: true,
                    start: (x, y),
                    at: (x, y),
                    since: self.now,
                    hit,
                    tap,
                    blob: self.blob_at(x, y),
                    moved_at: self.now,
                    ..Touch::default()
                };
                // Older Androids give the open island every touch, also the ones beside the blobs.
                let beside = self.open && self.touch.blob.is_none() && !self.typing();
                self.press.target = if self.touch.blob.is_some() { 0.0 } else { 10.0 };
                if beside && self.scene == Scene::Hidden {
                    self.touch.long_done = true;
                    // Not for an impatient second tap.
                    if self.now - self.opened_at > 500.0 {
                        self.close();
                    }
                }
            }
            MOVE if self.touch.down => self.moved(x, y),
            UP if self.touch.down => {
                self.moved(x, y);
                self.released();
                self.let_go();
                if self.touch.tap.is_some() {
                    self.press.target = 10.0;
                }
            }
            CANCEL if self.touch.down => {
                // Android watches the top edge for its own swipe and takes the touch away partway through one. It may
                // not report any movement first, only where the finger was in the end.
                self.touch.at = (x, y);
                let (dx, dy) = self.touch.travelled();
                if dy > SLOP && dy > dx.abs() && self.touch.blob.is_none() {
                    self.pull_open();
                }
                self.let_go();
            }
            // The battery warning leaves by itself; using the phone meanwhile shouldn't hide it.
            OUTSIDE if self.scene == Scene::Battery => {}
            // The keyboard counts as outside too, so while typing this only closes once the keyboard is put away.
            OUTSIDE if self.typing() && self.state[state::KEYBOARD] != 2.0 => {}
            // Touching a blob counts as outside the window of the one next to it.
            OUTSIDE if self.blob_at(x, y).is_some() => {}
            OUTSIDE => self.close(),
            _ => {}
        }
        self.touched_at = self.now;
    }

    fn pull_open(&mut self) {
        if self.open || self.touch.drag.is_some() || self.touch.long_done {
            return;
        }
        self.show(None);
        self.haptic(false);
        // The rest of this gesture belongs to nothing.
        self.touch.long_done = true;
    }

    /// Lets the stack roll on a bit.
    fn drop_scroll(&mut self) {
        let speed = if self.now - self.touch.moved_at > 80.0 {
            0.0
        } else {
            self.touch.speed.clamp(-5000.0, 5000.0)
        };
        let at = self.scroll.value;
        self.scroll.release(at, -speed);
        self.scroll.target = (at - speed * 0.18).clamp(0.0, self.scroll_room());
    }

    fn let_go(&mut self) {
        self.touch = Touch {
            tap: self.touch.tap,
            ..Touch::default()
        };
        self.press.target = 0.0;
        self.nudge.target = 0.0;
        for b in &mut self.blobs {
            b.dx.target = 0.0;
        }
    }

    pub(crate) fn act(&mut self, code: i32, key: i32, value: f32) {
        self.pending.push((code, key, value));
    }

    fn haptic(&mut self, firm: bool) {
        if self.settings.on(Set::haptics) {
            self.act(act::HAPTIC, firm as i32, 0.0);
        }
    }

    fn moved(&mut self, x: f32, y: f32) {
        let passed = (self.now - self.touch.moved_at) as f32 / 1000.0;
        if passed > 0.0 {
            let speed = (y - self.touch.at.1) / passed;
            self.touch.speed = if passed > 0.08 {
                speed
            } else {
                0.5 * self.touch.speed + 0.5 * speed
            };
            self.touch.moved_at = self.now;
        }
        self.touch.at = (x, y);
        let (dx, dy) = (x - self.touch.start.0, y - self.touch.start.1);
        if !self.touch.moved {
            let slop = if self.touch.blob.is_none() {
                PILL_SLOP
            } else {
                SLOP
            };
            if dx.hypot(dy) < slop || self.touch.long_done {
                return;
            }
            self.touch.moved = true;
            self.touch.sideways = dx.abs() > dy.abs();
            self.press.target = 0.0;
            // Start from here, or things would jump by the distance it took to notice the swipe.
            if self.touch.sideways {
                self.start_drag();
                if self.touch.drag.is_none() {
                    self.touch.start.0 = x - dx.signum();
                }
            } else if self.touch.blob.is_some() && !self.typing() && self.scroll_room() > 0.0 {
                self.touch.start.1 = y;
                self.touch.scroll = Some(self.scroll.value);
            }
        }
        let (dx, dy) = (x - self.touch.start.0, y - self.touch.start.1);
        if let Some((r, hit, from)) = self.touch.drag {
            let v = (from + dx / r.w().max(1.0)).clamp(0.0, 1.0);
            match hit {
                Hit::Brightness => self.slide_to(state::BRIGHTNESS, act::BRIGHTNESS, v),
                Hit::Volume => self.slide_to(state::VOLUME, act::VOLUME, v),
                Hit::TorchLevel => self.slide_to(state::TORCH, act::TORCH, v.max(0.02)),
                Hit::Seek(_) => self.touch.seek = Some(unlerp(r.l, r.r, x)),
                _ => {}
            }
        } else if let Some(from) = self.touch.scroll {
            // Past the ends it gives a little.
            let (to, room) = (from - dy, self.scroll_room());
            let held = to.clamp(0.0, room);
            self.scroll.snap(held + (to - held) * 0.25);
        } else if self.touch.blob.is_none() && !self.touch.sideways && dy > 2.0 * SLOP {
            self.pull_open();
        } else if self.touch.sideways && !self.touch.long_done {
            if let Some(part) = self.touch.blob {
                let free = matches!(part, Part::Note(_)) && !self.replying;
                if let Some(b) = self.blob(part) {
                    b.dx.snap(if free {
                        dx
                    } else {
                        (dx * 0.25).clamp(-36.0, 36.0)
                    });
                }
                return;
            }
            self.nudge.snap(match self.scene {
                Scene::Media(_) if self.settings.on(Set::swipe_skip) => {
                    (dx * 0.2).clamp(-14.0, 14.0)
                }
                _ => 0.0,
            });
        }
    }

    fn start_drag(&mut self) {
        let level = |i: usize| self.state[i];
        self.touch.drag = match (self.scene, self.touch.hit) {
            (_, Some((r, Hit::Brightness))) => Some((r, Hit::Brightness, level(state::BRIGHTNESS))),
            (_, Some((r, Hit::Volume))) => Some((r, Hit::Volume, level(state::VOLUME))),
            (_, Some((r, Hit::Seek(k)))) => Some((r, Hit::Seek(k), 0.0)),
            (_, Some((r, Hit::TorchLevel))) => Some((r, Hit::TorchLevel, level(state::TORCH))),
            (Scene::Torch, _) if self.is(state::TORCH_DIMS) => Some((
                Rect::new(0.0, 0.0, 170.0, 1.0),
                Hit::TorchLevel,
                level(state::TORCH),
            )),
            _ => None,
        };
    }

    fn slide_to(&mut self, which: usize, code: i32, v: f32) {
        let old = self.state[which];
        if old == v {
            return;
        }
        self.state[which] = v;
        self.act(code, 0, v);
        if v == 0.0 || v == 1.0 {
            self.haptic(false);
        }
    }

    fn released(&mut self) {
        let t = &self.touch;
        let (dx, dy) = t.travelled();
        if t.long_done {
            return;
        }
        if let Some((_, hit, _)) = t.drag {
            if let (Hit::Seek(key), Some(p)) = (hit, t.seek)
                && let Some(m) = self.media.iter_mut().find(|m| m.key == key)
            {
                let to = p as f64 * m.duration;
                (m.position, m.at) = (to, self.now);
                self.act(act::MEDIA_SEEK, key, to as f32);
            }
            return;
        }
        if !t.moved {
            return self.tapped();
        }
        let sideways = t.sideways;
        if let Some(part) = t.blob {
            let from = t.scroll;
            match part {
                Part::Note(key) if sideways && dx.abs() > 60.0 && !self.replying => {
                    self.act(act::NOTE_DISMISS, key, 0.0);
                    self.notes.retain(|n| n.key != key);
                    self.note = None;
                    self.haptic(false);
                }
                Part::Media(key)
                    if sideways && dx.abs() > 40.0 && self.settings.on(Set::swipe_skip) =>
                {
                    self.skip(key, dx);
                }
                _ if sideways => {}
                // At the end of a long stack another swipe up closes it, like it does for a short one.
                _ if dy < -22.0 && from.is_none_or(|f| f >= self.scroll_room() - 1.0) => {
                    self.close()
                }
                _ if from.is_some() => self.drop_scroll(),
                _ => {}
            }
            return;
        }
        match self.scene {
            Scene::Battery if !sideways && dy < -22.0 => self.close(),
            Scene::Media(key)
                if sideways && dx.abs() > 12.0 && self.settings.on(Set::swipe_skip) =>
            {
                self.skip(key, dx);
            }
            _ if !sideways && dy > SLOP => self.pull_open(),
            // Not far enough to mean anything else.
            _ if dx.hypot(dy) < PILL_TAP => self.tapped(),
            _ => {}
        }
    }

    fn skip(&mut self, key: i32, dx: f32) {
        let next = if dx < 0.0 {
            act::MEDIA_NEXT
        } else {
            act::MEDIA_PREV
        };
        self.act(next, key, 0.0);
        self.haptic(true);
    }

    fn tapped(&mut self) {
        let hit = self.touch.hit.map(|h| h.1);
        if let Some(hit) = hit {
            return self.press_hit(hit);
        }
        match (self.touch.blob, self.scene) {
            (Some(part @ Part::Note(_)), _) if !self.replying => self.open_app(part),
            (Some(_), _) => {}
            (_, Scene::Battery) => self.close(),
            _ if self.settings.get(Set::double_tap) == 0.0 => {
                self.show(None);
                self.haptic(false);
            }
            _ => match self.touch.tap.take() {
                Some(t) if self.touch.since - t < DOUBLE_MS => self.double_tapped(),
                _ => {
                    self.touch.tap = Some(self.now);
                    self.haptic(false);
                }
            },
        }
    }

    fn double_tapped(&mut self) {
        self.haptic(true);
        match self.settings.get(Set::double_tap) as i32 {
            1 => self.toggle_torch(),
            6 => {
                if self.notes_allowed() {
                    self.show(Some(Part::Notes));
                }
            }
            5 => {
                if let Some(m) = self.media.iter().find(|m| m.playing).or(self.media.first()) {
                    self.toggle_media(m.key);
                }
            }
            other => self.act(act::GESTURE, other, 0.0),
        }
    }

    /// Taps and long presses are decided by time passing, so the frame loop calls this.
    pub(crate) fn touch_timers(&mut self) {
        if self.touch.tap.is_some_and(|t| self.now >= t + DOUBLE_MS) && !self.touch.down {
            self.touch.tap = None;
            self.press.target = 0.0;
            if !self.open {
                self.show(None);
            }
        }
        let t = &self.touch;
        if t.down && !t.moved && !t.long_done && self.now >= t.since + LONG_MS {
            self.touch.long_done = true;
            self.touch.tap = None;
            self.press.target = 0.0;
            let part = self.touch.blob.or(match self.scene {
                Scene::Media(k) => Some(Part::Media(k)),
                Scene::Activity(k) => Some(Part::Activity(k)),
                _ => None,
            });
            match part {
                _ if self.typing() => {}
                Some(p @ (Part::Media(_) | Part::Activity(_) | Part::Note(_))) => {
                    self.haptic(true);
                    self.open_app(p);
                }
                None => {
                    self.haptic(true);
                    self.show(None);
                }
                _ => {}
            }
        }
    }

    /// Opens the app behind this.
    fn open_app(&mut self, part: Part) {
        match part {
            Part::Media(k) => self.act(act::MEDIA_OPEN, k, 0.0),
            Part::Activity(k) => self.act(act::ACTIVITY_OPEN, k, 0.0),
            Part::Note(k) => self.act(act::NOTE_OPEN, k, 0.0),
            _ => return,
        }
        self.close();
    }

    fn toggle_media(&mut self, key: i32) {
        let now = self.now;
        if let Some(m) = self.media.iter_mut().find(|m| m.key == key) {
            // Shown at once; the player's own report follows and corrects it if needed.
            m.position = m.position(now);
            m.at = now;
            m.playing = !m.playing;
            m.paused_at = if m.playing { f64::INFINITY } else { now };
        }
        self.act(act::MEDIA_TOGGLE, key, 0.0);
    }

    fn toggle_torch(&mut self) {
        let v = if self.is(state::TORCH) { 0.0 } else { 1.0 };
        self.state[state::TORCH] = v;
        self.act(act::TORCH, 0, v);
    }

    /// Moving on from a note, or away from a half-typed address, which is then dropped.
    fn end_page_edit(&mut self) {
        self.pad.edit = None;
    }

    fn press_hit(&mut self, hit: Hit) {
        self.haptic(false);
        match hit {
            Hit::Bubble => self.show(None),
            Hit::PlayPause(k) => self.toggle_media(k),
            Hit::Next(k) => self.act(act::MEDIA_NEXT, k, 0.0),
            Hit::Prev(k) => self.act(act::MEDIA_PREV, k, 0.0),
            Hit::Seek(k) => {
                if let (Some((r, _)), Some(m)) =
                    (self.touch.hit, self.media.iter_mut().find(|m| m.key == k))
                {
                    let to = unlerp(r.l, r.r, self.touch.at.0) as f64 * m.duration;
                    (m.position, m.at) = (to, self.now);
                    self.act(act::MEDIA_SEEK, k, to as f32);
                }
            }
            Hit::OpenApp(part) => self.open_app(part),
            Hit::Like(k) => self.act(act::MEDIA_LIKE, k, 0.0),
            Hit::Info(part) => {
                let which = match part {
                    Part::Weather => info::WEATHER,
                    Part::Network => info::NETWORK,
                    Part::Memory => info::MEMORY,
                    Part::Alarm => info::ALARM,
                    _ => info::POWER,
                };
                self.act(act::INFO_OPEN, which, 0.0);
                // The weather only loads again.
                if part != Part::Weather {
                    self.close();
                }
            }
            Hit::ActivityButton(k, i) => {
                self.act(act::ACTIVITY_ACTION, k, i as f32);
                if self.auto_opened {
                    self.close();
                }
            }
            Hit::NoteButton(k, i) => {
                self.act(act::NOTE_ACTION, k, i as f32);
                self.note = None;
            }
            Hit::Reply => self.replying = true,
            Hit::Send(k) => {
                self.act(act::NOTE_SEND, k, 0.0);
                (self.note, self.replying) = (None, false);
            }
            Hit::Torch => self.toggle_torch(),
            Hit::Dnd => {
                let v = if self.is(state::DND) { 0.0 } else { 1.0 };
                self.act(act::DND, 0, v);
            }
            Hit::Ringer => {
                let v = (self.state[state::RINGER] + 2.0) % 3.0;
                self.act(act::RINGER, 0, v);
            }
            Hit::Rotate => {
                let v = if self.is(state::ROTATE) { 0.0 } else { 1.0 };
                self.act(act::ROTATE, 0, v);
            }
            Hit::PadTab(sites) => {
                self.end_page_edit();
                self.pad.on_sites = sites;
            }
            Hit::PadNew if self.pad.on_sites => self.pad.edit = Some(Edit::Site),
            Hit::PadNew => {
                // Java makes the page and sends it back empty, ready to write on.
                self.act(act::PAD_NEW, 0, 0.0);
                self.pad.text.clear();
                self.pad.edit = Some(Edit::Page);
            }
            Hit::PadFull => {
                self.act(act::PAD_FULL, self.pad.on_sites as i32, 0.0);
                self.close();
            }
            Hit::PadPrev | Hit::PadNext => {
                let step = |i: usize, n: usize| {
                    if hit == Hit::PadNext {
                        (i + 1).min(n.max(1) - 1)
                    } else {
                        i.saturating_sub(1)
                    }
                };
                if self.pad.on_sites {
                    self.pad.sheet = step(self.pad.sheet, self.sheets());
                } else {
                    self.end_page_edit();
                    let to = step(self.pad.index, self.pad.count);
                    self.act(act::PAD_GO, to as i32, 0.0);
                }
            }
            Hit::PadDelete if self.pad.sure_until > 0.0 => {
                self.pad.sure_until = 0.0;
                self.end_page_edit();
                self.act(act::PAD_DELETE, self.pad.index as i32, 0.0);
            }
            Hit::PadDelete => self.pad.sure_until = self.now + 3000.0,
            Hit::PadText => self.pad.edit = Some(Edit::Page),
            Hit::PadDone => self.end_edit(),
            Hit::SiteRow(i) => {
                self.act(act::SITE_OPEN, i as i32, 0.0);
                self.close();
            }
            Hit::Saver => {
                self.act(act::SAVER, 0, 0.0);
                self.close();
            }
            Hit::Settings => {
                self.act(act::SETTINGS, 0, 0.0);
                self.close();
            }
            Hit::App(i) => {
                self.act(act::APP, i as i32, 0.0);
                self.close();
            }
            Hit::Brightness | Hit::Volume | Hit::TorchLevel => {}
        }
    }
}
