//! Sizes and drawing for every scene.

use crate::anim::{lerp, unlerp};
use crate::icons::Icon;
use crate::island::{Island, Page, SHEET, SOFT, Scene};
use crate::list::{Align, List, Rect, Style};
use crate::model::{Activity, AlertKind, Edit, Kind, Media, Note, clock, state};
use crate::settings::Set;
use crate::touch::Hit;

const BLACK: u32 = 0xFF00_0000;
const INK: u32 = 0xFFFF_FFFF;
const DIM: u32 = 0xA8FF_FFFF;
const FAINT: u32 = 0x26FF_FFFF;
const GREEN: u32 = 0xFF4C_D97B;
const RED: u32 = 0xFFFF_5D52;
const ORANGE: u32 = 0xFFFF_9A2E;
const AMBER: u32 = 0xFFFF_B454;
const PURPLE: u32 = 0xFFC7_72FE;

const PAD: f32 = 18.0;
/// Kept clear in the middle of the pill for the camera.
const CAMERA: f32 = 40.0;
/// The notes tab: where the writing area starts below the tabs, and how tall it is.
const PAD_BOX: f32 = 44.0;
const PAD_HEIGHT: f32 = 149.0;

fn style(size: f32, weight: i32, color: u32) -> Style {
    Style {
        size,
        weight,
        color,
    }
}

struct Paint {
    list: List,
    hits: Vec<(Rect, Hit)>,
    /// Off while drawing the scene that's fading out.
    live: bool,
}

impl Paint {
    fn hit(&mut self, r: Rect, hit: Hit) {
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
        (self.screen - 16.0).min(400.0)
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
        let top = pill + 10.0;
        let dots = if self.pages().len() > 1 { 12.0 } else { 0.0 };
        let inner = match scene {
            // The warning is drawn around the camera, so the island itself only covers the hole.
            Scene::Battery | Scene::Idle if scene == Scene::Battery || self.pinhole() => {
                let hole = self.settings.get(Set::hole);
                return (hole, hole, hole / 2.0);
            }
            Scene::Idle | Scene::Battery => return (width, pill, pill / 2.0),
            Scene::Media(_) => return sides(pill + 8.0),
            Scene::Torch => return sides(52.0),
            Scene::Alert => {
                let label = self.alert.as_ref().map_or(0, |a| a.label.chars().count()) as f32;
                return sides((label * 7.4 + pill + 6.0).clamp(84.0, 150.0));
            }
            Scene::Activity(k) => {
                let text = self
                    .activities
                    .iter()
                    .find(|a| a.key == k)
                    .map_or(0, |a| a.short(self.now).chars().count());
                return sides((text as f32 * 8.2 + 18.0).clamp(pill + 8.0, 96.0));
            }
            Scene::Open(Page::Media(_)) => 172.0 + dots,
            Scene::Open(Page::Controls) => {
                let rows = self.apps.len().div_ceil(5) as f32;
                104.0 + if rows > 0.0 { 6.0 + rows * 56.0 } else { 0.0 } + 14.0 + dots
            }
            Scene::Open(Page::Notes) => 248.0 + dots,
            Scene::Open(Page::Activity(k)) => {
                let a = self.activities.iter().find(|a| a.key == k);
                let bar = a.is_some_and(|a| a.fraction(self.now).is_some());
                let buttons = a.is_some_and(|a| !a.actions.is_empty());
                48.0 + if bar { 24.0 } else { 0.0 } + if buttons { 54.0 } else { 0.0 } + 16.0 + dots
            }
            Scene::Note(k) => {
                let n = self.notes.iter().find(|n| n.key == k);
                let body = n
                    .map_or(0.0, |n| 22.0 + self.note_lines(n) as f32 * 19.0)
                    .max(40.0);
                let row = self.replying || n.is_some_and(|n| n.can_reply || !n.actions.is_empty());
                body + if row { 54.0 } else { 0.0 } + 16.0
            }
        };
        (
            self.card_width(),
            top + inner,
            self.settings.get(Set::roundness),
        )
    }

