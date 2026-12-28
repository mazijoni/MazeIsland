//! Sizes and drawing for every scene.

use crate::anim::{lerp, unlerp};
use crate::icons::Icon;
use crate::island::{Island, SOFT, Scene};
use crate::list::{Align, List, Rect, Style, mix};
use crate::model::{Activity, AlertKind, Edit, Kind, Media, Note, clock, state};
use crate::settings::Set;
use crate::stack::{Part, SIDE};
use crate::touch::Hit;

pub(crate) const BLACK: u32 = 0xFF00_0000;
pub(crate) const INK: u32 = 0xFFFF_FFFF;
pub(crate) const DIM: u32 = 0xA8FF_FFFF;
pub(crate) const FAINT: u32 = 0x26FF_FFFF;
const GREEN: u32 = 0xFF4C_D97B;
const RED: u32 = 0xFFFF_5D52;
const ORANGE: u32 = 0xFFFF_9A2E;
const AMBER: u32 = 0xFFFF_B454;
const PURPLE: u32 = 0xFFC7_72FE;

/// Acrylic is this color, more or less see-through.
pub(crate) const SMOKE: u32 = 0x0012_1217;
/// Kept clear in the middle of the pill for the camera.
const CAMERA: f32 = 40.0;
/// The notes tab: where the writing area starts below the tabs, and how tall it is.
const PAD_BOX: f32 = 44.0;
const PAD_HEIGHT: f32 = 149.0;
/// The same while it shares the screen with other blobs.
const PAD_SHORT: f32 = 76.0;

pub(crate) fn style(size: f32, weight: i32, color: u32) -> Style {
    Style {
        size,
        weight,
        color,
    }
}

pub(crate) struct Paint {
    pub list: List,
    pub hits: Vec<(Rect, Hit)>,
    /// Off while drawing the scene that's fading out.
    pub live: bool,
}

impl Paint {
    pub fn hit(&mut self, r: Rect, hit: Hit) {
        if self.live {
            self.hits.push((r, hit));
        }
    }
}

fn icon_of(a: &Activity) -> (Icon, u32) {
    match a.kind {
        Kind::Timer | Kind::Stopwatch => (Icon::Timer, AMBER),
        Kind::Call | Kind::Ringing => (Icon::Call, GREEN),
        Kind::Navigation => (Icon::Nav, 0xFF6F_B1FF),
        Kind::Progress => (Icon::Download, a.accent),
    }
}

impl Island {
    pub(crate) fn pill(&self) -> f32 {
        self.settings.get(Set::height)
    }

    pub(crate) fn card_width(&self) -> f32 {
        (self.screen - 16.0).min(420.0)
    }

    /// Final width, height and corner radius of a scene.
    pub(crate) fn size(&self, scene: Scene) -> (f32, f32, f32) {
        let (width, pill) = (self.settings.get(Set::width), self.pill());
        let sides = |side: f32| {
            (
                width.max(CAMERA + 2.0 * side).min(self.screen - 16.0),
                pill,
                pill / 2.0,
            )
        };
        match scene {
            // The warning is drawn around the camera, so the island itself only covers the hole.
            Scene::Battery | Scene::Hidden => self.hole_size(),
            Scene::Idle if self.pinhole() => self.hole_size(),
            Scene::Idle => (width, pill, pill / 2.0),
            Scene::Media(_) => sides(pill + 8.0),
            Scene::Torch => sides(52.0),
            Scene::Alert => {
                let label = self.alert.as_ref().map_or(0, |a| a.label.chars().count()) as f32;
                sides((label * 7.4 + pill + 6.0).clamp(84.0, 150.0))
            }
            Scene::Activity(k) => {
                let text = self
                    .activities
                    .iter()
                    .find(|a| a.key == k)
                    .map_or(0, |a| a.short(self.now).chars().count());
                sides((text as f32 * 8.2 + 18.0).clamp(pill + 8.0, 96.0))
            }
        }
    }

    fn hole_size(&self) -> (f32, f32, f32) {
        let hole = self.settings.get(Set::hole);
        (hole, hole, hole / 2.0)
    }

    pub(crate) fn blob_height(&self, part: Part) -> f32 {
        match part {
            Part::Media(k) => {
                let m = self.media.iter().find(|m| m.key == k);
                let bar = m.is_some_and(|m| m.duration > 0.0);
                let words = m.is_some_and(|m| self.has_words(m));
                130.0 + if bar { 38.0 } else { 0.0 } + if words { 26.0 } else { 0.0 }
            }
            Part::Activity(k) => {
                let a = self.activities.iter().find(|a| a.key == k);
                let bar = a.is_some_and(|a| a.fraction(self.now).is_some());
                let buttons = a.is_some_and(|a| !a.actions.is_empty());
                74.0 + if bar { 22.0 } else { 0.0 } + if buttons { 52.0 } else { 0.0 }
            }
            Part::Note(k) => {
                let n = self.notes.iter().find(|n| n.key == k);
                let body = n
                    .map_or(0.0, |n| 22.0 + self.note_lines(n) as f32 * 19.0)
                    .max(40.0);
                let row = self.replying || n.is_some_and(|n| n.can_reply || !n.actions.is_empty());
                body + if row { 54.0 } else { 0.0 } + 28.0
            }
            Part::Torch => 64.0,
            Part::Controls => 128.0,
            Part::Shortcuts => 12.0 + 54.0 * self.apps.len().div_ceil(5) as f32,
            Part::Weather | Part::Alarm | Part::Power | Part::Network | Part::Memory => 62.0,
            Part::Notes => {
                let pages = self.pad.edit.is_none() || self.pad.count > 1;
                14.0 + PAD_BOX + self.pad_height() + if pages { 42.0 } else { 14.0 }
            }
        }
    }

    fn has_words(&self, m: &Media) -> bool {
        self.settings.on(Set::lyrics) && !m.lyrics.is_empty()
    }

    fn pad_height(&self) -> f32 {
        let alone = self.only == Some(Part::Notes) || self.pad.edit.is_some();
        if alone || self.pad.on_sites {
            PAD_HEIGHT
        } else {
            PAD_SHORT
        }
    }

    fn acrylic(&self) -> bool {
        self.settings.get(Set::style) == 0.0
    }

