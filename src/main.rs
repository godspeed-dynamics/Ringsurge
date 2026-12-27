#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod gfx;
#[cfg_attr(windows, path = "os_windows.rs")]
#[cfg_attr(not(windows), path = "os_linux.rs")]
mod os;
mod rng;
mod settings;
mod sim;
mod words;

use audio::{Knobs, Shared, Source};
use eframe::{egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Key, RichText, Stroke, Vec2, ViewportCommand}, egui_glow, glow};
use gfx::{Gfx, Scene};
use settings::{Ear, Hub, Link, PALETTES, Settings};
use sim::{Camera, Sim};
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicI32, Ordering}}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const ICON: &[u8] = include_bytes!("../assets/ringsurge.png");
const RED: Color32 = Color32::from_rgb(245, 61, 73);
const PALE: Color32 = Color32::from_rgb(212, 200, 196);
const GROUPS: [&str; 9] = ["Splash", "Spectrum", "Rings", "Camera", "Glitch", "Skull", "Trails and mirrors", "Screen", "Sound"];

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| ".".into()).join("ringsurge")
}
fn write(path: PathBuf, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())? }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}
fn read(path: PathBuf) -> Option<Settings> { serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok() }

/// What other programs tell us, asked once a second: the song that plays, and how far local time is from UTC.
#[derive(Default)]
struct World { song: Option<(String, String)> }
static ZONE: AtomicI32 = AtomicI32::new(0);
fn watch_world() -> Arc<Mutex<World>> {
    let w = Arc::new(Mutex::new(World::default())); let mine = w.clone();
    thread::spawn(move || for n in 0u32.. {
        if n % 300 == 0 { ZONE.store(os::zone(), Ordering::Relaxed) }
        let song = os::song();
        mine.lock().unwrap().song = song;
        thread::sleep(Duration::from_secs(1));
    });
    w
}
/// Seconds since local midnight.
fn day_secs() -> f64 { (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) + ZONE.load(Ordering::Relaxed) as f64).rem_euclid(86400.0) }

/// Shared with the drawing callback.
struct Stage { gfx: Result<Gfx, String>, sim: Sim, scene: Option<Scene>, words: Option<words::Picture>, hub: Option<words::Picture>, shot: Option<PathBuf>, note: Option<String> }

/// `--sheet DIR`: a picture of every built-in preset, then quit.
struct Sheet { dir: PathBuf, at: usize, since: f32 }

struct App {
    s: Settings, name: String, own: BTreeMap<String, Settings>, new_name: String,
    stage: Arc<Mutex<Stage>>, ear: Arc<Mutex<Shared>>, world: Arc<Mutex<World>>, devices: Vec<(String, String)>,
    panel: bool, full: bool, find: String, last: Instant, moved: Instant, fps: f32, scale: f32, note: String, note_at: Instant,
    song: Option<(String, String)>, hub_was: Option<(Hub, String, bool)>, picked: Arc<Mutex<Option<String>>>, slot: i64, px: [f32; 2], bars: Option<[f32; audio::BANDS]>, undo: Vec<Settings>, sheet: Option<Sheet>, kept: Settings, kept_at: Instant, mark: Option<egui::TextureHandle>,
}

