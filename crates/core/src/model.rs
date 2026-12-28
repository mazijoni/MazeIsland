//! What the island can show, and the numbers shared with the Java side (keep in step with `Native.java`).

/// Events coming in.
pub mod ev {
    pub const SCREEN: i32 = 0; // width_dp
    pub const SETTING: i32 = 1; // index value
    pub const STATE: i32 = 2; // which value
    pub const CLOCK: i32 = 3; // "14:05"
    pub const MEDIA: i32 = 4; // key app cover backdrop accent playing position speed duration can_seek | title artist
    pub const MEDIA_GONE: i32 = 5; // key
    pub const ACTIVITY: i32 = 6; // key kind app accent time running progress | title text actions...
    pub const ACTIVITY_GONE: i32 = 7; // key
    pub const NOTE: i32 = 8; // key app accent can_reply force | title text actions...
    pub const NOTE_GONE: i32 = 9; // key
    pub const ALERT: i32 = 10; // kind value | label
    pub const APPS: i32 = 11; // image ids...
    pub const CLOSE: i32 = 12;
    pub const OPEN: i32 = 13;
    pub const PAD: i32 = 14; // index count | the open page's text
    pub const SITE: i32 = 15; // index count image | title host
    pub const EDIT_DONE: i32 = 16; // the keyboard's own "done" key
    pub const LYRICS: i32 = 17; // key | the song's words with times, as an .lrc file
    pub const INFO: i32 = 18; // which numbers... | label, see `info`
    pub const ORDER: i32 = 19; // the blobs from the top, see `Section`
}

/// Indices for `ev::STATE`.
pub mod state {
    pub const BRIGHTNESS: usize = 0;
    pub const VOLUME: usize = 1;
    pub const TORCH: usize = 2;
    pub const TORCH_DIMS: usize = 3;
    pub const DND: usize = 4;
    pub const RINGER: usize = 5; // 0 silent, 1 vibrate, 2 sound
    pub const ROTATE: usize = 6;
    pub const BATTERY: usize = 7; // percent
    pub const CHARGING: usize = 8;
    pub const SCREEN_ON: usize = 9;
    pub const LOCKED: usize = 10;
    pub const LANDSCAPE: usize = 11;
    pub const SAVER: usize = 12; // Battery Saver, Extreme included
    pub const TIME_LEFT: usize = 13; // minutes, 0 when unknown
    pub const KEYBOARD: usize = 14; // 0 not known, 1 up, 2 put away
    pub const BLUR: usize = 15; // whether Android blurs behind windows right now
    pub const COUNT: usize = 16;
}

/// What `ev::INFO` is about. Without further numbers it's gone.
pub mod info {
    pub const WEATHER: i32 = 0; // sky temperature high low | place
    pub const NETWORK: i32 = 1; // down up (bytes a second) wifi | name
    pub const MEMORY: i32 = 2; // used total (GB)
    pub const ALARM: i32 = 3; // set | time day
    pub const POWER: i32 = 4; // watts temperature minutes_to_full
}

/// Actions going out.
pub mod act {
    pub const MEDIA_TOGGLE: i32 = 1;
    pub const MEDIA_NEXT: i32 = 2;
    pub const MEDIA_PREV: i32 = 3;
    pub const MEDIA_SEEK: i32 = 4;
    pub const MEDIA_OPEN: i32 = 5;
    pub const ACTIVITY_OPEN: i32 = 6;
    pub const ACTIVITY_ACTION: i32 = 7;
    pub const NOTE_OPEN: i32 = 8;
    pub const NOTE_ACTION: i32 = 9;
    pub const NOTE_SEND: i32 = 10;
    pub const NOTE_DISMISS: i32 = 11;
    pub const BRIGHTNESS: i32 = 12;
    pub const VOLUME: i32 = 13;
    pub const TORCH: i32 = 14;
    pub const DND: i32 = 15;
    pub const RINGER: i32 = 16;
    pub const ROTATE: i32 = 17;
    pub const APP: i32 = 18;
    pub const SETTINGS: i32 = 19;
    pub const GESTURE: i32 = 20; // key = double_tap choice
    pub const HAPTIC: i32 = 21; // key 0 light, 1 firm
    pub const SAVER: i32 = 22; // opens the Battery Saver settings
    pub const PAD_GO: i32 = 23; // key = page
    pub const PAD_NEW: i32 = 24;
    pub const PAD_DELETE: i32 = 25; // key = page
    pub const PAD_FULL: i32 = 26; // key 0 notes, 1 websites
    pub const SITE_OPEN: i32 = 27; // key = website
    pub const SITE_ADD: i32 = 28; // takes what's in the field
    pub const MEDIA_LIKE: i32 = 29;
    pub const WATCH: i32 = 30; // key 1: someone is looking at the network speed and so on, 0: not any more
    pub const INFO_OPEN: i32 = 31; // key = info
    pub const BAR: i32 = 32; // key = button of the side bar, see `bar.rs`
}

pub struct Media {
    pub key: i32,
    pub app: i32,
    pub cover: i32,
    pub backdrop: i32,
    pub accent: u32,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f64,
    pub speed: f64,
    pub duration: f64,
    pub can_seek: bool,
    /// The player's own picture for its like button, 0 when it has none.
    pub like: i32,
    /// Start of each line in ms, in order.
    pub lyrics: Vec<(f64, String)>,
    /// When `position` was right.
    pub at: f64,
    pub paused_at: f64,
}

