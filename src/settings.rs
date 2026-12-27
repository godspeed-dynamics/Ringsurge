//! Everything the panel can change. Sliders are declared once in `sliders!`; the panel, presets, dice and links all read that list.
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub struct Slider<'a> {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub value: &'a mut f32,
    pub neutral: f32,
    pub lo: f32,
    pub hi: f32,
    /// what the dice may choose from; empty = hands off
    pub dice: (f32, f32),
}

macro_rules! sliders {
    ($($group:literal { $($key:ident = $neutral:literal, $lo:literal .. $hi:literal, dice $a:literal .. $b:literal, $label:literal, $tip:literal;)* })*) => {
        #[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
        #[serde(default)]
        pub struct Settings {
            $($(pub $key: f32,)*)*
            pub centred: bool,
            pub bar_style: usize,
            pub splash_ink: usize,
            pub mirror: usize,
            pub hands: bool,
            pub hub: Hub,
            pub hub_text: String,
            pub hub_picture: String,
            pub hub_colours: bool,
            pub hub_round: bool,
            pub skull_place: usize,
            pub skull_always: bool,
            pub say_time: bool,
            pub say_song: bool,
            pub message: String,
            pub ink: [f32; 3],
            pub bone: [f32; 3],
            pub links: Vec<Link>,
        }
        impl Default for Settings {
            fn default() -> Self {
                Self {
                    $($($key: $neutral,)*)*
                    centred: false, bar_style: 0, splash_ink: 0, mirror: 0, hands: true, hub: Hub::Logo, hub_text: "SURGE".into(), hub_picture: String::new(), hub_colours: true, hub_round: false,
                    skull_place: 0, skull_always: false, say_time: false, say_song: true, message: String::new(),
                    ink: INK, bone: BONE, links: Vec::new(),
                }
            }
        }
        impl Settings {
            pub fn sliders(&mut self) -> Vec<Slider<'_>> {
                vec![$($(Slider { key: stringify!($key), group: $group, label: $label, tip: $tip, value: &mut self.$key, neutral: $neutral, lo: $lo, hi: $hi, dice: ($a, $b) },)*)*]
            }
        }
    };
}