impl App {
    fn new(cc: &eframe::CreationContext, o: Options) -> Self {
        dress(&cc.egui_ctx);
        let gfx = cc.gl.as_ref().ok_or("no OpenGL".to_string()).and_then(|gl| Gfx::new(gl));
        let mut own = BTreeMap::new();
        for e in std::fs::read_dir(config_dir().join("presets")).into_iter().flatten().flatten() {
            let p = e.path(); if p.extension().is_some_and(|x| x == "json") && let (Some(n), Some(s)) = (p.file_stem().and_then(|n| n.to_str()), read(p.clone())) { own.insert(n.to_string(), s); }
        }
        let (mut name, mut s) = ("Last time".to_string(), read(config_dir().join("session.json")).unwrap_or_default());
        if let Some(p) = &o.preset { if let Some((n, x)) = settings::built_in().into_iter().map(|(n, x)| (n.to_string(), x.keeping(&s))).chain(own.clone()).find(|(n, _)| n.eq_ignore_ascii_case(p)) { (name, s) = (n, x) } else { eprintln!("no preset called {p}") } }
        let stage = Stage { gfx, sim: Sim::new(rng::Rng::new()), scene: None, words: None, hub: None, shot: None, note: None };
        let mark = gfx::decode(ICON).ok().map(|p| cc.egui_ctx.load_texture("mark", egui::ColorImage::from_rgba_unmultiplied([p.w, p.h], &p.rgba), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR }));
        Self {
            mark, kept: read(config_dir().join("session.json")).unwrap_or_default(), kept_at: Instant::now(), s, name, own, new_name: String::new(), stage: Arc::new(Mutex::new(stage)), ear: audio::start(o.source), world: watch_world(), devices: os::devices(),
            panel: !o.hide && o.sheet.is_none(), full: false, find: String::new(), last: Instant::now(), moved: Instant::now(), fps: 60.0, scale: 1.0, note: String::new(), note_at: Instant::now(),
            song: None, hub_was: None, picked: Arc::default(), slot: -1, px: [1280.0, 720.0], bars: None, undo: vec![], sheet: o.sheet.map(|dir| Sheet { dir, at: 0, since: 0.0 }),
        }
    }
    fn say(&mut self, t: impl Into<String>) { self.note = t.into(); self.note_at = Instant::now() }
    fn load(&mut self, name: &str, s: Settings) { self.remember(); self.s = s; self.name = name.into() }
    fn remember(&mut self) { if self.undo.last() != Some(&self.s) { self.undo.push(self.s.clone()); if self.undo.len() > 50 { self.undo.remove(0); } } }
    fn dice(&mut self) { self.remember(); self.s.roll_dice(&mut self.stage.lock().unwrap().sim.rng); self.name = "Dice".into() }
    fn back(&mut self) { if let Some(s) = self.undo.pop() { self.s = s; self.name = "Before".into() } }
    fn letters(&self, f: impl FnOnce(usize, usize) -> words::Picture, steps: i32) {
        let w = 1920; let h = (w as f32 * self.px[1] / self.px[0]) as usize; let p = f(w, h.clamp(400, 4000));
        let mut g = self.stage.lock().unwrap(); g.words = Some(p); g.sim.say(steps);
    }
    fn tell_time(&self) { let m = (day_secs() / 60.0) as u32; let h = m / 60; self.letters(|w, t| words::clock(w, t, &format!("{}:{:02}", (h + 11) % 12 + 1, m % 60), if h < 12 { "AM" } else { "PM" }), 60) }
    fn picture(&mut self) {
        let dir = dirs::picture_dir().or_else(|| dirs::home_dir().map(|h| h.join("Pictures"))).unwrap_or_default().join("ringsurge"); let _ = std::fs::create_dir_all(&dir);
        let n = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()); self.stage.lock().unwrap().shot = Some(dir.join(format!("ringsurge-{n}.png")));
    }
    /// Remembers the look for next time.
    fn keep(&mut self) {
        self.kept_at = Instant::now(); if self.sheet.is_some() || self.kept == self.s { return }
        self.kept = self.s.clone(); if let Err(e) = write(config_dir().join("session.json"), &serde_json::to_string_pretty(&self.s).unwrap()) { eprintln!("{e}") }
    }
    fn hit(&self) { self.stage.lock().unwrap().sim.bass_hit(1.0, &self.s) }
    fn skull(&self) { let mut g = self.stage.lock().unwrap(); g.sim.show_skull(&self.s); g.sim.bass_hit(1.0, &self.s) }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() { return }
        let hit = |k: Key| ctx.input(|i| i.key_pressed(k) && !i.modifiers.ctrl && !i.modifiers.alt);
        if hit(Key::Tab) || hit(Key::H) { self.panel = !self.panel; if self.panel { self.note.clear() } else { self.say("Press Tab to bring the controls back") } }
        if hit(Key::F) || hit(Key::F11) { self.full = !self.full; ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full)) }
        if hit(Key::Escape) && self.full { self.full = false; ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false)) }
        if hit(Key::Space) { self.hit() }
        if hit(Key::S) { self.skull() }
        if hit(Key::G) { self.stage.lock().unwrap().sim.tear(1.0, self.s.glitch_len.max(8.0)) }
        if hit(Key::T) { self.tell_time() }
        if hit(Key::R) { self.dice() }
        if hit(Key::Z) { self.back() }
        if hit(Key::P) { self.picture() }
        for (i, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0].into_iter().enumerate() {
            if hit(k) && let Some((n, s)) = settings::built_in().into_iter().nth(i) { let s = s.keeping(&self.s); self.load(n, s) }
        }
    }

    /// One frame of everything that is not drawing.
    fn advance(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let dt = self.last.elapsed().as_secs_f32().clamp(0.0005, 0.25); self.last = Instant::now(); self.fps += (1.0 / dt - self.fps) * 0.05;
        let hits = {
            let mut g = self.ear.lock().unwrap(); let s = &self.s;
            g.knobs = Knobs { gain: s.gain, tilt: s.tilt, fall: s.fall, bass: s.bass_sense, tick: s.tick_sense, delay_ms: s.delay };
            self.bars = g.bars; std::mem::take(&mut g.hits)
        };
        // words
        let song = self.world.lock().unwrap().song.clone();
        if song != self.song { if let Some((t, a)) = &song && self.s.say_song && self.sheet.is_none() { self.letters(|w, h| words::title(w, h, t, a), 50) } self.song = song }
        let slot = (day_secs() / 300.0) as i64; if slot != self.slot { if self.slot >= 0 && self.s.say_time { self.tell_time() } self.slot = slot }
        if let Some(p) = self.picked.lock().unwrap().take() { self.s.hub_picture = p; self.s.hub = Hub::Picture }
        let hub = (self.s.hub, match self.s.hub { Hub::Text => self.s.hub_text.clone(), Hub::Picture => self.s.hub_picture.trim().to_string(), _ => String::new() }, self.s.hub_round);
        let mut new_hub = None;
        if self.hub_was.as_ref() != Some(&hub) {
            let own = |b: &[u8]| gfx::decode(b).ok().map(words::soak); let mark = || own(include_bytes!("../assets/mark.png"));
            new_hub = match hub.0 {
                Hub::Logo | Hub::Empty => mark(), Hub::Text => Some(words::hub(&hub.1)),
                Hub::Picture if hub.1.is_empty() => mark(),
                Hub::Picture => match words::file(&hub.1, hub.2) { Ok(p) => Some(p), Err(e) => { self.say(e); mark() } },
            };
            self.hub_was = Some(hub);
        }

        let ppp = ctx.pixels_per_point(); self.px = [(rect.width() * ppp).max(16.0), (rect.height() * ppp).max(16.0)];
        let inside = !ctx.egui_wants_pointer_input();
        let pointer = ctx.input(|i| i.pointer.hover_pos()).filter(|p| inside && rect.contains(*p) && self.moved.elapsed().as_secs() < 6).map(|p| [(p.x - rect.left()) / rect.width(), (p.y - rect.top()) / rect.height()]);
        let px_now = self.px; let mut g = self.stage.lock().unwrap();
        if new_hub.is_some() { g.hub = new_hub }
        let s = self.s.linked(|e| g.sim.hear(e));
        g.sim.take_hits(hits, &s); g.sim.step(dt, self.bars.as_ref(), &s, pointer);
        if let Some(sheet) = &mut self.sheet {
            let all = settings::built_in(); sheet.since += dt;
            if sheet.since > 1.6 && g.shot.is_none() && g.sim.age[0] > 0.12 && g.sim.age[0] < 0.45 {
                g.shot = Some(sheet.dir.join(format!("{:02} {}.png", sheet.at, self.name))); eprintln!("{}: {:.0} fps at {}x{}", self.name, self.fps, px_now[0], px_now[1]); sheet.at += 1; sheet.since = 0.0;
            } else if g.shot.is_none() && sheet.since > 0.05 && sheet.since - dt <= 0.05 {
                if let Some((n, s)) = all.into_iter().nth(sheet.at) { self.s = s.keeping(&self.s); self.name = n.into() } else { ctx.send_viewport_cmd(ViewportCommand::Close) }
            }
        }
        let k = (self.scale).clamp(0.2, 2.0); let px = [(self.px[0] * k) as i32, (self.px[1] * k) as i32];
        let d = day_secs(); let tick = d.fract() as f32; let ease = { let x = (tick / 0.3).min(1.0) - 1.0; 1.0 + 2.4 * x * x * x + 1.4 * x * x }; let secs = d.floor() - 1.0 + ease as f64; // the second hand springs to the next second
        let hands = [secs / 120.0, secs / 10.0, secs * 6.0].map(|v| (v % 360.0).to_radians() as f32);
        let cam = Camera::new([px[0] as f32, px[1] as f32], &g.sim, &s);
        g.scene = Some(Scene { s, cam, dt, hands, px });
        let note = g.note.take(); drop(g);
        if let Some(n) = note { self.say(n) }
    }

    fn paint(&self, ui: &egui::Ui, rect: egui::Rect) {
        let stage = self.stage.clone();
        let call = egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl(); let mut g = stage.lock().unwrap(); let Stage { gfx, sim, scene, words, hub, shot, note } = &mut *g;
            let (Ok(gfx), Some(scene)) = (gfx, scene) else { return };
            if let Some(p) = words.take() { gfx.set_words(gl, &p) }
            if let Some(p) = hub.take() { gfx.set_hub(gl, &p) }
            let v = info.viewport_in_pixels(); let path = shot.take();
            match gfx.draw(gl, painter.intermediate_fbo(), [v.left_px, v.from_bottom_px, v.width_px, v.height_px], scene, sim, path.is_some()) {
                Ok(Some(p)) => { let path = path.unwrap(); *note = Some(format!("Saved {}", path.display())); thread::spawn(move || if let Err(e) = gfx::save(&path, &p) { eprintln!("{}: {e}", path.display()) }); }
                Ok(None) => {}
                Err(e) => gfx.trouble = Some(e),
            }
        });
        ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(call) });
    }

    // ---------------------------------------------------------------- panel
    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(m) = &self.mark { ui.image((m.id(), Vec2::splat(38.0))); }
            ui.label(RichText::new("RINGSURGE").font(FontId::new(22.0, FontFamily::Proportional)).color(RED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.weak(format!("{:.0} fps", self.fps)); });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Dice").on_hover_text("Roll a new look (R)").clicked() { self.dice() }
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Back")).on_hover_text("Undo the last preset, dice or reset (Z)").clicked() { self.back() }
            if ui.button("Hit").on_hover_text("A bass hit by hand (Space)").clicked() { self.hit() }
            if ui.button("Skull").on_hover_text("S").clicked() { self.skull() }
            if ui.button("Glitch").on_hover_text("G").clicked() { self.stage.lock().unwrap().sim.tear(1.0, self.s.glitch_len.max(8.0)) }
            if ui.button("Picture").on_hover_text("Save what you see to Pictures/ringsurge (P)").clicked() { self.picture() }
        });
        ui.weak("Press Tab to hide or show these controls");
        ui.weak(if self.full { "Press F or Esc to leave full screen" } else { "Press F for full screen" });
        self.meter(ui);
        ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Find a control").desired_width(f32::INFINITY));
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 190.0).max(80.0);
            if self.find.trim().is_empty() {
                egui::CollapsingHeader::new("Presets").default_open(true).show(ui, |ui| self.presets(ui));
                egui::CollapsingHeader::new("Colours").show(ui, |ui| self.colours(ui));
                for g in GROUPS { egui::CollapsingHeader::new(g).default_open(g == "Splash").show(ui, |ui| { self.extras(ui, g); self.sliders(ui, |s| s.group == g) }); }
                egui::CollapsingHeader::new("Links: let the music turn a control").show(ui, |ui| self.links(ui));
                egui::CollapsingHeader::new("Logo and words").show(ui, |ui| self.words(ui));
                egui::CollapsingHeader::new("Shaders and speed").show(ui, |ui| self.files(ui));
            } else {
                let f = self.find.trim().to_lowercase(); self.sliders(ui, |s| s.label.to_lowercase().contains(&f) || s.tip.to_lowercase().contains(&f) || s.group.to_lowercase().contains(&f));
            }
            ui.add_space(20.0);
        });
    }
    fn meter(&self, ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover()); let p = ui.painter(); p.rect_filled(r, 0.0, Color32::from_black_alpha(120));
        let w = r.width() / 48.0; let g = self.stage.lock().unwrap();
        for (i, v) in g.sim.shown.iter().enumerate() {
            let x = r.left() + i as f32 * w; let c = if i < 11 { RED } else if i < 34 { Color32::from_rgb(160, 45, 52) } else { PALE };
            p.rect_filled(egui::Rect::from_min_max(egui::pos2(x + 1.0, r.bottom() - 1.0 - v * (r.height() - 2.0)), egui::pos2(x + w - 0.5, r.bottom())), 0.0, c);
        }
        if g.sim.punch > 0.02 { p.rect_stroke(r, 0.0, Stroke::new(2.0, RED.gamma_multiply(g.sim.punch)), egui::StrokeKind::Inside); }
        if self.bars.is_none() { p.text(r.center(), Align2::CENTER_CENTER, "No sound. Play some music, or pick the built-in loop under Sound", FontId::proportional(12.0), PALE); }
    }
    fn sliders(&mut self, ui: &mut egui::Ui, want: impl Fn(&settings::Slider) -> bool) {
        let linked: Vec<String> = self.s.links.iter().map(|l| l.key.clone()).collect(); let mut changed = false;
        for p in self.s.sliders().into_iter().filter(want) {
            ui.horizontal(|ui| {
                let off = *p.value != p.neutral;
                let name = RichText::new(p.label).color(if linked.iter().any(|k| k == p.key) { RED } else if off { Color32::WHITE } else { PALE.gamma_multiply(0.8) });
                let l = ui.add_sized([112.0, 18.0], egui::Label::new(name).sense(egui::Sense::click()).truncate());
                if l.on_hover_text(format!("{}{}Double-click for the normal value", p.tip, if p.tip.is_empty() { "" } else { "\n" })).double_clicked() { *p.value = p.neutral; changed = true }
                changed |= ui.add(egui::Slider::new(p.value, p.lo..=p.hi).max_decimals(2)).changed();
            });
        }
        if changed && !self.name.ends_with('*') { self.name.push('*') }
    }
    fn presets(&mut self, ui: &mut egui::Ui) {
        let mut pick = None; let mut gone = None;
        ui.horizontal_wrapped(|ui| for (i, (n, s)) in settings::built_in().into_iter().enumerate() {
            if ui.selectable_label(self.name.trim_end_matches('*') == n, n).on_hover_text(format!("Key {}", (i + 1) % 10)).clicked() { pick = Some((n.to_string(), s.keeping(&self.s))) }
        });
        if !self.own.is_empty() {
            ui.weak("Yours (right-click to delete)");
            ui.horizontal_wrapped(|ui| for (n, s) in &self.own {
                let r = ui.selectable_label(self.name.trim_end_matches('*') == n, n); if r.clicked() { pick = Some((n.clone(), s.clone())) }
                r.context_menu(|ui| if ui.button(format!("Delete {n}")).clicked() { gone = Some(n.clone()); ui.close() });
            });
        }
        if let Some((n, s)) = pick { self.load(&n, s) }
        if let Some(n) = gone { match std::fs::remove_file(config_dir().join(format!("presets/{n}.json"))) { Ok(()) => { self.own.remove(&n); } Err(e) => self.say(e.to_string()) } }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("Name for this look").desired_width(170.0));
            let n: String = self.new_name.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(40).collect();
            if ui.add_enabled(!n.is_empty(), egui::Button::new(if self.own.contains_key(&n) { "Replace" } else { "Save" })).clicked() {
                match write(config_dir().join(format!("presets/{n}.json")), &serde_json::to_string_pretty(&self.s).unwrap()) { Ok(()) => { self.own.insert(n.clone(), self.s.clone()); self.name = n.clone(); self.new_name.clear(); self.say(format!("Saved {n}")) } Err(e) => self.say(e) }
            }
        });
    }
    fn colours(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| for (n, a, b) in PALETTES {
            let (r, c) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), egui::Sense::click()); let col = |c: [f32; 3]| Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
            let mid = r.left() + r.width() * 0.62; let p = ui.painter();
            p.rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(mid, r.bottom())), 0.0, col(a)); p.rect_filled(egui::Rect::from_min_max(egui::pos2(mid, r.top()), r.max), 0.0, col(b));
            if self.s.ink == a && self.s.bone == b { p.rect_stroke(r, 0.0, Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside); }
            if c.on_hover_text(n).clicked() { (self.s.ink, self.s.bone) = (a, b) }
        });
        ui.horizontal(|ui| { ui.color_edit_button_rgb(&mut self.s.ink); ui.label("Main"); ui.add_space(12.0); ui.color_edit_button_rgb(&mut self.s.bone); ui.label("Second, also tints the metal"); });
        self.sliders(ui, |p| p.key == "hue" || p.key == "hue_speed");
    }
    fn extras(&mut self, ui: &mut egui::Ui, group: &str) {
        let choose = |ui: &mut egui::Ui, label: &str, v: &mut usize, names: &[&str]| { ui.horizontal(|ui| { ui.add_sized([112.0, 18.0], egui::Label::new(label)); egui::ComboBox::from_id_salt(label).selected_text(names[(*v).min(names.len() - 1)]).show_ui(ui, |ui| for (i, n) in names.iter().enumerate() { ui.selectable_value(v, i, *n); }); }); };
        let s = &mut self.s;
        match group {
            "Splash" => choose(ui, "Made of", &mut s.splash_ink, &["Everything mixed", "Liquid", "Torn picture", "Data"]),
            "Spectrum" => choose(ui, "Bar style", &mut s.bar_style, &["Mixed", "Slabs", "Stacks", "Hairs"]),
            "Rings" => { ui.checkbox(&mut s.hands, "Clock hands"); }
            "Camera" => { ui.checkbox(&mut s.centred, "Rings in the middle of the screen"); }
            "Skull" => { ui.checkbox(&mut s.skull_always, "Always there"); choose(ui, "Place", &mut s.skull_place, &["Anywhere", "Middle"]) }
            "Trails and mirrors" => choose(ui, "Mirror", &mut s.mirror, &["Off", "Left and right", "Four ways"]),
            "Sound" => {
                let mut g = self.ear.lock().unwrap(); let now = g.source.clone();
                let label = match &now { Source::Speakers => "What the speakers play".to_string(), Source::Demo => "Built-in loop (silent)".into(), Source::Device(d) => self.devices.iter().find(|x| x.0 == *d).map_or(d.clone(), |x| x.1.clone()) };
                egui::ComboBox::from_id_salt("source").width(ui.available_width() - 10.0).selected_text(label).truncate().show_ui(ui, |ui| {
                    ui.selectable_value(&mut g.source, Source::Speakers, "What the speakers play"); ui.selectable_value(&mut g.source, Source::Demo, "Built-in loop (silent)");
                    for (id, n) in &self.devices { ui.selectable_value(&mut g.source, Source::Device(id.clone()), n); }
                });
                ui.weak(g.status.clone()); drop(g);
                if ui.button("Look for devices again").clicked() { self.devices = os::devices() }
            }
            _ => {}
        }
    }
    fn links(&mut self, ui: &mut egui::Ui) {
        let names: Vec<(&str, String)> = self.s.sliders().iter().filter(|p| p.group != "Sound").map(|p| (p.key, format!("{}: {}", p.group, p.label))).collect(); let mut gone = None;
        for (i, l) in self.s.links.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("ear").width(110.0).selected_text(l.ear.name()).show_ui(ui, |ui| for e in Ear::ALL { ui.selectable_value(&mut l.ear, e, e.name()); });
                    egui::ComboBox::from_id_salt("key").width(ui.available_width() - 45.0).truncate().selected_text(names.iter().find(|n| n.0 == l.key).map_or("?", |n| &n.1)).show_ui(ui, |ui| for (k, n) in &names { ui.selectable_value(&mut l.key, k.to_string(), n); });
                    if ui.button("x").on_hover_text("Remove").clicked() { gone = Some(i) }
                });
                ui.horizontal(|ui| { ui.add_sized([112.0, 18.0], egui::Label::new("Amount")); ui.add(egui::Slider::new(&mut l.amount, -1.0..=1.0).max_decimals(2)); });
            });
        }
        if let Some(i) = gone { self.s.links.remove(i); }
        if ui.button("Add a link").clicked() { self.s.links.push(Link { ear: Ear::Bass, key: "zoom".into(), amount: 0.1 }) }
    }
    fn words(&mut self, ui: &mut egui::Ui) {
        ui.label("In the middle of the rings");
        ui.horizontal_wrapped(|ui| for (h, n) in [(Hub::Logo, "Ringsurge"), (Hub::Picture, "Your picture"), (Hub::Text, "Your word"), (Hub::Empty, "Nothing")] { ui.selectable_value(&mut self.s.hub, h, n); });
        if self.s.hub == Hub::Text { ui.add(egui::TextEdit::singleline(&mut self.s.hub_text).char_limit(12)); }
        if self.s.hub == Hub::Picture {
            ui.horizontal(|ui| {
                if ui.button("Choose...").clicked() {
                    let (picked, ctx) = (self.picked.clone(), ui.ctx().clone());
                    thread::spawn(move || if let Some(p) = rfd::FileDialog::new().set_title("Picture for the middle of the rings").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg"]).pick_file() { *picked.lock().unwrap() = Some(p.display().to_string()); ctx.request_repaint() });
                }
                ui.add(egui::TextEdit::singleline(&mut self.s.hub_picture).hint_text("or type where it is").desired_width(f32::INFINITY));
            });
            ui.checkbox(&mut self.s.hub_colours, "Keep its own colours").on_hover_text("Off: drawn in the two colours of the look");
            ui.checkbox(&mut self.s.hub_round, "Cut to a circle").on_hover_text("Good for photos");
        }
        if self.s.hub != Hub::Empty { self.sliders(ui, |p| p.key == "hub_size") }
        ui.separator();
        ui.checkbox(&mut self.s.say_song, "Show each new song"); ui.checkbox(&mut self.s.say_time, "Show the time every 5 minutes");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.s.message).hint_text("Say something").char_limit(160).desired_width(170.0));
            if ui.add_enabled(!self.s.message.trim().is_empty(), egui::Button::new("Show")).clicked() { let m = self.s.message.clone(); self.letters(|w, h| words::title(w, h, &m, ""), 60) }
            if ui.button("Time").on_hover_text("T").clicked() { self.tell_time() }
        });
        if self.stage.lock().unwrap().sim.talking() && ui.button("Take the words away").clicked() { self.stage.lock().unwrap().sim.quiet_words() }
    }
    fn files(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| { ui.add_sized([112.0, 18.0], egui::Label::new("Sharpness")); ui.add(egui::Slider::new(&mut self.scale, 0.25..=2.0).max_decimals(2)); });
        ui.weak("Lower it if the picture stutters.");
        ui.label("Edit the shaders while they run: every save shows at once. Delete a file to get the original back.");
        if ui.button("Put the shaders in a folder and open it").clicked() {
            let d = gfx::shader_dir(); let mut bad = None;
            for (n, t) in gfx::SHADERS { if !d.join(n).exists() && let Err(e) = write(d.join(n), t) { bad = Some(e) } }
            self.say(bad.unwrap_or(format!("Shaders are in {}", d.display()))); os::open_folder(&d);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); let rect = ctx.content_rect();
        self.keys(&ctx);
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_down()) { self.moved = Instant::now() }
        self.advance(&ctx, rect); self.paint(ui, rect);
        if ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) && !ctx.egui_wants_pointer_input() { self.full = !self.full; ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full)) }
        if self.panel {
            let frame = egui::Frame::new().fill(Color32::from_rgba_unmultiplied(12, 10, 11, 232)).inner_margin(12.0).stroke(Stroke::new(1.0, Color32::from_rgb(81, 31, 34)));
            egui::Panel::right("panel").default_size(380.0).min_size(330.0).frame(frame).show(ui, |ui| self.panel(ui));
        } else if self.moved.elapsed().as_millis() > 1500 { ctx.set_cursor_icon(egui::CursorIcon::None) }
        let trouble = match &self.stage.lock().unwrap().gfx { Ok(g) => g.trouble.clone(), Err(e) => Some(e.clone()) };
        let note = trouble.map(|t| (t, true)).or((self.note_at.elapsed().as_secs() < 4 && !self.note.is_empty()).then(|| (self.note.clone(), false)));
        if let Some((t, bad)) = note {
            egui::Area::new(egui::Id::unique("note")).anchor(Align2::LEFT_BOTTOM, [16.0, -16.0]).show(&ctx, |ui| egui::Frame::new().fill(Color32::from_black_alpha(225)).inner_margin(10.0).show(ui, |ui| { ui.set_max_width(700.0); ui.colored_label(if bad { RED } else { PALE }, t) }));
        }
        if self.kept_at.elapsed().as_secs() >= 5 { self.keep() }
        ctx.request_repaint();
    }
    fn on_exit(&mut self, _: Option<&glow::Context>) {
        self.keep();
        thread::sleep(Duration::from_millis(if self.sheet.is_some() { 600 } else { 0 })); // the last picture is still being written
    }
}