impl Media {
    pub fn position(&self, now: f64) -> f64 {
        let p = if self.playing {
            self.position + (now - self.at) * self.speed
        } else {
            self.position
        };
        if self.duration > 0.0 {
            p.clamp(0.0, self.duration)
        } else {
            p.max(0.0)
        }
    }
}

impl Media {
    /// The line being sung, when it started, and when the next one does.
    pub fn line(&self, now: f64) -> Option<(&str, f64, f64)> {
        let at = self.position(now);
        let i = self.lyrics.partition_point(|l| l.0 <= at).checked_sub(1)?;
        let next = self.lyrics.get(i + 1).map_or(f64::INFINITY, |l| l.0);
        Some((&self.lyrics[i].1, self.lyrics[i].0, next))
    }
}

/// Reads an .lrc file: `[01:23.45] words`, possibly with several times in front of one line.
pub fn lyrics(text: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for line in text.lines().take(2000) {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let time = tag.split_once(':').and_then(|(m, s)| {
                Some(m.parse::<u32>().ok()? as f64 * 60_000.0 + s.parse::<f64>().ok()? * 1000.0)
            });
            times.extend(time.filter(|t| t.is_finite() && *t >= 0.0));
            rest = after.trim();
        }
        out.extend(times.into_iter().map(|t| (t, rest.to_string())));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The small facts at the bottom of the stack.
#[derive(Default)]
pub struct Info {
    pub weather: Option<Weather>,
    pub network: Option<Network>,
    pub memory: Option<(f32, f32)>,
    pub alarm: Option<(String, String)>,
    pub power: Option<(f32, f32, f32)>,
}

pub struct Weather {
    /// The world weather code, 0 clear up to 99 thunder with hail. Nights are 100 higher.
    pub sky: i32,
    pub now: f32,
    pub high: f32,
    pub low: f32,
    pub place: String,
}

pub struct Network {
    pub down: f64,
    pub up: f64,
    pub wifi: bool,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Timer,
    Stopwatch,
    Call,
    Ringing,
    Navigation,
    Progress,
}

impl Kind {
    pub fn from(n: f64) -> Kind {
        match n as i32 {
            0 => Kind::Timer,
            1 => Kind::Stopwatch,
            2 => Kind::Call,
            3 => Kind::Ringing,
            4 => Kind::Navigation,
            _ => Kind::Progress,
        }
    }
}

pub struct Activity {
    pub key: i32,
    pub kind: Kind,
    pub app: i32,
    pub accent: u32,
    pub title: String,
    pub text: String,
    pub actions: Vec<String>,
    /// Time left (timer) or elapsed, in ms, right at `at`. Negative when there's no clock.
    pub time: f64,
    pub at: f64,
    pub running: bool,
    /// Longest time left seen, for the timer's bar.
    pub total: f64,
    /// 0..1, or negative when unknown.
    pub progress: f32,
}

impl Activity {
    pub fn has_clock(&self) -> bool {
        self.time >= 0.0
    }

    pub fn clock(&self, now: f64) -> f64 {
        if !self.running {
            return self.time;
        }
        match self.kind {
            Kind::Timer => (self.time - (now - self.at)).max(0.0),
            _ => self.time + (now - self.at),
        }
    }

    /// What the short pill shows on its right side.
    pub fn short(&self, now: f64) -> String {
        if self.has_clock() {
            let ms = self.clock(now);
            // A countdown shows 0:01 until the last second is really gone.
            clock(
                (if self.kind == Kind::Timer {
                    ms / 1000.0 - 0.001
                } else {
                    ms / 1000.0
                })
                .max(0.0),
                self.kind == Kind::Timer,
            )
        } else if self.progress >= 0.0 {
            format!("{}%", (self.progress * 100.0) as i32)
        } else {
            self.title.clone()
        }
    }

    pub fn fraction(&self, now: f64) -> Option<f32> {
        if self.kind == Kind::Timer && self.has_clock() && self.total > 0.0 {
            Some((self.clock(now) / self.total) as f32)
        } else {
            (self.progress >= 0.0).then_some(self.progress)
        }
    }
}

/// The notes tab. The notes themselves live on the Java side; this is what's needed to show them.
#[derive(Default)]
pub struct Pad {
    pub text: String,
    pub index: usize,
    pub count: usize,
    pub sites: Vec<SavedSite>,
    /// Showing the websites rather than the notes.
    pub on_sites: bool,
    /// Which handful of websites is showing.
    pub sheet: usize,
    pub edit: Option<Edit>,
    /// Delete was tapped once; until then a second tap means it.
    pub sure_until: f64,
}

#[derive(Default, Clone)]
pub struct SavedSite {
    pub title: String,
    pub host: String,
    pub image: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Page,
    Site,
}

pub struct Note {
    pub key: i32,
    pub app: i32,
    pub accent: u32,
    pub title: String,
    pub text: String,
    pub actions: Vec<String>,
    pub can_reply: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlertKind {
    Charging,
    Saver,
    Ringer,
    Dnd,
    Headphones,
    Plane,
    Full,
}

pub struct Alert {
    pub kind: AlertKind,
    pub value: i32,
    pub label: String,
    pub until: f64,
}

/// `90.0` is `1:30`; hours only when needed.
pub fn clock(seconds: f64, round_up: bool) -> String {
    let s = if round_up {
        seconds.ceil()
    } else {
        seconds.floor()
    } as u64;
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}
