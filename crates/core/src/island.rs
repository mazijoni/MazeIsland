//! State, events and the frame loop. Drawing is in `draw.rs`, gestures in `touch.rs`.

use crate::anim::{Spring, Tune};
use crate::list::{HEADER, List, Rect};
use crate::model::*;
use crate::settings::{Set, Settings};
use crate::stack::{Blob, Part, Section};
use crate::touch::{Hit, Touch};

/// What the small island around the camera shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Idle,
    Media(i32),
    Activity(i32),
    Torch,
    Alert,
    Battery,
    /// Everything it had to show is in the stack below.
    Hidden,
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
/// How wide the closed island is for a finger, at least.
const EASY: f32 = 120.0;
const PAUSED_CARD_MS: f64 = 3000.0;
/// For this long after pausing, opening the island still goes to the player.
const RESUME_MS: f64 = 900_000.0;
/// How far the pinhole's soft edge reaches, in hole sizes from the centre.
pub(crate) const SOFT: f32 = 1.2;
/// Window height while the battery warning is on screen.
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
    pub(crate) screen_height: f32,
    /// Height of the status bar.
    pub(crate) safe: f32,
    pub(crate) media: Vec<Media>,
    pub(crate) activities: Vec<Activity>,
    pub(crate) notes: Vec<Note>,
    pub(crate) alert: Option<Alert>,
    pub(crate) low: Low,
    pub(crate) apps: Vec<i32>,
    pub(crate) pad: Pad,
    pub(crate) info: Info,

    pub(crate) open: bool,
    /// Opened for this one thing: an incoming call, or the notes.
    pub(crate) only: Option<Part>,
    /// Opened by an incoming call rather than by a tap.
    pub(crate) auto_opened: bool,
    pub(crate) note: Option<i32>,
    pub(crate) replying: bool,
    pub(crate) touched_at: f64,
    pub(crate) opened_at: f64,

    pub(crate) scene: Scene,
    pub(crate) previous: Scene,
    pub(crate) fade: f32,

    pub(crate) blobs: Vec<Blob>,
    /// Every section once, from the top.
    pub(crate) order: Vec<Section>,
    pub(crate) blob_id: i32,
    pub(crate) scroll: Spring,
    pub(crate) scrolled: f32,
    /// Only grows while the stack is open: resizing the window is work.
    tall: f32,
    watching: bool,

    pub(crate) x: Spring,
    pub(crate) y: Spring,
    pub(crate) w: Spring,
    pub(crate) h: Spring,
    pub(crate) radius: Spring,
    pub(crate) bubble: Spring,
    pub(crate) press: Spring,
    pub(crate) nudge: Spring,
    pub(crate) shown: Spring,
    /// How much of the small island is solid black rather than acrylic.
    pub(crate) ink: Spring,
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
            screen_height: 900.0,
            safe: 0.0,
            media: Vec::new(),
            activities: Vec::new(),
            notes: Vec::new(),
            alert: None,
            low: Low::default(),
            shade: rest,
            soft: rest,
            apps: Vec::new(),
            pad: Pad::default(),
            info: Info::default(),
            open: false,
            only: None,
            auto_opened: false,
            note: None,
            replying: false,
            touched_at: 0.0,
            opened_at: 0.0,
            wave: rest,
            scene: Scene::Idle,
            previous: Scene::Idle,
            fade: 1.0,
            blobs: Vec::new(),
            order: Section::ALL.to_vec(),
            blob_id: 0,
            scroll: rest,
            scrolled: 0.0,
            tall: 0.0,
            watching: false,
            ink: rest,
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
            ev::SCREEN => {
                self.screen = (n(0) as f32).clamp(200.0, 4000.0);
                if n(1) > 0.0 {
                    self.screen_height = (n(1) as f32).clamp(300.0, 6000.0);
                }
                self.safe = (n(2) as f32).clamp(0.0, 150.0);
            }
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
                let title: String = words.next().unwrap_or("").into();
                let lyrics = old
                    .filter(|m| m.title == title)
                    .map_or(Vec::new(), |m| m.lyrics.clone());
                let m = Media {
                    key,
                    lyrics,
                    like: n(10) as i32,
                    app: n(1) as i32,
                    cover: n(2) as i32,
                    backdrop: n(3) as i32,
                    accent: n(4) as i64 as u32 | 0xFF00_0000,
                    playing,
                    position: n(6),
                    speed: if n(7) > 0.0 { n(7) } else { 1.0 },
                    duration: n(8),
                    can_seek: n(9) != 0.0,
                    title,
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
                    self.show(Some(Part::Activity(key)));
                    self.auto_opened = true;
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
                let busy = self.typing() && self.note != Some(key);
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
                    6 => AlertKind::Plane,
                    7 => AlertKind::Full,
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
                let page = |i| n(i).clamp(0.0, 1e6) as usize;
                (self.pad.index, self.pad.count) = (page(0), page(1));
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
            ev::LYRICS => {
                if let Some(m) = self.media.iter_mut().find(|m| m.key == key) {
                    m.lyrics = lyrics(text);
                }
            }
            ev::ORDER => {
                let wanted: Vec<i32> = nums.iter().map(|&n| n as i32).collect();
                self.order = Section::sorted(&wanted);
            }
            ev::INFO => {
                let known = nums.len() > 1;
                let [first, second] = [0, 1].map(|_| words.next().unwrap_or("").to_string());
                match key {
                    info::WEATHER => {
                        self.info.weather = known.then(|| Weather {
                            sky: n(1) as i32,
                            now: n(2) as f32,
                            high: n(3) as f32,
                            low: n(4) as f32,
                            place: first,
                        })
                    }
                    info::NETWORK => {
                        self.info.network = known.then(|| Network {
                            down: n(1).max(0.0),
                            up: n(2).max(0.0),
                            wifi: n(3) != 0.0,
                            name: first,
                        })
                    }
                    info::MEMORY => {
                        self.info.memory = known.then(|| (n(1) as f32, n(2) as f32));
                    }
                    info::ALARM => self.info.alarm = known.then_some((first, second)),
                    info::POWER => {
                        self.info.power = known.then(|| (n(1) as f32, n(2) as f32, n(3) as f32))
                    }
                    _ => {}
                }
            }
            ev::CLOSE => self.close(),
            ev::OPEN => self.show(None),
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
            let limit = self.settings.get(Set::charge_limit);
            if limit > 0.0 && self.is(state::CHARGING) && old < limit && value >= limit && old > 0.0
            {
                self.alert = Some(Alert {
                    kind: AlertKind::Full,
                    value: value as i32,
                    label: "Unplug".into(),
                    until: self.now + 3.0 * ALERT_MS,
                });
                self.pending.push((act::HAPTIC, 1, 0.0));
            }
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
        (self.open, self.only, self.note) = (false, None, None);
        (self.replying, self.auto_opened) = (false, false);
    }

    /// Opens the stack, or just one thing.
    pub(crate) fn show(&mut self, only: Option<Part>) {
        (self.open, self.only) = (true, only);
        (self.replying, self.auto_opened) = (false, false);
        self.alert = None;
        self.low.on &= !self.low.seen;
        self.scroll.snap(0.0);
        self.touched_at = self.now;
        self.opened_at = self.now;
    }

    /// Songs paused a while ago aren't.
    pub(crate) fn worth_showing(&self, m: &Media) -> bool {
        m.playing || self.now - m.paused_at < RESUME_MS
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

    /// How many websites fit at a time.
    pub(crate) fn sheet(&self) -> usize {
        3
    }

    pub(crate) fn sheets(&self) -> usize {
        self.pad.sites.len().div_ceil(self.sheet()).max(1)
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

    pub(crate) fn visible(&self) -> bool {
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
        if !self.open {
            (self.pad.edit, self.pad.sure_until) = (None, 0.0);
        }
        if self.pad.sure_until > 0.0 && now >= self.pad.sure_until {
            self.pad.sure_until = 0.0;
        }
        let gone = match self.only {
            Some(Part::Activity(k)) => !self.activities.iter().any(|a| a.key == k),
            Some(Part::Notes) => !self.notes_allowed(),
            _ => false,
        };
        if self.pad.edit.is_some() && !self.notes_allowed() {
            self.pad.edit = None;
        }
        if self.open && (gone || now >= self.close_deadline()) {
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
        let stopped = self.media.iter().filter(|m| m.paused_at.is_finite());
        let last = stopped.map(|m| m.paused_at).fold(0.0, f64::max);
        if last > self.opened_at && !self.media.iter().any(|m| m.playing) && at < NEVER {
            at = at.min(last.max(self.touched_at) + PAUSED_CARD_MS);
        }
        at
    }

    // ---- frame ----

    /// Advances to `now` (ms) and returns the display list. See `list.rs` for the format and `header` for the first words.
    pub fn frame(&mut self, now: f64) -> &[i32] {
        let elapsed = (now - self.frame_at).max(0.0);
        self.frame_at = now;
        let dt = if self.animating {
            (elapsed / 1000.0).min(0.1) as f32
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
        let target = if self.open {
            Scene::Hidden
        } else if self.low.on {
            Scene::Battery
        } else if self.alert.is_some() {
            Scene::Alert
        } else {
            compact
        };
        self.go(target);
        let visible = self.visible();
        if !visible {
            self.blobs.clear();
        }
        if self.scene == Scene::Battery && visible && !self.low.seen {
            (self.low.seen, self.low.until) = (true, self.now + LOW_MS);
        }
        // While the stack is open a black circle stays on the camera.
        let empty =
            matches!(self.scene, Scene::Idle | Scene::Hidden) && !self.settings.on(Set::idle_pill);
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
        if matches!(self.scene, Scene::Idle | Scene::Battery | Scene::Hidden) {
            // A pinhole shares its centre with the pill it grows into.
            self.y.target = (self.y.target + (self.pill() - h) / 2.0).max(0.0);
        }
        self.w.target = w;
        self.h.target = h;
        self.radius.target = r;
        let room = self.x.target + w / 2.0 + 6.0 + h <= self.screen;
        let shows = matches!(
            self.scene,
            Scene::Media(_) | Scene::Activity(_) | Scene::Torch
        );
        let bubble = second.filter(|_| shows && room);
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
        let shape = Tune::new(0.36, 1.0 - 0.3 * bounce);
        let black = matches!(self.scene, Scene::Battery | Scene::Hidden)
            || self.scene == Scene::Idle && self.pinhole();
        self.ink.target = if black { 100.0 } else { 0.0 };
        self.ink.step(dt, Tune::new(0.3, 1.0));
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
        if visible {
            self.step_stack(dt);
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
        let playing = self
            .media
            .iter()
            .any(|m| m.playing && self.blobs.iter().any(|b| b.part == Part::Media(m.key)));
        let waves = playing && self.settings.on(Set::wavy) && self.touch.seek.is_none();
        self.wave.target = if waves { 100.0 } else { 0.0 };
        self.wave.step(dt, Tune::new(0.45, 1.0));
        self.fade = (self.fade + dt / 0.24).min(1.0);

        self.reply_box = None;
        self.hits.clear();
        if self.shown.value > 0.5 || !self.blobs.is_empty() {
            self.draw();
        }
        // Counting bytes and memory only makes sense while someone looks.
        let watching = self.open && visible && self.only.is_none();
        if watching != self.watching {
            self.watching = watching;
            self.act(act::WATCH, watching as i32, 0.0);
        }

        self.animating = self.fade < 1.0
            || self.blobs.iter().any(|b| b.moving())
            || [
                &self.x,
                &self.y,
                &self.w,
                &self.h,
                &self.radius,
                &self.bubble,
                &self.press,
                &self.nudge,
                &self.scroll,
                &self.ink,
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
        // Interrupted halfway: keep the older scene as the outgoing one only while it's still the visible one.
        if self.fade > 0.5 {
            self.previous = self.scene;
        }
        self.scene = target;
        self.fade = 0.0;
        self.nudge.target = 0.0;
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
        if self.open {
            at = at.min(self.close_deadline());
        }
        if self.pad.sure_until > 0.0 {
            at = at.min(self.pad.sure_until);
        }
        at = at.min(self.touch.wake(self.now));
        if visible {
            if let (Scene::Media(k), _) | (_, Some(Scene::Media(k))) = self.compact()
                && let Some(m) = self.media.iter().find(|m| m.key == k && !m.playing)
            {
                at = at.min(m.paused_at + PAUSED_MS);
            }
            // The pill and every blob, each with its own pace.
            let mut parts: Vec<(Part, bool)> = self.blobs.iter().map(|b| (b.part, true)).collect();
            for scene in [
                Some(self.scene),
                self.bubble_scene.filter(|_| self.bubble.target > 0.0),
            ]
            .into_iter()
            .flatten()
            {
                match scene {
                    Scene::Media(k) => parts.push((Part::Media(k), false)),
                    Scene::Activity(k) => parts.push((Part::Activity(k), false)),
                    _ => {}
                }
            }
            for (part, big) in parts {
                at = at.min(self.part_wake(part, big));
            }
        }
        if at == NEVER {
            -1
        } else {
            (at - now).ceil().clamp(1.0, 3_600_000.0) as i32
        }
    }

    /// When this part has to be drawn again.
    fn part_wake(&self, part: Part, big: bool) -> f64 {
        let now = self.now;
        match part {
            Part::Media(k) => {
                let Some(m) = self.media.iter().find(|m| m.key == k && m.playing) else {
                    return NEVER;
                };
                let calm = self.is(state::SAVER);
                let mut at = NEVER;
                if big && self.waving() {
                    at = now + 33.0;
                } else if self.settings.on(Set::equalizer) && !calm {
                    at = now + 66.0;
                } else if big {
                    at = now + 1000.0 - m.position(now) % 1000.0;
                }
                if big && self.settings.on(Set::lyrics) && !m.lyrics.is_empty() {
                    let first = m.lyrics[0].0;
                    let next = m.line(now).map_or(first, |l| l.2);
                    let wait = ((next - m.position(now)) / m.speed).max(1.0);
                    at = at.min(now + wait);
                }
                at
            }
            Part::Activity(k) => {
                let Some(a) = self
                    .activities
                    .iter()
                    .find(|a| a.key == k && a.running && a.has_clock())
                else {
                    return NEVER;
                };
                let part = a.clock(now) % 1000.0;
                let left = if a.kind == Kind::Timer {
                    part
                } else {
                    1000.0 - part
                };
                if a.kind == Kind::Timer && a.clock(now) <= 0.0 {
                    return NEVER;
                }
                now + if left < 1.0 { 1000.0 } else { left }
            }
            _ => NEVER,
        }
    }

    fn emit(&mut self, visible: bool, wake: i32) -> &[i32] {
        let f = |v: f32| v.to_bits() as i32;
        let mut h = [0; HEADER];
        h[2] = wake;
        // Touches outside these areas go to the app underneath. The header has the box around all of them.
        let mut areas = Vec::with_capacity(8);
        if visible {
            // Also while it's open: touching the camera again closes it.
            areas.push(self.touch_area());
            areas.extend(self.blobs.iter().filter(|b| !b.leaving).map(|b| b.rest()));
        }
        let mut touch = areas.first().copied().unwrap_or_default();
        for r in &areas {
            self.list.touchable(*r);
            touch = Rect {
                l: touch.l.min(r.l),
                t: touch.t.min(r.t),
                r: touch.r.max(r.r),
                b: touch.b.max(r.b),
            };
        }
        [h[3], h[4], h[5], h[6]] = [f(touch.l), f(touch.t), f(touch.r), f(touch.b)];
        let soon = self.warm_up();
        let calm = self.blobs.is_empty()
            && soon.is_none()
            && self.scene != Scene::Battery
            && self.shade.value == 0.0
            && self.h.value <= self.h.target + 0.1;
        h[7] = f(if calm {
            self.tall = 0.0;
            let reach = areas.first().map_or(0.0, |r| r.b);
            let pill = self.settings.get(Set::offset_y) + self.pill().max(self.h.target) + 14.0;
            let (_, y) = self.camera();
            pill.max(reach).max(if self.pinhole() {
                y + self.settings.get(Set::hole) * SOFT + 2.0
            } else {
                0.0
            })
        } else {
            let lowest = self.blobs.iter().map(|b| b.rest().b).fold(0.0, f32::max);
            let lowest = lowest.max(soon.unwrap_or(0.0)) + 24.0;
            let dark = self.scene == Scene::Battery || self.shade.value > 0.0;
            self.tall = self
                .tall
                .max(lowest)
                .max(if dark { TALL } else { 120.0 })
                .min(self.screen_height.max(TALL));
            self.tall
        });
        if let Some(r) = self.reply_box {
            [h[8], h[9], h[10], h[11]] = [f(r.l), f(r.t), f(r.r), f(r.b)];
            h[12] |= 1;
        }
        h[12] |= (self.open || self.note.is_some() || self.scene == Scene::Battery) as i32 * 2;
        [h[18], h[19]] = [f(self.screen), h[7]];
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
        // It's small and at the very top, where thumbs aren't precise, and nothing in that part of the status bar needs
        // touches. So it listens as far down as the status bar reaches.
        let extra = ((EASY - r.w()) / 2.0).max(0.0);
        (r.l, r.r) = (r.l - extra, r.r + extra);
        // A camera in a corner gets all of its room on the other side.
        let push = (-r.l).max(0.0) - (r.r - self.screen).max(0.0);
        Rect {
            l: (r.l + push).max(0.0),
            t: 0.0,
            r: (r.r + push).min(self.screen),
            b: (r.b + 6.0).max(self.safe.clamp(42.0, 56.0)),
        }
    }
}

fn upsert<T>(items: &mut Vec<T>, item: T, key: impl Fn(&T) -> i32) {
    match items.iter_mut().find(|i| key(i) == key(&item)) {
        Some(slot) => *slot = item,
        None => items.push(item),
    }
}