/// Black, red and square, in the desktop's own letters.
fn dress(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("chakra".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/ChakraPetch-Medium.ttf"))));
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "chakra".into()); ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals; let line = Color32::from_rgb(81, 31, 34);
        v.selection.bg_fill = Color32::from_rgb(150, 30, 40); v.selection.stroke = Stroke::new(1.0, Color32::WHITE); v.slider_trailing_fill = true; v.hyperlink_color = RED;
        v.window_fill = Color32::from_rgb(16, 14, 15); v.window_stroke = Stroke::new(1.0, line); v.window_corner_radius = CornerRadius::ZERO; v.menu_corner_radius = CornerRadius::ZERO; v.extreme_bg_color = Color32::from_rgb(8, 7, 7);
        for (w, bg) in [(&mut v.widgets.noninteractive, 18), (&mut v.widgets.inactive, 38), (&mut v.widgets.hovered, 58), (&mut v.widgets.active, 80), (&mut v.widgets.open, 46)] {
            w.corner_radius = CornerRadius::ZERO; w.bg_fill = Color32::from_rgb(bg, bg * 3 / 4, bg * 3 / 4 + 2); w.weak_bg_fill = w.bg_fill; w.fg_stroke.color = PALE;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, line); v.widgets.hovered.bg_stroke = Stroke::new(1.0, RED);
        s.spacing.item_spacing = Vec2::new(7.0, 5.0);
    });
}