    /// The tint, darker when there's no blur to keep what's behind it from getting in the way of the text.
    pub(crate) fn tint(&self) -> u32 {
        let mut a = self.settings.get(Set::darkness) / 100.0;
        if !self.is(state::BLUR) || self.settings.get(Set::blur) == 0.0 {
            a = a.max(0.8);
        }
        ((a * 255.0) as u32) << 24 | SMOKE
    }

    /// One sheet of acrylic: `now` is where it's drawn, `seen` where that ends up on the screen.
    #[allow(clippy::too_many_arguments)]
    fn draw_plate(
        &self,
        p: &mut Paint,
        id: i32,
        now: Rect,
        (seen, window, strength): (Rect, Rect, f32),
        radius: f32,
        backdrop: i32,
        dark: f32,
    ) {
        if !self.acrylic() {
            p.list.rect(now, radius, BLACK);
        } else if self.is(state::BLUR) {
            let strength = strength * self.settings.get(Set::blur) / 100.0;
            p.list.blur(id, seen, window, radius, strength);
        }
        if backdrop != 0 {
            let alpha = p.list.alpha;
            p.list.alpha *= if self.acrylic() { 0.62 } else { 1.0 };
            p.list.image(backdrop, now, radius);
            p.list.alpha = alpha;
        }
        let own = self.tint().max(((dark * 255.0) as u32) << 24 | SMOKE);
        let tint = if backdrop != 0 {
            // The picture is dark enough to need less.
            (((own >> 24) * 3 / 4) << 24) | SMOKE
        } else {
            own
        };
        if self.acrylic() {
            p.list.plate(now, radius, tint);
        } else if backdrop != 0 {
            p.list.rect(now, radius, 0x7000_0000);
        }
    }

    /// Close enough without asking Android to measure: the text is cut to this many lines anyway.
    fn note_lines(&self, n: &Note) -> i32 {
        let per_line = ((self.card_width() - 2.0 * SIDE - 52.0) / 7.0).max(8.0) as usize;
        let lines: usize = n
            .text
            .lines()
            .map(|l| l.chars().count().div_ceil(per_line).max(1))
            .sum();
        lines.clamp(1, 4) as i32
    }

    pub(crate) fn draw(&mut self) {
        let mut p = Paint {
            list: std::mem::take(&mut self.list),
            hits: std::mem::take(&mut self.hits),
            live: false,
        };
        let shown = (self.shown.value / 100.0).clamp(0.0, 1.0);
        p.list.alpha = shown;
        self.draw_dark(&mut p, shown);
        let hero = self.hero();
        for i in 0..self.blobs.len() {
            self.draw_blob(&mut p, i, hero.is_some());
        }
        if shown > 0.0 {
            self.draw_pill(&mut p, shown, hero.is_some());
        }
        if let Some((m, r, radius)) = hero {
            // The cover travels between the pill and its blob instead of fading.
            p.list.alpha = 1.0;
            self.draw_cover(&mut p, m, r, radius);
        }
        (self.list, self.hits) = (p.list, p.hits);
        self.reply_box = self.field();
    }

    fn draw_pill(&self, p: &mut Paint, shown: f32, hero: bool) {
        let (x, y, w, h) = (
            self.x.value,
            self.y.value,
            self.w.value.max(1.0),
            self.h.value.max(1.0),
        );
        let body = Rect::new(x - w / 2.0, y, w, h);
        let radius = self.radius.value.clamp(0.0, h / 2.0);
        p.list.alpha = shown;
        p.list.save();
        // It swells under a finger right away, so a tap never feels ignored.
        let swell = match self.scene {
            Scene::Battery => 0.0,
            Scene::Idle if self.pinhole() => 0.03,
            _ => 0.01,
        };
        let scale = (1.0 + self.press.value * swell) * lerp(0.7, 1.0, shown);
        p.list.transform(0.0, 0.0, scale, x, y + h / 2.0);
        self.draw_bubble(p, body);
        let glass = self.acrylic() && self.settings.on(Set::glass_pill);
        let ink = if glass {
            self.ink.value.clamp(0.0, 100.0) / 100.0
        } else {
            1.0
        };
        if ink < 1.0 {
            p.list.alpha = shown * (1.0 - ink);
            let (tw, th) = (self.w.target, self.h.target);
            let rest = Rect::new(self.x.target - tw / 2.0, self.y.target, tw, th);
            let blur = (body, rest.grow(14.0), p.list.alpha);
            self.draw_plate(p, 0, body, blur, radius, 0, 0.0);
        }
        if ink > 0.0 {
            p.list.alpha = shown * ink;
            p.list.rect(body, radius, BLACK);
        }
        p.list.save();
        p.list.clip(body, radius);
        // The outgoing scene is gone before the new one is half in, so text never overlaps.
        let leaving = (1.0 - self.fade / 0.4).max(0.0);
        let entering = unlerp(0.35, 1.0, self.fade);
        for (scene, alpha, dx) in [
            (self.previous, leaving, 0.0),
            (self.scene, entering, self.nudge.value),
        ] {
            if alpha <= 0.0 {
                continue;
            }
            p.list.alpha = shown * alpha;
            let (sw, sh, _) = self.size(scene);
            p.list.save();
            p.list.transform(dx, 0.0, 1.0, x, y);
            self.draw_scene(p, scene, Rect::new(x - sw / 2.0, y, sw, sh), hero);
            p.list.restore();
        }
        p.list.restore();
        p.list.restore();
    }

