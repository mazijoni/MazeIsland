//! Prints display lists for a set of scenes as JSON, for `tools/preview.py`. `-- bench` times the engine instead.
use maze_core::Island;
use maze_core::model::{ev, state};
use std::time::Instant;

struct Rig {
    i: Island,
    now: f64,
    prep: Vec<i32>,
}

impl Rig {
    fn new() -> Self {
        let mut r = Rig {
            i: Island::new(),
            now: 1000.0,
            prep: vec![],
        };
        r.ev(ev::SCREEN, "", &[411.0, 915.0, 48.0]);
        r.ev(ev::STATE, "", &[state::BLUR as f64, 1.]);
        r.ev(ev::CLOCK, "21:47", &[]);
        r.ev(ev::APPS, "", &[10., 11., 12., 13., 14., 15., 16.]);
        for (k, v) in [
            (state::BATTERY, 82.0),
            (state::BRIGHTNESS, 0.6),
            (state::VOLUME, 0.35),
        ] {
            r.ev(ev::STATE, "", &[k as f64, v]);
        }
        r
    }
    fn ev(&mut self, kind: i32, text: &str, nums: &[f64]) {
        self.i.event(self.now, kind, text, nums);
        self.step(0.0);
    }
    fn step(&mut self, ms: f64) {
        self.now += ms;
        let out = self.i.frame(self.now);
        self.prep
            .extend_from_slice(&out[maze_core::list::HEADER..out[0] as usize]);
    }
    fn run(&mut self, ms: f64) {
        for _ in 0..(ms / 8.0) as i32 {
            self.step(8.0);
        }
    }
    fn song(&mut self, playing: bool) {
        self.ev(
            ev::MEDIA,
            "Night Drive\u{1f}Neon Harbor",
            &[
                1.,
                10.,
                2.,
                3.,
                0xFFFF9C5Bu32 as f64,
                playing as u8 as f64,
                83e3,
                1.,
                214e3,
                1.,
            ],
        );
    }
    fn timer(&mut self) {
        self.ev(
            ev::ACTIVITY,
            "Pasta\u{1f}Timer\u{1f}Pause\u{1f}Add 1 min",
            &[2., 0., 0., 0., 600e3, 1., -1.],
        );
        self.ev(
            ev::ACTIVITY,
            "Pasta\u{1f}Timer\u{1f}Pause\u{1f}Add 1 min",
            &[2., 0., 0., 0., 272e3, 1., -1.],
        );
    }
    fn call(&mut self, kind: f64) {
        self.ev(
            ev::ACTIVITY,
            "Alex Hansen\u{1f}Mobile\u{1f}Decline\u{1f}Answer",
            &[
                3.,
                kind,
                11.,
                0.,
                if kind == 3. { -1. } else { 65e3 },
                1.,
                -1.,
            ],
        );
    }
    fn shot(&self, name: &str) {
        let out = self.i.last_frame();
        println!(
            "{{\"name\":{name:?},\"prep\":{:?},\"draw\":{:?}}}",
            self.prep,
            &out[out[0] as usize..]
        );
    }
}

fn scene(name: &str, setup: impl Fn(&mut Rig)) {
    let mut r = Rig::new();
    setup(&mut r);
    r.shot(name);
}

fn facts(r: &mut Rig) {
    r.ev(ev::INFO, "Oslo", &[0., 2., 4., 6., -1.]);
    r.ev(ev::INFO, "Wi-Fi", &[1., 2.4e6, 8e4, 1.]);
    r.ev(ev::INFO, "", &[2., 5.2, 7.6]);
    r.ev(ev::INFO, "07:00\u{1f}Monday", &[3., 1.]);
    r.ev(
        ev::PAD,
        "Airship ideas\nPropellers on both sides so it turns right too",
        &[0., 3.],
    );
}

fn bench() {
    let mut r = Rig::new();
    r.song(true);
    r.timer();
    let mut worst = 0u128;
    let start = Instant::now();
    let n = 200_000;
    for i in 0..n {
        if i % 120 == 0 {
            r.i.event(
                r.now,
                if i % 240 == 0 { ev::OPEN } else { ev::CLOSE },
                "",
                &[],
            );
        }
        r.now += 8.33;
        let t = Instant::now();
        r.i.frame(r.now);
        worst = worst.max(t.elapsed().as_nanos());
    }
    println!(
        "{n} animated frames, {:.2} us each on average",
        start.elapsed().as_secs_f64() * 1e6 / n as f64
    );
}