sliders! {
    "Sound" {
        gain = 1.0, 0.1..4.0, dice 0.0..0.0, "Gain", "On top of the automatic level";
        tilt = 0.6, 0.0..1.2, dice 0.0..0.0, "Treble lift", "How much the high notes are raised against the low ones";
        fall = 1.0, 0.2..3.0, dice 0.6..1.6, "Fall speed", "How quickly the bars drop back";
        bass_sense = 1.0, 0.3..3.0, dice 0.0..0.0, "Bass trigger", "Higher: softer kicks set off a surge too";
        tick_sense = 1.0, 0.3..3.0, dice 0.0..0.0, "Tick trigger", "Same, for mids and highs";
        delay = 0.0, 0.0..500.0, dice 0.0..0.0, "Delay (ms)", "Hold the picture back when the speakers lag behind, as on a TV or Bluetooth";
    }
    "Hub" {
        hub_size = 1.0, 0.3..2.5, dice 0.0..0.0, "Logo size", "Of whatever is in the middle of the rings";
    }
    "Splash" {
        splash = 1.0, 0.0..1.5, dice 0.7..1.4, "Strength", "0 = no splash at all";
        reach = 1.0, 0.1..3.0, dice 0.6..2.2, "Reach", "How far it is thrown";
        life = 1.0, 0.3..4.0, dice 0.7..2.2, "Hang time", "How long it stays in the air";
        drops = 1.0, 0.0..1.4, dice 0.3..1.4, "Drops", "How many fly ahead of the sheet";
        spikes = 2.4, 0.6..6.0, dice 1.0..4.5, "Spikiness", "Low = a full wave, high = a few long spikes";
        arms = 1.0, 0.4..4.0, dice 0.5..2.5, "Arms", "How many tongues there are round the ring";
        swirl = 0.0, -2.0..2.0, dice -0.9..0.9, "Swirl", "Bends the splash into a spiral";
        shatter = 1.0, 0.0..4.0, dice 0.0..3.0, "Shatter", "How many slices jump out of place";
        drag = 1.0, 0.0..4.0, dice 0.5..2.5, "Drag", "How far the splash pulls the picture along";
        push = 1.0, 0.0..5.0, dice 0.5..3.0, "Plate push", "How hard the plates round the hub are kicked outwards";
        volt = 1.0, 0.0..2.0, dice 0.5..1.6, "Voltage", "The flicker near the hub at each hit";
    }
    "Spectrum" {
        bars = 1.0, 0.0..1.0, dice 1.0..1.0, "Bars", "How solid the bars are";
        height = 1.0, 0.2..3.0, dice 0.7..1.9, "Height", "Length of the bars";
        span = 2.234, 0.6..3.1416, dice 1.6..3.1416, "Span", "How far round the ring they go; far right = all the way";
        ticks = 1.0, 0.0..1.0, dice 1.0..1.0, "Ticks", "The small marks for mids and highs";
    }
    "Rings" {
        speed = 1.0, -8.0..8.0, dice -4.0..4.0, "Idle speed", "How fast the rings turn by themselves";
        kick = 1.0, -4.0..4.0, dice -2.5..2.5, "Kick spin", "How hard a bass hit spins them";
        current = 1.0, 0.0..1.5, dice 0.5..1.4, "Current", "Red light racing round the channels";
        heat = 0.0, 0.0..1.0, dice 0.0..0.6, "Hub heat", "Glow of the hub";
        metal = 1.0, 0.0..2.5, dice 0.4..1.5, "Metal", "Brightness of the plates; 0 = light only";
        night = 0.35, 0.0..1.0, dice 0.1..0.6, "Night", "Deeper, dimmer red";
        edges = 1.0, 0.0..5.0, dice 0.5..3.0, "Edge light", "Edges of the plates light up with the bass";
        pulse = 1.0, 0.0..4.0, dice 0.0..2.5, "Pulse", "Bands of light running through the coloured parts";
    }
    "Camera" {
        zoom = 1.0, 0.3..4.0, dice 0.45..1.5, "Zoom", "Below 0.5 the whole clock fits";
        pan_x = 0.0, -1.0..1.0, dice 0.0..0.0, "Pan left/right", "";
        pan_y = 0.0, -1.0..1.0, dice 0.0..0.0, "Pan up/down", "";
        roll = 0.0, -180.0..180.0, dice 0.0..0.0, "Tilt", "Degrees";
        roll_speed = 0.0, -60.0..60.0, dice -8.0..8.0, "Turning", "Degrees a second";
        punch_in = 0.0, -1.0..1.0, dice -0.1..0.5, "Punch in", "The camera jumps at each hit";
        shake = 0.0, 0.0..1.0, dice 0.0..0.35, "Shake", "";
        pointer = 1.0, 0.0..3.0, dice 1.0..1.0, "Mouse depth", "The picture shifts with the mouse";
        lamp = 1.0, 0.0..2.0, dice 1.0..1.0, "Mouse light", "";
    }
    "Glitch" {
        glitch_hit = 0.0, 0.0..1.0, dice 0.0..0.4, "On bass hits", "Chance that a hit also tears the whole picture";
        glitch_base = 0.0, 0.0..1.0, dice 0.0..0.12, "Always", "Tearing that never stops";
        glitch_len = 6.0, 2.0..30.0, dice 3.0..10.0, "Length", "Steps of a torn moment";
        split = 1.0, 0.0..5.0, dice 0.5..3.0, "Colour slip", "How far the red comes loose";
    }
    "Skull" {
        skull_drop = 0.95, 0.0..1.0, dice 0.3..1.0, "On drops", "Chance when the bass comes back after a break";
        skull_stray = 0.04, 0.0..1.0, dice 0.0..0.12, "On hard kicks", "Chance on any other hard kick";
        skull_size = 1.0, 0.3..1.8, dice 0.7..1.4, "Size", "";
        skull_time = 1.8, 0.5..10.0, dice 1.2..3.0, "Stays (s)", "";
        skull_turn = 1.0, 0.0..4.0, dice 0.5..2.0, "Head turn", "How far it looks round";
    }
    "Trails and mirrors" {
        trails = 0.0, 0.0..0.99, dice 0.0..0.93, "Trails", "How long bright things linger";
        trail_zoom = 0.3, -1.0..1.0, dice -0.2..0.8, "Trail flow", "Trails stream outwards (right) or inwards (left)";
        trail_spin = 0.0, -1.0..1.0, dice -0.4..0.4, "Trail spin", "";
        ripple = 0.0, 0.0..1.0, dice 0.0..0.5, "Ripple", "Trails wobble like water; needs trails";
        folds = 0.0, 0.0..16.0, dice 0.0..0.0, "Kaleidoscope", "Number of slices; below 2 = off";
        fold_speed = 0.0, -1.0..1.0, dice -0.2..0.2, "Kaleidoscope turn", "";
    }
    "Screen" {
        bright = 1.0, 0.2..2.5, dice 1.0..1.0, "Brightness", "";
        contrast = 1.0, 0.5..2.5, dice 0.95..1.4, "Contrast", "";
        satur = 1.0, 0.0..2.0, dice 0.8..1.3, "Colour", "";
        hue = 0.0, -180.0..180.0, dice 0.0..0.0, "Hue", "Turns the main colour";
        hue_speed = 0.0, -90.0..90.0, dice 0.0..0.0, "Hue drift", "Degrees a second";
        bloom = 0.0, 0.0..2.0, dice 0.0..0.35, "Bloom", "Soft glow round bright parts";
        chroma = 0.0, 0.0..2.0, dice 0.0..0.5, "Lens split", "";
        pixel = 1.0, 1.0..40.0, dice 1.0..1.0, "Pixels", "Size of a pixel";
        poster = 0.0, 0.0..12.0, dice 0.0..0.0, "Few colours", "Steps per colour; below 2 = off";
        scan = 0.0, 0.0..1.0, dice 0.0..0.4, "Scan lines", "";
        grain = 0.0, 0.0..1.0, dice 0.0..0.3, "Grain", "";
        vignette = 0.0, 0.0..1.0, dice 0.0..0.6, "Dark corners", "";
        negative = 0.0, 0.0..1.0, dice 0.0..0.0, "Negative", "";
    }
}

