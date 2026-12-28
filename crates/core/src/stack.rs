//! The stack: separate blobs under the status bar while the island is open. Which ones, where they go, how they move.

use crate::anim::{Spring, Tune, lerp};
use crate::island::Island;
use crate::list::Rect;
use crate::model::{Kind, state};
use crate::settings::Set;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Note(i32),
    Activity(i32),
    Media(i32),
    Torch,
    Controls,
    Shortcuts,
    Weather,
    Alarm,
    Power,
    Network,
    Memory,
    Notes,
}

pub(crate) struct Blob {
    pub part: Part,
    /// Stays the same for as long as the blob exists, so its blur can follow it.
    pub id: i32,
    pub l: Spring,
    pub w: Spring,
    pub y: Spring,
    pub h: Spring,
    /// How much of it is here, 0..100.
    pub t: Spring,
    /// Pushed aside by a finger.
    pub dx: Spring,
    /// Seconds until it starts appearing: they come one after another.
    wait: f32,
    pub leaving: bool,
}

pub(crate) const GAP: f32 = 8.0;
pub(crate) const SIDE: f32 = 14.0;
/// Blobs start this much higher and come down.
const RISE: f32 = 30.0;

impl Blob {
    fn new(part: Part, id: i32, place: Rect, wait: f32) -> Self {
        let mut y = Spring::at(place.t - RISE);
        y.target = place.t;
        let mut t = Spring::at(0.0);
        t.target = 100.0;
        Blob {
            part,
            id,
            l: Spring::at(place.l),
            w: Spring::at(place.w()),
            y,
            h: Spring::at(place.h()),
            t,
            dx: Spring::at(0.0),
            wait,
            leaving: false,
        }
    }

    pub fn place(&self) -> Rect {
        Rect::new(self.l.value, self.y.value, self.w.value, self.h.value)
    }

    pub fn rest(&self) -> Rect {
        Rect::new(self.l.target, self.y.target, self.w.target, self.h.target)
    }

    pub fn scale(&self) -> f32 {
        lerp(0.9, 1.0, self.t.value / 100.0)
    }

    /// Where it really is on the screen: scaled around the middle of its top edge.
    pub fn seen(&self) -> Rect {
        let (r, s) = (self.place(), self.scale());
        Rect::new(
            r.cx() - r.w() * s / 2.0 + self.dx.value,
            r.t,
            r.w() * s,
            r.h() * s,
        )
    }

    pub fn moving(&self) -> bool {
        self.wait > 0.0
            || [&self.l, &self.w, &self.y, &self.h, &self.t, &self.dx]
                .iter()
                .any(|s| s.moving())
    }

    fn step(&mut self, dt: f32, bounce: f32) {
        if self.wait > 0.0 {
            self.wait -= dt;
            return;
        }
        let place = Tune::new(0.4, 1.0 - 0.38 * bounce);
        for s in [&mut self.l, &mut self.w, &mut self.y, &mut self.h] {
            s.step(dt, place);
        }
        let fade = if self.leaving { 0.2 } else { 0.28 };
        self.t.step(dt, Tune::new(fade, 1.0));
        self.dx.step(dt, Tune::new(0.35, 0.8));
    }
}

impl Island {
    /// Everything that should be in the stack right now, from the top.
    pub(crate) fn parts(&self) -> Vec<Part> {
        let note = self.note.map(Part::Note);
        if !self.open || self.replying {
            return note.into_iter().collect();
        }
        if self.pad.edit.is_some() {
            // Alone at the top, clear of the keyboard.
            return vec![Part::Notes];
        }
        let mut parts: Vec<Part> = note.into_iter().collect();
        if let Some(only) = self.only {
            parts.push(only);
            return parts;
        }
        if self.settings.on(Set::activities) {
            let call = |k: Kind| matches!(k, Kind::Call | Kind::Ringing);
            for first in [true, false] {
                let some = self.activities.iter().filter(|a| call(a.kind) == first);
                parts.extend(some.take(4).map(|a| Part::Activity(a.key)));
            }
        }
        if self.settings.on(Set::media) {
            let some = self.media.iter().filter(|m| self.worth_showing(m));
            parts.extend(some.take(2).map(|m| Part::Media(m.key)));
        }
        if self.is(state::TORCH) {
            parts.push(Part::Torch);
        }
        parts.push(Part::Controls);
        if self.settings.on(Set::shortcuts) && !self.apps.is_empty() {
            parts.push(Part::Shortcuts);
        }
        for (part, wanted, known) in [
            (Part::Weather, Set::weather, self.info.weather.is_some()),
            (Part::Alarm, Set::alarm, self.info.alarm.is_some()),
            (Part::Network, Set::network, self.info.network.is_some()),
            (Part::Memory, Set::memory, self.info.memory.is_some()),
            (
                Part::Power,
                Set::power,
                self.info.power.is_some() && self.is(state::CHARGING),
            ),
        ] {
            if known && self.settings.on(wanted) {
                parts.push(part);
            }
        }
        if self.notes_allowed() {
            parts.push(Part::Notes);
        }
        parts
    }