    /// Close enough without asking Android to measure: the text is cut to this many lines anyway.
    fn note_lines(&self, n: &Note) -> i32 {
        let per_line = ((self.card_width() - 2.0 * PAD - 52.0) / 7.0).max(8.0) as usize;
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
        let (x, y, w, h) = (
            self.x.value,
            self.y.value,
            self.w.value.max(1.0),
            self.h.value.max(1.0),
        );
        let body = Rect::new(x - w / 2.0, y, w, h);
        let radius = self.radius.value.clamp(0.0, h / 2.0);
        p.list.alpha = shown;
        self.draw_dark(&mut p, shown);
        p.list.alpha = shown;
        p.list.save();
        p.list.transform(
            0.0,
            0.0,
            (1.0 - self.press.value * 0.005) * lerp(0.7, 1.0, shown),
            x,
            y,
        );

        self.draw_bubble(&mut p, body);
        p.list.rect(body, radius, BLACK);
        p.list.save();
        p.list.clip(body, radius);

        // The outgoing scene is gone before the new one is half in, so text never overlaps.
        let leaving = (1.0 - self.fade / 0.4).max(0.0);
        let entering = unlerp(0.35, 1.0, self.fade);
        let hero = self.hero();
        let settled = self.pager.value.abs() < 3.0;
        let mut scenes = Vec::with_capacity(3);
        if let Some(page) = self.beside() {
            let dx = self.pager.value - self.pager.value.signum() * self.card_width();
            scenes.push((Scene::Open(page), 1.0, false, dx));
        }
        scenes.push((self.previous, leaving, false, 0.0));
        let dx = if matches!(self.scene, Scene::Open(_)) {
            self.pager.value
        } else {
            self.nudge.value
        };
        scenes.push((self.scene, entering, settled, dx));
        for (scene, alpha, live, dx) in scenes {
            if alpha <= 0.0 {
                continue;
            }
            p.live = live;
            p.list.alpha = shown * alpha;
            let (sw, sh, _) = self.size(scene);
            let area = Rect::new(x - sw / 2.0, y, sw, sh);
            // Cards grow with their contents, so nothing is cut off at the sides on the way.
            let scale = if scene.is_card() {
                (w / sw).clamp(0.4, 1.04)
            } else {
                1.0
            };
            if let (Scene::Open(Page::Media(k)), true) = (scene, self.settings.on(Set::backdrop))
                && let Some(m) = self.media.iter().find(|m| m.key == k && m.backdrop != 0)
            {
                let place = Rect {
                    l: body.l + dx,
                    r: body.r + dx,
                    ..body
                };
                let round = if dx == 0.0 { radius } else { 0.0 };
                p.list.image(m.backdrop, place, round);
                p.list.rect(place, round, 0x7000_0000);
                // The picture melts into the camera instead of ending at it with a hard edge.
                let (cx, cy) = self.camera();
                let edge = self.settings.get(Set::hole) / 2.0 + 2.0;
                // Layers from huge and faint to small and strong. Together they have no visible beginning, and only
                // the last one is solid, just past the edge of the hole.
                let full = p.list.alpha * (1.0 - dx.abs() / self.card_width()).clamp(0.0, 1.0);
                for (rx, ry, strength) in [
                    (330.0, 230.0, 0.55),
                    (210.0, 140.0, 0.55),
                    (125.0, 86.0, 0.6),
                ] {
                    p.list.alpha = full * strength;
                    p.list.glow(cx, cy, rx, ry, 0.0);
                }
                p.list.alpha = full;
                p.list.glow(cx, cy, edge * 4.6, edge * 4.0, 0.22);
                p.list.alpha = shown * alpha;
            }
            p.list.save();
            p.list.transform(dx, 0.0, scale, x, y);
            self.draw_scene(&mut p, scene, area, hero.is_some());
            p.list.restore();
        }
        if let Scene::Open(page) = self.scene {
            // The clock, battery and dots stay put while the pages slide under them.
            let (sw, _, _) = self.size(self.scene);
            p.live = settled;
            p.list.alpha = shown * entering;
            p.list.save();
            p.list.transform(0.0, 0.0, (w / sw).clamp(0.4, 1.04), x, y);
            let area = Rect::new(x - sw / 2.0, y, sw, h.max(self.pill()));
            self.draw_strip(&mut p, area, y + self.pill() / 2.0);
            self.draw_dots(&mut p, page, area);
            p.list.restore();
        }
        if let Some((m, from, to)) = hero {
            // The cover travels between the pill and the card instead of fading.
            let t = unlerp(self.pill(), self.size(Scene::Open(Page::Media(m.key))).1, h);
            let mix = |a: f32, b: f32| lerp(a, b, t);
            let r = Rect {
                l: mix(from.l, to.l),
                t: mix(from.t, to.t),
                r: mix(from.r, to.r),
                b: mix(from.b, to.b),
            };
            p.list.alpha = shown;
            self.draw_cover(&mut p, m, r, mix(from.w() / 2.0, 12.0));
        }
        p.list.restore();
        p.list.restore();
        (self.list, self.hits) = (p.list, p.hits);
        if let (Some(edit), Scene::Open(Page::Notes), true) = (
            self.pad.edit,
            self.scene,
            self.fade >= 1.0 && self.pager.value == 0.0,
        ) {
            let (sw, _, _) = self.size(self.scene);
            let l = x - sw / 2.0 + PAD;
            let top = y + self.pill() + 10.0 + PAD_BOX;
            self.reply_box = Some(match edit {
                Edit::Page => Rect::new(
                    l + 14.0,
                    top + 12.0,
                    sw - 2.0 * PAD - 28.0,
                    PAD_HEIGHT - 24.0,
                ),
                Edit::Site => Rect::new(l + 14.0, top + 6.0, sw - 2.0 * PAD - 28.0, 44.0),
            });
        }
        if self.replying
            && self.fade >= 1.0
            && let Scene::Note(_) = self.scene
        {
            let (sw, sh, _) = self.size(self.scene);
            let l = x - sw / 2.0 + PAD;
            self.reply_box = Some(Rect::new(
                l + 14.0,
                y + sh - 60.0,
                sw - 2.0 * PAD - 66.0,
                44.0,
            ));
        }
    }