    fn draw_blob(&self, p: &mut Paint, i: usize, hero: bool) {
        let b = &self.blobs[i];
        let place = b.place();
        // Scrolled up behind the status bar, or pushed aside: it fades on the way.
        let over = unlerp(place.h() * -0.6, 0.0, place.t - self.stack_top() + 12.0);
        let aside = 1.0 - (b.dx.value.abs() / self.card_width()).min(1.0) * 0.8;
        let t = (b.t.value / 100.0).clamp(0.0, 1.0) * over * aside;
        if t <= 0.0 || place.t > self.screen_height {
            return;
        }
        let radius = self
            .settings
            .get(Set::roundness)
            .min(place.h().max(0.0) / 2.0);
        p.list.alpha = t;
        p.list.save();
        p.list
            .transform(b.dx.value, 0.0, b.scale(), place.cx(), place.t);
        let backdrop = match b.part {
            Part::Media(k) if self.settings.on(Set::backdrop) => self
                .media
                .iter()
                .find(|m| m.key == k)
                .map_or(0, |m| m.backdrop),
            _ => 0,
        };
        // Android's own pop-up is right behind these two.
        let ringing = |k| {
            self.activities
                .iter()
                .any(|a| a.key == k && a.kind == Kind::Ringing)
        };
        let dark = match b.part {
            Part::Note(_) => 0.86,
            Part::Activity(k) if ringing(k) => 0.86,
            _ => 0.0,
        };
        let (area, strength) = b.blur();
        let blur = (area, self.blur_window(b.home), strength * over * aside);
        self.draw_plate(p, b.id, place, blur, radius, backdrop, dark);
        let growing = b.h.moving();
        if growing {
            p.list.save();
            p.list.clip(place, radius);
        }
        p.live = !b.leaving && t > 0.6;
        // Contents keep to where the blob will end up, so nothing is squeezed on the way.
        let a = Rect {
            l: place.l + SIDE,
            t: place.t + 14.0,
            r: place.r - SIDE,
            b: place.t + b.h.target - 14.0,
        };
        match b.part {
            Part::Media(k) => self.draw_player(p, k, a, hero),
            Part::Activity(k) => self.draw_activity(p, k, a),
            Part::Note(k) => self.draw_note(p, k, a),
            Part::Torch => self.draw_torch(p, a),
            Part::Controls => self.draw_controls(p, a),
            Part::Shortcuts => self.draw_shortcuts(p, a),
            Part::Notes => self.draw_pad(p, a),
            small => self.draw_small(p, small, a),
        }
        p.live = false;
        if growing {
            p.list.restore();
        }
        p.list.restore();
    }

    /// Where Android's own text field goes, once everything is in place.
    fn field(&self) -> Option<Rect> {
        let part = match (self.replying, self.pad.edit) {
            (true, _) => Part::Note(self.note?),
            (_, Some(_)) => Part::Notes,
            _ => return None,
        };
        let b = self.blobs.iter().find(|b| b.part == part)?;
        if b.t.value < 99.0 || b.leaving {
            return None;
        }
        let r = b.rest();
        let (l, w) = (r.l + SIDE + 14.0, r.w() - 2.0 * SIDE - 28.0);
        let top = r.t + 14.0 + PAD_BOX;
        Some(match self.pad.edit {
            Some(Edit::Page) => Rect::new(l, top + 12.0, w, PAD_HEIGHT - 24.0),
            Some(Edit::Site) => Rect::new(l, top + 6.0, w, 44.0),
            None => Rect::new(l, r.b - 58.0, w - 34.0, 44.0),
        })
    }

    /// The song's cover on its way between the pill and its blob.
    fn hero(&self) -> Option<(&Media, Rect, f32)> {
        let (key, b) = self.blobs.iter().find_map(|b| match b.part {
            Part::Media(k) if b.t.value < 100.0 => Some((k, b)),
            _ => None,
        })?;
        let from_pill = self.scene == Scene::Media(key)
            || self.previous == Scene::Media(key) && self.fade < 1.0;
        if !from_pill || self.shown.value <= 0.0 && self.scene != Scene::Hidden {
            return None;
        }
        let m = self.media.iter().find(|m| m.key == key)?;
        let (w, _, _) = self.size(Scene::Media(key));
        let y = self.settings.get(Set::offset_y);
        let small = self.small_cover(self.x.value - w / 2.0, y);
        let big = Rect::new(b.l.value + SIDE, b.y.value + 14.0, 56.0, 56.0);
        let t = (b.t.value / 100.0).clamp(0.0, 1.0);
        Some((m, mix(small, big, t), lerp(small.w() / 2.0, 12.0, t)))
    }

    fn small_cover(&self, left: f32, top: f32) -> Rect {
        let pill = self.pill();
        Rect::around(left + pill / 2.0 + 1.0, top + pill / 2.0, pill - 9.0)
    }

    fn draw_cover(&self, p: &mut Paint, m: &Media, r: Rect, radius: f32) {
        if m.cover != 0 {
            p.list.image(m.cover, r, radius);
        } else if m.app != 0 {
            p.list.image(m.app, r, radius);
        } else {
            p.list.rect(r, radius, FAINT);
            p.list.icon(Icon::Note, r.cx(), r.cy(), r.w() * 0.6, INK);
        }
    }

    fn accent(&self, c: u32) -> u32 {
        if self.settings.on(Set::colors) {
            c
        } else {
            INK
        }
    }

    fn draw_bubble(&self, p: &mut Paint, body: Rect) {
        let t = (self.bubble.value / 100.0).max(0.0);
        let (Some(scene), true) = (self.bubble_scene, t > 0.01) else {
            return;
        };
        let size = self.pill();
        let cx = lerp(body.r - size / 2.0, body.r + 6.0 + size / 2.0, t);
        let r = Rect::around(cx, body.t + size / 2.0, size * lerp(0.6, 1.0, t.min(1.0)));
        p.live = true;
        let before = p.list.alpha;
        if self.acrylic() && self.settings.on(Set::glass_pill) {
            let x = self.x.target + self.w.target / 2.0 + 6.0;
            let rest = Rect::new(x, self.y.target, size, size);
            let blur = (r, rest.grow(14.0), before * t.min(1.0));
            self.draw_plate(p, 1, r, blur, r.w() / 2.0, 0, 0.0);
        } else {
            p.list.rect(r, r.w() / 2.0, BLACK);
        }
        p.list.alpha *= t.min(1.0);
        match scene {
            Scene::Media(k) => {
                if let Some(m) = self.media.iter().find(|m| m.key == k) {
                    self.draw_cover(p, m, r.grow(-4.5), (r.w() - 9.0) / 2.0);
                }
            }
            Scene::Activity(k) => {
                if let Some(a) = self.activities.iter().find(|a| a.key == k) {
                    let (icon, color) = icon_of(a);
                    if let Some(f) = a.fraction(self.now) {
                        // Whole degrees, so the ring only redraws when it visibly moves.
                        p.list
                            .arc(r.grow(-4.0), -90.0, (360.0 * f).round(), 2.4, color);
                    }
                    p.list.icon(icon, r.cx(), r.cy(), size * 0.5, color);
                }
            }
            _ => p.list.icon(Icon::Torch, r.cx(), r.cy(), size * 0.56, INK),
        }
        p.list.alpha = before;
        p.hit(r.grow(4.0), Hit::Bubble);
        p.live = false;
    }