    pub(crate) fn notes_allowed(&self) -> bool {
        self.settings.on(Set::notebook) && !self.is(state::LOCKED)
    }

    /// Where the first blob starts: under the status bar and the camera.
    pub(crate) fn stack_top(&self) -> f32 {
        let (_, y) = self.camera();
        let camera = y + self.settings.get(Set::hole).max(self.pill()) / 2.0;
        camera.max(self.safe) + 6.0
    }

    /// Resting places, before scrolling, and how tall the whole stack is.
    fn layout(&self, parts: &[Part]) -> (Vec<Rect>, f32) {
        let width = self.card_width();
        let left = (self.screen - width) / 2.0;
        let half = (width - GAP) / 2.0;
        let small = |p: &Part| {
            matches!(
                p,
                Part::Weather | Part::Alarm | Part::Network | Part::Memory | Part::Power
            )
        };
        let top = self.stack_top();
        let (mut y, mut out, mut i) = (top, Vec::with_capacity(parts.len()), 0);
        while i < parts.len() {
            let h = self.blob_height(parts[i]);
            if small(&parts[i]) && parts.get(i + 1).is_some_and(small) {
                out.push(Rect::new(left, y, half, h));
                out.push(Rect::new(left + half + GAP, y, half, h));
                i += 1;
            } else {
                out.push(Rect::new(left, y, width, h));
            }
            y += h + GAP;
            i += 1;
        }
        (out, (y - GAP - top).max(0.0))
    }

    /// How far the stack can scroll before its end is in view.
    pub(crate) fn scroll_room(&self) -> f32 {
        let (_, total) = self.layout(&self.parts());
        (total - (self.screen_height - self.stack_top() - 28.0)).max(0.0)
    }

    pub(crate) fn step_stack(&mut self, dt: f32) {
        let parts = self.parts();
        let (places, total) = self.layout(&parts);
        let room = (total - (self.screen_height - self.stack_top() - 28.0)).max(0.0);
        if self.touch.scroll.is_none() {
            self.scroll.target = self.scroll.target.clamp(0.0, room);
        }
        self.scroll.step(dt, Tune::new(0.35, 1.0));
        let up = self.scroll.value;
        // A scrolled stack follows at once; only a change in the stack itself is animated.
        let moved = self.scrolled - up;
        self.scrolled = up;

        for b in &mut self.blobs {
            b.y.value += moved;
            match parts.iter().position(|p| *p == b.part) {
                Some(i) => {
                    let r = places[i];
                    (b.l.target, b.w.target, b.h.target) = (r.l, r.w(), r.h());
                    b.y.target = r.t - up;
                    b.t.target = 100.0;
                    b.leaving = false;
                }
                None => {
                    if !b.leaving {
                        b.leaving = true;
                        b.y.target = b.y.value - RISE * 0.5;
                    }
                    b.t.target = 0.0;
                    b.wait = 0.0;
                }
            }
        }
        let mut fresh = 0;
        for (part, r) in parts.iter().zip(&places) {
            if self.blobs.iter().any(|b| b.part == *part) {
                continue;
            }
            self.blob_id = self.blob_id % 1_000_000 + 1;
            let r = Rect::new(r.l, r.t - up, r.w(), r.h());
            let wait = fresh as f32 * 0.022;
            self.blobs
                .push(Blob::new(*part, self.blob_id + 10, r, wait));
            fresh += 1;
        }
        let bounce = self.settings.get(Set::bounce) / 100.0;
        for b in &mut self.blobs {
            b.step(dt, bounce);
        }
        self.blobs.retain(|b| !b.leaving || b.t.value > 0.0);
    }

    /// The blob under a finger.
    pub(crate) fn blob_at(&self, x: f32, y: f32) -> Option<Part> {
        let hit = |b: &&Blob| !b.leaving && b.seen().has(x, y);
        self.blobs.iter().find(hit).map(|b| b.part)
    }

    pub(crate) fn blob(&mut self, part: Part) -> Option<&mut Blob> {
        self.blobs.iter_mut().find(|b| b.part == part)
    }
}