struct Options { source: Source, preset: Option<String>, sheet: Option<PathBuf>, hide: bool, full: bool }
const HELP: &str = "ringsurge: music visualiser made from the ring clock wallpaper
  --preset NAME   start with this look       --list      names of all looks
  --demo          built-in silent loop       --hide      start without the panel
  --listen SECS   print what is heard       --version
  --full          start in full screen       --sheet DIR save a picture of every built-in look, then quit
Keys: Tab panel, F full screen, Space hit, S skull, G glitch, T time, R dice, Z back, P picture, 1-0 presets";

/// `--listen`: is there sound, and what is in it? For finding faults without a window.
fn listen(source: Source, secs: u32) {
    for (_, n) in os::devices() { println!("device: {n}") }
    let ear = audio::start(source); let (mut hits, mut loud) = ([0; 3], 0.0f32);
    for _ in 0..secs {
        thread::sleep(Duration::from_secs(1)); let mut g = ear.lock().unwrap();
        for h in g.hits.drain(..) { hits[match h { audio::Hit::Bass { .. } => 0, audio::Hit::Mid => 1, audio::Hit::High => 2 }] += 1 }
        let top = g.bars.map(|b| (0..b.len()).max_by(|x, y| b[*x].total_cmp(&b[*y])).map_or((0, 0.0), |i| (i, b[i]))); if let Some((_, v)) = top { loud = loud.max(v) }
        println!("{}: {}", g.status, top.map_or("silence".into(), |(i, v)| format!("loudest in band {i} ({v:.2})")));
    }
    println!("bass {} mids {} highs {} loudest {loud:.2} song {:?}", hits[0], hits[1], hits[2], os::song());
}

