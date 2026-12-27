//! OpenGL: four passes, rings -> surge -> trail -> final. Shaders lying in ~/.config/ringsurge/shaders replace the built-in ones while the program runs.
use crate::{settings::{BONE, INK, Settings}, sim::{Camera, Sim}, words::Picture};
use eframe::glow::{self, HasContext, NativeFramebuffer, NativeProgram, NativeTexture, NativeUniformLocation, NativeVertexArray};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, time::{Instant, SystemTime}};

type R<T> = Result<T, String>;
pub const SHADERS: [(&str, &str); 4] = [
    ("rings.frag", include_str!("../shaders/rings.frag")), ("surge.frag", include_str!("../shaders/surge.frag")),
    ("trail.frag", include_str!("../shaders/trail.frag")), ("final.frag", include_str!("../shaders/final.frag")),
];
const VERTEX: &str = "#version 330 core\nout vec2 pos;\nvoid main() { vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0); pos = p * 0.5 + 0.5; gl_Position = vec4(p, 0.0, 1.0); }\n";

struct Program { id: NativeProgram, at: RefCell<HashMap<&'static str, Option<NativeUniformLocation>>> }
struct Target { fbo: NativeFramebuffer, tex: NativeTexture }

pub struct Gfx {
    programs: Vec<Program>, stamps: [Option<SystemTime>; 4], looked: Instant, pub trouble: Option<String>,
    vao: NativeVertexArray, map: NativeTexture, base: NativeTexture, skull: NativeTexture, hub: NativeTexture, hub_size: [f32; 2], words: NativeTexture,
    size: [i32; 2], targets: Vec<Target>, flip: usize,
}
/// Everything one picture needs.
pub struct Scene { pub s: Settings, pub cam: Camera, pub dt: f32, pub hands: [f32; 3], pub px: [i32; 2] }

pub fn shader_dir() -> PathBuf { crate::config_dir().join("shaders") }

pub fn decode(bytes: &[u8]) -> R<Picture> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes)); d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("picture too large")?]; let i = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let rgba = match i.color_type { png::ColorType::Rgba => buf, png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(), t => return Err(format!("unexpected colours: {t:?}")) };
    Ok(Picture { w: i.width as usize, h: i.height as usize, rgba })
}

unsafe fn upload(gl: &glow::Context, tex: NativeTexture, p: &Picture) { unsafe {
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, p.w as i32, p.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&p.rgba)));
    gl.generate_mipmap(glow::TEXTURE_2D);
    for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::MIRRORED_REPEAT), (glow::TEXTURE_WRAP_T, glow::MIRRORED_REPEAT)] {
        gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
    }
} }
unsafe fn compile(gl: &glow::Context, name: &str, frag: &str) -> R<Program> { unsafe {
    let id = gl.create_program()?; let mut parts = vec![]; let mut bad = None;
    for (kind, src) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, frag)] {
        let s = gl.create_shader(kind)?; gl.shader_source(s, src); gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) { bad = Some(gl.get_shader_info_log(s)) }
        gl.attach_shader(id, s); parts.push(s);
    }
    if bad.is_none() { gl.link_program(id); if !gl.get_program_link_status(id) { bad = Some(gl.get_program_info_log(id)) } }
    for s in parts { gl.detach_shader(id, s); gl.delete_shader(s) }
    if let Some(b) = bad { gl.delete_program(id); return Err(format!("{name}: {}", b.trim())) }
    Ok(Program { id, at: RefCell::default() })
} }

