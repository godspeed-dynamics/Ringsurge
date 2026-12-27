//! Sound in, spectrum and hits out. `parec` records what the speakers play; 60 times a second that becomes 48 bands (35 Hz - 14 kHz)
//! and a list of hits. Bands 0-10 are bass, 11-33 mids, 34-47 highs, as in the wallpaper.
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use std::{
    collections::VecDeque, io::Read, process::{Child, Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}, mpsc}, thread, time::{Duration, Instant},
};

pub const BANDS: usize = 48;
const RATE: usize = 48000;
const HOP: usize = RATE / 60;
const LONG: usize = 4096; // fine enough for the low notes
const SHORT: usize = 2048; // quick enough for the rest

#[derive(Clone, PartialEq, Debug)]
pub enum Source { Speakers, Device(String), Demo }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Bass { power: f32, drop: bool, hard: bool }, Mid, High }

#[derive(Clone)]
pub struct Knobs { pub gain: f32, pub tilt: f32, pub fall: f32, pub bass: f32, pub tick: f32, pub delay_ms: f32 }
impl Default for Knobs { fn default() -> Self { Self { gain: 1.0, tilt: 0.6, fall: 1.0, bass: 1.0, tick: 1.0, delay_ms: 0.0 } } }

pub struct Shared { pub bars: Option<[f32; BANDS]>, pub hits: Vec<Hit>, pub knobs: Knobs, pub source: Source, pub status: String }

