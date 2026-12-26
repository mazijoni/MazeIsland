//! Gestures: taps, double taps, long presses, swipes and sliders.

use crate::anim::unlerp;
use crate::island::{Island, Page, Scene};
use crate::list::Rect;
use crate::model::{Edit, act, state};
use crate::settings::Set;

/// What sits under a finger. Drawing records these with their areas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Bubble,
    PlayPause(i32),
    Next(i32),
    Prev(i32),
    Seek(i32),
    OpenApp,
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
    Dot(Page),
}

const SLOP: f32 = 9.0;
const LONG_MS: f64 = 420.0;
const DOUBLE_MS: f64 = 260.0;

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
    /// Where the pages were when the finger came down.
    pager: f32,
    /// Speed to the side, per second.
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

    pub fn wake(&self) -> f64 {
        let long = if self.down && !self.moved && !self.long_done {
            self.since + LONG_MS
        } else {
            f64::INFINITY
        };
        self.tap.map_or(long, |t| long.min(t + DOUBLE_MS))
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
                    pager: self.pager.value,
                    moved_at: self.now,
                    ..Touch::default()
                };
                self.press.target = if self.scene.is_card() { 0.0 } else { 10.0 };
            }
            MOVE if self.touch.down => self.moved(x, y),
            UP if self.touch.down => {
                self.moved(x, y);
                self.released();
                self.let_go();
            }
            CANCEL if self.touch.down => {
                // Android watches the top edge for its own swipe and takes the touch away partway through one. It may
                // not report any movement first, only where the finger was in the end.
                self.touch.at = (x, y);
                let (dx, dy) = self.touch.travelled();
                if dy > SLOP && dy > dx.abs() {
                    self.pull_open();
                }
                self.let_go();
            }
            // The battery warning leaves by itself; using the phone meanwhile shouldn't hide it.
            OUTSIDE if self.scene == Scene::Battery => {}
            // The keyboard counts as outside too, so while typing this only closes once the keyboard is put away.
            OUTSIDE if self.typing() && self.state[state::KEYBOARD] != 2.0 => {}
            OUTSIDE => self.close(),
            _ => {}
        }
        self.touched_at = self.now;
    }

    fn pull_open(&mut self) {
        if self.scene.is_card() || self.touch.drag.is_some() || self.touch.long_done {
            return;
        }
        self.open_best();
        self.haptic(false);
        // The rest of this gesture belongs to nothing.
        self.touch.long_done = true;
    }

    /// The pages follow the finger. Past the first and last one they pull back.
    fn drag_pages(&mut self, to: f32) {
        self.pager.snap(to);
        if to != 0.0 && self.beside().is_none() {
            let width = self.card_width();
            self.pager
                .snap(to.signum() * width * 0.4 * (1.0 - 1.0 / (to.abs() / width + 1.0)));
        }
    }

    /// Settles on the page the swipe was heading for.
    fn drop_pages(&mut self) {
        // A finger that stopped before letting go isn't flicking.
        let speed = if self.now - self.touch.moved_at > 80.0 {
            0.0
        } else {
            self.touch.speed.clamp(-4000.0, 4000.0)
        };
        let (at, width) = (self.pager.value, self.card_width());
        let heading = at + speed * 0.15;
        let next = self
            .beside()
            .filter(|_| heading.abs() > width * 0.35 && heading * at > 0.0);
        let mut from = at;
        if let Some(next) = next {
            from -= at.signum() * width;
            self.open_page(next);
            self.turned = true;
            self.haptic(false);
        } else if self.beside().is_none() {
            // Pulled past the end.
            self.pager.target = 0.0;
            return;
        }
        self.pager.release(from, speed);
        self.pager.target = 0.0;
    }

    fn let_go(&mut self) {
        self.touch = Touch {
            tap: self.touch.tap,
            ..Touch::default()
        };
        self.press.target = 0.0;
        self.nudge.target = 0.0;
        self.pager.target = 0.0;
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
            let speed = (x - self.touch.at.0) / passed;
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
            if dx.hypot(dy) < SLOP || self.touch.long_done {
                return;
            }
            self.touch.moved = true;
            self.touch.sideways = dx.abs() > dy.abs();
            self.press.target = 0.0;
            // Start from here, or the page would jump by the distance it took to notice the swipe.
            if self.touch.sideways {
                self.start_drag();
                if self.touch.drag.is_none() {
                    self.touch.start.0 = x - dx.signum();
                }
            }
        }
        let dx = x - self.touch.start.0;
        if let Some((r, hit, from)) = self.touch.drag {
            let v = (from + dx / r.w().max(1.0)).clamp(0.0, 1.0);
            match hit {
                Hit::Brightness => self.slide_to(state::BRIGHTNESS, act::BRIGHTNESS, v),
                Hit::Volume => self.slide_to(state::VOLUME, act::VOLUME, v),
                Hit::TorchLevel => self.slide_to(state::TORCH, act::TORCH, v.max(0.02)),
                Hit::Seek(_) => self.touch.seek = Some(unlerp(r.l, r.r, x)),
                _ => {}
            }
        } else if !self.touch.sideways && dy > 2.0 * SLOP {
            self.pull_open();
        } else if self.touch.sideways && !self.touch.long_done {
            if matches!(self.scene, Scene::Open(_)) && !self.typing() {
                return self.drag_pages(self.touch.pager + dx);
            }
            self.nudge.snap(match self.scene {
                Scene::Note(_) if !self.replying => dx,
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
        match self.scene {
            Scene::Open(_) if sideways && !self.typing() => self.drop_pages(),
            Scene::Note(key) if sideways && dx.abs() > 60.0 && !self.replying => {
                self.act(act::NOTE_DISMISS, key, 0.0);
                self.notes.retain(|n| n.key != key);
                self.note = None;
                self.haptic(false);
            }
            Scene::Open(_) | Scene::Note(_) | Scene::Battery if !sideways && dy < -22.0 => {
                self.close()
            }
            Scene::Media(key)
                if sideways && dx.abs() > 12.0 && self.settings.on(Set::swipe_skip) =>
            {
                self.act(
                    if dx < 0.0 {
                        act::MEDIA_NEXT
                    } else {
                        act::MEDIA_PREV
                    },
                    key,
                    0.0,
                );
                self.haptic(true);
            }
            _ if !sideways && dy > SLOP => self.pull_open(),
            _ => {}
        }
    }

    fn tapped(&mut self) {
        let hit = self.touch.hit.map(|h| h.1);
        if let Some(hit) = hit {
            return self.press_hit(hit);
        }
        match self.scene {
            Scene::Note(_) if !self.replying => self.open_app(),
            Scene::Battery => self.close(),
            s if s.is_card() => {}
            _ if self.settings.get(Set::double_tap) == 0.0 => {
                self.open_best();
                self.haptic(false);
            }
            _ => match self.touch.tap.take() {
                Some(t) if self.now - t < DOUBLE_MS => self.double_tapped(),
                _ => self.touch.tap = Some(self.now),
            },
        }
    }

    fn double_tapped(&mut self) {
        self.haptic(true);
        match self.settings.get(Set::double_tap) as i32 {
            1 => self.toggle_torch(),
            6 => {
                if self.pages().contains(&Page::Notes) {
                    self.open_page(Page::Notes);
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
            if !self.scene.is_card() {
                self.open_best();
                self.haptic(false);
            }
        }
        let t = &self.touch;
        if t.down && !t.moved && !t.long_done && self.now >= t.since + LONG_MS {
            self.touch.long_done = true;
            self.touch.tap = None;
            self.press.target = 0.0;
            if !self.typing() && self.scene != Scene::Open(Page::Notes) {
                self.haptic(true);
                self.open_app();
            }
        }
    }

    /// Opens the app behind whatever is showing.
    fn open_app(&mut self) {
        match self.scene {
            Scene::Media(k) | Scene::Open(Page::Media(k)) => self.act(act::MEDIA_OPEN, k, 0.0),
            Scene::Activity(k) | Scene::Open(Page::Activity(k)) => {
                self.act(act::ACTIVITY_OPEN, k, 0.0)
            }
            Scene::Note(k) => self.act(act::NOTE_OPEN, k, 0.0),
            _ => return self.open_page(Page::Controls),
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
            Hit::Bubble => match self.bubble_scene {
                Some(Scene::Media(k)) => self.open_page(Page::Media(k)),
                Some(Scene::Activity(k)) => self.open_page(Page::Activity(k)),
                _ => self.open_page(Page::Controls),
            },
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
            Hit::OpenApp => self.open_app(),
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
            Hit::Dot(p) => self.open_page(p),
            Hit::Brightness | Hit::Volume | Hit::TorchLevel => {}
        }
    }
}
