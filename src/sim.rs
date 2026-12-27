//! What moves: rings, hits in flight, skull, torn moments. The numbers are the ones of the wallpaper (ReactiveWallpaper.qml, RingClock.qml).
use crate::{audio::{BANDS, Hit}, rng::Rng, settings::{Ear, Settings}};

pub const HUB: [f32; 2] = [830.0, 620.0];

pub struct Sim {
    pub rng: Rng,
    pub time: f32,
    pub beat: f32, pub level: f32, pub mid: f32, pub high: f32, pub sound: f32, pub shown: [f32; BANDS],
    pub punch: f32, pub mid_tick: f32, pub high_tick: f32, pub tick_seed: f32, pub flow: f32,
    pub age: [f32; 3], pub force: [f32; 3], pub seed_hit: f32, pub seed_old: f32,
    pub turn: [f32; 4], push: f32, notch: f32, pub slip: [f32; 4],
    pub glitch: f32, pub glitch_seed: f32, glitch_left: f32, glitch_all: f32, glitch_power: f32, glitch_clock: f32,
    pub words: f32, words_left: i32, words_all: i32,
    pub skull: f32, pub skull_seed: f32, pub skull_turn: f32, pub skull_box: [f32; 4], skull_left: i32, skull_all: i32, skull_from: f32, skull_to: f32, skull_clock: f32, skull_ago: f32,
    pub roll: f32, pub fold: f32, pub hue: f32, pub shake: [f32; 2],
    pub glow: f32, pub shift: [f32; 2], pub mouse: [f32; 2],
    pub hits: [u32; 3], pub drops: u32,
}

fn ease(now: &mut f32, to: f32, k: f32) { *now += (to - *now) * k }
fn mean(v: &[f32]) -> f32 { v.iter().sum::<f32>() / v.len() as f32 }

