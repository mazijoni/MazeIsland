//! Every setting, in one table. Android's SettingsPage.java decides which page each one is on.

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
        offset_x "Sideways" "For a camera that isn't in the middle." slide(-180.0, 180.0, 1.0, "") => 0.0;
        offset_y "From the top" "" slide(0.0, 40.0, 1.0, "") => 8.0;
        width "Width" "" slide(60.0, 200.0, 2.0, "") => 104.0;
        height "Height" "" slide(22.0, 46.0, 1.0, "") => 32.0;
    }
    "Closed" {
        closed "Shape" "A pinhole only covers the camera, until there's music, a timer or a call. Or always, until you tap it." Kind::Choice(&["Pill", "Pinhole", "Always pinhole"]) => 0.0;
        hole "Pinhole size" "" slide(14.0, 48.0, 1.0, "") => 26.0;
        blend "Soft shadow around the pinhole" "" Kind::Toggle => 0.0;
    }
    "Look" {
        style "Blobs are made of" "Android turns the blur off during Battery Saver." Kind::Choice(&["Acrylic", "Black"]) => 0.0;
        darkness "Darkness" "" slide(20.0, 95.0, 5.0, "%") => 65.0;
        blur "Blur" "" slide(0.0, 100.0, 5.0, "%") => 60.0;
        glass_pill "See-through when closed too" "Off keeps it black, so it blends in with the camera." Kind::Toggle => 0.0;
        idle_pill "Show when nothing's going on" "" Kind::Toggle => 1.0;
        roundness "Round corners" "" slide(8.0, 40.0, 1.0, "") => 26.0;
        bounce "Bounce" "" slide(0.0, 100.0, 5.0, "%") => 35.0;
        backdrop "Album cover behind the player" "" Kind::Toggle => 1.0;
        colors "Colors from the album cover" "" Kind::Toggle => 1.0;
        gray_apps "Gray app icons" "" Kind::Toggle => 0.0;
        wavy "Wavy progress bar" "" Kind::Toggle => 1.0;
        lyrics "Lyrics" "Found on lrclib.net, which gets the song's title and artist." Kind::Toggle => 1.0;
        equalizer "Moving equalizer" "Off saves a little battery." Kind::Toggle => 1.0;
    }
    "Gestures" {
        double_tap "Double tap the island" "" Kind::Choice(&["Nothing", "Flashlight", "Screenshot", "Lock screen", "Camera", "Play or pause", "Notes"]) => 1.0;
        swipe_skip "Swipe to skip songs" "On the closed island and on the player." Kind::Toggle => 1.0;
        haptics "Vibrate on touch" "" Kind::Toggle => 1.0;
        auto_close "Close by itself after" "" slide(0.0, 30.0, 1.0, " s") => 8.0;
    }
    "What it shows" {
        media "Show what's playing" "Music and video, from any app." Kind::Toggle => 1.0;
        activities "Timers, calls, navigation and downloads" "" Kind::Toggle => 1.0;
        notes "Messages in the island" "Read and reply there. Android's own pop-ups still show too." Kind::Toggle => 0.0;
        alerts "Short alerts" "Charging, sound mode, headphones and airplane mode." Kind::Toggle => 1.0;
        low_battery "Low battery warning" "At 20%, 10% and 5%." Kind::Toggle => 1.0;
        charge_limit "Tell me when it's charged to" "" slide(0.0, 100.0, 5.0, "%") => 0.0;
        notebook "Show notes and websites" "Never on the lock screen." Kind::Toggle => 1.0;
        lock_screen "Show on the lock screen" "Private messages stay hidden there." Kind::Toggle => 1.0;
        landscape "Show in landscape" "" Kind::Toggle => 0.0;
    }
    "Blobs when open" {
        controls "Show quick controls" "Brightness, volume, flashlight and more." Kind::Toggle => 1.0;
        shortcuts "Show shortcuts" "" Kind::Toggle => 1.0;
        weather "Weather" "From open-meteo.com" Kind::Toggle => 1.0;
        network "Internet speed" "" Kind::Toggle => 1.0;
        memory "Memory" "" Kind::Toggle => 1.0;
        alarm "Next alarm" "" Kind::Toggle => 1.0;
        power "Charging speed" "While it's charging." Kind::Toggle => 1.0;
    }
    "Side bar" {
        bar "Where it is" "Tap or pull the handle for quick buttons and your shortcuts." Kind::Choice(&["Off", "Right", "Left"]) => 1.0;
        bar_place "Handle height" "" slide(10.0, 90.0, 2.0, "%") => 40.0;
        bar_size "Handle size" "" slide(30.0, 120.0, 5.0, "") => 60.0;
    }
    "Widget" {
        widget_flip "Player at the bottom" "Of the larger widgets, closer to your thumb." Kind::Toggle => 0.0;
    }
    "Extras" {
        edge_light "Light up the edge for notifications" "In the app's color." Kind::Toggle => 0.0;
        tint "Warm screen" "Easier on your eyes in the evening." slide(0.0, 60.0, 5.0, "%") => 0.0;
        shake "Shake for the flashlight" "" Kind::Toggle => 0.0;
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