pub const INK: [f32; 3] = [0.961, 0.239, 0.286];
pub const BONE: [f32; 3] = [0.831, 0.784, 0.769];

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Hub { #[serde(alias = "Gsd")] Logo, Picture, Text, Empty }

/// What a link listens to.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Ear { Bass, Mids, Highs, Loudness, Hit, Tick, Slow, Drift }
impl Ear {
    pub const ALL: [Ear; 8] = [Ear::Bass, Ear::Mids, Ear::Highs, Ear::Loudness, Ear::Hit, Ear::Tick, Ear::Slow, Ear::Drift];
    pub fn name(self) -> &'static str {
        match self {
            Ear::Bass => "Bass", Ear::Mids => "Mids", Ear::Highs => "Highs", Ear::Loudness => "Loudness", Ear::Hit => "Bass hit", Ear::Tick => "Mid hit",
            Ear::Slow => "Slow wave (8 s)", Ear::Drift => "Drift (40 s)",
        }
    }
}

/// The music turns a slider: value + amount x range x what the ear hears.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Link { pub ear: Ear, pub key: String, pub amount: f32 }

impl Settings {
    /// The settings as they are right now, with all links applied.
    pub fn linked(&self, hear: impl Fn(Ear) -> f32) -> Settings {
        let mut s = self.clone();
        for l in &self.links {
            let v = hear(l.ear);
            if let Some(p) = s.sliders().into_iter().find(|p| p.key == l.key) { *p.value = (*p.value + l.amount * (p.hi - p.lo) * v).clamp(p.lo, p.hi) }
        }
        s
    }

    /// A built-in look, without touching what belongs to you: logo, words, sound.
    pub fn keeping(mut self, mine: &Settings) -> Settings {
        let mut from = mine.clone();
        for (a, b) in self.sliders().into_iter().zip(from.sliders()) { if a.group == "Sound" && a.key != "fall" || a.group == "Hub" { *a.value = *b.value } }
        Settings { hub: from.hub, hub_text: from.hub_text, hub_picture: from.hub_picture, hub_colours: from.hub_colours, hub_round: from.hub_round, say_time: from.say_time, say_song: from.say_song, message: from.message, ..self }
    }

    /// New values for the looks; sound, words and the logo stay as they are.
    pub fn roll_dice(&mut self, rng: &mut Rng) {
        for p in self.sliders() {
            if p.dice.0 == p.dice.1 { if p.group != "Sound" && p.group != "Hub" { *p.value = p.neutral } continue }
            *p.value = if rng.f() < 0.4 { p.neutral } else { p.dice.0 + rng.f() * (p.dice.1 - p.dice.0) };
        }
        self.centred = rng.f() < 0.6;
        self.bar_style = rng.below(4);
        self.splash_ink = if rng.f() < 0.6 { 0 } else { 1 + rng.below(3) };
        self.mirror = if rng.f() < 0.8 { 0 } else { 1 + rng.below(2) };
        if rng.f() < 0.2 { self.folds = (3 + rng.below(8)) as f32 }
        if rng.f() < 0.6 { self.trails = 0.0 }
        let (_, ink, bone) = PALETTES[if rng.f() < 0.5 { 0 } else { rng.below(PALETTES.len()) }];
        (self.ink, self.bone) = (ink, bone);
        self.links.clear();
        let keys = ["zoom", "swirl", "trail_spin", "chroma", "reach", "height", "roll", "split", "arms", "metal"];
        for _ in 0..rng.below(3) {
            self.links.push(Link { ear: Ear::ALL[rng.below(8)], key: keys[rng.below(keys.len())].into(), amount: (rng.f() - 0.5) * 0.3 });
        }
    }
}

