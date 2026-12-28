use maze_core::list::HEADER;
use maze_core::model::{act, ev, info, state};
use maze_core::settings::{SPECS, Set};
use maze_core::touch::{CANCEL, DOWN, MOVE, OUTSIDE, UP};
use maze_core::{Bar, Island};

/// Runs an island on a fake clock and reads its output the way the Android view does.
struct Phone {
    island: Island,
    now: f64,
    actions: Vec<(i32, i32, f32)>,
    out: Vec<i32>,
    frames: u32,
}

impl Phone {
    fn new() -> Self {
        let mut p = Phone {
            island: Island::new(),
            now: 1000.0,
            actions: vec![],
            out: vec![],
            frames: 0,
        };
        p.event(ev::SCREEN, "", &[411.0, 915.0, 48.0]);
        p.run(100.0);
        p
    }
    fn event(&mut self, kind: i32, text: &str, nums: &[f64]) {
        self.island.event(self.now, kind, text, nums);
        self.frame();
    }
    fn set(&mut self, id: Set, v: f64) {
        self.event(ev::SETTING, "", &[id as usize as f64, v]);
    }
    fn state(&mut self, which: usize, v: f64) {
        self.event(ev::STATE, "", &[which as f64, v]);
    }
    fn frame(&mut self) -> i32 {
        self.out = self.island.frame(self.now).to_vec();
        self.frames += 1;
        check(&self.out, &mut self.actions);
        self.out[2]
    }
    /// Sleeps exactly as long as the island asks, like the real view.
    fn run(&mut self, ms: f64) {
        let end = self.now + ms;
        while self.now < end {
            let wake = self.frame();
            if wake < 0 {
                self.now = end;
            } else {
                self.now = (self.now + if wake == 0 { 8.33 } else { wake as f64 }).min(end);
            }
        }
        self.frame();
    }
    fn area(&self) -> [f32; 4] {
        [3, 4, 5, 6].map(|i| f32::from_bits(self.out[i] as u32))
    }
    fn height(&self) -> f32 {
        self.area()[3]
    }
    /// The parts of the window that take touches: each blob, or only the island on the camera.
    fn blobs(&self) -> Vec<[f32; 4]> {
        let (mut i, mut found) = (HEADER, vec![]);
        while i < self.out[0] as usize {
            i += match self.out[i] {
                20 | 21 => 3 + self.out[i + 2] as usize,
                22 => 4,
                23 => 12,
                _ => {
                    found.push([1, 2, 3, 4].map(|n| f32::from_bits(self.out[i + n] as u32)));
                    5
                }
            };
        }
        if found.len() > 1 {
            found.remove(0);
        }
        found
    }
    fn open(&self) -> bool {
        self.out[12] & 2 != 0
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.island.touch(self.now, DOWN, x, y);
        self.run(40.0);
        self.island.touch(self.now, UP, x, y);
        self.run(20.0);
    }
    fn swipe(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.island.touch(self.now, DOWN, from.0, from.1);
        for i in 1..=8 {
            self.run(12.0);
            let t = i as f32 / 8.0;
            self.island.touch(
                self.now,
                MOVE,
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t,
            );
        }
        self.island.touch(self.now, UP, to.0, to.1);
        self.run(20.0);
    }
    fn song(&mut self, key: i32, playing: bool) {
        self.event(
            ev::MEDIA,
            "Night Drive\u{1f}Neon Harbor",
            &[
                key as f64,
                1.0,
                2.0,
                3.0,
                0xFFC772FEu32 as f64,
                playing as u8 as f64,
                60_000.0,
                1.0,
                200_000.0,
                1.0,
            ],
        );
    }
    fn did(&mut self, code: i32) -> Option<(i32, f32)> {
        let found = self
            .actions
            .iter()
            .find(|a| a.0 == code)
            .map(|a| (a.1, a.2));
        self.actions.clear();
        found
    }
}

/// Walks the list; panics on anything the Java side couldn't replay.
fn check(out: &[i32], actions: &mut Vec<(i32, i32, f32)>) {
    let (prep, end) = (out[0] as usize, out[1] as usize);
    assert_eq!(end, out.len());
    let mut i = HEADER;
    let mut depth = 0;
    while i < end {
        if i == prep {
            assert_eq!(depth, 0);
        }
        let floats = |a: usize, b: usize| {
            for &w in &out[i + a..i + b] {
                assert!(f32::from_bits(w as u32).is_finite());
            }
        };
        i += match out[i] {
            1 => {
                depth += 1;
                1
            }
            2 => {
                depth -= 1;
                assert!(depth >= 0);
                1
            }
            3 => {
                floats(1, 6);
                6
            }
            4 => {
                floats(1, 6);
                6
            }
            5 => {
                floats(1, 6);
                7
            }
            6 => {
                floats(2, 8);
                9
            }
            7 => {
                floats(2, 5);
                6
            }
            8 => {
                floats(2, 6);
                assert!((0..128).contains(&out[i + 1]));
                9
            }
            9 => {
                floats(2, 5);
                8
            }
            10 => {
                floats(1, 8);
                9
            }
            11 => {
                floats(1, 7);
                7
            }
            12 => {
                floats(1, 8);
                9
            }
            13 => {
                floats(1, 6);
                8
            }
            23 => {
                assert!(i < prep);
                floats(2, 12);
                12
            }
            24 => {
                assert!(i < prep);
                floats(1, 5);
                5
            }
            20 | 21 => {
                assert!(i < prep);
                3 + out[i + 2] as usize
            }
            22 => {
                assert!(i < prep);
                actions.push((out[i + 1], out[i + 2], f32::from_bits(out[i + 3] as u32)));
                4
            }
            other => panic!("unknown op {other} at {i}"),
        };
    }
    assert_eq!(depth, 0);
}