/// Sets uniforms of the program in use.
struct Set<'a> { gl: &'a glow::Context, p: &'a Program, unit: u32 }
impl Set<'_> {
    fn at(&self, n: &'static str) -> Option<NativeUniformLocation> { *self.p.at.borrow_mut().entry(n).or_insert_with(|| unsafe { self.gl.get_uniform_location(self.p.id, n) }) }
    fn f(&self, n: &'static str, v: &[f32]) { unsafe {
        let l = self.at(n);
        match v.len() { 1 => self.gl.uniform_1_f32_slice(l.as_ref(), v), 2 => self.gl.uniform_2_f32_slice(l.as_ref(), v), 3 => self.gl.uniform_3_f32_slice(l.as_ref(), v), 4 => self.gl.uniform_4_f32_slice(l.as_ref(), v), _ => self.gl.uniform_1_f32_slice(l.as_ref(), v) }
    } }
    fn i(&self, n: &'static str, v: i32) { unsafe { self.gl.uniform_1_i32(self.at(n).as_ref(), v) } }
    fn tex(&mut self, n: &'static str, t: NativeTexture) { unsafe { self.gl.active_texture(glow::TEXTURE0 + self.unit); self.gl.bind_texture(glow::TEXTURE_2D, Some(t)); } self.i(n, self.unit as i32); self.unit += 1 }
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> R<Self> { unsafe {
        let mut programs = vec![]; for (n, s) in SHADERS { programs.push(compile(gl, n, s)?) }
        let load = |b: &[u8]| -> R<NativeTexture> { let t = gl.create_texture()?; upload(gl, t, &decode(b)?); Ok(t) };
        let empty = || -> R<NativeTexture> { let t = gl.create_texture()?; upload(gl, t, &Picture { w: 1, h: 1, rgba: vec![0; 4] }); Ok(t) };
        Ok(Self {
            programs, stamps: [None; 4], looked: Instant::now(), trouble: None, vao: gl.create_vertex_array()?,
            map: load(include_bytes!("../assets/rotor-map.png"))?, base: load(include_bytes!("../assets/rotor-base.png"))?, skull: load(include_bytes!("../assets/skull.png"))?,
            hub: empty()?, hub_size: [1.0; 2], words: empty()?, size: [0; 2], targets: vec![], flip: 0,
        })
    } }
    pub fn set_words(&self, gl: &glow::Context, p: &Picture) { unsafe { upload(gl, self.words, p) } }
    pub fn set_hub(&mut self, gl: &glow::Context, p: &Picture) { self.hub_size = p.fit(if p.w == p.h { 99.0 } else { 91.0 }); unsafe { upload(gl, self.hub, p) } }

    /// Picks up edited shader files. A broken one is reported and the last good one stays.
    fn reload(&mut self, gl: &glow::Context) {
        if self.looked.elapsed().as_millis() < 400 { return }
        self.looked = Instant::now();
        for (i, (name, own)) in SHADERS.iter().enumerate() {
            let path = shader_dir().join(name); let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if stamp == self.stamps[i] { continue }
            self.stamps[i] = stamp;
            let text = if stamp.is_some() { std::fs::read_to_string(&path).unwrap_or_default() } else { own.to_string() };
            match unsafe { compile(gl, name, &text) } { Ok(p) => { unsafe { gl.delete_program(self.programs[i].id) } self.programs[i] = p; self.trouble = None } Err(e) => self.trouble = Some(e) }
        }
    }
    unsafe fn target(gl: &glow::Context, px: [i32; 2], float: bool) -> R<Target> { unsafe {
        let (tex, fbo) = (gl.create_texture()?, gl.create_framebuffer()?);
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        let (inner, kind) = if float { (glow::RGBA16F, glow::HALF_FLOAT) } else { (glow::RGBA8, glow::UNSIGNED_BYTE) };
        gl.tex_image_2d(glow::TEXTURE_2D, 0, inner as i32, px[0], px[1], 0, glow::RGBA, kind, glow::PixelUnpackData::Slice(None));
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::MIRRORED_REPEAT), (glow::TEXTURE_WRAP_T, glow::MIRRORED_REPEAT)] { gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32) }
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE { return Err("the graphics driver refuses the drawing buffer".into()) }
        gl.clear_color(0.0, 0.0, 0.0, 1.0); gl.clear(glow::COLOR_BUFFER_BIT);
        Ok(Target { fbo, tex })
    } }
    fn pass(&self, gl: &glow::Context, program: usize, to: Option<NativeFramebuffer>, area: [i32; 4], set: impl FnOnce(&mut Set)) { unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, to); gl.viewport(area[0], area[1], area[2], area[3]);
        let p = &self.programs[program]; gl.use_program(Some(p.id)); set(&mut Set { gl, p, unit: 0 }); gl.draw_arrays(glow::TRIANGLES, 0, 3);
    } }

    /// Draws into `screen` at `area`. `shot`: also hand back the picture, rows from the top.
    pub fn draw(&mut self, gl: &glow::Context, screen: Option<NativeFramebuffer>, area: [i32; 4], c: &Scene, sim: &Sim, shot: bool) -> R<Option<Picture>> { unsafe {
        self.reload(gl);
        for x in [glow::BLEND, glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::CULL_FACE, glow::FRAMEBUFFER_SRGB] { gl.disable(x) }
        gl.bind_vertex_array(Some(self.vao));
        if self.size != c.px {
            for t in self.targets.drain(..) { gl.delete_framebuffer(t.fbo); gl.delete_texture(t.tex) }
            for float in [false, false, true, true] { self.targets.push(Self::target(gl, c.px, float)?) }
            self.size = c.px;
        }
        let (s, cam, full) = (&c.s, &c.cam, [0, 0, c.px[0], c.px[1]]); let px = [c.px[0] as f32, c.px[1] as f32];
        let [a0, a1, a2] = sim.age; let force: [f32; 3] = std::array::from_fn(|i| sim.force[i] * (1.0 - sim.age[i]));
        let wave = [a0 * 1300.0, a1 * 1300.0, a2 * 1300.0, sim.seed_hit];
        let see = |u: &Set| { u.f("px", &px); u.f("view", &cam.view); u.f("focus", &cam.focus); u.f("turnCam", &cam.turn); };
        let rad: [f32; 4] = std::array::from_fn(|i| (sim.turn[i] + sim.slip[i]).to_radians());
        let words = sim.words;
        self.pass(gl, 0, Some(self.targets[0].fbo), full, |u| {
            see(u); u.f("spin", &rad); u.f("hands", &[c.hands[0], c.hands[1], c.hands[2], s.hands as u8 as f32]);
            for (n, v) in [("intro", 1.0), ("heat", s.heat), ("night", s.night), ("gauge", -1.0), ("mark", if s.hub == crate::settings::Hub::Empty || words > 0.0 { 0.0 } else { 1.0 }), ("bass", (sim.beat * 0.45 + sim.punch * 0.75).min(1.0) * s.current), ("kMetal", s.metal)] { u.f(n, &[v]) }
            // the hits light the channels for their own, fixed time: undo the hang time of the splash
            u.f("wave", &[wave[0] * s.life, wave[1], wave[2], wave[3]]); u.f("wavePow", &[force[0], force[1], force[2], 0.0]);
            u.tex("map", self.map); u.tex("base", self.base); u.tex("logo", self.hub);
            u.f("markSize", &self.hub_size.map(|v| v * s.hub_size)); u.f("markRaw", &[(s.hub == crate::settings::Hub::Picture && s.hub_colours) as u8 as f32]);
        });
        let accent = INK.map(|v| v / (1.0 + 0.45 * s.night));
        self.pass(gl, 1, Some(self.targets[1].fbo), full, |u| {
            see(u); u.f("mouse", &sim.mouse); u.f("accent", &[accent[0], accent[1], accent[2], 1.0]); u.f("accent2", &[BONE[0], BONE[1], BONE[2], 1.0]);
            for (n, v) in [
                ("glow", sim.glow), ("beat", sim.beat), ("level", sim.level), ("glitch", sim.glitch), ("seed", sim.glitch_seed), ("hour", words), ("flow", sim.flow), ("sound", sim.sound * (1.0 - 0.85 * words)),
                ("punch", sim.punch), ("mid", sim.mid), ("high", sim.high), ("midTick", sim.mid_tick), ("highTick", sim.high_tick), ("tickSeed", sim.tick_seed), ("skull", sim.skull), ("skullSeed", sim.skull_seed), ("skullTurn", sim.skull_turn),
                ("kReach", s.reach), ("kDrops", s.drops), ("kSharp", s.spikes), ("kArms", s.arms), ("kSwirl", s.swirl), ("kShatter", s.shatter), ("kDrag", s.drag), ("kSplash", s.splash), ("kPush", s.push), ("kVolt", s.volt),
                ("kHeight", s.height), ("kSpan", s.span), ("kBars", s.bars), ("kTicks", s.ticks), ("kEdges", s.edges), ("kPulse", s.pulse), ("kSplit", s.split),
            ] { u.f(n, &[v]) }
            u.i("kStyle", s.bar_style as i32); u.i("kInk", s.splash_ink as i32);
            u.f("wave", &wave); u.f("wavePow", &[force[0], force[1], force[2], sim.seed_old]); u.f("waveAge", &[a0, a1, a2, 1.0]);
            u.f("skullBox", &sim.skull_box); u.f("bands", &sim.shown);
            u.tex("src", self.targets[0].tex); u.tex("wordTex", self.words); u.tex("skullTex", self.skull);
        });
        self.flip ^= 1; let (now, past) = (2 + self.flip, 3 - self.flip); let sixty = (c.dt * 60.0).clamp(0.05, 4.0);
        self.pass(gl, 2, Some(self.targets[now].fbo), full, |u| {
            u.f("px", &px); u.f("hub", &cam.hub);
            for (n, v) in [("keep", if s.trails > 0.001 { s.trails.powf(sixty) } else { 0.0 }), ("zoom", s.trail_zoom * 0.05 * sixty), ("spin", s.trail_spin * 0.05 * sixty), ("ripple", s.ripple), ("time", sim.time)] { u.f(n, &[v]) }
            u.tex("now", self.targets[1].tex); u.tex("past", self.targets[past].tex);
        });
        let tex = self.targets[now].tex;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, if s.bloom > 0.003 { gl.generate_mipmap(glow::TEXTURE_2D); glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR } as i32);
        let ink = turn_hue(s.ink, s.hue + sim.hue);
        let last = |to: Option<NativeFramebuffer>, area: [i32; 4], flip: f32| self.pass(gl, 3, to, area, |u| {
            u.f("px", &px); u.f("hub", &cam.hub);
            for (n, v) in [
                ("time", sim.time % 61.7), ("punch", sim.punch), ("folds", s.folds), ("mirror", s.mirror as f32), ("foldSpin", sim.fold), ("pixel", s.pixel), ("chroma", s.chroma), ("bloom", s.bloom), ("scan", s.scan), ("grain", s.grain),
                ("vignette", s.vignette), ("bright", s.bright), ("contrast", s.contrast), ("satur", s.satur), ("negative", s.negative), ("poster", s.poster), ("flip", flip),
            ] { u.f(n, &[v]) }
            u.f("red0", &INK); u.f("bone0", &BONE); u.f("red1", &ink); u.f("bone1", &s.bone); u.tex("now", tex);
        });
        last(screen, area, 1.0);
        let mut picture = None;
        if shot {
            let t = Self::target(gl, c.px, false)?; last(Some(t.fbo), full, 0.0);
            let mut p = Picture { w: c.px[0] as usize, h: c.px[1] as usize, rgba: vec![0; (c.px[0] * c.px[1] * 4) as usize] };
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1); gl.read_pixels(0, 0, c.px[0], c.px[1], glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut p.rgba)));
            gl.delete_framebuffer(t.fbo); gl.delete_texture(t.tex); picture = Some(p);
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, screen); gl.active_texture(glow::TEXTURE0);
        Ok(picture)
    } }
}