// ---------------------------------------------------------------- spectrum
pub struct Spectrum {
    long: Arc<dyn RealToComplex<f32>>, short: Arc<dyn RealToComplex<f32>>, ring: VecDeque<f32>, mags: [Vec<f32>; 2], sens: f32, found: bool, quiet: u32,
    peak: [f32; BANDS], fell: [f32; BANDS], edges: [f32; BANDS + 1],
}
impl Spectrum {
    pub fn new() -> Self {
        let mut p = RealFftPlanner::new();
        Self {
            long: p.plan_fft_forward(LONG), short: p.plan_fft_forward(SHORT), ring: VecDeque::from(vec![0.0; LONG]), mags: [vec![], vec![]], sens: 1.0, found: false, quiet: 0,
            peak: [0.0; BANDS], fell: [0.0; BANDS], edges: std::array::from_fn(|i| 35.0 * (14000.0f32 / 35.0).powf(i as f32 / BANDS as f32)),
        }
    }
    fn magnitudes(&mut self, k: usize) {
        let fft = if k == 0 { &self.long } else { &self.short };
        let n = fft.len();
        let mut x: Vec<f32> = self.ring.iter().skip(LONG - n).enumerate().map(|(i, v)| v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
        let mut y = vec![Complex::default(); n / 2 + 1];
        if fft.process(&mut x, &mut y).is_ok() { self.mags[k] = y.iter().map(|c| c.norm() * 4.0 / n as f32).collect() }
    }
    /// One sixtieth of a second of mono sound. None = silence.
    pub fn feed(&mut self, hop: &[f32], k: &Knobs) -> Option<[f32; BANDS]> {
        self.ring.drain(..hop.len()); self.ring.extend(hop);
        let loud = hop.iter().fold(0.0f32, |a, v| a.max(v.abs())) > 2e-4;
        self.quiet = if loud { 0 } else { self.quiet + 1 };
        if self.quiet > 20 { self.peak = [0.0; BANDS]; return None }
        self.magnitudes(0); self.magnitudes(1);
        let (mut out, mut over) = ([0.0; BANDS], false);
        for i in 0..BANDS {
            let (a, b) = (self.edges[i], self.edges[i + 1]);
            let m = &self.mags[usize::from(a > 300.0)];
            let bin = RATE as f32 / ((m.len() - 1) * 2) as f32;
            let (lo, hi, mid) = ((a / bin).ceil() as usize, (b / bin).ceil() as usize, (a + b) * 0.5 / bin);
            let at = mid as usize;
            let between = m[at] + (m[at + 1] - m[at]) * (mid - at as f32);
            let v = m[lo.min(m.len() - 1)..hi.clamp(lo, m.len())].iter().fold(between, |x, y| x.max(*y)) * (mid * bin / 200.0).powf(k.tilt) * self.sens;
            over |= v > 1.0;
            let v = (v * k.gain).min(1.0);
            // straight up, down with growing speed
            self.fell[i] += 0.028 * k.fall;
            let hang = self.peak[i] * (1.0 - self.fell[i] * self.fell[i] * 6.0);
            if v >= hang { self.peak[i] = v; self.fell[i] = 0.0 }
            out[i] = v.max(hang);
        }
        // level: loud parts just reach the top
        if over { self.sens *= 0.98; self.found = true } else if self.quiet == 0 { self.sens = (self.sens * if self.found { 1.0012 } else { 1.06 }).min(2000.0) }
        Some(out)
    }
}

// ---------------------------------------------------------------- hits

/// A hit is a sudden rise against the recent average. Time is counted in frames.
#[derive(Default)]
pub struct Listener { now: u32, before: Vec<f32>, past: VecDeque<[f32; BANDS]>, usual: [f32; 3], last: [u32; 3], strongest: f32, hardest: f32, since: u32 }
impl Listener {
    fn rise(&self, v: &[f32], a: usize, z: usize) -> f32 { (a..z).map(|i| (v[i] - self.before.get(i).unwrap_or(&0.0)).max(0.0)).sum::<f32>() / (z - a) as f32 }
    fn tick(&mut self, k: usize, f: f32, least: f32, factor: f32, wait: u32) -> bool {
        let is = f > least + self.usual[k] * factor && self.now - self.last[k] > wait;
        self.usual[k] = self.usual[k] * 0.95 + f * 0.05;
        if is { self.last[k] = self.now }
        is
    }
    pub fn hear(&mut self, bars: Option<&[f32; BANDS]>, k: &Knobs) -> Vec<Hit> {
        self.now += 1;
        let Some(v) = bars else { self.before.clear(); self.past.clear(); self.since = 0; return vec![] };
        let mut hits = vec![];
        if self.since == 0 { self.since = self.now }
        let (b, m, h) = (self.rise(v, 0, 11), self.rise(v, 18, 34), self.rise(v, 34, 48));
        // kicks: the rise over 3 frames, against the strongest kick of the last while, so quiet passages count too
        self.past.push_back(*v); if self.past.len() > 4 { self.past.pop_front(); }
        let kick = (0..8).map(|i| (v[i] - self.past[0][i]).max(0.0)).sum::<f32>() / 8.0;
        if kick > (self.strongest * 0.42 / k.bass).max(0.03 / k.bass) && self.now - self.last[0] > 14 {
            let hard = kick > self.hardest * 0.55;
            let drop = hard && self.now - self.since.max(self.last[0]) > 120; // 2 s of music without a kick
            hits.push(Hit::Bass { power: (0.6 + 0.4 * kick / kick.max(self.strongest)).min(1.0), drop, hard });
            self.last[0] = self.now;
        }
        self.strongest = kick.max(self.strongest * 0.9975); self.hardest = kick.max(self.hardest * 0.9997);
        if self.tick(1, (m - b * 0.25).max(0.0), 0.02 / k.tick, 1.5 / k.tick, 6) { hits.push(Hit::Mid) }
        if self.tick(2, h, 0.015 / k.tick, 1.4 / k.tick, 4) { hits.push(Hit::High) }
        self.before = v.to_vec();
        hits
    }
}

// ---------------------------------------------------------------- a small techno loop, for when nothing plays
pub struct Demo { n: u64, noise: u32, hp: f32 }
impl Demo {
    pub fn new() -> Self { Self { n: 0, noise: 1, hp: 0.0 } }
    pub fn next(&mut self) -> f32 {
        const TAU: f32 = std::f32::consts::TAU;
        let t = self.n as f64 / RATE as f64; self.n += 1;
        let beat = t * 132.0 / 60.0;
        let (bar, b, s) = ((beat / 4.0) as u64, beat.fract() as f32, (beat * 4.0).fract() as f32);
        let brk = bar % 8 == 7; // every eighth bar is a break, then the drop
        let sec = 60.0 / 132.0;
        self.noise ^= self.noise << 13; self.noise ^= self.noise >> 17; self.noise ^= self.noise << 5;
        let white = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0; let hiss = white - self.hp; self.hp = white;
        let kt = b * sec;
        let kick = if brk { 0.0 } else { (TAU * (48.0 * kt + 9.0 * (1.0 - (-kt * 34.0).exp()) / 1.7)).sin() * (-kt * 9.0).exp() * 0.75 };
        let hat = hiss * (-(((b + 0.5).fract()) * sec) * 45.0).exp() * 0.16 + hiss * (-s * sec * 0.25 * 160.0).exp() * 0.05;
        let clap = if (beat as u64) % 2 == 1 { white * (-kt * 26.0).exp() * 0.14 } else { 0.0 };
        let step = (beat * 4.0) as usize;
        let note = [55.0f64, 55.0, 65.4, 55.0, 82.4, 55.0, 73.4, 49.0][step % 8] * if brk { 4.0 } else { 2.0 };
        let saw = ((t * note).fract() as f32 * 2.0 - 1.0) * (-s * 3.0).exp() * if brk { 0.16 } else { 0.10 };
        (kick + hat + clap + saw) * 0.8
    }
}

// ---------------------------------------------------------------- threads
fn pactl(args: &[&str]) -> String { Command::new("pactl").args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }

/// (name for parec, name for people)
pub fn devices() -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&pactl(&["-f", "json", "list", "sources"])) else { return vec![] };
    let text = |s: &serde_json::Value, k: &str| s[k].as_str().unwrap_or_default().to_string();
    v.as_array().map(|a| a.iter().map(|s| (text(s, "name"), text(s, "description").replacen("Monitor of ", "Output: ", 1))).collect()).unwrap_or_default()
}