impl Sim {
    pub fn new(rng: Rng) -> Self {
        Self {
            rng, time: 0.0, beat: 0.0, level: 0.0, mid: 0.0, high: 0.0, sound: 0.0, shown: [0.0; BANDS], punch: 0.0, mid_tick: 0.0, high_tick: 0.0, tick_seed: 0.0, flow: 0.0,
            age: [1.0; 3], force: [0.0; 3], seed_hit: 0.0, seed_old: 0.0, turn: [20.0, -40.0, 75.0, 10.0], push: 0.0, notch: 0.0, slip: [0.0; 4],
            glitch: 0.0, glitch_seed: 0.0, glitch_left: 0.0, glitch_all: 1.0, glitch_power: 0.0, glitch_clock: 0.0, words: 0.0, words_left: 0, words_all: 1,
            skull: 0.0, skull_seed: 0.0, skull_turn: 3.0, skull_box: [0.5, 0.48, 0.9, 0.0], skull_left: 0, skull_all: 22, skull_from: 0.0, skull_to: 7.0, skull_clock: 0.0, skull_ago: 99.0,
            roll: 0.0, fold: 0.0, hue: 0.0, shake: [0.0; 2], glow: 0.0, shift: [0.0; 2], mouse: [0.5; 2], hits: [0; 3], drops: 0,
        }
    }
    pub fn hear(&self, e: Ear) -> f32 {
        let wave = |secs: f32| (self.time * std::f32::consts::TAU / secs).sin();
        match e {
            Ear::Bass => self.beat, Ear::Mids => self.mid, Ear::Highs => self.high, Ear::Loudness => self.level, Ear::Hit => self.punch, Ear::Tick => self.mid_tick,
            Ear::Slow => wave(8.0), Ear::Drift => wave(40.0) * 0.6 + wave(17.3) * 0.4,
        }
    }
    pub fn bass_hit(&mut self, power: f32, s: &Settings) {
        // the oldest of the three makes room
        self.age = [0.0, self.age[0], self.age[1]]; self.force = [power, self.force[0], self.force[1]];
        self.seed_old = self.seed_hit; self.seed_hit = self.rng.f() * 10.0;
        self.punch = self.punch.max(power); self.push = (self.push + power).min(1.3);
        if self.rng.f() < s.glitch_hit { self.tear(0.9, s.glitch_len) }
    }
    pub fn tear(&mut self, power: f32, steps: f32) {
        if self.words_left > 0 || (self.glitch_left > 0.0 && power <= self.glitch_power) { return }
        (self.glitch_power, self.glitch_left, self.glitch_all, self.glitch_clock) = (power, steps, steps.max(1.0), 1.0);
    }
    pub fn say(&mut self, steps: i32) { self.words_left = steps; self.words_all = steps; self.glitch_left = 0.0; self.glitch_clock = 1.0 }
    pub fn quiet_words(&mut self) { self.words_left = self.words_left.min(11) }
    pub fn talking(&self) -> bool { self.words_left > 0 }
    pub fn show_skull(&mut self, s: &Settings) {
        self.skull_ago = 0.0;
        self.place_skull(s);
        self.skull_from = self.rng.f() * 3.0; self.skull_to = 4.0 + self.rng.f() * 3.0;
        if self.rng.f() < 0.5 { std::mem::swap(&mut self.skull_from, &mut self.skull_to) }
        let mid = (self.skull_from + self.skull_to) * 0.5;
        self.skull_from = mid + (self.skull_from - mid) * s.skull_turn; self.skull_to = mid + (self.skull_to - mid) * s.skull_turn;
        self.skull_all = (s.skull_time / 0.08) as i32; self.skull_left = self.skull_all; self.skull_clock = 1.0;
    }
    fn place_skull(&mut self, s: &Settings) {
        let x = if s.skull_place == 0 { 0.28 + self.rng.f() * 0.44 } else { 0.5 };
        self.skull_box = [x, 0.48, (0.80 + self.rng.f() * 0.22) * s.skull_size, if self.rng.f() < 0.5 { 1.0 } else { 0.0 }];
    }
    pub fn take_hits(&mut self, hits: Vec<Hit>, s: &Settings) {
        for h in hits {
            match h {
                Hit::Bass { power, drop, hard } => {
                    self.hits[0] += 1; self.drops += drop as u32;
                    if if drop { self.rng.f() < s.skull_drop } else { hard && self.skull_ago > 10.0 && self.rng.f() < s.skull_stray } { self.show_skull(s) }
                    self.bass_hit(power, s);
                }
                Hit::Mid => { self.hits[1] += 1; self.mid_tick = 1.0; self.tick_seed = self.rng.f() * 10.0; self.notch += 6.0 }
                Hit::High => { self.hits[2] += 1; self.high_tick = 1.0; self.tick_seed = self.rng.f() * 10.0 }
            }
        }
    }
    pub fn step(&mut self, dt: f32, bars: Option<&[f32; BANDS]>, s: &Settings, pointer: Option<[f32; 2]>) {
        let t = dt.min(0.05);
        self.time += t; self.skull_ago += t;
        let k = |rate: f32| 1.0 - (-t * rate).exp();
        // sound
        let (up, dn) = (k(28.0), k(7.0));
        let to = bars.map_or([0.0; 4], |v| [mean(&v[0..11]), (mean(v) * 1.6).min(1.0), mean(&v[11..34]), mean(&v[34..48])]);
        let follow = |v: &mut f32, to: f32, up: f32, dn: f32| { let k = if to > *v { up } else { dn }; ease(v, to, k) };
        follow(&mut self.beat, to[0], up, dn); ease(&mut self.level, to[1], dn); follow(&mut self.mid, to[2], up, dn); follow(&mut self.high, to[3], up, dn);
        for i in 0..BANDS { follow(&mut self.shown[i], bars.map_or(0.0, |b| (b[i].powf(0.8) * 1.15).min(1.0)), k(70.0), k(11.0)) }
        ease(&mut self.sound, if bars.is_some() { 1.0 } else { 0.0 }, k(4.0));
        if bars.is_some() { self.flow = (self.flow + t * (0.35 + self.level * 0.5)).fract() }
        let fade = |v: &mut f32, rate: f32| { *v *= (-t * rate).exp(); if *v < 0.004 { *v = 0.0 } };
        fade(&mut self.punch, 6.5); fade(&mut self.mid_tick, 11.0); fade(&mut self.high_tick, 18.0);
        for a in &mut self.age { *a = (*a + t / (0.75 * s.life)).min(1.0) }
        // rings
        let p = self.push * s.kick;
        let go = if self.notch < 0.05 { self.notch } else { self.notch * k(32.0) }; self.notch -= go;
        let calm = (1.0 - 0.5 * s.night) * s.speed;
        for (i, (idle, kick, click)) in [(1.0, 85.0, 0.0), (-1.5, -120.0, 0.0), (2.5, 150.0, 1.0), (-5.0, -210.0, -1.0)].into_iter().enumerate() {
            self.turn[i] = (self.turn[i] + t * (calm * idle + kick * p) + click * go) % 360.0;
        }
        self.push = if self.push < 0.01 { 0.0 } else { self.push * (-t * 6.0).exp() };
        // camera and drift
        self.roll = (self.roll + s.roll_speed * t) % 360.0; self.fold = (self.fold + s.fold_speed * t) % std::f32::consts::TAU; self.hue = (self.hue + s.hue_speed * t) % 360.0;
        let j = s.shake * self.punch * 34.0; self.shake = [(self.rng.f() - 0.5) * j, (self.rng.f() - 0.5) * j];
        let m = pointer.unwrap_or([0.5; 2]);
        for i in 0..2 { ease(&mut self.shift[i], (m[i] - 0.5) * 2.0 * s.pointer, k(6.0)) }
        ease(&mut self.glow, if pointer.is_some() { s.lamp } else { 0.0 }, k(6.0)); if pointer.is_some() { self.mouse = m }
        // torn moments, 11 steps a second
        self.glitch_clock += t / 0.09;
        if self.glitch_clock >= 1.0 { self.glitch_clock %= 1.0; self.glitch_step(s) }
        // skull, 12 steps a second
        self.skull_clock += t / 0.08;
        if self.skull_clock >= 1.0 { self.skull_clock %= 1.0; self.skull_step(s) }
    }
    fn glitch_step(&mut self, s: &Settings) {
        let slip = |rng: &mut Rng, chance: f32, size: f32| -> [f32; 4] { std::array::from_fn(|_| if rng.f() < chance { (rng.f() - 0.5) * size } else { 0.0 }) };
        if self.words_left > 0 {
            let (at, left) = (self.words_all - self.words_left, self.words_left); let rough = at < 14 || left < 12;
            if rough || at % 4 == 0 {
                self.glitch_seed = self.rng.f() * 10.0;
                self.glitch = if rough { 0.8 + self.rng.f() * 0.2 } else { 0.22 + self.rng.f() * 0.2 };
                self.words = if at < 14 { at as f32 / 14.0 } else if left < 12 { left as f32 / 12.0 } else { 0.95 + self.rng.f() * 0.05 };
                self.slip = slip(&mut self.rng, if rough { 1.0 } else { 0.0 }, 24.0);
            }
            self.words_left -= 1; return;
        }
        self.words = 0.0;
        if self.glitch_left <= 0.0 {
            self.slip = [0.0; 4]; self.glitch = s.glitch_base * (0.7 + 0.3 * self.rng.f());
            if self.glitch > 0.0 { self.glitch_seed = self.rng.f() * 10.0 }
            return;
        }
        let out = self.glitch_left / self.glitch_all;
        self.glitch_seed = self.rng.f() * 10.0;
        self.glitch = (self.glitch_power * (0.45 + 0.55 * out) * (0.7 + 0.3 * self.rng.f())).max(s.glitch_base);
        self.slip = slip(&mut self.rng, if self.glitch_power > 0.5 { 0.4 } else { 0.0 }, 16.0 * self.glitch_power);
        self.glitch_left -= 1.0;
    }
    fn skull_step(&mut self, s: &Settings) {
        let r = self.rng.f();
        if s.skull_always {
            self.skull_left = 0; if self.skull == 0.0 { self.place_skull(s) }
            self.skull_box[0] = if s.skull_place == 0 { self.skull_box[0] } else { 0.5 }; self.skull_box[2] = 0.9 * s.skull_size;
            self.skull = if r < 0.06 { 0.6 } else { 1.0 }; if r < 0.35 { self.skull_seed = self.rng.f() * 10.0 }
            self.skull_turn = 3.5 + 3.5 * s.skull_turn.min(1.0) * (self.time * 0.45 * s.skull_turn.max(1.0)).sin();
            return;
        }
        if self.skull_left <= 0 { self.skull = 0.0; return }
        let (at, left) = (self.skull_all - self.skull_left, self.skull_left);
        self.skull = if at < 3 { 0.45 + 0.2 * at as f32 } else if left < 6 { left as f32 / 6.0 * (0.35 + 0.65 * r) } else if r < 0.12 { 0.55 } else { 1.0 };
        self.skull_turn = self.skull_from + (self.skull_to - self.skull_from) * at as f32 / self.skull_all as f32;
        if at < 3 || left < 6 || r < 0.45 { self.skull_seed = self.rng.f() * 10.0 }
        self.skull_left -= 1;
    }
}