const MID: f32 = 205.5;
const PILL_Y: f32 = 24.0;
/// The first blob starts below the status bar.
const TOP: f32 = 54.0;

#[test]
fn an_idle_island_never_wakes_up() {
    let mut p = Phone::new();
    p.run(2000.0);
    let before = p.frames;
    p.run(3_600_000.0);
    assert!(
        p.frames - before <= 2,
        "drew {} frames in an idle hour",
        p.frames - before
    );
    assert_eq!(p.out[2], -1);
}

#[test]
fn screen_off_stops_everything() {
    let mut p = Phone::new();
    p.song(1, true);
    p.run(500.0);
    p.state(state::SCREEN_ON, 0.0);
    assert_eq!(p.frame(), -1);
}

#[test]
fn music_costs_at_most_sixteen_frames_a_second() {
    let mut p = Phone::new();
    p.song(1, true);
    p.run(2000.0);
    let before = p.frames;
    p.run(10_000.0);
    assert!(p.frames - before <= 165);
    p.set(Set::equalizer, 0.0);
    p.run(1000.0);
    let before = p.frames;
    p.run(10_000.0);
    assert!(p.frames - before <= 2);
}

#[test]
fn a_timer_draws_once_a_second() {
    let mut p = Phone::new();
    p.event(
        ev::ACTIVITY,
        "Timer",
        &[5.0, 0.0, 0.0, 0.0, 300_000.0, 1.0, -1.0],
    );
    p.run(2000.0);
    let before = p.frames;
    p.run(10_000.0);
    let drawn = p.frames - before;
    assert!((10..=22).contains(&drawn), "{drawn} frames");
}

#[test]
fn tap_opens_and_outside_closes() {
    let mut p = Phone::new();
    let closed = p.height();
    p.tap(MID, PILL_Y);
    assert!(!p.open(), "waits for a second tap first");
    p.run(400.0);
    assert!(p.open() && p.height() > closed + 80.0);
    assert!(
        p.blobs().iter().all(|b| b[1] >= 48.0),
        "the status bar and the camera stay free"
    );
    p.island.touch(p.now, OUTSIDE, 0.0, 0.0);
    p.run(600.0);
    assert!(!p.open() && p.height() == closed);
}

#[test]
fn tap_opens_at_once_without_a_double_tap_action() {
    let mut p = Phone::new();
    p.set(Set::double_tap, 0.0);
    p.tap(MID, PILL_Y);
    assert!(p.open());
}

#[test]
fn swiping_down_opens_even_when_android_takes_the_gesture() {
    let mut p = Phone::new();
    p.event(
        ev::ACTIVITY,
        "Timer",
        &[5.0, 0.0, 0.0, 0.0, 300_000.0, 1.0, -1.0],
    );
    p.run(700.0);
    p.swipe((MID, PILL_Y), (MID, 120.0));
    assert!(p.open());
    p.event(ev::CLOSE, "", &[]);
    p.run(700.0);
    // Android watches the top edge too, and may cancel the touch halfway.
    p.island.touch(p.now, DOWN, MID, PILL_Y);
    p.run(16.0);
    p.island.touch(p.now, CANCEL, MID, PILL_Y + 40.0);
    p.run(700.0);
    assert!(p.open());
}

#[test]
fn double_tap_toggles_the_torch() {
    let mut p = Phone::new();
    p.tap(MID, PILL_Y);
    p.tap(MID, PILL_Y);
    assert_eq!(p.did(act::TORCH), Some((0, 1.0)));
    p.run(600.0);
    assert!(!p.open());
}

#[test]
fn swipes_skip_songs() {
    let mut p = Phone::new();
    p.song(7, true);
    p.run(600.0);
    p.swipe((MID + 30.0, PILL_Y), (MID - 40.0, PILL_Y));
    assert_eq!(p.did(act::MEDIA_NEXT), Some((7, 0.0)));
    p.swipe((MID - 30.0, PILL_Y), (MID + 40.0, PILL_Y));
    assert_eq!(p.did(act::MEDIA_PREV), Some((7, 0.0)));
    p.set(Set::swipe_skip, 0.0);
    p.swipe((MID + 30.0, PILL_Y), (MID - 40.0, PILL_Y));
    assert_eq!(p.did(act::MEDIA_NEXT), None);
}

#[test]
fn player_buttons_and_seeking() {
    let mut p = Phone::new();
    p.song(7, true);
    p.event(ev::OPEN, "", &[]);
    p.run(700.0);
    let controls_y = TOP + 14.0 + 123.0;
    p.tap(MID, controls_y);
    assert_eq!(p.did(act::MEDIA_TOGGLE), Some((7, 0.0)));
    p.tap(MID + 76.0, controls_y);
    assert_eq!(p.did(act::MEDIA_NEXT), Some((7, 0.0)));
    let bar_y = TOP + 14.0 + 80.0;
    p.swipe((60.0, bar_y), (MID, bar_y));
    let (key, to) = p.did(act::MEDIA_SEEK).unwrap();
    assert_eq!(key, 7);
    assert!((to - 100_000.0).abs() < 1000.0, "seeked to {to}");
}

#[test]
fn closes_by_itself_but_not_under_a_finger() {
    let mut p = Phone::new();
    p.event(ev::OPEN, "", &[]);
    p.run(7000.0);
    assert!(p.open());
    p.island.touch(p.now, DOWN, 60.0, 80.0);
    p.run(400.0);
    p.island.touch(p.now, MOVE, 60.0, 82.0);
    p.run(12_000.0);
    assert!(p.open() || p.did(act::HAPTIC).is_some());
    p.island.touch(p.now, CANCEL, 0.0, 0.0);
    p.run(9000.0);
    assert!(!p.open());
}