fn turn_hue(c: [f32; 3], deg: f32) -> [f32; 3] {
    if deg.abs() < 0.01 { return c }
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); let d = hi - lo; if d < 1e-4 { return c }
    let h = if hi == c[0] { (c[1] - c[2]) / d } else if hi == c[1] { 2.0 + (c[2] - c[0]) / d } else { 4.0 + (c[0] - c[1]) / d } * 60.0 + deg;
    let f = |n: f32| { let k = (n + h / 60.0).rem_euclid(6.0); hi - d * k.min(4.0 - k).clamp(0.0, 1.0) };
    [f(5.0), f(3.0), f(1.0)]
}

pub fn save(path: &std::path::Path, p: &Picture) -> R<()> {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.set_compression(png::Compression::Fast);
    e.write_header().and_then(|mut w| w.write_image_data(&p.rgba)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hue_goes_round() {
        assert!(turn_hue(INK, 360.0).iter().zip(INK).all(|(a, b)| (a - b).abs() < 1e-3));
        let g = turn_hue([1.0, 0.0, 0.0], 120.0); assert!(g[1] > 0.99 && g[0] < 0.01 && g[2] < 0.01, "{g:?}");
    }
    #[test]
    fn art_opens() { for b in [&include_bytes!("../assets/skull.png")[..], include_bytes!("../assets/rotor-map.png"), include_bytes!("../assets/mark.png")] { decode(b).unwrap(); } }
}