    fn draw_scene(&self, p: &mut Paint, scene: Scene, a: Rect, hero: bool) {
        let pill = self.pill();
        let mid = a.t + pill / 2.0;
        match scene {
            Scene::Idle | Scene::Battery | Scene::Hidden => {}
            Scene::Media(k) => {
                let Some(m) = self.media.iter().find(|m| m.key == k) else {
                    return;
                };
                if !hero {
                    let r = self.small_cover(a.l, a.t);
                    self.draw_cover(p, m, r, r.w() / 2.0);
                }
                self.draw_bars(p, m, a.r - pill / 2.0 - 3.0, mid, pill * 0.5);
            }
            Scene::Activity(k) => {
                let Some(act) = self.activities.iter().find(|x| x.key == k) else {
                    return;
                };
                let (icon, color) = icon_of(act);
                p.list
                    .icon(icon, a.l + pill / 2.0 + 2.0, mid, pill * 0.6, color);
                let max = (a.w() - CAMERA) / 2.0 - 12.0;
                p.list.text(
                    &act.short(self.now),
                    a.r - 12.0,
                    mid,
                    max,
                    style(14.0, 600, color),
                    Align::Right,
                );
            }
            Scene::Torch => {
                let level = self.state[state::TORCH];
                p.list
                    .icon(Icon::Torch, a.l + pill / 2.0 + 2.0, mid, pill * 0.6, INK);
                let text = if self.is(state::TORCH_DIMS) {
                    format!("{}%", (level * 100.0).round())
                } else {
                    "On".into()
                };
                p.list.text(
                    &text,
                    a.r - 13.0,
                    mid,
                    50.0,
                    style(14.0, 600, INK),
                    Align::Right,
                );
            }
            Scene::Alert => self.draw_alert(p, a, mid),
        }
    }

    /// Where the low battery text and button go.
    pub(crate) fn battery_area(&self) -> Rect {
        let (x, y) = self.camera();
        let width = 250.0;
        let margin = 12.0 + width / 2.0;
        let x = x.clamp(margin, (self.screen - margin).max(margin));
        let top = y + self.settings.get(Set::hole) / 2.0 + 14.0;
        let last = if self.is(state::SAVER) { 26.0 } else { 54.0 };
        Rect::new(x - width / 2.0, top, width, 58.0 + last)
    }

    /// Darkness that fades out from the camera: a soft edge for the pinhole, and the low battery notification.
    fn draw_dark(&self, p: &mut Paint, shown: f32) {
        let (x, y) = self.camera();
        let hole = self.settings.get(Set::hole);
        let soft = self.soft.value / 100.0;
        if soft > 0.01 {
            p.list.alpha = shown * soft * 0.92;
            let reach = hole * SOFT;
            p.list.glow(x, y, reach, reach, hole / 2.0 / reach);
        }
        let t = self.shade.value / 100.0;
        if t <= 0.01 {
            return;
        }
        let area = self.battery_area();
        let grow = lerp(0.35, 1.0, t);
        p.list.alpha = shown * unlerp(0.0, 0.5, t) * 0.97;
        // Wide enough that everything written on it is on solid ground, wherever the camera is.
        let rx = (area.cx() - x).abs() + 290.0;
        let ry = (area.b - y) * 1.65;
        p.list.glow(x, y, rx * grow, ry * grow, 0.55);

        let color = if self.low.level <= 10.0 { RED } else { ORANGE };
        p.list.alpha = shown * unlerp(0.25, 0.7, t);
        let ring = Rect::around(x, y, hole + 11.0);
        p.list.arc(ring, 0.0, 360.0, 3.5, 0x30FF_FFFF);
        // The ring fills up to the level as the darkness arrives.
        let sweep = 3.6 * self.low.level * unlerp(0.3, 1.0, t);
        p.list.arc(ring, -90.0, sweep.max(1.0), 3.5, color);

        p.live = self.scene == Scene::Battery;
        p.list.alpha = shown * unlerp(0.45, 0.9, t);
        let cx = area.cx();
        let level = format!("{}%", self.low.level.round());
        p.list.text(
            &level,
            cx,
            area.t + 16.0,
            200.0,
            style(32.0, 600, color),
            Align::Center,
        );
        let minutes = self.state[state::TIME_LEFT].max(0.0) as i32;
        let detail = if minutes > 0 {
            format!("About {} left", duration(minutes))
        } else {
            "Low battery".into()
        };
        let soft_ink = style(15.0, 500, 0xD8FF_FFFF);
        p.list.text(
            &detail,
            cx,
            area.t + 46.0,
            area.w(),
            soft_ink,
            Align::Center,
        );
        if self.is(state::SAVER) {
            let y = area.t + 71.0;
            p.list.icon(Icon::Leaf, cx - 72.0, y, 18.0, ORANGE);
            p.list.text(
                "Battery Saver is on",
                cx + 10.0,
                y,
                180.0,
                style(15.0, 600, ORANGE),
                Align::Center,
            );
        }
        if !self.is(state::SAVER) {
            let r = Rect::new(cx - 88.0, area.b - 42.0, 176.0, 42.0);
            p.list.rect(r, 21.0, color);
            p.list.icon(Icon::Leaf, r.l + 26.0, r.cy(), 20.0, BLACK);
            p.list.text(
                "Battery Saver",
                r.cx() + 12.0,
                r.cy(),
                130.0,
                style(15.0, 600, BLACK),
                Align::Center,
            );
            p.hit(r, Hit::Saver);
        }
        p.live = false;
    }

    fn draw_bars(&self, p: &mut Paint, m: &Media, cx: f32, cy: f32, height: f32) {
        let color = self.accent(m.accent);
        let moving = m.playing && self.settings.on(Set::equalizer) && !self.is(state::SAVER);
        let t = self.now / 1000.0;
        for i in 0..4 {
            let level = if moving {
                let k = i as f64;
                let wave = (t * (7.3 + k * 1.9) + k * 1.7).sin() * 0.6
                    + (t * (12.7 - k * 2.3) + k * 0.9).sin() * 0.4;
                0.28 + 0.72 * wave.abs() as f32
            } else if m.playing {
                [0.5, 0.9, 0.65, 0.4][i]
            } else {
                0.2
            };
            let h = (height * level).max(3.0);
            let x = cx + (i as f32 - 1.5) * 4.6;
            p.list
                .rect(Rect::new(x - 1.4, cy - h / 2.0, 2.8, h), 1.4, color);
        }
    }