#[test]
fn a_ringing_phone_opens_and_answering_closes() {
    let mut p = Phone::new();
    let call = |p: &mut Phone, kind: f64| {
        p.event(
            ev::ACTIVITY,
            "Alex\u{1f}Mobile\u{1f}Decline\u{1f}Answer",
            &[3.0, kind, 0.0, 0.0, 0.0, 1.0, -1.0],
        );
    };
    call(&mut p, 3.0);
    p.run(20_000.0);
    assert!(p.open(), "a ringing call must stay open");
    assert_eq!(p.blobs().len(), 1, "only the call");
    let y = p.height() - 36.0;
    p.tap(300.0, y);
    assert_eq!(p.did(act::ACTIVITY_ACTION), Some((3, 1.0)));
    call(&mut p, 2.0);
    p.run(600.0);
    assert!(!p.open());
}

#[test]
fn notifications_show_reply_and_go_away() {
    let mut p = Phone::new();
    p.event(ev::NOTE, "Sam\u{1f}Hi", &[8.0, 0.0, 0.0, 1.0]);
    assert!(!p.open(), "off by default, Android's own pop-ups are used");
    p.set(Set::notes, 1.0);
    let note = |p: &mut Phone, key: f64| {
        p.event(
            ev::NOTE,
            "Sam\u{1f}Are you on tonight?\u{1f}Mark read",
            &[key, 0.0, 0.0, 1.0],
        )
    };
    note(&mut p, 9.0);
    p.run(700.0);
    assert!(p.open());
    let y = p.height() - 40.0;
    p.tap(90.0, y);
    p.run(600.0);
    assert_eq!(p.out[12] & 1, 1, "reply box is up");
    p.run(30_000.0);
    assert!(p.open(), "never closes while typing");
    let y = p.height() - 40.0;
    p.tap(361.0, y);
    assert_eq!(p.did(act::NOTE_SEND), Some((9, 0.0)));
    assert_eq!(p.out[12] & 1, 0);

    note(&mut p, 10.0);
    p.run(700.0);
    p.swipe((MID, 80.0), (MID + 120.0, 82.0));
    assert_eq!(p.did(act::NOTE_DISMISS), Some((10, 0.0)));

    note(&mut p, 11.0);
    p.run(6500.0);
    assert!(!p.open(), "peeks, then leaves");
}

#[test]
fn sliders_follow_the_finger() {
    let mut p = Phone::new();
    p.state(state::BRIGHTNESS, 0.5);
    p.event(ev::OPEN, "", &[]);
    p.run(700.0);
    p.swipe((60.0, TOP + 34.0), (101.0, TOP + 34.0));
    let last = p
        .actions
        .iter()
        .rev()
        .find(|a| a.0 == act::BRIGHTNESS)
        .unwrap()
        .2;
    assert!((0.65..0.8).contains(&last), "{last}");
}

#[test]
fn two_things_at_once_get_a_bubble() {
    let mut p = Phone::new();
    p.song(1, true);
    p.run(800.0);
    let one = p.area()[2] - p.area()[0];
    p.event(
        ev::ACTIVITY,
        "Timer",
        &[5.0, 0.0, 0.0, 0.0, 300_000.0, 1.0, -1.0],
    );
    p.run(800.0);
    assert!(p.area()[2] - p.area()[0] > one + 20.0);
    let x = p.area()[2] - 14.0;
    p.tap(x, PILL_Y);
    assert!(p.open());
    p.run(700.0);
    // Timer, song, controls: everything that's going on, each on its own.
    assert!(p.blobs().len() >= 3);
}

#[test]
fn repeated_content_is_not_redrawn_and_strings_are_sent_once() {
    let mut p = Phone::new();
    p.song(1, false);
    p.event(ev::OPEN, "", &[]);
    p.run(1000.0);
    p.frame();
    assert_eq!(p.out[12] & 4, 0, "nothing changed");
    let mut i = HEADER;
    while i < p.out[0] as usize {
        assert!(p.out[i] > 21, "no strings or icons sent again");
        i += match p.out[i] {
            22 => 4,
            23 => 12,
            _ => 5,
        };
    }
}

#[test]
fn stays_on_screen_wherever_the_camera_is() {
    let mut p = Phone::new();
    for offset in [-180.0, -90.0, 0.0, 90.0, 180.0] {
        p.set(Set::offset_x, offset);
        for open in [ev::OPEN, ev::CLOSE] {
            p.event(open, "", &[]);
            p.run(800.0);
            let [l, _, r, _] = p.area();
            assert!(l >= 0.0 && r <= 411.0 && r - l > 40.0);
        }
    }
}

#[test]
fn a_pinhole_sits_on_the_camera_and_grows_for_music() {
    let mut p = Phone::new();
    p.set(Set::closed, 1.0);
    p.set(Set::style, 1.0);
    p.set(Set::hole, 24.0);
    p.run(800.0);
    // The black circle: the only rectangle drawn.
    let circle = |p: &Phone| {
        let i = (p.out[0] as usize..p.out.len())
            .find(|&i| p.out[i] == 5 && p.out[i + 6] == 0xFF00_0000u32 as i32)
            .unwrap();
        [1, 2, 3, 4, 5].map(|n| f32::from_bits(p.out[i + n] as u32))
    };
    assert_eq!(
        circle(&p),
        [MID - 12.0, 12.0, MID + 12.0, 36.0, 12.0],
        "round, centred where the pill was"
    );
    let [l, _, r, _] = p.area();
    assert!((119.0..125.0).contains(&(r - l)), "still easy to hit");

    p.song(1, true);
    p.run(800.0);
    let [l, _, r, _] = circle(&p)[..4].try_into().unwrap();
    assert!(r - l > 100.0, "grew for the song");

    p.set(Set::closed, 2.0);
    p.run(800.0);
    assert_eq!(circle(&p)[2] - circle(&p)[0], 24.0, "always a pinhole");
    let before = p.frames;
    p.run(10_000.0);
    assert!(p.frames - before <= 2, "and asleep, even with music");
    p.tap(MID, PILL_Y);
    p.run(1000.0);
    assert!(p.open());
    p.tap(MID, TOP + 14.0 + 123.0);
    assert_eq!(
        p.did(act::MEDIA_TOGGLE),
        Some((1, 0.0)),
        "a tap still opens the song"
    );
}