/// The part of the picture on the screen, in source units (the ring round the hub has a radius of 132).
pub struct Camera { pub view: [f32; 2], pub focus: [f32; 2], pub turn: [f32; 2], pub hub: [f32; 2] }
impl Camera {
    pub fn new(px: [f32; 2], sim: &Sim, s: &Settings) -> Self {
        let asp = px[0] / px[1];
        let zoom = (s.zoom * (1.0 + 0.25 * s.punch_in * sim.punch)).max(0.05);
        let w = 1235.0f32.min(1390.0 * asp) / zoom;
        let view = [w, w / asp];
        let mid = if s.centred { HUB } else { [640.0, 720.0] };
        let focus = std::array::from_fn(|i| mid[i] - [s.pan_x, s.pan_y][i] * 900.0 + sim.shift[i] * view[i] * 0.0155 + sim.shake[i]);
        let a = (s.roll + sim.roll).to_radians(); let (sn, c) = a.sin_cos();
        let d = [HUB[0] - focus[0], HUB[1] - focus[1]];
        Self { view, focus, turn: [c, sn], hub: [(c * d[0] + sn * d[1]) / view[0] + 0.5, (-sn * d[0] + c * d[1]) / view[1] + 0.5] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hub_sits_where_the_wallpaper_has_it() {
        let (sim, mut s) = (Sim::new(Rng::seeded(5)), Settings::default());
        let c = Camera::new([2560.0, 1440.0], &sim, &s);
        assert!((c.hub[0] - 0.654).abs() < 0.01 && (c.hub[1] - 0.356).abs() < 0.01, "{:?}", c.hub);
        s.centred = true; s.roll = 70.0;
        let c = Camera::new([2560.0, 1440.0], &sim, &s);
        assert!((c.hub[0] - 0.5).abs() < 1e-3 && (c.hub[1] - 0.5).abs() < 1e-3);
    }
    #[test]
    fn a_hit_fades_and_everything_stays_finite() {
        let mut sim = Sim::new(Rng::seeded(9)); let mut s = Settings::default();
        for n in 0..50 { s.roll_dice(&mut sim.rng); let l = s.linked(|e| sim.hear(e)); if n % 3 == 0 { sim.show_skull(&l) } sim.bass_hit(1.0, &l); for _ in 0..40 { sim.step(0.016, Some(&[0.7; BANDS]), &l, None) } }
        assert!(sim.turn.iter().chain(&sim.shown).all(|v| v.is_finite()));
        for _ in 0..600 { sim.step(0.016, None, &Settings::default(), None) }
        assert_eq!((sim.punch, sim.skull, sim.age), (0.0, 0.0, [1.0; 3]));
    }
}