    fn draw_alert(&self, p: &mut Paint, a: Rect, mid: f32) {
        let Some(alert) = &self.alert else { return };
        let (icon, color, value) = match alert.kind {
            AlertKind::Charging => (Icon::Bolt, GREEN, format!("{}%", alert.value)),
            AlertKind::Saver => (
                Icon::Leaf,
                ORANGE,
                if alert.value != 0 { "On" } else { "Off" }.into(),
            ),
            AlertKind::Ringer => (
                [Icon::Mute, Icon::Vibrate, Icon::Volume][alert.value.clamp(0, 2) as usize],
                INK,
                String::new(),
            ),
            AlertKind::Dnd => (
                Icon::Dnd,
                PURPLE,
                if alert.value != 0 { "On" } else { "Off" }.into(),
            ),
            AlertKind::Headphones => (Icon::Headphones, INK, String::new()),
            AlertKind::Plane => (
                Icon::Plane,
                AMBER,
                if alert.value != 0 { "On" } else { "Off" }.into(),
            ),
            AlertKind::Full => (Icon::Bolt, GREEN, format!("{}%", alert.value)),
        };
        let max = (a.w() - CAMERA) / 2.0 - 14.0;
        p.list.text(
            &alert.label,
            a.l + 14.0,
            mid,
            max,
            style(14.0, 600, INK),
            Align::Left,
        );
        p.list.icon(icon, a.r - 20.0, mid, 18.0, color);
        p.list.text(
            &value,
            a.r - 32.0,
            mid,
            max - 20.0,
            style(14.0, 600, color),
            Align::Right,
        );
    }

    fn draw_player(&self, p: &mut Paint, key: i32, a: Rect, hero: bool) {
        let Some(m) = self.media.iter().find(|m| m.key == key) else {
            return;
        };
        let accent = self.accent(m.accent);
        let cover = Rect::new(a.l, a.t, 56.0, 56.0);
        if !hero {
            self.draw_cover(p, m, cover, 12.0);
        }
        let text = a.l + 70.0;
        let room = a.r - 34.0 - text;
        let title = if m.title.is_empty() {
            "Playing"
        } else {
            &m.title
        };
        let title_y = if m.artist.is_empty() {
            a.t + 28.0
        } else {
            a.t + 18.0
        };
        p.list.text(
            title,
            text,
            title_y,
            room,
            style(17.0, 600, INK),
            Align::Left,
        );
        p.list.text(
            &m.artist,
            text,
            a.t + 40.0,
            room,
            style(14.0, 400, DIM),
            Align::Left,
        );
        self.draw_bars(p, m, a.r - 10.0, a.t + 28.0, 20.0);
        p.hit(
            Rect::new(a.l, a.t, a.w(), 58.0),
            Hit::OpenApp(Part::Media(key)),
        );

        let bar_y = a.t + 80.0;
        if m.duration > 0.0 {
            let held = self
                .touch
                .seek
                .filter(|_| self.touch.dragging(Hit::Seek(key)));
            let position = held.map_or(m.position(self.now), |s| s as f64 * m.duration);
            let fill = (position / m.duration) as f32;
            // Played: a wave that travels while the song plays. Then a handle, then the rest as a plain line.
            let thick = 5.0;
            let (l, r) = (a.l + thick / 2.0, a.r - thick / 2.0);
            // Quarter-dp steps: a long song would otherwise redraw for movement nobody can see.
            let at = l + ((r - l) * fill * 4.0).round() / 4.0;
            let gap = 7.0;
            if at + gap < r {
                let rest = Rect {
                    l: at + gap - thick / 2.0,
                    t: bar_y - thick / 2.0,
                    r: a.r,
                    b: bar_y + thick / 2.0,
                };
                p.list.rect(rest, thick / 2.0, 0x38FF_FFFF);
            }
            if at - gap > l {
                // One wave length passes in 1.4 seconds.
                let phase = if self.waving() {
                    (self.now / 1400.0).fract() as f32
                } else {
                    0.0
                };
                p.list.wave(
                    l,
                    at - gap,
                    bar_y,
                    3.2 * self.wave.value / 100.0,
                    30.0,
                    phase,
                    thick,
                    accent,
                );
            }
            let tall = if held.is_some() { 24.0 } else { 18.0 };
            p.list.rect(
                Rect::new(at - 2.25, bar_y - tall / 2.0, 4.5, tall),
                2.25,
                accent,
            );
            let small = || style(12.0, 500, DIM);
            p.list.text(
                &clock(position / 1000.0, false),
                a.l,
                bar_y + 16.0,
                80.0,
                small(),
                Align::Left,
            );
            p.list.text(
                &clock(m.duration / 1000.0, false),
                a.r,
                bar_y + 16.0,
                80.0,
                small(),
                Align::Right,
            );
            if m.can_seek {
                p.hit(
                    Rect {
                        t: bar_y - 16.0,
                        b: bar_y + 18.0,
                        ..a
                    },
                    Hit::Seek(key),
                );
            }
        }
        let mut y = a.t + if m.duration > 0.0 { 123.0 } else { 85.0 };
        if self.has_words(m) {
            // A new line comes up from below.
            if let Some((line, since, _)) = m.line(self.now) {
                let t = unlerp(0.0, 260.0, (m.position(self.now) - since) as f32);
                let before = p.list.alpha;
                p.list.alpha *= t;
                p.list.text(
                    line,
                    a.cx(),
                    y - 10.0 + 6.0 * (1.0 - t),
                    a.w() - 8.0,
                    style(15.0, 600, INK),
                    Align::Center,
                );
                p.list.alpha = before;
            }
            y += 26.0;
        }
        if m.like != 0 {
            p.list.image(m.like, Rect::around(a.r - 16.0, y, 26.0), 0.0);
            p.hit(Rect::around(a.r - 16.0, y, 46.0), Hit::Like(key));
        }
        let x = a.cx();
        for (dx, icon, size, hit) in [
            (-76.0, Icon::Prev, 34.0, Hit::Prev(key)),
            (
                0.0,
                if m.playing { Icon::Pause } else { Icon::Play },
                44.0,
                Hit::PlayPause(key),
            ),
            (76.0, Icon::Next, 34.0, Hit::Next(key)),
        ] {
            p.list.icon(icon, x + dx, y, size, INK);
            p.hit(Rect::around(x + dx, y, 54.0), hit);
        }
    }