#[test]
fn low_battery_warns_at_the_right_moments() {
    let mut p = Phone::new();
    let shown = |p: &Phone| p.open();
    p.state(state::BATTERY, 15.0);
    p.run(1000.0);
    assert!(!shown(&p), "starting up on a low battery isn't news");
    p.state(state::BATTERY, 21.0);
    p.state(state::BATTERY, 20.0);
    p.run(1500.0);
    assert!(shown(&p));
    p.island.touch(p.now, OUTSIDE, 0.0, 0.0);
    p.run(1000.0);
    assert!(shown(&p), "using the phone doesn't hide it");
    p.run(9000.0);
    assert!(!shown(&p), "leaves by itself");
    p.state(state::BATTERY, 19.0);
    p.run(500.0);
    assert!(!shown(&p), "once per step");

    p.state(state::BATTERY, 10.0);
    p.run(1500.0);
    assert!(shown(&p));
    let y = p.height() - 21.0;
    p.tap(MID, y);
    assert!(
        p.did(act::SAVER).is_some(),
        "the button opens Battery Saver"
    );

    p.state(state::BATTERY, 30.0);
    p.state(state::CHARGING, 1.0);
    p.state(state::BATTERY, 9.0);
    p.run(500.0);
    assert!(!shown(&p), "never while charging");
    p.state(state::CHARGING, 0.0);

    // With the screen off it waits until someone can see it.
    p.state(state::BATTERY, 12.0);
    p.state(state::SCREEN_ON, 0.0);
    p.state(state::BATTERY, 10.0);
    p.run(60_000.0);
    p.state(state::SCREEN_ON, 1.0);
    p.run(2000.0);
    assert!(shown(&p));
    p.state(state::CHARGING, 1.0);
    p.run(1500.0);
    assert!(!shown(&p), "plugging in ends it");
    let before = p.frames;
    p.run(3_600_000.0);
    assert!(p.frames - before <= 2);
}

#[test]
fn battery_saver_rests_the_equalizer() {
    let mut p = Phone::new();
    p.song(1, true);
    p.state(state::SAVER, 1.0);
    p.run(2000.0);
    let before = p.frames;
    p.run(10_000.0);
    assert!(p.frames - before <= 2);
}

fn wave_height(p: &Phone) -> f32 {
    // Found by its fixed wave length.
    let i = (p.out[0] as usize..p.out.len() - 8)
        .find(|&i| p.out[i] == 12 && f32::from_bits(p.out[i + 5] as u32) == 30.0)
        .expect("a wave");
    f32::from_bits(p.out[i + 4] as u32)
}

/// How wide the black part around the camera is.
fn black(p: &Phone) -> f32 {
    let i = (p.out[0] as usize..p.out.len())
        .find(|&i| p.out[i] == 5 && p.out[i + 6] == 0xFF00_0000u32 as i32)
        .unwrap();
    f32::from_bits(p.out[i + 3] as u32) - f32::from_bits(p.out[i + 1] as u32)
}

#[test]
fn pausing_goes_back_to_the_pinhole_at_once() {
    let mut p = Phone::new();
    p.set(Set::closed, 1.0);
    p.run(600.0);
    let closed = black(&p);
    p.song(1, true);
    p.run(1000.0);
    assert_ne!(black(&p), closed);
    p.song(1, false);
    p.run(400.0);
    assert_ne!(black(&p), closed, "not between two songs");
    p.run(1300.0);
    assert_eq!(black(&p), closed);

    p.tap(MID, PILL_Y);
    p.run(700.0);
    let pause_y = TOP + 14.0 + 123.0;
    p.run(5000.0);
    assert!(p.open(), "opened while paused: stays for the usual time");
    p.tap(MID, pause_y);
    assert_eq!(
        p.did(act::MEDIA_TOGGLE),
        Some((1, 0.0)),
        "still opens the player, so you can go on"
    );
    p.run(1500.0);
    p.tap(MID, pause_y);
    p.run(2500.0);
    assert!(p.open(), "time to change your mind");
    p.run(1500.0);
    assert!(!p.open());
    p.run(900.0);
    assert_eq!(black(&p), closed);
}

#[test]
fn the_progress_bar_waves_only_while_playing() {
    let mut p = Phone::new();
    p.song(1, true);
    p.event(ev::OPEN, "", &[]);
    p.run(1500.0);
    assert!(wave_height(&p) > 3.0);
    let before = p.frames;
    p.run(3000.0);
    let drawn = p.frames - before;
    assert!(
        (60..=95).contains(&drawn),
        "about 30 a second, was {drawn} in 3 s"
    );
    p.song(1, false);
    p.run(1500.0);
    assert_eq!(wave_height(&p), 0.0);
}

/// Opens the notes, alone. Row of tabs at y 85, writing area below, footer at 282.
fn notes(p: &mut Phone) {
    p.event(ev::PAD, "Milk\nBread", &[0.0, 2.0]);
    p.set(Set::double_tap, 6.0);
    p.tap(MID, PILL_Y);
    p.tap(MID, PILL_Y);
    p.run(900.0);
    assert!(p.open());
    p.actions.clear();
}

