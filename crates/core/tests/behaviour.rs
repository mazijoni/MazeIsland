use maze_core::Island;
use maze_core::model::{act, ev, state};
use maze_core::settings::{SPECS, Set};
use maze_core::touch::{CANCEL, DOWN, MOVE, OUTSIDE, UP};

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
        p.event(ev::SCREEN, "", &[411.0]);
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
    let mut i = 16;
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
    let controls_y = 8.0 + 32.0 + 10.0 + 130.0;
    p.tap(MID, controls_y);
    assert_eq!(p.did(act::MEDIA_TOGGLE), Some((7, 0.0)));
    p.tap(MID + 76.0, controls_y);
    assert_eq!(p.did(act::MEDIA_NEXT), Some((7, 0.0)));
    let bar_y = 8.0 + 32.0 + 10.0 + 80.0;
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
    p.island.touch(p.now, DOWN, 40.0, 60.0);
    p.run(400.0);
    p.island.touch(p.now, MOVE, 40.0, 62.0);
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
    let y = p.height() - 40.0;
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
    p.swipe((MID, 70.0), (MID + 120.0, 72.0));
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
    p.swipe((60.0, 72.0), (101.0, 72.0));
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
    p.tap(MID, 8.0 + 32.0 + 10.0 + 130.0);
    assert_eq!(
        p.did(act::MEDIA_TOGGLE),
        Some((1, 0.0)),
        "the bubble was the song"
    );
}

