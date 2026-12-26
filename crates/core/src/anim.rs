//! Springs and fades. Everything settles to an exact value, so the engine can tell when to stop drawing.

#[derive(Clone, Copy, Debug)]
pub struct Tune {
    stiffness: f32,
    damping: f32,
}

impl Tune {
    /// `response` is roughly how long one swing takes in seconds; `damping` of 1 means no overshoot.
    pub fn new(response: f32, damping: f32) -> Self {
        let omega = std::f32::consts::TAU / response;
        Tune {
            stiffness: omega * omega,
            damping: 2.0 * damping * omega,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
}

impl Spring {
    pub fn at(value: f32) -> Self {
        Spring {
            value,
            target: value,
            velocity: 0.0,
        }
    }

    pub fn snap(&mut self, value: f32) {
        *self = Spring::at(value);
    }

    /// Lets go of something at `value` that's moving at `velocity` per second.
    pub fn release(&mut self, value: f32, velocity: f32) {
        self.value = value;
        self.velocity = velocity;
    }

    pub fn moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }

    /// Fixed 4 ms substeps keep it stable on any refresh rate.
    pub fn step(&mut self, dt: f32, tune: Tune) {
        if !self.moving() {
            return;
        }
        let steps = (dt / 0.004).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as u32 {
            let pull = (self.target - self.value) * tune.stiffness;
            self.velocity = (self.velocity + pull * h) / (1.0 + tune.damping * h);
            self.value += self.velocity * h;
        }
        if (self.target - self.value).abs() < 0.05 && self.velocity.abs() < 1.5 {
            self.snap(self.target);
        }
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn unlerp(a: f32, b: f32, v: f32) -> f32 {
    ((v - a) / (b - a)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_exactly_at_every_frame_rate() {
        for fps in [30.0, 60.0, 90.0, 120.0, 240.0] {
            let mut s = Spring::at(100.0);
            s.target = 380.0;
            let mut frames = 0;
            while s.moving() {
                s.step(1.0 / fps, Tune::new(0.4, 0.8));
                frames += 1;
                assert!(s.value.is_finite() && s.value < 440.0);
                assert!(frames < 2 * fps as u32, "never settled at {fps} fps");
            }
            assert_eq!(s.value, 380.0);
        }
    }
}
