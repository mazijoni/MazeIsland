//! State, events and the frame loop. Drawing is in `draw.rs`, gestures in `touch.rs`.

use crate::anim::{Spring, Tune, lerp};
use crate::list::{HEADER, List, Rect};
use crate::model::*;
use crate::settings::{Set, Settings};
use crate::touch::{Hit, Touch};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Media(i32),
    Activity(i32),
    Controls,
    Notes,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Idle,
    Media(i32),
    Activity(i32),
    Torch,
    Alert,
    Battery,
    Note(i32),
    Open(Page),
}

impl Scene {
    pub fn is_card(self) -> bool {
        matches!(self, Scene::Note(_) | Scene::Open(_) | Scene::Battery)
    }
}

const ALERT_MS: f64 = 2600.0;
const NOTE_MS: f64 = 5500.0;
const LOW_MS: f64 = 9000.0;
/// The same moments Pixels remind you at, plus a last one.
const LOW_AT: [f32; 3] = [20.0, 10.0, 5.0];
/// A paused song stays in the pill this long.
///
/// Just long enough to sit through the gap some players leave between two songs.
const PAUSED_MS: f64 = 1000.0;
/// An open player closes this soon after pausing in it, unless it's touched again.
const PAUSED_CARD_MS: f64 = 3000.0;
/// For this long after pausing, opening the island still goes to the player.
const RESUME_MS: f64 = 900_000.0;
/// How far the pinhole's soft edge reaches, in hole sizes from the centre.
pub(crate) const SOFT: f32 = 1.2;
pub(crate) const SHEET: usize = 3;
/// Window height while anything bigger than the pill is on screen.
const TALL: f32 = 460.0;
const NEVER: f64 = f64::INFINITY;

/// The low battery notification. It waits its turn: the time only runs once it's really on screen.
#[derive(Default)]
pub(crate) struct Low {
    pub on: bool,
    pub level: f32,
    seen: bool,
    until: f64,
}

pub struct Island {
    pub settings: Settings,
    pub(crate) state: [f32; state::COUNT],
    pub(crate) clock: String,
    pub(crate) screen: f32,
    pub(crate) media: Vec<Media>,
    pub(crate) activities: Vec<Activity>,
    pub(crate) notes: Vec<Note>,
    pub(crate) alert: Option<Alert>,
    pub(crate) low: Low,
    pub(crate) apps: Vec<i32>,
    pub(crate) pad: Pad,

    pub(crate) open: Option<Page>,
    /// Opened by an incoming call rather than by a tap.
    pub(crate) auto_opened: bool,
    pub(crate) note: Option<i32>,
    pub(crate) replying: bool,
    pub(crate) touched_at: f64,
    opened_at: f64,

    pub(crate) scene: Scene,
    pub(crate) previous: Scene,
    pub(crate) fade: f32,
    /// How far the open page is from its place while swiping between pages. Its neighbour is right beside it.
    pub(crate) pager: Spring,
    /// A swipe already put the pages where they are.
    pub(crate) turned: bool,

    pub(crate) x: Spring,
    pub(crate) y: Spring,
    pub(crate) w: Spring,
    pub(crate) h: Spring,
    pub(crate) radius: Spring,
    pub(crate) bubble: Spring,
    pub(crate) press: Spring,
    pub(crate) nudge: Spring,
    pub(crate) shown: Spring,
    /// The low battery notification's darkness, and the soft edge of a closed pinhole.
    pub(crate) shade: Spring,
    pub(crate) soft: Spring,
    /// How much the progress bar waves, 0..100.
    pub(crate) wave: Spring,
    placed: bool,

    pub(crate) touch: Touch,
    pub(crate) hits: Vec<(Rect, Hit)>,
    pub(crate) reply_box: Option<Rect>,
    pub(crate) bubble_scene: Option<Scene>,