    fn draw_activity(&self, p: &mut Paint, key: i32, a: Rect) {
        let Some(act) = self.activities.iter().find(|x| x.key == key) else {
            return;
        };
        let (icon, color) = icon_of(act);
        let badge = Rect::new(a.l, a.t, 48.0, 48.0);
        if act.app != 0
            && matches!(
                act.kind,
                Kind::Call | Kind::Ringing | Kind::Progress | Kind::Navigation
            )
        {
            p.list.image(act.app, badge, 24.0);
        } else {
            p.list.rect(badge, 24.0, color & 0xFF_FFFF | 0x3300_0000);
            p.list.icon(icon, badge.cx(), badge.cy(), 28.0, color);
        }
        let mut right = a.r;
        if act.has_clock() || act.progress >= 0.0 {
            let short = act.short(self.now);
            p.list.text(
                &short,
                a.r,
                badge.cy(),
                150.0,
                style(30.0, 500, color),
                Align::Right,
            );
            right -= short.len() as f32 * 17.0 + 8.0;
        }
        let x = a.l + 60.0;
        let y = if act.text.is_empty() {
            badge.cy()
        } else {
            a.t + 14.0
        };
        p.list.text(
            &act.title,
            x,
            y,
            right - x,
            style(16.0, 600, INK),
            Align::Left,
        );
        p.list.text(
            &act.text,
            x,
            a.t + 35.0,
            right - x,
            style(14.0, 400, DIM),
            Align::Left,
        );
        p.hit(
            Rect::new(a.l, a.t, a.w(), 50.0),
            Hit::OpenApp(Part::Activity(key)),
        );
        let mut y = a.t + 48.0;
        if let Some(f) = act.fraction(self.now) {
            let bar = Rect::new(a.l, y + 12.0, a.w(), 6.0);
            p.list.rect(bar, 3.0, FAINT);
            p.list.rect(
                Rect {
                    r: bar.l + ((bar.w() - 6.0) * f * 4.0).round() / 4.0 + 6.0,
                    ..bar
                },
                3.0,
                color,
            );
            y += 22.0;
        }
        let buttons = act.actions.len();
        for (i, r) in row(Rect::new(a.l, y + 12.0, a.w(), 42.0), buttons).enumerate() {
            let fill = match act.kind {
                Kind::Ringing if i == buttons - 1 && buttons > 1 => GREEN,
                Kind::Ringing | Kind::Call if i == 0 => RED,
                _ => FAINT,
            };
            let ink = if fill == GREEN { BLACK } else { INK };
            button(
                p,
                &act.actions[i],
                r,
                fill,
                ink,
                Hit::ActivityButton(key, i),
            );
        }
    }

    fn draw_note(&self, p: &mut Paint, key: i32, a: Rect) {
        let Some(n) = self.notes.iter().find(|n| n.key == key) else {
            return;
        };
        let icon = Rect::new(a.l, a.t, 40.0, 40.0);
        if n.app != 0 {
            p.list.image(n.app, icon, 20.0);
        } else {
            p.list.rect(icon, 20.0, FAINT);
            p.list.icon(Icon::Bell, icon.cx(), icon.cy(), 22.0, INK);
        }
        let x = a.l + 52.0;
        p.list.text(
            &n.title,
            x,
            a.t + 9.0,
            a.r - x,
            style(16.0, 600, INK),
            Align::Left,
        );
        p.list.block(
            &n.text,
            x,
            a.t + 20.0,
            a.r - x,
            self.note_lines(n),
            style(14.0, 400, 0xD0FF_FFFF),
        );
        let bottom = Rect::new(a.l, a.b - 44.0, a.w(), 44.0);
        if self.replying {
            p.list.rect(bottom, 22.0, FAINT);
            let send = Rect::around(bottom.r - 22.0, bottom.cy(), 36.0);
            p.list.rect(send, 18.0, self.accent(n.accent));
            p.list
                .icon(Icon::Send, send.cx() + 1.0, send.cy(), 20.0, BLACK);
            p.hit(send.grow(6.0), Hit::Send(key));
            return;
        }
        let replies = n.can_reply as usize;
        for (i, r) in row(bottom, (replies + n.actions.len()).min(3)).enumerate() {
            if i < replies {
                button(p, "Reply", r, FAINT, self.accent(n.accent), Hit::Reply);
            } else {
                button(
                    p,
                    &n.actions[i - replies],
                    r,
                    FAINT,
                    INK,
                    Hit::NoteButton(key, i - replies),
                );
            }
        }
    }

    fn draw_pad(&self, p: &mut Paint, a: Rect) {
        let pad = &self.pad;
        let mut x = a.l;
        for (label, w, sites) in [("Notes", 76.0, false), ("Websites", 98.0, true)] {
            let r = Rect::new(x, a.t, w, 34.0);
            let on = pad.on_sites == sites;
            p.list.rect(r, 17.0, if on { INK } else { FAINT });
            p.list.text(
                label,
                r.cx(),
                r.cy(),
                w - 12.0,
                style(14.0, 600, if on { BLACK } else { INK }),
                Align::Center,
            );
            p.hit(r.grow(3.0), Hit::PadTab(sites));
            x += w + 8.0;
        }
        if pad.edit.is_some() {
            let r = Rect::new(a.r - 48.0, a.t, 48.0, 34.0);
            p.list.rect(r, 17.0, PURPLE);
            p.list.icon(Icon::Check, r.cx(), r.cy(), 22.0, BLACK);
            p.hit(r.grow(6.0), Hit::PadDone);
        } else {
            p.list.icon(Icon::Add, a.r - 14.0, a.t + 17.0, 27.0, INK);
            p.hit(Rect::around(a.r - 14.0, a.t + 17.0, 44.0), Hit::PadNew);
            p.list.icon(Icon::Full, a.r - 60.0, a.t + 17.0, 21.0, DIM);
            p.hit(Rect::around(a.r - 60.0, a.t + 17.0, 44.0), Hit::PadFull);
        }

        let area = Rect::new(a.l, a.t + PAD_BOX, a.w(), self.pad_height());
        let foot = area.b + 21.0;
        if pad.on_sites {
            self.draw_sites(p, area);
        } else {
            p.list.rect(area, 18.0, FAINT);
            // While typing, Android's own text field is in this place.
            if pad.edit.is_none() {
                let (text, color) = if pad.text.trim().is_empty() {
                    ("Tap to write", DIM)
                } else {
                    (pad.text.as_str(), INK)
                };
                p.list.block(
                    text,
                    area.l + 14.0,
                    area.t + 12.0,
                    area.w() - 28.0,
                    if area.h() > 100.0 { 7 } else { 3 },
                    style(15.0, 400, color),
                );
            }
            p.hit(area, Hit::PadText);
            let sure = pad.sure_until > 0.0;
            if sure {
                p.list.text(
                    "Tap again to delete",
                    a.r - 34.0,
                    foot,
                    150.0,
                    style(13.0, 600, RED),
                    Align::Right,
                );
            }
            if pad.edit.is_none() && (pad.count > 1 || !pad.text.is_empty()) {
                p.list.icon(
                    Icon::Trash,
                    a.r - 14.0,
                    foot,
                    22.0,
                    if sure { RED } else { DIM },
                );
                p.hit(Rect::around(a.r - 14.0, foot, 40.0), Hit::PadDelete);
            }
        }
        let (i, n) = if pad.on_sites {
            (pad.sheet, self.sheets())
        } else {
            (pad.index, pad.count.max(1))
        };
        if n > 1 && pad.edit != Some(Edit::Site) {
            let ends = |on: bool| if on { INK } else { 0x40FF_FFFF };
            p.list.icon(Icon::Left, a.l + 12.0, foot, 26.0, ends(i > 0));
            p.hit(Rect::around(a.l + 12.0, foot, 42.0), Hit::PadPrev);
            p.list.text(
                &format!("{} of {n}", i + 1),
                a.l + 58.0,
                foot,
                64.0,
                style(13.0, 600, DIM),
                Align::Center,
            );
            p.list
                .icon(Icon::Right, a.l + 104.0, foot, 26.0, ends(i + 1 < n));
            p.hit(Rect::around(a.l + 104.0, foot, 42.0), Hit::PadNext);
        }
    }