fn main() {
    os::use_console();
    let mut o = Options { source: Source::Speakers, preset: None, sheet: None, hide: false, full: false }; let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--demo" => o.source = Source::Demo, "--hide" => o.hide = true, "--full" => o.full = true, "--preset" => o.preset = a.next(),
            "--sheet" => { o.sheet = a.next().map(PathBuf::from); if let Some(d) = &o.sheet { let _ = std::fs::create_dir_all(d); } }
            "--list" => { for (n, _) in settings::built_in() { println!("{n}") } return }
            "--help" | "-h" => { println!("{HELP}"); return }
            "--version" | "-V" => { println!("ringsurge {}", env!("CARGO_PKG_VERSION")); return }
            "--listen" => return listen(o.source, a.next().and_then(|n| n.parse().ok()).unwrap_or(5)),
            _ => { eprintln!("unknown option {x}\n{HELP}"); std::process::exit(2) }
        }
    }
    let view = egui::ViewportBuilder::default().with_title("Ringsurge").with_app_id("ringsurge").with_inner_size([1600.0, 900.0]).with_min_inner_size([480.0, 320.0]).with_fullscreen(o.full);
    let view = match gfx::decode(ICON) { Ok(p) => view.with_icon(egui::IconData { width: p.w as u32, height: p.h as u32, rgba: p.rgba }), Err(_) => view };
    let full = o.full;
    let end = eframe::run_native("ringsurge", eframe::NativeOptions { viewport: view, ..Default::default() }, Box::new(move |cc| { let mut a = App::new(cc, o); a.full = full; Ok(Box::new(a)) }));
    if let Err(e) = end {
        eprintln!("{e}");
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Ringsurge").set_description(format!("Ringsurge cannot start: {e}\n\nIt needs a graphics driver with OpenGL 3.3.")).show();
        std::process::exit(1);
    }
}