    pub(crate) list: List,
    pub(crate) now: f64,
    frame_at: f64,
    animating: bool,
    pub(crate) pending: Vec<(i32, i32, f32)>,
    out: Vec<i32>,
    last_draw: Vec<i32>,
}

impl Default for Island {
    fn default() -> Self {
        Self::new()
    }
}

impl Island {
    pub fn new() -> Self {
        let mut state = [0.0; state::COUNT];
        state[state::SCREEN_ON] = 1.0;
        state[state::RINGER] = 2.0;
        let rest = Spring::at(0.0);
        Island {
            settings: Settings::default(),
            state,
            clock: String::new(),
            screen: 400.0,
            media: Vec::new(),
            activities: Vec::new(),
            notes: Vec::new(),
            alert: None,
            low: Low::default(),
            shade: rest,
            soft: rest,
            apps: Vec::new(),
            pad: Pad::default(),
            open: None,
            auto_opened: false,
            note: None,
            replying: false,
            touched_at: 0.0,
            opened_at: 0.0,
            wave: rest,
            scene: Scene::Idle,
            previous: Scene::Idle,
            fade: 1.0,
            pager: rest,
            turned: false,
            x: rest,
            y: rest,
            w: rest,
            h: rest,
            radius: rest,
            bubble: rest,
            press: rest,
            nudge: rest,
            shown: rest,
            placed: false,
            touch: Touch::default(),
            hits: Vec::new(),
            reply_box: None,
            bubble_scene: None,
            list: List::new(),
            now: 0.0,
            frame_at: 0.0,
            animating: false,
            pending: Vec::new(),
            out: Vec::with_capacity(2048),
            last_draw: Vec::with_capacity(1024),
        }
    }

    // ---- events ----

