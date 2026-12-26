//! Every setting, in one table. The Android settings screen is built from this, so adding a row here is all it takes.

pub enum Kind {
    Toggle,
    Slider {
        min: f32,
        max: f32,
        step: f32,
        unit: &'static str,
    },
    Choice(&'static [&'static str]),
}

pub struct Spec {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
    pub default: f32,
}

macro_rules! settings {
    ($($section:literal { $($id:ident $label:literal $hint:literal $kind:expr => $default:expr;)* })*) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum Set { $($($id),*),* }
        pub const SPECS: &[Spec] = &[$($(Spec {
            section: $section, key: stringify!($id), label: $label, hint: $hint, kind: $kind, default: $default,
        }),*),*];
    };
}

const fn slide(min: f32, max: f32, step: f32, unit: &'static str) -> Kind {
    Kind::Slider {
        min,
        max,
        step,
        unit,
    }
}

settings! {
    "Fit" {
        offset_x "Sideways" "0 is the middle. Move it for a corner camera." slide(-180.0, 180.0, 1.0, "") => 0.0;
        offset_y "From the top" "" slide(0.0, 40.0, 1.0, "") => 8.0;
        width "Width" "" slide(60.0, 200.0, 2.0, "") => 104.0;
        height "Height" "" slide(22.0, 46.0, 1.0, "") => 32.0;
    }
    "Closed" {
        closed "Shape when closed" "Pinhole hides the island over the camera until there's music, a timer or a call. Always pinhole waits for your tap." Kind::Choice(&["Pill", "Pinhole", "Always pinhole"]) => 0.0;
        hole "Pinhole size" "" slide(14.0, 48.0, 1.0, "") => 26.0;
        blend "Fade the area around the camera" "A soft shadow around the closed pinhole. The music player always blends in." Kind::Toggle => 0.0;
    }
    "Look" {
        idle_pill "Show when nothing is happening" "Off hides it until there's something to show." Kind::Toggle => 1.0;
        roundness "Corner roundness when open" "" slide(8.0, 48.0, 1.0, "") => 34.0;
        bounce "Bounce" "" slide(0.0, 100.0, 5.0, "%") => 35.0;
        backdrop "Album cover behind the player" "" Kind::Toggle => 1.0;
        colors "Colors from the album cover" "Off uses plain white." Kind::Toggle => 1.0;
        gray_apps "Gray app icons" "Takes the color out of the shortcuts in the island." Kind::Toggle => 0.0;
        wavy "Wavy progress bar" "Moves while a song plays and goes flat when it's paused." Kind::Toggle => 1.0;
        equalizer "Moving equalizer" "Off saves a little battery while music plays. It also rests during Battery Saver." Kind::Toggle => 1.0;
    }
    "Gestures" {
        double_tap "Double tap" "" Kind::Choice(&["Nothing", "Flashlight", "Screenshot", "Lock screen", "Camera", "Play or pause", "Notes"]) => 1.0;
        swipe_skip "Swipe to skip songs" "" Kind::Toggle => 1.0;
        haptics "Vibrate on touch" "" Kind::Toggle => 1.0;
        auto_close "Close by itself after" "0 keeps it open." slide(0.0, 30.0, 1.0, " s") => 8.0;
    }
    "What it shows" {
        media "Music and video" "" Kind::Toggle => 1.0;
        activities "Timers, calls, navigation and downloads" "" Kind::Toggle => 1.0;
        notes "Notifications" "Messages open in the island and you can reply there. Android's own pop-ups still show too." Kind::Toggle => 0.0;
        alerts "Charging, sound mode and headphones" "" Kind::Toggle => 1.0;
        low_battery "Low battery" "At 20% in orange, at 10% and 5% in red." Kind::Toggle => 1.0;
        notebook "Notes tab" "Your own notes and saved websites. Never on the lock screen." Kind::Toggle => 1.0;
        lock_screen "Show on the lock screen" "Private messages stay hidden there." Kind::Toggle => 1.0;
        landscape "Show in landscape" "" Kind::Toggle => 0.0;
    }
}

#[derive(Clone)]
pub struct Settings([f32; SPECS.len()]);

impl Default for Settings {
    fn default() -> Self {
        let mut v = [0.0; SPECS.len()];
        for (v, spec) in v.iter_mut().zip(SPECS) {
            *v = spec.default;
        }
        Settings(v)
    }
}

impl Settings {
    pub fn get(&self, id: Set) -> f32 {
        self.0[id as usize]
    }
    pub fn on(&self, id: Set) -> bool {
        self.get(id) != 0.0
    }
    /// Out-of-range values are clamped, unknown settings are ignored.
    pub fn set(&mut self, index: usize, value: f32) {
        let Some(spec) = SPECS.get(index) else { return };
        if !value.is_finite() {
            return;
        }
        self.0[index] = match spec.kind {
            Kind::Toggle => (value != 0.0) as u8 as f32,
            Kind::Slider { min, max, .. } => value.clamp(min, max),
            Kind::Choice(names) => value.round().clamp(0.0, names.len() as f32 - 1.0),
        };
    }
}

/// One line per setting, tab-separated: section, key, label, hint, type, default, then the type's own fields.
pub fn schema() -> String {
    let mut out = String::new();
    for s in SPECS {
        let kind = match s.kind {
            Kind::Toggle => format!("toggle\t{}", s.default),
            Kind::Slider {
                min,
                max,
                step,
                unit,
            } => format!("slider\t{}\t{min}\t{max}\t{step}\t{unit}", s.default),
            Kind::Choice(names) => format!("choice\t{}\t{}", s.default, names.join("|")),
        };
        out += &format!(
            "{}\t{}\t{}\t{}\t{kind}\n",
            s.section, s.key, s.label, s.hint
        );
    }
    out
}