#[test]
fn repeated_content_is_not_redrawn_and_strings_are_sent_once() {
    let mut p = Phone::new();
    p.song(1, false);
    p.event(ev::OPEN, "", &[]);
    p.run(1000.0);
    p.frame();
    assert_eq!(p.out[12] & 4, 0, "nothing changed");
    assert_eq!(p.out[0], 16, "no strings or icons sent again");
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
    assert!((44.0..60.0).contains(&(r - l)), "still easy to hit");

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
    p.tap(MID, 8.0 + 32.0 + 10.0 + 130.0);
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

#[test]
fn the_album_picture_fades_out_at_the_camera() {
    let mut p = Phone::new();
    p.set(Set::offset_x, 30.0);
    p.song(1, true);
    p.event(ev::OPEN, "", &[]);
    p.run(1200.0);
    // Glow: x y radius_x radius_y core alpha, right after the picture and its dimming.
    let glow = |p: &Phone| {
        (p.out[0] as usize..p.out.len() - 6).find(|&i| {
            p.out[i] == 11
                && f32::from_bits(p.out[i + 5] as u32) == 0.22
                && f32::from_bits(p.out[i + 1] as u32) == MID + 30.0
        })
    };
    let at = glow(&p).expect("a fade centred on the camera");
    let [y, ry, core] = [2, 4, 5].map(|n| f32::from_bits(p.out[at + n] as u32));
    assert_eq!(y, PILL_Y);
    assert!(ry * core >= 13.0, "solid black past the edge of the hole");
    p.set(Set::backdrop, 0.0);
    p.run(500.0);
    assert!(glow(&p).is_none(), "nothing to blend on plain black");
}

fn wave_height(p: &Phone) -> f32 {
    // Found by its fixed wave length.
    let i = (p.out[0] as usize..p.out.len() - 8)
        .find(|&i| p.out[i] == 12 && f32::from_bits(p.out[i + 5] as u32) == 30.0)
        .expect("a wave");
    f32::from_bits(p.out[i + 4] as u32)
}

#[test]
fn pausing_goes_back_to_the_pinhole_at_once() {
    let mut p = Phone::new();
    p.set(Set::closed, 1.0);
    p.run(600.0);
    let closed = p.area();
    p.song(1, true);
    p.run(1000.0);
    assert_ne!(p.area(), closed);
    p.song(1, false);
    p.run(400.0);
    assert_ne!(p.area(), closed, "not between two songs");
    p.run(1300.0);
    assert_eq!(p.area(), closed);

    p.tap(MID, PILL_Y);
    p.run(700.0);
    let pause_y = 8.0 + 32.0 + 10.0 + 130.0;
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
    p.run(600.0);
    assert_eq!(p.area(), closed);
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

/// Opens the notes tab. Row of tabs at y 67, writing area below, footer at 266.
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
    p.tap(369.0, 67.0);
    p.run(100.0);
    assert_eq!(p.out[12] & 1, 0, "done");

    p.tap(130.0, 266.0);
    assert_eq!(p.did(act::PAD_GO), Some((1, 0.0)));
    p.event(ev::PAD, "Second", &[1.0, 2.0]);
    p.tap(379.0, 266.0);
    assert_eq!(p.did(act::PAD_DELETE), None, "asks first");
    p.tap(379.0, 266.0);
    assert_eq!(p.did(act::PAD_DELETE), Some((1, 0.0)));
    p.event(ev::PAD, "Milk", &[0.0, 1.0]);
    p.tap(379.0, 266.0);
    p.run(3500.0);
    p.tap(379.0, 266.0);
    assert_eq!(p.did(act::PAD_DELETE), None, "too late, asks again");

    p.tap(379.0, 67.0);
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
    p.tap(150.0, 67.0);
    p.run(100.0);
    p.tap(130.0, 266.0);
    p.run(100.0);
    p.tap(MID, 110.0);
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
    p.tap(379.0, 67.0);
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

/// Where a text is on screen right now, moves included, and None when it isn't drawn.
fn text_x(p: &Phone, slot: i32) -> Option<f32> {
    let f = |i: usize| f32::from_bits(p.out[i] as u32);
    let (mut i, mut at, mut stack) = (p.out[0] as usize, 0.0, vec![]);
    while i < p.out.len() {
        i += match p.out[i] {
            1 => {
                stack.push(at);
                1
            }
            2 => {
                at = stack.pop().unwrap();
                1
            }
            3 => 6,
            4 => {
                at += f(i + 1);
                6
            }
            5 => 7,
            6 => 9,
            7 => 6,
            8 => {
                if p.out[i + 1] == slot {
                    return Some(f(i + 2) + at);
                }
                9
            }
            9 => 8,
            10 => 9,
            11 => 7,
            12 => 9,
            other => panic!("op {other}"),
        };
    }
    None
}

/// The slot a string was sent in. Runs until it appears.
fn slot_of(p: &mut Phone, text: &str) -> i32 {
    let wanted: Vec<i32> = text.encode_utf16().map(i32::from).collect();
    for _ in 0..100 {
        let mut i = 16;
        while i < p.out[0] as usize {
            i += match p.out[i] {
                20 if p.out[i + 3..i + 3 + p.out[i + 2] as usize] == wanted => return p.out[i + 1],
                20 | 21 => 3 + p.out[i + 2] as usize,
                _ => 4,
            };
        }
        p.now += 8.33;
        p.frame();
    }
    panic!("{text} never appeared");
}

#[test]
fn pages_follow_the_finger_without_a_single_jump() {
    let mut p = Phone::new();
    p.event(
        ev::MEDIA,
        "Night Drive\u{1f}Neon",
        &[1.0, 1.0, 2.0, 3.0, 0.0, 1.0, 0.0, 1.0, 9e4, 1.0],
    );
    p.event(ev::OPEN, "", &[]);
    let title = slot_of(&mut p, "Night Drive");
    p.run(1500.0);
    let home = text_x(&p, title).unwrap();

    // Slanted on purpose, at 120 Hz.
    p.island.touch(p.now, DOWN, 300.0, 100.0);
    let mut last = home;
    let mut finger = 300.0;
    for i in 0..30 {
        p.now += 8.33;
        finger -= 5.0;
        p.island.touch(p.now, MOVE, finger, 100.0 + i as f32 * 4.6);
        p.frame();
        let x = text_x(&p, title).unwrap();
        assert!(
            (last - x).abs() <= 5.5,
            "jumped from {last} to {x} on step {i}"
        );
        assert!(x <= last, "went backwards");
        last = x;
    }
    assert!(
        (home - last - 141.0).abs() < 8.0,
        "stays under the finger, moved {}",
        home - last
    );
    p.island.touch(p.now, UP, finger, 238.0);
    let mut frames = 0;
    loop {
        p.now += 8.33;
        p.frame();
        let Some(x) = text_x(&p, title) else { break };
        assert!(
            x <= last + 0.01 && last - x < 14.0,
            "jumped from {last} to {x} after letting go"
        );
        last = x;
        frames += 1;
        assert!(frames < 200);
    }
    assert!(home - last > 350.0, "left through the side");
    p.run(500.0);

    // Back again, and a small pull that isn't enough.
    p.swipe((100.0, 125.0), (300.0, 125.0));
    p.run(900.0);
    assert_eq!(text_x(&p, title), Some(home));
    p.swipe((300.0, 100.0), (285.0, 100.0));
    p.run(900.0);
    assert_eq!(text_x(&p, title), Some(home), "comes back");
    // First page: gives a little, then returns.
    p.island.touch(p.now, DOWN, 100.0, 60.0);
    p.run(20.0);
    p.island.touch(p.now, MOVE, 120.0, 60.0);
    p.island.touch(p.now, MOVE, 380.0, 60.0);
    p.frame();
    let pulled = text_x(&p, title).unwrap() - home;
    assert!((20.0..120.0).contains(&pulled), "pulled {pulled}");
    p.island.touch(p.now, UP, 380.0, 60.0);
    p.run(900.0);
    assert_eq!(text_x(&p, title), Some(home));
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
                let kind = rnd(18) as i32;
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
                let (x, y) = (rnd(420) as f32, rnd(300) as f32);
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