#[test]
fn notes_can_be_written_turned_and_deleted() {
    let mut p = Phone::new();
    notes(&mut p);
    p.tap(MID, 150.0);
    p.run(300.0);
    assert_eq!(
        (p.out[12] & 1, p.out[14]),
        (1, 1),
        "the writing field is up"
    );
    // Keys on the keyboard are touches outside the island.
    p.state(state::KEYBOARD, 1.0);
    p.island.touch(p.now, OUTSIDE, 0.0, 0.0);
    p.run(60_000.0);
    assert!(p.open() && p.out[12] & 1 == 1, "stays while typing");
    p.tap(369.0, 85.0);
    p.run(100.0);
    assert_eq!(p.out[12] & 1, 0, "done");

    p.tap(130.0, 282.0);
    assert_eq!(p.did(act::PAD_GO), Some((1, 0.0)));
    p.event(ev::PAD, "Second", &[1.0, 2.0]);
    p.tap(379.0, 282.0);
    assert_eq!(p.did(act::PAD_DELETE), None, "asks first");
    p.tap(379.0, 282.0);
    assert_eq!(p.did(act::PAD_DELETE), Some((1, 0.0)));
    p.event(ev::PAD, "Milk", &[0.0, 1.0]);
    p.tap(379.0, 282.0);
    p.run(3500.0);
    p.tap(379.0, 282.0);
    assert_eq!(p.did(act::PAD_DELETE), None, "too late, asks again");

    p.tap(379.0, 85.0);
    p.run(100.0);
    assert!(p.did(act::PAD_NEW).is_some());
    assert_eq!(p.out[14], 1, "a new page is ready to write on");
    p.state(state::KEYBOARD, 2.0);
    p.island.touch(p.now, OUTSIDE, 0.0, 0.0);
    p.run(600.0);
    assert!(!p.open(), "keyboard put away: outside closes again");
}

#[test]
fn websites_open_and_can_be_added() {
    let mut p = Phone::new();
    notes(&mut p);
    for i in 0..4 {
        p.event(ev::SITE, "VG\u{1f}vg.no", &[i as f64, 4.0, 20.0 + i as f64]);
    }
    p.tap(150.0, 85.0);
    p.run(100.0);
    p.tap(130.0, 282.0);
    p.run(100.0);
    p.tap(MID, 135.0);
    assert_eq!(
        p.did(act::SITE_OPEN),
        Some((3, 0.0)),
        "the fourth one, on the second sheet"
    );
    p.run(600.0);
    assert!(!p.open());

    p.tap(MID, PILL_Y);
    p.tap(MID, PILL_Y);
    p.run(900.0);
    p.tap(379.0, 85.0);
    p.run(100.0);
    assert_eq!(p.out[14], 2);
    p.event(ev::EDIT_DONE, "", &[]);
    assert!(p.did(act::SITE_ADD).is_some());
    p.event(ev::SITE, "", &[0.0, 0.0]);
    p.run(100.0);
}

#[test]
fn notes_stay_off_the_lock_screen() {
    let mut p = Phone::new();
    notes(&mut p);
    p.state(state::LOCKED, 1.0);
    p.run(600.0);
    assert!(!p.open());
    p.tap(MID, PILL_Y);
    p.tap(MID, PILL_Y);
    p.run(900.0);
    assert!(!p.open());
}

#[test]
fn the_keyboard_does_not_close_a_reply() {
    let mut p = Phone::new();
    p.set(Set::notes, 1.0);
    p.event(ev::NOTE, "Sam\u{1f}Hi", &[9.0, 0.0, 0.0, 1.0]);
    p.run(900.0);
    let y = p.height() - 40.0;
    p.tap(MID, y);
    p.run(400.0);
    p.island.touch(p.now, OUTSIDE, 0.0, 0.0);
    p.run(400.0);
    assert_eq!(p.out[12] & 1, 1);
}

/// Where the plates are, as drawn: left, top, right, bottom.
fn plates(p: &Phone) -> Vec<[f32; 4]> {
    let mut i = p.out[0] as usize;
    let mut found = vec![];
    while i < p.out.len() {
        if p.out[i] == 13 {
            found.push([1, 2, 3, 4].map(|n| f32::from_bits(p.out[i + n] as u32)));
        }
        i += match p.out[i] {
            1 | 2 => 1,
            3 | 4 | 7 => 6,
            5 | 11 => 7,
            9 | 13 => 8,
            _ => 9,
        };
    }
    found
}

fn facts(p: &mut Phone) {
    let e = |p: &mut Phone, text, nums: &[f64]| p.event(ev::INFO, text, nums);
    e(p, "Oslo", &[info::WEATHER as f64, 61.0, 4.0, 6.0, -1.0]);
    e(p, "Wi-Fi", &[info::NETWORK as f64, 2.4e6, 8e4, 1.0]);
    e(p, "", &[info::MEMORY as f64, 5.2, 7.6]);
    e(p, "07:00\u{1f}Monday", &[info::ALARM as f64, 1.0]);
}