    /// Malformed events are ignored rather than trusted: missing numbers read as 0, missing strings as "".
    pub fn event(&mut self, now: f64, kind: i32, text: &str, nums: &[f64]) {
        self.now = self.now.max(now);
        let n = |i: usize| {
            nums.get(i)
                .copied()
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        };
        let key = n(0) as i32;
        let mut words = text.split('\u{1f}');
        match kind {
            ev::SCREEN => self.screen = (n(0) as f32).clamp(200.0, 4000.0),
            ev::SETTING => self.settings.set(n(0) as usize, n(1) as f32),
            ev::STATE => self.set_state(n(0) as usize, n(1) as f32),
            ev::CLOCK => self.clock = text.into(),
            ev::MEDIA => {
                let old = self.media.iter().find(|m| m.key == key);
                let playing = n(5) != 0.0;
                let paused_at = match old {
                    _ if playing => NEVER,
                    Some(m) if !m.playing => m.paused_at,
                    Some(_) => self.now,
                    None => self.now - PAUSED_MS,
                };
                let m = Media {
                    key,
                    app: n(1) as i32,
                    cover: n(2) as i32,
                    backdrop: n(3) as i32,
                    accent: n(4) as i64 as u32 | 0xFF00_0000,
                    playing,
                    position: n(6),
                    speed: if n(7) > 0.0 { n(7) } else { 1.0 },
                    duration: n(8),
                    can_seek: n(9) != 0.0,
                    title: words.next().unwrap_or("").into(),
                    artist: words.next().unwrap_or("").into(),
                    at: self.now,
                    paused_at,
                };
                upsert(&mut self.media, m, |m| m.key);
            }
            ev::MEDIA_GONE => self.media.retain(|m| m.key != key),
            ev::ACTIVITY => {
                let old = self.activities.iter().find(|a| a.key == key);
                let time = nums
                    .get(4)
                    .copied()
                    .filter(|v| v.is_finite())
                    .unwrap_or(-1.0);
                let a = Activity {
                    key,
                    kind: Kind::from(n(1)),
                    app: n(2) as i32,
                    accent: n(3) as i64 as u32 | 0xFF00_0000,
                    time,
                    at: self.now,
                    running: n(5) != 0.0,
                    total: old.map_or(time, |a| a.total.max(time)),
                    progress: nums.get(6).map_or(-1.0, |&p| p as f32).min(1.0),
                    title: words.next().unwrap_or("").into(),
                    text: words.next().unwrap_or("").into(),
                    actions: words
                        .filter(|w| !w.is_empty())
                        .take(3)
                        .map(Into::into)
                        .collect(),
                };
                let (ringing, was) = (a.kind == Kind::Ringing, old.map(|a| a.kind));
                upsert(&mut self.activities, a, |a| a.key);
                if ringing && was != Some(Kind::Ringing) && self.settings.on(Set::activities) {
                    (self.open, self.auto_opened, self.note) =
                        (Some(Page::Activity(key)), true, None);
                    self.replying = false;
                } else if !ringing && was == Some(Kind::Ringing) && self.auto_opened {
                    self.close();
                }
            }
            ev::ACTIVITY_GONE => self.activities.retain(|a| a.key != key),
            // A fifth number forces it, for the "try it" button.
            ev::NOTE if !self.settings.on(Set::notes) && n(4) == 0.0 => {}
            ev::NOTE => {
                let note = Note {
                    key,
                    app: n(1) as i32,
                    accent: n(2) as i64 as u32 | 0xFF00_0000,
                    can_reply: n(3) != 0.0,
                    title: words.next().unwrap_or("").into(),
                    text: words.next().unwrap_or("").into(),
                    actions: words
                        .filter(|w| !w.is_empty())
                        .take(3)
                        .map(Into::into)
                        .collect(),
                };
                // Never pull the card away from someone who is using it.
                let busy = self.open.is_some() || (self.replying && self.note != Some(key));
                upsert(&mut self.notes, note, |n| n.key);
                if !busy {
                    self.note = Some(key);
                    self.touched_at = self.now;
                }
                if self.notes.len() > 20 {
                    let shown = self.note;
                    let drop = self
                        .notes
                        .iter()
                        .position(|n| Some(n.key) != shown)
                        .unwrap();
                    self.notes.remove(drop);
                }
            }
            ev::NOTE_GONE => {
                self.notes.retain(|n| n.key != key);
            }
            // Low battery comes from the battery level by itself; this is for the "try it" button.
            ev::ALERT if key == 1 => self.warn_low(n(1) as f32),
            ev::ALERT => {
                let kind = match key {
                    0 => AlertKind::Charging,
                    2 => AlertKind::Ringer,
                    3 => AlertKind::Dnd,
                    4 => AlertKind::Headphones,
                    _ => AlertKind::Saver,
                };
                if self.settings.on(Set::alerts) {
                    self.alert = Some(Alert {
                        kind,
                        value: n(1) as i32,
                        label: text.into(),
                        until: self.now + ALERT_MS,
                    });
                }
            }
            ev::APPS => self.apps = nums.iter().take(10).map(|&n| n as i32).collect(),
            ev::PAD => {
                (self.pad.index, self.pad.count) = (n(0).max(0.0) as usize, n(1).max(0.0) as usize);
                self.pad.text = text.into();
                self.pad.sure_until = 0.0;
            }
            ev::SITE => {
                let (i, count) = (n(0).max(0.0) as usize, (n(1).max(0.0) as usize).min(60));
                self.pad.sites.resize(count, SavedSite::default());
                if let Some(site) = self.pad.sites.get_mut(i) {
                    *site = SavedSite {
                        title: words.next().unwrap_or("").into(),
                        host: words.next().unwrap_or("").into(),
                        image: n(2) as i32,
                    };
                }
                self.pad.sheet = self.pad.sheet.min(self.sheets() - 1);
            }
            ev::EDIT_DONE => self.end_edit(),
            ev::CLOSE => self.close(),
            ev::OPEN => self.open_best(),
            _ => {}
        }
    }