/// Keeps the right recorder running: follows the default speakers, starts again when it dies.
fn recorder(shared: Arc<Mutex<Shared>>, send: mpsc::SyncSender<(u64, Vec<f32>)>, current: Arc<AtomicU64>) {
    let mut child: Option<(Child, String)> = None;
    let mut asked = Instant::now() - Duration::from_secs(9);
    let (mut speakers, mut turn) = (String::new(), 0u64);
    loop {
        let source = shared.lock().unwrap().source.clone();
        if source == Source::Speakers && asked.elapsed() > Duration::from_secs(2) { asked = Instant::now(); let s = pactl(&["get-default-sink"]); speakers = if s.is_empty() { s } else { s + ".monitor" } }
        let want = match &source { Source::Speakers => speakers.clone(), Source::Device(d) => d.clone(), Source::Demo => String::new() };
        let dead = child.as_mut().is_some_and(|(c, _)| !matches!(c.try_wait(), Ok(None)));
        if dead || child.as_ref().map_or(!want.is_empty(), |(_, n)| *n != want) {
            if let Some((mut c, _)) = child.take() { let _ = c.kill(); let _ = c.wait(); }
            turn += 1; current.store(turn, Ordering::Relaxed);
            if !want.is_empty() {
                if dead { thread::sleep(Duration::from_millis(700)) }
                let made = Command::new("parec").args(["--format=float32le", "--rate=48000", "--channels=2", "--latency-msec=12", "--client-name=ringsurge", "-d", &want]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
                match made {
                    Ok(mut c) => {
                        let (mut pipe, send, id) = (c.stdout.take().unwrap(), send.clone(), turn);
                        thread::spawn(move || {
                            let (mut buf, mut have) = ([0u8; 8192], 0);
                            while let Ok(n) = pipe.read(&mut buf[have..]) {
                                if n == 0 { break }
                                have += n; let whole = have / 8 * 8;
                                let f = |i: usize| f32::from_le_bytes(buf[i..i + 4].try_into().unwrap());
                                let mono = (0..whole / 8).map(|i| (f(i * 8) + f(i * 8 + 4)) * 0.5).collect();
                                if send.send((id, mono)).is_err() { break }
                                buf.copy_within(whole..have, 0); have -= whole;
                            }
                        });
                        shared.lock().unwrap().status = format!("Listening to {want}");
                        child = Some((c, want));
                    }
                    Err(e) => { shared.lock().unwrap().status = format!("Cannot start parec: {e}"); thread::sleep(Duration::from_secs(2)) }
                }
            } else { shared.lock().unwrap().status = if source == Source::Demo { "Playing the built-in loop (silent)".into() } else { "No speakers found".into() } }
        }
        if Arc::strong_count(&shared) <= 2 { if let Some((mut c, _)) = child { let _ = c.kill(); let _ = c.wait(); } return }
        thread::sleep(Duration::from_millis(150));
    }
}

pub fn start(source: Source) -> Arc<Mutex<Shared>> {
    let shared = Arc::new(Mutex::new(Shared { bars: None, hits: vec![], knobs: Knobs::default(), source, status: String::new() }));
    let (send, recv) = mpsc::sync_channel::<(u64, Vec<f32>)>(64);
    let current = Arc::new(AtomicU64::new(0));
    { let (s, c) = (shared.clone(), current.clone()); thread::spawn(move || recorder(s, send, c)); }
    let s = shared.clone();
    thread::spawn(move || {
        let (mut spectrum, mut listener, mut demo) = (Spectrum::new(), Listener::default(), Demo::new());
        let mut wait: Vec<f32> = vec![]; // sound not used yet
        let mut line: VecDeque<(Option<[f32; BANDS]>, Vec<Hit>)> = VecDeque::new();
        let mut clock = Instant::now();
        while Arc::strong_count(&s) > 1 {
            let (knobs, is_demo) = { let g = s.lock().unwrap(); (g.knobs.clone(), g.source == Source::Demo) };
            if is_demo {
                while recv.try_recv().is_ok() {}
                clock = clock.max(Instant::now() - Duration::from_millis(100)) + Duration::from_micros(16_667);
                thread::sleep(clock.saturating_duration_since(Instant::now()));
                wait.clear(); wait.extend((0..HOP).map(|_| demo.next()));
            } else {
                match recv.recv_timeout(Duration::from_millis(60)) {
                    Ok((id, x)) if id == current.load(Ordering::Relaxed) => wait.extend(x),
                    Ok(_) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => wait.extend([0.0; HOP * 3]), // idle speakers send nothing at all
                    Err(_) => return,
                }
                clock = Instant::now();
            }
            let hops = wait.len() / HOP;
            for h in 0..hops {
                let bars = spectrum.feed(&wait[h * HOP..(h + 1) * HOP], &knobs);
                let hits = listener.hear(bars.as_ref(), &knobs);
                line.push_back((bars, hits));
                while line.len() > (knobs.delay_ms * 0.06) as usize {
                    let (bars, hits) = line.pop_front().unwrap();
                    let mut g = s.lock().unwrap(); g.bars = bars; g.hits.extend(hits);
                    let n = g.hits.len(); if n > 64 { g.hits.drain(..n - 64); } // window hidden: nobody collects them
                }
            }
            wait.drain(..hops * HOP);
        }
    });
    shared
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(secs: usize, mut f: impl FnMut() -> f32) -> (Vec<(usize, Hit)>, [f32; BANDS]) {
        let (mut s, mut l, k) = (Spectrum::new(), Listener::default(), Knobs::default());
        let (mut hits, mut last) = (vec![], [0.0; BANDS]);
        for n in 0..secs * 60 {
            let hop: Vec<f32> = (0..HOP).map(|_| f()).collect();
            let b = s.feed(&hop, &k); hits.extend(l.hear(b.as_ref(), &k).into_iter().map(|h| (n, h)));
            last = b.unwrap_or([0.0; BANDS]);
        }
        (hits, last)
    }
    #[test]
    fn a_tone_lands_in_its_band() {
        for (freq, near) in [(60.0f32, 4usize), (440.0, 20), (5000.0, 39)] {
            let mut n = 0;
            let (_, b) = run(3, || { n += 1; (std::f32::consts::TAU * freq * (n as f32 / RATE as f32)).sin() * 0.3 });
            let top = (0..BANDS).max_by(|a, c| b[*a].total_cmp(&b[*c])).unwrap();
            assert!(top.abs_diff(near) <= 1, "{freq} Hz came out in band {top}");
        }
    }
    #[test]
    fn silence_is_nothing() { let (h, b) = run(2, || 0.0); assert!(h.is_empty()); assert_eq!(b, [0.0; BANDS]) }
    #[test]
    fn every_kick_and_the_drop_are_heard() {
        let mut d = Demo::new();
        let (hits, _) = run(30, || d.next()); // two breaks, at bars 7 and 15
        let beat = 60.0 * 60.0 / 132.0;
        let bass: Vec<_> = hits.iter().filter(|(n, h)| *n > 240 && matches!(h, Hit::Bass { .. })).collect();
        let kicks = (0..66).filter(|b| b / 4 % 8 != 7 && *b as f32 * beat > 240.0).count();
        assert!(bass.len().abs_diff(kicks) <= 4, "{} hits for {kicks} kicks", bass.len());
        let late = bass.iter().filter(|(n, _)| { let p = *n as f32 % beat; p > 6.0 }).count();
        assert!(late <= 3, "{late} of {} hits are off the beat", bass.len());
        let drops = bass.iter().filter(|(_, h)| matches!(h, Hit::Bass { drop: true, .. })).count();
        assert!((1..=2).contains(&drops), "{drops} drops");
    }
}