#[test]
fn blobs_are_separate_and_never_overlap() {
    let mut p = Phone::new();
    facts(&mut p);
    p.event(ev::APPS, "", &[10.0, 11.0, 12.0]);
    p.song(1, true);
    p.event(ev::OPEN, "", &[]);
    for _ in 0..60 {
        p.now += 8.33;
        p.frame();
    }
    p.run(1500.0);
    let all = plates(&p);
    // Song, controls, shortcuts, four small ones and the notes.
    assert_eq!(all.len(), 8);
    for (i, a) in all.iter().enumerate() {
        assert!(a[0] >= 0.0 && a[2] <= 411.0 && a[1] >= 48.0);
        for b in &all[i + 1..] {
            let apart = a[2] + 7.9 <= b[0]
                || b[2] + 7.9 <= a[0]
                || a[3] + 7.9 <= b[1]
                || b[3] + 7.9 <= a[1];
            assert!(apart, "{a:?} touches {b:?}");
        }
    }
    assert_eq!(p.blobs().len(), 8, "and only they take touches");
    // A touch on one of them is no reason to close, one in between is.
    p.island.touch(p.now, OUTSIDE, MID, all[1][1] + 20.0);
    p.run(300.0);
    assert!(p.open());
    p.island.touch(p.now, OUTSIDE, MID, all[1][1] - 4.0);
    p.run(900.0);
    assert!(!p.open() && plates(&p).is_empty());
}

#[test]
fn blobs_arrive_and_leave_without_a_jump() {
    let mut p = Phone::new();
    p.song(1, true);
    p.run(800.0);
    p.event(ev::OPEN, "", &[]);
    let mut last: Option<f32> = None;
    for i in 0..240 {
        if i == 120 {
            p.event(ev::CLOSE, "", &[]);
        }
        p.now += 8.33;
        p.frame();
        // The widest plate at the top is the song.
        let top = plates(&p)
            .iter()
            .filter(|r| r[2] - r[0] > 300.0)
            .map(|r| r[1])
            .fold(f32::INFINITY, f32::min);
        if top.is_finite() {
            if let Some(last) = last {
                assert!(
                    (top - last).abs() < 6.0,
                    "from {last} to {top} on frame {i}"
                );
            }
            last = Some(top);
        }
    }
    assert!(plates(&p).is_empty(), "all of them are gone");
}

#[test]
fn a_long_stack_scrolls_and_then_closes() {
    let mut p = Phone::new();
    p.event(ev::SCREEN, "", &[411.0, 500.0, 48.0]);
    facts(&mut p);
    p.song(1, true);
    p.event(ev::OPEN, "", &[]);
    p.run(1200.0);
    let before = plates(&p)[0][1];
    p.swipe((200.0, 400.0), (200.0, 150.0));
    p.run(900.0);
    assert!(p.open(), "scrolls first");
    let lowest = p.blobs().iter().map(|b| b[3]).fold(0.0, f32::max);
    assert!(lowest <= 500.0, "the end is in view, was {lowest}");
    assert!(p.blobs()[0][1] < before - 40.0);
    p.swipe((200.0, 400.0), (200.0, 200.0));
    p.run(900.0);
    assert!(!p.open(), "at the end it closes");
}

#[test]
fn blur_follows_the_blobs_and_turns_off_with_android() {
    let mut p = Phone::new();
    let blurred = |p: &Phone| {
        let (mut i, mut n) = (HEADER, 0);
        while i < p.out[0] as usize {
            i += match p.out[i] {
                20 | 21 => 3 + p.out[i + 2] as usize,
                22 => 4,
                23 => {
                    n += 1;
                    12
                }
                _ => 5,
            };
        }
        n
    };
    let tint = |p: &Phone| {
        let i = (p.out[0] as usize..p.out.len())
            .find(|&i| p.out[i] == 13)
            .unwrap();
        (p.out[i + 6] as u32) >> 24
    };
    p.set(Set::glass_pill, 1.0);
    p.run(500.0);
    assert_eq!(blurred(&p), 0);
    let dark = tint(&p);
    p.set(Set::glass_pill, 0.0);
    p.state(state::BLUR, 1.0);
    p.run(500.0);
    assert_eq!(blurred(&p), 0, "black");
    p.set(Set::glass_pill, 1.0);
    p.run(500.0);
    assert_eq!(blurred(&p), 1, "the pill");
    assert!(tint(&p) < dark, "without blur it has to be darker to read");
    p.event(ev::OPEN, "", &[]);
    p.run(900.0);
    assert_eq!(blurred(&p), p.blobs().len());
    p.set(Set::style, 1.0);
    p.run(300.0);
    assert_eq!(blurred(&p), 0, "black needs none");
    // The windows are made while a tap waits for a second one, with the same numbers the blobs get afterwards.
    p.set(Set::style, 0.0);
    p.event(ev::CLOSE, "", &[]);
    p.run(1000.0);
    let blurs = |p: &Phone| {
        let (mut i, mut all) = (HEADER, vec![]);
        while i < p.out[0] as usize {
            i += match p.out[i] {
                20 | 21 => 3 + p.out[i + 2] as usize,
                22 => 4,
                23 => {
                    all.push((p.out[i + 1], p.out[i + 6..i + 10].to_vec()));
                    12
                }
                _ => 5,
            };
        }
        all.retain(|b| b.0 > 10);
        all
    };
    p.island.touch(p.now, DOWN, MID, PILL_Y);
    p.frame();
    assert!(blurs(&p).is_empty(), "could still be a swipe");
    p.island.touch(p.now, UP, MID, PILL_Y);
    p.frame();
    let early = blurs(&p);
    assert!(early.len() > 1 && f32::from_bits(p.out[7] as u32) > 200.0);
    p.run(1500.0);
    assert!(p.open());
    assert_eq!(blurs(&p), early, "no window has to change");
}

#[test]
fn lyrics_follow_the_song() {
    let mut p = Phone::new();
    p.set(Set::wavy, 0.0);
    p.set(Set::equalizer, 0.0);
    p.song(1, true);
    p.event(ev::OPEN, "", &[]);
    p.run(900.0);
    let tall = p.height();
    p.event(
        ev::LYRICS,
        "[ar:Nobody]\n[01:10.00]third\n[00:10.00][01:05.5] first\nno time\n[00:62.00]second",
        &[1.0],
    );
    p.run(900.0);
    assert!(p.height() > tall + 20.0, "makes room for a line");
    let lines = maze_core::model::lyrics("[00:62.00]b\n[x]c\n[00:01.5] a");
    assert_eq!(lines, [(1500.0, "a".into()), (62_000.0, "b".into())]);
    // The song was at 60 s: a new line at 62, 65.5 and 70.
    let before = p.frames;
    p.run(12_000.0);
    let drawn = p.frames - before;
    assert!((14..=160).contains(&drawn), "{drawn}");
}