    fn set_state(&mut self, which: usize, value: f32) {
        // A slider under the finger wins over the echo of its own change.
        let held = match which {
            state::BRIGHTNESS => self.touch.dragging(Hit::Brightness),
            state::VOLUME => self.touch.dragging(Hit::Volume),
            state::TORCH => value > 0.0 && self.touch.dragging(Hit::TorchLevel),
            _ => false,
        };
        let old = self.state.get(which).copied().unwrap_or(0.0);
        if which < state::COUNT && !held {
            self.state[which] = value;
        }
        if which == state::BATTERY {
            let crossed = LOW_AT.iter().any(|&at| old > at && value <= at);
            if crossed && !self.is(state::CHARGING) && self.settings.on(Set::low_battery) {
                self.warn_low(value);
            } else if self.low.on && value <= LOW_AT[0] {
                self.low.level = value;
            }
        }
        if which == state::CHARGING && value != 0.0 {
            self.low.on = false;
        }
        if which == state::SCREEN_ON && value == 0.0 {
            self.close();
            self.alert = None;
        }
    }

    fn warn_low(&mut self, level: f32) {
        self.low = Low {
            on: true,
            level: level.clamp(0.0, 100.0),
            ..Low::default()
        };
    }

    pub(crate) fn is(&self, which: usize) -> bool {
        self.state[which] != 0.0
    }

    // ---- what to show ----

    pub(crate) fn close(&mut self) {
        self.low.on &= !self.low.seen;
        (self.open, self.note, self.replying, self.auto_opened) = (None, None, false, false);
    }

    pub(crate) fn open_page(&mut self, page: Page) {
        (self.open, self.note, self.replying, self.auto_opened) = (Some(page), None, false, false);
        self.alert = None;
        self.low.on &= !self.low.seen;
        self.touched_at = self.now;
        self.opened_at = self.now;
    }

    /// Opens on whatever the pill is showing.
    pub(crate) fn open_best(&mut self) {
        let page = match self.compact().0 {
            Scene::Media(k) => Page::Media(k),
            Scene::Activity(k) => Page::Activity(k),
            Scene::Idle => {
                let now = self.now;
                let paused = self
                    .media
                    .iter()
                    .filter(|m| now - m.paused_at < RESUME_MS && self.settings.on(Set::media))
                    .max_by(|a, b| a.paused_at.total_cmp(&b.paused_at));
                paused.map_or(Page::Controls, |m| Page::Media(m.key))
            }
            _ => Page::Controls,
        };
        self.open_page(page);
    }

    pub(crate) fn pages(&self) -> Vec<Page> {
        let mut pages: Vec<Page> = Vec::new();
        if self.settings.on(Set::activities) {
            pages.extend(self.activities.iter().map(|a| Page::Activity(a.key)));
        }
        if self.settings.on(Set::media) {
            pages.extend(self.media.iter().map(|m| Page::Media(m.key)));
        }
        pages.push(Page::Controls);
        if self.settings.on(Set::notebook) && !self.is(state::LOCKED) {
            pages.push(Page::Notes);
        }
        pages
    }

    /// The pill's content, and what goes in the bubble beside it.
    pub(crate) fn compact(&self) -> (Scene, Option<Scene>) {
        let mut items = Vec::with_capacity(4);
        if self.settings.on(Set::activities) {
            let calls = self
                .activities
                .iter()
                .filter(|a| matches!(a.kind, Kind::Call | Kind::Ringing));
            let rest = self
                .activities
                .iter()
                .filter(|a| !matches!(a.kind, Kind::Call | Kind::Ringing));
            items.extend(calls.chain(rest).map(|a| Scene::Activity(a.key)));
        }
        if self.settings.on(Set::media) {
            let recent = |m: &&Media| !m.playing && self.now - m.paused_at < PAUSED_MS;
            let m = self
                .media
                .iter()
                .find(|m| m.playing)
                .or_else(|| self.media.iter().find(recent));
            items.extend(m.map(|m| Scene::Media(m.key)));
        }
        if self.is(state::TORCH) {
            items.push(Scene::Torch);
        }
        (
            items.first().copied().unwrap_or(Scene::Idle),
            items.get(1).copied(),
        )
    }