    fn draw_sites(&self, p: &mut Paint, area: Rect) {
        let help = |p: &mut Paint, text: &str, y: f32| {
            p.list.block(
                text,
                area.l + 14.0,
                y,
                area.w() - 28.0,
                4,
                style(14.0, 400, DIM),
            );
        };
        if self.pad.edit == Some(Edit::Site) {
            p.list
                .rect(Rect::new(area.l, area.t + 6.0, area.w(), 44.0), 14.0, FAINT);
            help(
                p,
                "Type or paste an address. You can also use Share in your browser and pick Maze Island 2.",
                area.t + 62.0,
            );
            return;
        }
        if self.pad.sites.is_empty() {
            p.list.rect(area, 18.0, FAINT);
            p.list
                .icon(Icon::Globe, area.cx(), area.t + 46.0, 34.0, DIM);
            p.list.text(
                "No websites saved yet",
                area.cx(),
                area.t + 84.0,
                area.w() - 20.0,
                style(15.0, 600, INK),
                Align::Center,
            );
            p.list.text(
                "Tap +, or Share from your browser",
                area.cx(),
                area.t + 107.0,
                area.w() - 20.0,
                style(13.0, 400, DIM),
                Align::Center,
            );
            p.hit(area, Hit::PadNew);
            return;
        }
        let first = self.pad.sheet * self.sheet();
        for (row, (i, site)) in self
            .pad
            .sites
            .iter()
            .enumerate()
            .skip(first)
            .take(self.sheet())
            .enumerate()
        {
            let r = Rect::new(area.l, area.t + row as f32 * 51.0, area.w(), 47.0);
            p.list.rect(r, 14.0, FAINT);
            p.list
                .image(site.image, Rect::around(r.l + 26.0, r.cy(), 30.0), 15.0);
            let x = r.l + 52.0;
            p.list.text(
                &site.title,
                x,
                r.t + 15.5,
                r.r - x - 12.0,
                style(15.0, 600, INK),
                Align::Left,
            );
            p.list.text(
                &site.host,
                x,
                r.t + 33.5,
                r.r - x - 12.0,
                style(12.5, 400, DIM),
                Align::Left,
            );
            p.hit(r, Hit::SiteRow(i));
        }
    }

    fn draw_controls(&self, p: &mut Paint, a: Rect) {
        let half = (a.w() - 10.0) / 2.0;
        for (i, (which, icon, hit)) in [
            (state::BRIGHTNESS, Icon::Sun, Hit::Brightness),
            (state::VOLUME, Icon::Volume, Hit::Volume),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::new(a.l + i as f32 * (half + 10.0), a.t, half, 44.0);
            let level = self.state[which].clamp(0.0, 1.0);
            p.list.save();
            p.list.clip(r, 22.0);
            p.list.rect(r, 0.0, FAINT);
            p.list.rect(
                Rect {
                    r: r.l + r.w() * level,
                    ..r
                },
                0.0,
                INK,
            );
            // Black on the filled part, white on the empty part.
            let over = r.l + r.w() * level > r.l + 24.0;
            let icon = if which == state::VOLUME && level == 0.0 {
                Icon::Mute
            } else {
                icon
            };
            p.list.icon(
                icon,
                r.l + 24.0,
                r.cy(),
                22.0,
                if over { BLACK } else { INK },
            );
            p.list.restore();
            p.hit(r, hit);
        }

        let ringer = self.state[state::RINGER];
        let toggles = [
            (Icon::Torch, self.is(state::TORCH), Hit::Torch),
            (Icon::Dnd, self.is(state::DND), Hit::Dnd),
            (
                [Icon::Mute, Icon::Vibrate, Icon::Volume][ringer.clamp(0.0, 2.0) as usize],
                ringer < 2.0,
                Hit::Ringer,
            ),
            (Icon::Rotate, self.is(state::ROTATE), Hit::Rotate),
            (Icon::Settings, false, Hit::Settings),
        ];
        let step = a.w() / 5.0;
        for (i, (icon, on, hit)) in toggles.into_iter().enumerate() {
            let r = Rect::around(a.l + step * (i as f32 + 0.5), a.t + 77.0, 46.0);
            p.list.rect(r, 23.0, if on { INK } else { FAINT });
            p.list
                .icon(icon, r.cx(), r.cy(), 24.0, if on { BLACK } else { INK });
            p.hit(r.grow(5.0), hit);
        }
    }