#[test]
fn the_charge_limit_speaks_up_once() {
    let mut p = Phone::new();
    p.set(Set::charge_limit, 80.0);
    p.state(state::CHARGING, 1.0);
    p.state(state::BATTERY, 79.0);
    p.did(0);
    p.state(state::BATTERY, 80.0);
    assert!(p.did(act::HAPTIC).is_some());
    p.state(state::BATTERY, 81.0);
    assert!(p.did(act::HAPTIC).is_none());
}

#[test]
fn numbers_are_only_counted_while_someone_looks() {
    let mut p = Phone::new();
    p.event(ev::OPEN, "", &[]);
    assert_eq!(p.did(act::WATCH), Some((1, 0.0)));
    p.event(ev::CLOSE, "", &[]);
    assert_eq!(p.did(act::WATCH), Some((0, 0.0)));
}

#[test]
fn the_side_bar_opens_presses_and_sleeps() {
    let mut b = Bar::new();
    let mut actions = vec![];
    let mut now = 1000.0;
    let mut run = |b: &mut Bar, ms: f64, actions: &mut Vec<_>| {
        let (end, mut frames) = (now + ms, 0);
        let mut out = vec![];
        while now < end {
            out = b.frame(now).to_vec();
            check(&out, actions);
            frames += 1;
            now += match out[2] {
                -1 => end - now,
                0 => 8.33,
                n => (n as f64).min(end - now),
            };
        }
        (out, frames)
    };
    let f = |out: &[i32], i: usize| f32::from_bits(out[i] as u32);
    b.event(1000.0, ev::SCREEN, "", &[411.0, 915.0, 48.0]);
    b.event(1000.0, ev::APPS, "", &[1.0, 2.0, 3.0]);
    let (out, _) = run(&mut b, 1000.0, &mut actions);
    assert!(f(&out, 18) - f(&out, 16) <= 24.0, "closed: a sliver");
    let y = f(&out, 17) + 30.0;
    let (_, frames) = run(&mut b, 3_600_000.0, &mut actions);
    assert!(frames <= 2, "sleeps");
    run(&mut b, 1.0, &mut actions);
    b.touch(0.0, DOWN, 405.0, y);
    b.touch(0.0, UP, 405.0, y);
    let (out, _) = run(&mut b, 1000.0, &mut actions);
    assert_eq!(out[12] & 2, 2, "open");
    let (l, t, r, bottom) = (f(&out, 3), f(&out, 4), f(&out, 5), f(&out, 6));
    assert!(l > 280.0 && r < 411.0 && t > 40.0 && bottom < 900.0);
    actions.clear();
    b.touch(0.0, DOWN, r - 28.0, t + 28.0);
    b.touch(0.0, UP, r - 28.0, t + 28.0);
    run(&mut b, 100.0, &mut actions);
    assert!(actions.contains(&(act::TORCH, 0, 1.0)));
    b.touch(0.0, OUTSIDE, 0.0, 0.0);
    let (out, _) = run(&mut b, 1000.0, &mut actions);
    assert_eq!(out[12] & 2, 0);
    // Random touches and odd sizes.
    for i in 0..4000u32 {
        let v = i.wrapping_mul(2654435761) >> 7;
        b.event(0.0, ev::SCREEN, "", &[(v % 900) as f64, (v % 1300) as f64]);
        b.event(0.0, ev::SETTING, "", &[(v % 60) as f64, (v % 100) as f64]);
        b.touch(0.0, (v % 5) as i32, (v % 411) as f32, (v % 915) as f32);
        run(&mut b, 30.0, &mut actions);
    }
}

/// Thirty thousand random events and touches, including nonsense values.
#[test]
fn survives_random_input() {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let words = [
        "",
        "Timer",
        "\u{1f}\u{1f}\u{1f}\u{1f}",
        "Ærlig talt 😀\u{1f}日本語\nto linjer\u{1f}Svar\u{1f}OK",
        "a\u{1f}b\u{1f}c\u{1f}d\u{1f}e\u{1f}f",
    ];
    let odd = [f64::NAN, f64::INFINITY, -1.0, 1e300, -1e300];
    let mut p = Phone::new();
    for _ in 0..30_000 {
        match rnd(4) {
            0 | 1 => {
                let kind = rnd(21) as i32;
                let nums: Vec<f64> = (0..rnd(12))
                    .map(|i| match rnd(12) {
                        0 => odd[rnd(5) as usize],
                        _ if i == 0 => rnd(8) as f64,
                        _ => rnd(100_000) as f64 / [1.0, 100.0, 100_000.0][rnd(3) as usize],
                    })
                    .collect();
                if kind != ev::SETTING || rnd(10) == 0 {
                    p.event(kind, words[rnd(5) as usize], &nums);
                }
            }
            2 => {
                let (x, y) = (rnd(420) as f32, rnd(900) as f32);
                p.island.touch(p.now, rnd(6) as i32, x, y);
            }
            _ => p.run(rnd(300) as f64),
        }
        if rnd(50) == 0 {
            p.state(state::SCREEN_ON, 1.0);
        }
    }
}

#[test]
fn settings_table_is_sound() {
    let schema = maze_core::settings::schema();
    assert_eq!(schema.lines().count(), SPECS.len());
    let mut keys: Vec<_> = SPECS.iter().map(|s| s.key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), SPECS.len());
}