    /// Websites come three at a time.
    pub(crate) fn sheets(&self) -> usize {
        self.pad.sites.len().div_ceil(SHEET).max(1)
    }

    /// Finishes typing. A note is saved as it's typed; a website is only added here.
    pub(crate) fn end_edit(&mut self) {
        if self.pad.edit.take() == Some(Edit::Site) {
            self.act(act::SITE_ADD, 0, 0.0);
        }
        self.touched_at = self.now;
    }

    pub(crate) fn typing(&self) -> bool {
        self.replying || self.pad.edit.is_some()
    }

    pub(crate) fn pinhole(&self) -> bool {
        self.settings.on(Set::closed)
    }

    /// The middle of the camera.
    pub(crate) fn camera(&self) -> (f32, f32) {
        let x = self.screen / 2.0 + self.settings.get(Set::offset_x);
        let hole = self.settings.get(Set::hole);
        let y = self.settings.get(Set::offset_y) + self.pill() / 2.0;
        (x, y.max(hole / 2.0))
    }

    /// Whether the progress bar's wave travels. During Battery Saver it keeps its shape but stands still.
    pub(crate) fn waving(&self) -> bool {
        self.settings.on(Set::wavy) && !self.is(state::SAVER)
    }

    fn visible(&self) -> bool {
        self.is(state::SCREEN_ON)
            && (self.settings.on(Set::lock_screen) || !self.is(state::LOCKED))
            && (self.settings.on(Set::landscape) || !self.is(state::LANDSCAPE))
    }

    fn expire(&mut self) {
        let now = self.now;
        if self.alert.as_ref().is_some_and(|a| now >= a.until) {
            self.alert = None;
        }
        if self.touch.down {
            self.touched_at = now;
            self.low.until = self.low.until.max(now + 3000.0);
        }
        if self.low.on && self.low.seen && now >= self.low.until {
            self.low.on = false;
        }
        if self
            .note
            .is_some_and(|k| !self.notes.iter().any(|n| n.key == k))
        {
            (self.note, self.replying) = (None, false);
        }
        if self.note.is_some() && now >= self.note_deadline() {
            self.note = None;
        }
        if self.open != Some(Page::Notes) {
            (self.pad.edit, self.pad.sure_until) = (None, 0.0);
        }
        if self.pad.sure_until > 0.0 && now >= self.pad.sure_until {
            self.pad.sure_until = 0.0;
        }
        if self.open.is_some_and(|p| !self.pages().contains(&p))
            || (self.open.is_some() && now >= self.close_deadline())
        {
            self.close();
        }
    }

    fn note_deadline(&self) -> f64 {
        if self.replying {
            NEVER
        } else {
            self.touched_at + NOTE_MS
        }
    }

    fn close_deadline(&self) -> f64 {
        let seconds = self.settings.get(Set::auto_close) as f64;
        let mut at = if seconds == 0.0 || self.auto_opened || self.pad.edit.is_some() {
            NEVER
        } else {
            self.touched_at + seconds * 1000.0
        };
        // Pausing means being done with it. Opening a song that was already paused doesn't count.
        if let Some(Page::Media(k)) = self.open
            && let Some(m) = self.media.iter().find(|m| m.key == k && !m.playing)
            && m.paused_at > self.opened_at
        {
            at = at.min(m.paused_at.max(self.touched_at) + PAUSED_CARD_MS);
        }
        at
    }

    // ---- frame ----