fn main() {
    if std::env::args().any(|a| a == "bench") {
        return bench();
    }
    scene("idle", |r| r.run(500.));
    scene("pinhole", |r| {
        r.ev(
            ev::SETTING,
            "",
            &[maze_core::settings::Set::blend as usize as f64, 1.],
        );
        let closed = maze_core::settings::Set::closed as usize as f64;
        r.ev(ev::SETTING, "", &[closed, 1.]);
        r.run(800.)
    });
    for (name, ms, saver) in [
        ("low battery 250 ms", 250., 0.),
        ("low battery", 1800., 0.),
        ("low, saver on", 1800., 1.),
    ] {
        scene(name, move |r| {
            r.ev(ev::STATE, "", &[state::SAVER as f64, saver]);
            r.ev(ev::STATE, "", &[state::TIME_LEFT as f64, 80.]);
            r.ev(ev::ALERT, "", &[1., if saver > 0. { 10. } else { 20. }]);
            r.run(ms)
        });
    }
    scene("gray apps", |r| {
        r.ev(
            ev::SETTING,
            "",
            &[maze_core::settings::Set::gray_apps as usize as f64, 1.],
        );
        r.ev(ev::OPEN, "", &[]);
        r.run(900.)
    });
    scene("music", |r| {
        r.song(true);
        r.run(700.)
    });
    scene("timer and music", |r| {
        r.song(true);
        r.timer();
        r.run(900.)
    });
    scene("torch", |r| {
        r.ev(ev::STATE, "", &[2., 0.6]);
        r.ev(ev::STATE, "", &[3., 1.]);
        r.run(700.)
    });
    scene("charging", |r| {
        r.ev(ev::ALERT, "Charging", &[0., 82.]);
        r.run(700.)
    });
    scene("headphones", |r| {
        r.ev(ev::ALERT, "Pixel Buds Pro", &[4., 0.]);
        r.run(700.)
    });
    for ms in [50., 100., 170.] {
        scene(&format!("opening {ms} ms"), move |r| {
            facts(r);
            r.song(true);
            r.run(700.);
            r.ev(ev::OPEN, "", &[]);
            r.run(ms)
        });
    }
    scene("open with music", |r| {
        facts(r);
        r.song(true);
        r.run(700.);
        r.ev(ev::OPEN, "", &[]);
        r.run(900.)
    });
    scene("open, lyrics, timer", |r| {
        facts(r);
        r.song(true);
        r.timer();
        r.ev(ev::LYRICS, "[01:20]These are the words right now", &[1.]);
        r.ev(ev::STATE, "", &[2., 0.6]);
        r.ev(ev::STATE, "", &[3., 1.]);
        r.ev(ev::OPEN, "", &[]);
        r.run(1300.)
    });
    scene("nothing going on", |r| {
        facts(r);
        r.ev(ev::STATE, "", &[state::CHARGING as f64, 1.]);
        r.ev(ev::INFO, "", &[4., 18.4, 31., 52.]);
        r.ev(ev::OPEN, "", &[]);
        r.run(1300.)
    });
    scene("incoming call", |r| {
        r.call(3.);
        r.run(900.)
    });
    let note = "Sam\u{1f}Are you on tonight? We finally got the airship to fly, but it only turns left 😅\u{1f}Mark as read";
    scene("message", move |r| {
        r.ev(ev::NOTE, note, &[4., 12., 0xFF6FB1FFu32 as f64, 1., 1.]);
        r.run(900.)
    });
    scene("replying", move |r| {
        r.ev(ev::NOTE, note, &[4., 12., 0xFF6FB1FFu32 as f64, 1., 1.]);
        r.run(900.);
        let y = f32::from_bits(r.i.last_frame()[6] as u32) - 40.;
        r.i.touch(r.now, 0, 90., y);
        r.i.touch(r.now, 1, 90., y);
        r.run(900.)
    });
    scene("corner camera", |r| {
        r.ev(ev::SETTING, "", &[0., -150.]);
        r.song(true);
        r.ev(ev::OPEN, "", &[]);
        r.run(1200.)
    });
}