    fn draw_shortcuts(&self, p: &mut Paint, a: Rect) {
        let step = a.w() / 5.0;
        for (i, &id) in self.apps.iter().enumerate() {
            let r = Rect::around(
                a.l + step * ((i % 5) as f32 + 0.5),
                a.t + 19.0 + 54.0 * (i / 5) as f32,
                46.0,
            );
            p.list
                .picture(id, r, 23.0, self.settings.on(Set::gray_apps));
            p.hit(r.grow(4.0), Hit::App(i));
        }
    }

    fn draw_torch(&self, p: &mut Paint, a: Rect) {
        let level = self.state[state::TORCH].clamp(0.0, 1.0);
        let button = Rect::around(a.l + 20.0, a.cy(), 40.0);
        p.list.rect(button, 20.0, INK);
        p.list
            .icon(Icon::Torch, button.cx(), button.cy(), 23.0, BLACK);
        p.hit(button.grow(8.0), Hit::Torch);
        let bar = Rect {
            l: a.l + 54.0,
            t: a.cy() - 18.0,
            r: a.r,
            b: a.cy() + 18.0,
        };
        if !self.is(state::TORCH_DIMS) {
            p.list.text(
                "Flashlight is on",
                bar.l,
                a.cy(),
                bar.w(),
                style(16.0, 600, INK),
                Align::Left,
            );
            return;
        }
        p.list.save();
        p.list.clip(bar, 18.0);
        p.list.rect(bar, 0.0, FAINT);
        let lit = Rect {
            r: bar.l + bar.w() * level,
            ..bar
        };
        p.list.rect(lit, 0.0, AMBER);
        p.list.restore();
        p.list.text(
            &format!("{}%", (level * 100.0).round()),
            bar.l + 16.0,
            a.cy(),
            80.0,
            style(14.0, 600, if level > 0.18 { BLACK } else { INK }),
            Align::Left,
        );
        p.hit(bar, Hit::TorchLevel);
    }

    /// Half as wide as the others: an icon, one big fact and one small one.
    fn draw_small(&self, p: &mut Paint, part: Part, a: Rect) {
        let (icon, color, big, small) = match part {
            Part::Weather => {
                let Some(w) = &self.info.weather else { return };
                let (icon, color, sky) = sky(w.sky);
                let range = format!("{}° / {}°", w.high.round(), w.low.round());
                let place = if w.place.is_empty() {
                    range
                } else {
                    format!("{}, {range}", w.place)
                };
                let big = format!("{}° {sky}", w.now.round());
                (icon, color, big, place)
            }
            Part::Alarm => {
                let Some((time, day)) = &self.info.alarm else {
                    return;
                };
                (Icon::Alarm, AMBER, time.clone(), day.clone())
            }
            Part::Network => {
                let Some(n) = &self.info.network else { return };
                let icon = if n.wifi { Icon::Wifi } else { Icon::Signal };
                let small = format!("↑ {}  {}", speed(n.up), n.name);
                (icon, 0xFF6F_B1FF, format!("↓ {}", speed(n.down)), small)
            }
            Part::Memory => {
                let Some((used, total)) = self.info.memory else {
                    return;
                };
                let part = if total > 0.0 { used / total } else { 0.0 };
                let r = Rect::around(a.l + 17.0, a.cy(), 32.0);
                p.list.arc(r, 0.0, 360.0, 3.0, FAINT);
                p.list
                    .arc(r, -90.0, (360.0 * part).clamp(1.0, 360.0), 3.0, PURPLE);
                (
                    Icon::Memory,
                    PURPLE,
                    format!("{}% memory", (part * 100.0).round()),
                    format!("{used:.1} of {total:.1} GB"),
                )
            }
            Part::Power => {
                let Some((watts, warm, minutes)) = self.info.power else {
                    return;
                };
                let small = if minutes > 0.0 {
                    format!("{warm:.0}°, full in {}", duration(minutes as i32))
                } else {
                    format!("{warm:.0}°")
                };
                (Icon::Bolt, GREEN, format!("{watts:.1} W"), small)
            }
            _ => return,
        };
        let size = if part == Part::Memory { 18.0 } else { 27.0 };
        p.list.icon(icon, a.l + 17.0, a.cy(), size, color);
        let x = a.l + 43.0;
        p.list.text(
            &big,
            x,
            a.cy() - 9.0,
            a.r - x,
            style(16.0, 600, INK),
            Align::Left,
        );
        p.list.text(
            &small,
            x,
            a.cy() + 11.0,
            a.r - x,
            style(12.5, 400, DIM),
            Align::Left,
        );
        p.hit(a.grow(12.0), Hit::Info(part));
    }
}

fn sky(code: i32) -> (Icon, u32, &'static str) {
    let night = code >= 100;
    match code % 100 {
        0 | 1 if night => (Icon::Moon, 0xFFC9_D4FF, "Clear"),
        0 | 1 => (Icon::Sun, AMBER, "Sunny"),
        2 => (Icon::Partly, 0xFFFF_D27A, "Some clouds"),
        3 => (Icon::Cloud, 0xFFC4_CEDA, "Cloudy"),
        45 | 48 => (Icon::Fog, 0xFFC4_CEDA, "Fog"),
        71..=77 | 85 | 86 => (Icon::Snow, INK, "Snow"),
        95..=99 => (Icon::Thunder, AMBER, "Thunder"),
        _ => (Icon::Rain, 0xFF6F_B1FF, "Rain"),
    }
}

/// Bytes a second, the way people read them.
fn speed(bytes: f64) -> String {
    if bytes < 1000.0 {
        "0 KB/s".into()
    } else if bytes < 999_500.0 {
        format!("{:.0} KB/s", bytes / 1000.0)
    } else {
        format!("{:.1} MB/s", bytes / 1e6)
    }
}

fn duration(minutes: i32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Splits a strip into equal buttons.
fn row(r: Rect, n: usize) -> impl Iterator<Item = Rect> {
    let w = (r.w() - 8.0 * (n.max(1) - 1) as f32) / n.max(1) as f32;
    (0..n).map(move |i| Rect::new(r.l + i as f32 * (w + 8.0), r.t, w, r.h()))
}

fn button(p: &mut Paint, label: &str, r: Rect, fill: u32, ink: u32, hit: Hit) {
    p.list.rect(r, r.h() / 2.0, fill);
    p.list.text(
        label,
        r.cx(),
        r.cy(),
        r.w() - 20.0,
        style(14.0, 600, ink),
        Align::Center,
    );
    p.hit(r, hit);
}