    /// Advances to `now` (ms) and returns the display list. See `list.rs` for the format and `header` for the first words.
    pub fn frame(&mut self, now: f64) -> &[i32] {
        let elapsed = (now - self.frame_at).max(0.0);
        self.frame_at = now;
        let dt = if self.animating {
            (elapsed / 1000.0).min(0.05) as f32
        } else {
            1.0 / 120.0
        };
        self.now = self.now.max(now);
        self.list.begin();
        self.touch_timers();
        self.expire();

        // "Always pinhole": what's going on only shows after a tap.
        let (compact, second) = if self.settings.get(Set::closed) == 2.0 {
            (Scene::Idle, None)
        } else {
            self.compact()
        };
        let target = if let Some(key) = self.note {
            Scene::Note(key)
        } else if let Some(page) = self.open {
            Scene::Open(page)
        } else if self.low.on {
            Scene::Battery
        } else if self.alert.is_some() {
            Scene::Alert
        } else {
            compact
        };
        self.go(target);

        let visible = self.visible();
        if self.scene == Scene::Battery && visible && !self.low.seen {
            (self.low.seen, self.low.until) = (true, self.now + LOW_MS);
        }
        let empty = self.scene == Scene::Idle && !self.settings.on(Set::idle_pill);
        self.shown.target = if visible && !empty { 100.0 } else { 0.0 };
        let (w, h, r) = self.size(self.scene);
        let margin = 8.0 + w / 2.0;
        let middle = self.screen / 2.0;
        let wanted = middle + self.settings.get(Set::offset_x);
        self.x.target = if margin >= middle {
            middle
        } else {
            wanted.clamp(margin, self.screen - margin)
        };
        self.y.target = self.settings.get(Set::offset_y);
        if matches!(self.scene, Scene::Idle | Scene::Battery) {
            // A pinhole shares its centre with the pill it grows into.
            self.y.target = (self.y.target + (self.pill() - h) / 2.0).max(0.0);
        }
        self.w.target = w;
        // Between two pages the card is between their heights as well.
        self.h.target = match self.beside() {
            Some(page) => {
                let t = (self.pager.value.abs() / self.card_width()).min(1.0);
                lerp(h, self.size(Scene::Open(page)).1, t)
            }
            None => h,
        };
        self.radius.target = r;
        let room = self.x.target + w / 2.0 + 6.0 + h <= self.screen;
        let bubble = second.filter(|_| !self.scene.is_card() && self.scene != Scene::Alert && room);
        self.bubble.target = if bubble.is_some() { 100.0 } else { 0.0 };
        if bubble.is_some() {
            self.bubble_scene = bubble;
        }

        if !self.placed {
            // First frame: be in place instead of flying in.
            for s in [
                &mut self.x,
                &mut self.y,
                &mut self.w,
                &mut self.h,
                &mut self.radius,
                &mut self.shown,
            ] {
                s.snap(s.target);
            }
            self.placed = true;
        }
        let bounce = self.settings.get(Set::bounce) / 100.0;
        let shape = if self.scene.is_card() {
            Tune::new(0.42, 1.0 - 0.4 * bounce)
        } else {
            Tune::new(0.36, 1.0 - 0.3 * bounce)
        };
        for s in [
            &mut self.x,
            &mut self.y,
            &mut self.w,
            &mut self.h,
            &mut self.radius,
        ] {
            s.step(dt, shape);
        }
        self.bubble.step(dt, shape);
        self.press.step(dt, Tune::new(0.22, 0.8));
        self.nudge.step(dt, Tune::new(0.35, 0.6));
        let before = self.pager.value;
        self.pager.step(dt, Tune::new(0.36, 1.0));
        if self.pager.target == 0.0 && before * self.pager.value < 0.0 {
            // A hard flick must not show a glimpse of the page on the other side.
            self.pager.snap(0.0);
        }
        self.shown.step(dt, Tune::new(0.3, 1.0));
        let low = self.scene == Scene::Battery;
        self.shade.target = if low { 100.0 } else { 0.0 };
        // Darkness comes on slowly and leaves faster.
        self.shade
            .step(dt, Tune::new(if low { 1.1 } else { 0.5 }, 1.0));
        let soft = self.scene == Scene::Idle && self.pinhole() && self.settings.on(Set::blend);
        self.soft.target = if soft { 100.0 } else { 0.0 };
        self.soft.step(dt, Tune::new(0.5, 1.0));
        let playing = matches!(self.scene, Scene::Open(Page::Media(k)) if self.media.iter().any(|m| m.key == k && m.playing));
        let waves = playing && self.settings.on(Set::wavy) && self.touch.seek.is_none();
        self.wave.target = if waves { 100.0 } else { 0.0 };
        self.wave.step(dt, Tune::new(0.45, 1.0));
        self.fade = (self.fade + dt / 0.24).min(1.0);

        self.reply_box = None;
        self.hits.clear();
        if self.shown.value > 0.5 {
            self.draw();
        }

        self.animating = self.fade < 1.0
            || [
                &self.x,
                &self.y,
                &self.w,
                &self.h,
                &self.radius,
                &self.bubble,
                &self.press,
                &self.nudge,
                &self.pager,
                &self.shown,
                &self.shade,
                &self.soft,
                &self.wave,
            ]
            .iter()
            .any(|s| s.moving());
        let wake = if !self.is(state::SCREEN_ON) {
            self.animating = false;
            -1
        } else if self.animating {
            0
        } else {
            self.next_wake(visible)
        };
        self.emit(visible, wake)
    }