pub const PALETTES: [(&str, [f32; 3], [f32; 3]); 8] = [
    ("Black and red", INK, BONE),
    ("Amber", [1.0, 0.55, 0.08], [0.92, 0.86, 0.72]),
    ("Phosphor", [0.22, 0.86, 0.36], [0.76, 0.90, 0.78]),
    ("Ice", [0.20, 0.62, 0.98], [0.86, 0.92, 0.96]),
    ("Violet", [0.62, 0.30, 0.98], [0.86, 0.82, 0.92]),
    ("Bone", [0.80, 0.77, 0.72], [0.96, 0.95, 0.92]),
    ("Red on blue steel", [0.98, 0.22, 0.20], [0.52, 0.66, 0.84]),
    ("Toxic", [0.78, 0.92, 0.10], [0.66, 0.62, 0.74]),
];

fn with(f: impl FnOnce(&mut Settings)) -> Settings { let mut s = Settings::default(); f(&mut s); s }
fn link(ear: Ear, key: &str, amount: f32) -> Link { Link { ear, key: key.into(), amount } }

pub fn built_in() -> Vec<(&'static str, Settings)> {
    vec![
        ("Wallpaper", Settings::default()),
        ("Centre stage", with(|s| { s.centred = true; s.zoom = 0.72; s.span = 3.1416; s.reach = 1.3; s.punch_in = 0.25 })),
        ("Whole machine", with(|s| { s.centred = true; s.zoom = 0.39; s.reach = 2.6; s.life = 1.5; s.speed = 3.0; s.kick = 1.6; s.height = 1.3; s.span = 3.1416 })),
        ("Tidal", with(|s| { s.centred = true; s.zoom = 0.7; s.splash_ink = 1; s.spikes = 1.3; s.reach = 1.7; s.life = 2.0; s.shatter = 0.0; s.drops = 1.4; s.arms = 0.7; s.trails = 0.86; s.trail_zoom = 0.35; s.ripple = 0.5 })),
        ("Whirlpool", with(|s| { s.centred = true; s.zoom = 0.62; s.swirl = 1.1; s.reach = 1.9; s.life = 1.7; s.trails = 0.90; s.trail_zoom = -0.25; s.trail_spin = 0.35; s.speed = 3.0; s.span = 3.1416 })),
        ("Overload", with(|s| { s.reach = 1.8; s.shatter = 3.0; s.push = 3.5; s.volt = 1.7; s.glitch_hit = 0.35; s.split = 3.0; s.punch_in = 0.3; s.shake = 0.35; s.edges = 3.0; s.kick = 2.5; s.skull_stray = 0.15; s.scan = 0.25 })),
        ("Light only", with(|s| { s.centred = true; s.zoom = 0.62; s.metal = 0.0; s.trails = 0.88; s.trail_zoom = 0.45; s.current = 1.4; s.span = 3.1416; s.height = 1.6; s.edges = 0.0; s.bar_style = 3 })),
        ("Mandala", with(|s| { s.centred = true; s.zoom = 1.25; s.folds = 8.0; s.fold_speed = 0.12; s.reach = 1.7; s.life = 1.6; s.speed = 4.0; s.links = vec![link(Ear::Slow, "zoom", 0.06)] })),
        ("Headbanger", with(|s| { s.skull_always = true; s.skull_place = 1; s.skull_size = 1.05; s.centred = true; s.zoom = 0.75; s.reach = 1.8; s.punch_in = 0.2; s.skull_turn = 0.8 })),
        ("Terminal", with(|s| { (s.ink, s.bone) = (PALETTES[2].1, PALETTES[2].2); s.centred = true; s.zoom = 0.75; s.splash_ink = 3; s.scan = 0.6; s.grain = 0.25; s.vignette = 0.7; s.pixel = 4.0; s.bar_style = 2; s.span = 2.8 })),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looks_leave_your_logo_alone() {
        let mut me = Settings { hub: Hub::Picture, hub_picture: "/a.png".into(), hub_size: 1.7, delay: 120.0, say_song: false, reach: 0.2, ..Default::default() };
        for (_, s) in built_in() { let n = s.clone().keeping(&me); assert_eq!((n.hub, n.hub_picture.as_str(), n.hub_size, n.delay, n.say_song, n.reach), (Hub::Picture, "/a.png", 1.7, 120.0, false, s.reach)) }
        me.roll_dice(&mut Rng::seeded(3)); assert_eq!((me.hub, me.hub_size, me.delay), (Hub::Picture, 1.7, 120.0));
    }
    #[test]
    fn old_files_still_open() { assert_eq!(serde_json::from_str::<Settings>(r#"{"hub":"Logo","reach":2.0}"#).unwrap(), Settings { reach: 2.0, ..Default::default() });
        assert_eq!(serde_json::from_str::<Settings>(r#"{"hub":"Gsd"}"#).unwrap().hub, Hub::Logo) } // a logo that is gone
}