    /// The song's cover, when it's moving between pill and card.
    fn hero(&self) -> Option<(&Media, Rect, Rect)> {
        let key = match (self.previous, self.scene) {
            (Scene::Media(a), Scene::Open(Page::Media(b)))
            | (Scene::Open(Page::Media(a)), Scene::Media(b))
                if a == b =>
            {
                a
            }
            _ => return None,
        };
        if self.fade >= 1.0 && !self.h.moving() {
            return None;
        }
        let m = self.media.iter().find(|m| m.key == key)?;
        let small = self.size(Scene::Media(key));
        let big = self.size(Scene::Open(Page::Media(key)));
        let (x, y) = (self.x.value, self.y.value);
        Some((
            m,
            self.small_cover(x - small.0 / 2.0, y),
            Rect::new(x - big.0 / 2.0 + PAD, y + self.pill() + 10.0, 56.0, 56.0),
        ))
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
        p.list.rect(r, r.w() / 2.0, BLACK);
        let before = p.list.alpha;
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
            Scene::Idle | Scene::Battery => {}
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
            Scene::Note(k) => {
                self.draw_strip(p, a, mid);
                self.draw_note(p, k, a);
            }
            Scene::Open(page) => {
                let inner = Rect {
                    l: a.l + PAD,
                    t: a.t + pill + 10.0,
                    r: a.r - PAD,
                    b: a.b,
                };
                match page {
                    Page::Media(k) => self.draw_player(p, k, inner, hero),
                    Page::Activity(k) => self.draw_activity(p, k, inner),
                    Page::Controls => self.draw_controls(p, inner),
                    Page::Notes => self.draw_pad(p, inner),
                }
            }
        }
    }

    /// Clock and battery on either side of the camera, or together when the camera sits in a corner.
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

    fn draw_strip(&self, p: &mut Paint, a: Rect, mid: f32) {
        let offset = self.settings.get(Set::offset_x);
        let small = |c| style(13.0, 600, c);
        let battery = self.state[state::BATTERY];
        let level = format!("{battery}%");
        let color = if self.is(state::CHARGING) {
            GREEN
        } else if battery <= 10.0 {
            RED
        } else if battery <= 20.0 || self.is(state::SAVER) {
            ORANGE
        } else {
            DIM
        };
        let y = mid + 2.0;
        let (clock_x, clock_align, battery_x, battery_align) = if offset < -40.0 {
            (a.r - 74.0, Align::Right, a.r - PAD, Align::Right)
        } else if offset > 40.0 {
            (a.l + PAD, Align::Left, a.l + 74.0, Align::Left)
        } else {
            (a.l + PAD, Align::Left, a.r - PAD, Align::Right)
        };
        p.list
            .text(&self.clock, clock_x, y, 80.0, small(DIM), clock_align);
        if battery > 0.0 {
            p.list
                .text(&level, battery_x, y, 60.0, small(color), battery_align);
        }
    }

    fn draw_dots(&self, p: &mut Paint, page: Page, a: Rect) {
        let pages = self.pages();
        if pages.len() < 2 {
            return;
        }
        let gap = 14.0;
        let left = a.cx() - gap * (pages.len() - 1) as f32 / 2.0;
        let current = pages.iter().position(|q| *q == page).unwrap_or(0) as f32;
        let last = (pages.len() - 1) as f32;
        for (i, q) in pages.into_iter().enumerate() {
            let x = left + gap * i as f32;
            p.list
                .rect(Rect::around(x, a.b - 12.0, 5.0), 2.5, 0x55FF_FFFF);
            p.hit(Rect::new(x - gap / 2.0, a.b - 24.0, gap, 24.0), Hit::Dot(q));
        }
        // The bright one travels with the swipe.
        let at = (current - self.pager.value / self.card_width()).clamp(0.0, last);
        p.list
            .rect(Rect::around(left + gap * at, a.b - 12.0, 6.0), 3.0, INK);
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
        p.hit(Rect::new(a.l, a.t, a.w(), 58.0), Hit::OpenApp);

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
        let y = a.t + 130.0;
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
            p.hit(Rect::around(x + dx, y, 58.0), hit);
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
        p.hit(Rect::new(a.l, a.t, a.w(), 50.0), Hit::OpenApp);
        let mut y = a.t + 48.0;
        if let Some(f) = act.fraction(self.now) {
            let bar = Rect::new(a.l, y + 14.0, a.w(), 6.0);
            p.list.rect(bar, 3.0, FAINT);
            p.list.rect(
                Rect {
                    r: bar.l + ((bar.w() - 6.0) * f * 4.0).round() / 4.0 + 6.0,
                    ..bar
                },
                3.0,
                color,
            );
            y += 24.0;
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

    fn draw_note(&self, p: &mut Paint, key: i32, area: Rect) {
        let Some(n) = self.notes.iter().find(|n| n.key == key) else {
            return;
        };
        let a = Rect {
            l: area.l + PAD,
            t: area.t + self.pill() + 10.0,
            r: area.r - PAD,
            b: area.b,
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
        let bottom = Rect::new(a.l, a.b - 60.0, a.w(), 44.0);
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

        let area = Rect::new(a.l, a.t + PAD_BOX, a.w(), PAD_HEIGHT);
        let foot = area.b + 23.0;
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
                    7,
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
        let first = self.pad.sheet * SHEET;
        for (row, (i, site)) in self
            .pad
            .sites
            .iter()
            .enumerate()
            .skip(first)
            .take(SHEET)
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
            let r = Rect::around(a.l + step * (i as f32 + 0.5), a.t + 81.0, 46.0);
            p.list.rect(r, 23.0, if on { INK } else { FAINT });
            p.list
                .icon(icon, r.cx(), r.cy(), 24.0, if on { BLACK } else { INK });
            p.hit(r.grow(5.0), hit);
        }
        for (i, &id) in self.apps.iter().enumerate() {
            let r = Rect::around(
                a.l + step * ((i % 5) as f32 + 0.5),
                a.t + 138.0 + 56.0 * (i / 5) as f32,
                46.0,
            );
            p.list
                .picture(id, r, 23.0, self.settings.on(Set::gray_apps));
            p.hit(r.grow(5.0), Hit::App(i));
        }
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