    pub fn last_frame(&self) -> &[i32] {
        &self.out
    }

    fn go(&mut self, target: Scene) {
        if self.scene == target {
            return;
        }
        let pages = self.pages();
        let at = |s: Scene| match s {
            Scene::Open(p) => pages.iter().position(|q| *q == p),
            _ => None,
        };
        let turned = std::mem::take(&mut self.turned);
        if let (Some(a), Some(b)) = (at(self.scene), at(target)) {
            // From one page to another: they slide, whether swiped or picked with a dot.
            if !turned {
                self.pager.snap(if b > a {
                    self.card_width()
                } else {
                    -self.card_width()
                });
                self.pager.target = 0.0;
            }
            (self.previous, self.scene, self.fade) = (self.scene, target, 1.0);
            return;
        }
        self.pager.snap(0.0);
        // Interrupted halfway: keep the older scene as the outgoing one only while it's still the visible one.
        if self.fade > 0.5 {
            self.previous = self.scene;
        }
        self.scene = target;
        self.fade = 0.0;
        self.nudge.target = 0.0;
    }

    /// The page that's partly in view next to the open one.
    pub(crate) fn beside(&self) -> Option<Page> {
        let Scene::Open(page) = self.scene else {
            return None;
        };
        if self.pager.value == 0.0 {
            return None;
        }
        let pages = self.pages();
        let i = pages.iter().position(|p| *p == page)?;
        let next = if self.pager.value < 0.0 {
            i + 1
        } else {
            i.wrapping_sub(1)
        };
        pages.get(next).copied()
    }

    /// Milliseconds until something changes by itself, or -1 for "only when an event arrives".
    fn next_wake(&self, visible: bool) -> i32 {
        let mut at = NEVER;
        let now = self.now;
        if let Some(a) = &self.alert {
            at = at.min(a.until);
        }
        if self.low.on && self.low.seen {
            at = at.min(self.low.until);
        }
        if self.note.is_some() {
            at = at.min(self.note_deadline());
        }
        if self.open.is_some() {
            at = at.min(self.close_deadline());
        }
        if self.pad.sure_until > 0.0 {
            at = at.min(self.pad.sure_until);
        }
        at = at.min(self.touch.wake());
        if visible {
            if let (Scene::Media(k), _) | (_, Some(Scene::Media(k))) = self.compact()
                && let Some(m) = self.media.iter().find(|m| m.key == k && !m.playing)
            {
                at = at.min(m.paused_at + PAUSED_MS);
            }
            match self.scene {
                Scene::Media(k) | Scene::Open(Page::Media(k)) => {
                    if let Some(m) = self.media.iter().find(|m| m.key == k && m.playing) {
                        if self.scene.is_card() && self.waving() {
                            at = at.min(now + 33.0);
                        } else if self.settings.on(Set::equalizer) && !self.is(state::SAVER) {
                            at = at.min(now + 66.0);
                        } else if self.scene.is_card() {
                            at = at.min(now + 1000.0 - m.position(now) % 1000.0);
                        }
                    }
                }
                Scene::Activity(k) | Scene::Open(Page::Activity(k)) => {
                    if let Some(a) = self
                        .activities
                        .iter()
                        .find(|a| a.key == k && a.running && a.has_clock())
                    {
                        let part = a.clock(now) % 1000.0;
                        let left = if a.kind == Kind::Timer {
                            part
                        } else {
                            1000.0 - part
                        };
                        if a.kind != Kind::Timer || a.clock(now) > 0.0 {
                            at = at.min(now + if left < 1.0 { 1000.0 } else { left });
                        }
                    }
                }
                _ => {}
            }
        }
        if at == NEVER {
            -1
        } else {
            (at - now).ceil().clamp(1.0, 3_600_000.0) as i32
        }
    }