/// Opens with one touch that goes down, wanders to the side and comes up again.
fn opens_after(p: &mut Phone, x: f32, y: f32, wander: (f32, f32), ms: f64) -> bool {
    p.island.touch(p.now, DOWN, x, y);
    p.run(ms / 2.0);
    p.island.touch(p.now, MOVE, x + wander.0, y + wander.1);
    p.run(ms / 2.0);
    p.island.touch(p.now, UP, x + wander.0, y + wander.1);
    p.run(190.0);
    let open = p.open();
    p.event(ev::CLOSE, "", &[]);
    p.run(1000.0);
    open
}

#[test]
fn the_closed_island_is_easy_to_hit() {
    for hole in [false, true] {
        for song in [false, true] {
            let mut p = Phone::new();
            p.set(Set::closed, hole as u8 as f64);
            if song {
                p.song(1, true);
            }
            p.run(1000.0);
            let [l, t, r, b] = p.blobs()[0];
            assert!(r - l >= 119.0 && r - l < 200.0 && t == 0.0 && (42.0..=60.0).contains(&b));
            let window = f32::from_bits(p.out[7] as u32);
            assert!(window >= b, "all of it is in the window");
            for (x, y) in [(MID, 2.0), (MID - 55.0, 20.0), (MID + 55.0, 40.0)] {
                assert!(x > l && x < r && y < b);
                assert!(opens_after(&mut p, x, y, (0.0, 0.0), 60.0), "a tap");
                assert!(
                    opens_after(&mut p, x, y, (13.0, 6.0), 90.0),
                    "a rolling thumb"
                );
                assert!(opens_after(&mut p, x, y, (-3.0, -12.0), 90.0), "upwards");
                assert!(opens_after(&mut p, x, y, (2.0, 2.0), 380.0), "a slow one");
                assert!(opens_after(&mut p, x, y, (4.0, 25.0), 120.0), "a pull");
            }
        }
    }
}

#[test]
fn it_answers_a_finger_at_once() {
    let mut p = Phone::new();
    p.run(500.0);
    let before = p.out.clone();
    p.island.touch(p.now, DOWN, MID, PILL_Y);
    p.run(30.0);
    assert_ne!(before, p.out, "swells");
    p.island.touch(p.now, UP, MID, PILL_Y);
    p.run(5.0);
    assert!(p.did(act::HAPTIC).is_some(), "and ticks before it opens");
}

#[test]
fn the_camera_closes_it_again_but_not_by_accident() {
    let mut p = Phone::new();
    p.tap(MID, PILL_Y);
    p.run(200.0);
    assert!(p.open());
    p.tap(MID, PILL_Y);
    p.run(200.0);
    assert!(p.open(), "an impatient second tap");
    p.run(600.0);
    p.tap(MID, PILL_Y);
    p.run(900.0);
    assert!(!p.open());
}

#[test]
fn around_the_camera_it_is_black() {
    let mut p = Phone::new();
    p.state(state::BLUR, 1.0);
    p.song(1, true);
    p.run(1000.0);
    assert!(plates(&p).is_empty(), "no acrylic when closed");
    p.event(ev::OPEN, "", &[]);
    p.run(1000.0);
    assert_eq!(plates(&p).len(), p.blobs().len(), "only the blobs");
    p.event(ev::CLOSE, "", &[]);
    p.set(Set::glass_pill, 1.0);
    p.run(1000.0);
    assert_eq!(plates(&p).len(), 1, "unless asked for");
}

#[test]
fn every_player_and_the_notes_come_before_the_facts() {
    let mut p = Phone::new();
    facts(&mut p);
    for key in 1..=3 {
        p.song(key, key == 1);
    }
    p.event(ev::OPEN, "", &[]);
    p.run(1200.0);
    let all = p.blobs();
    // Three players, controls, notes, four facts.
    assert_eq!(all.len(), 9);
    assert!(all[..5].iter().all(|b| b[2] - b[0] > 300.0));
    assert!(all[5..].iter().all(|b| b[2] - b[0] < 220.0));
}

#[test]
fn blobs_keep_the_order_someone_chose() {
    let mut p = Phone::new();
    facts(&mut p);
    p.song(1, true);
    p.event(ev::OPEN, "", &[]);
    p.run(1200.0);
    let height = |b: &[f32; 4]| (b[3] - b[1]).round();
    let before: Vec<f32> = p.blobs().iter().map(height).collect();
    // Song, controls, notes, two rows of facts.
    assert_eq!(before.len(), 7);
    // While it's open: notes and one small one first, then the rest as it was. Nonsense and repeats don't matter.
    p.event(ev::ORDER, "", &[4.0, 7.0, 99.0, 4.0, -3.0, 2.0]);
    p.run(1200.0);
    let mut after = p.blobs();
    after.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(after.len(), before.len());
    assert_eq!(height(&after[0]), before[2], "the notes");
    assert!(
        height(&after[1]) == 62.0 && after[1][2] - after[1][0] > 300.0,
        "a small one alone takes the whole width"
    );
    assert_eq!(height(&after[2]), before[1], "the controls");
    assert_eq!(height(&after[3]), before[0], "the song");
    p.event(ev::ORDER, "", &[]);
    p.run(1200.0);
    let mut back = p.blobs();
    back.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(back.iter().map(height).collect::<Vec<_>>(), before);
}

#[test]
fn it_never_opens_empty() {
    let mut p = Phone::new();
    for off in [Set::controls, Set::shortcuts, Set::notebook, Set::weather] {
        p.set(off, 0.0);
    }
    p.event(ev::OPEN, "", &[]);
    p.run(800.0);
    assert_eq!(p.blobs().len(), 1);
}