    fn emit(&mut self, visible: bool, wake: i32) -> &[i32] {
        let f = |v: f32| v.to_bits() as i32;
        let mut h = [0; HEADER];
        h[2] = wake;
        // Touches outside this area go to the app underneath.
        let touch = if visible {
            self.touch_area()
        } else {
            Rect::default()
        };
        [h[3], h[4], h[5], h[6]] = [f(touch.l), f(touch.t), f(touch.r), f(touch.b)];
        let calm =
            !self.scene.is_card() && self.shade.value == 0.0 && self.h.value <= self.h.target + 0.1;
        h[7] = f(if calm {
            let pill = self.settings.get(Set::offset_y) + self.pill().max(self.h.target) + 14.0;
            let (_, y) = self.camera();
            pill.max(if self.pinhole() {
                y + self.settings.get(Set::hole) * SOFT + 2.0
            } else {
                0.0
            })
        } else {
            TALL
        });
        if let Some(r) = self.reply_box {
            [h[8], h[9], h[10], h[11]] = [f(r.l), f(r.t), f(r.r), f(r.b)];
            h[12] |= 1;
        }
        h[12] |=
            (self.open.is_some() || self.note.is_some() || self.scene == Scene::Battery) as i32 * 2;
        h[13] = self.note.unwrap_or(0);
        // Which field: 0 reply, 1 note, 2 website.
        h[14] = match self.pad.edit {
            None => 0,
            Some(Edit::Page) => 1,
            Some(Edit::Site) => 2,
        };
        for (code, key, value) in self.pending.drain(..) {
            self.list.action(code, key, value);
        }
        self.list.finish(h, &mut self.out);
        let draw = &self.out[self.out[0] as usize..];
        if draw != self.last_draw {
            self.last_draw.clear();
            self.last_draw.extend_from_slice(draw);
            self.out[12] |= 4; // Something changed: redraw.
        }
        &self.out
    }

    fn touch_area(&self) -> Rect {
        if self.scene == Scene::Battery {
            return Rect {
                t: 0.0,
                ..self.battery_area()
            };
        }
        let (w, h) = (self.w.target, self.h.target);
        let mut r = Rect::new(self.x.target - w / 2.0, self.y.target, w, h);
        if self.bubble.target > 0.0 {
            r.r += 6.0 + h;
        }
        // A pinhole is smaller than a fingertip.
        let extra = ((44.0 - r.w()) / 2.0).max(0.0);
        (r.l, r.r) = (r.l - extra, r.r + extra);
        r.t = 0.0;
        Rect {
            l: r.l.max(0.0),
            t: r.t,
            r: r.r.min(self.screen),
            b: r.b + 4.0,
        }
    }
}

fn upsert<T>(items: &mut Vec<T>, item: T, key: impl Fn(&T) -> i32) {
    match items.iter_mut().find(|i| key(i) == key(&item)) {
        Some(slot) => *slot = item,
        None => items.push(item),
    }
}
