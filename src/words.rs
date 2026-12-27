//! Words torn into the picture: white letters on nothing, laid out as in the wallpaper.
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};

pub struct Picture { pub w: usize, pub h: usize, pub rgba: Vec<u8> }
fn font() -> FontRef<'static> { FontRef::try_from_slice(include_bytes!("../assets/ChakraPetch-Bold.ttf")).expect("the built-in font is fine") }

fn width(f: &FontRef, text: &str, size: f32) -> f32 {
    let s = f.as_scaled(PxScale::from(size)); let mut last: Option<GlyphId> = None; let mut x = 0.0;
    for c in text.chars() { let g = s.glyph_id(c); if let Some(l) = last { x += s.kern(l, g) } x += s.h_advance(g); last = Some(g) }
    x
}
impl Picture {
    fn new(w: usize, h: usize) -> Self { Self { w, h, rgba: vec![0; w * h * 4] } }
    /// y = the line the letters stand on
    fn put(&mut self, f: &FontRef, text: &str, size: f32, mut x: f32, y: f32) {
        let s = f.as_scaled(PxScale::from(size)); let mut last: Option<GlyphId> = None;
        for c in text.chars() {
            let id = s.glyph_id(c); if let Some(l) = last { x += s.kern(l, id) }
            if let Some(o) = f.outline_glyph(id.with_scale_and_position(size, point(x, y))) {
                let b = o.px_bounds();
                o.draw(|gx, gy, v| {
                    let (px, py) = (gx as i64 + b.min.x as i64, gy as i64 + b.min.y as i64);
                    if px >= 0 && py >= 0 && (px as usize) < self.w && (py as usize) < self.h {
                        let i = (py as usize * self.w + px as usize) * 4; let v = (v.clamp(0.0, 1.0) * 255.0) as u8;
                        for k in 0..4 { self.rgba[i + k] = self.rgba[i + k].max(v) }
                    }
                });
            }
            x += s.h_advance(id); last = Some(id);
        }
    }
}
fn cut(f: &FontRef, text: &str, size: f32, room: f32) -> String {
    if width(f, text, size) <= room { return text.into() }
    let mut t: String = text.into(); while !t.is_empty() && width(f, &(t.clone() + "..."), size) > room { t.pop(); } t.trim_end().to_string() + "..."
}
fn wrap(f: &FontRef, text: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match lines.last_mut() { Some(l) if width(f, &format!("{l} {word}"), size) <= room => { l.push(' '); l.push_str(word) } _ => lines.push(word.into()) }
    }
    lines
}

/// The time: big digits, small AM/PM.
pub fn clock(w: usize, h: usize, big: &str, small: &str) -> Picture {
    let (f, wf) = (font(), w.min(h * 16 / 9) as f32); let mut p = Picture::new(w, h);
    let (a, b, gap) = (wf * 0.36, wf * 0.108, wf * 0.015); let all = width(&f, big, a) + gap + width(&f, small, b);
    let (x, y) = ((w as f32 - all) / 2.0, h as f32 * 0.43 + a * 0.27);
    p.put(&f, big, a, x, y); p.put(&f, small, b, x + width(&f, big, a) + gap, y); p
}
/// A title over at most three lines, as large as it fits, and a line below.
pub fn title(w: usize, h: usize, big: &str, sub: &str) -> Picture {
    let (f, wf, big) = (font(), w.min(h * 16 / 9) as f32, big.to_uppercase()); let mut p = Picture::new(w, h);
    let (room, tall) = (w as f32 * 0.88, wf * 0.36); let mut size = wf * 0.18; let mut lines = wrap(&f, &big, size, room);
    while size > 24.0 && (lines.len() > 3 || lines.len() as f32 * size * 0.86 > tall || lines.iter().any(|l| width(&f, l, size) > room)) { size *= 0.94; lines = wrap(&f, &big, size, room) }
    lines.truncate(3);
    let step = size * 0.86; let small = wf * 0.054; let block = step * lines.len() as f32 + if sub.is_empty() { 0.0 } else { small * 1.2 };
    let mut y = h as f32 * 0.43 - block / 2.0 + size * 0.68;
    for l in &lines { let l = cut(&f, l, size, room); p.put(&f, &l, size, (w as f32 - width(&f, &l, size)) / 2.0, y); y += step }
    let sub = cut(&f, sub, small, room); p.put(&f, &sub, small, (w as f32 - width(&f, &sub, small)) / 2.0, y - step + small * 1.35 + size * 0.05); p
}
impl Picture {
    /// Size at which everything visible lies within `radius` of the middle.
    pub fn fit(&self, radius: f32) -> [f32; 2] {
        let (w, h) = (self.w as f32, self.h as f32); let mut far = 1.0f32;
        for y in 0..self.h { for x in 0..self.w { if self.rgba[(y * self.w + x) * 4 + 3] > 40 { far = far.max((x as f32 + 0.5 - w / 2.0).hypot(y as f32 + 0.5 - h / 2.0)) } } }
        [w * radius / far, h * radius / far]
    }
}
/// SVG to PNG, 1024 pixels on the long side.
fn drawing(svg: &[u8]) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia::{Pixmap, Transform}, usvg};
    let t = usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| e.to_string())?; let (w, h) = (t.size().width(), t.size().height()); let k = 1024.0 / w.max(h);
    let mut p = Pixmap::new(((w * k) as u32).max(1), ((h * k) as u32).max(1)).ok_or("odd size")?; resvg::render(&t, Transform::from_scale(k, k), &mut p.as_mut()); p.encode_png().map_err(|e| e.to_string())
}
/// A picture file for the hub: PNG, JPEG, WebP, GIF, BMP, or SVG. `round`: cut to a circle.
pub fn file(path: &str, round: bool) -> Result<Picture, String> {
    let path = path.trim().trim_start_matches("file://"); let bad = |e: String| format!("Cannot use {path}: {e}");
    let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
    let bytes = if path.to_lowercase().ends_with(".svg") { drawing(&bytes).map_err(bad)? } else { bytes };
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| bad(e.to_string()))?;
    let mut limits = image::Limits::default(); limits.max_image_width = Some(16384); limits.max_image_height = Some(16384); r.limits(limits);
    let mut i = r.decode().map_err(|e| bad(e.to_string()))?;
    if i.width().max(i.height()) > 1024 { i = i.thumbnail(1024, 1024) }
    if round { let n = i.width().min(i.height()); i = i.crop_imm((i.width() - n) / 2, (i.height() - n) / 2, n, n) }
    let (w, h) = (i.width() as usize, i.height() as usize); let mut rgba = i.to_rgba8().into_raw(); let r = w as f32 / 2.0;
    if round { for y in 0..h { for x in 0..w { let d = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r); let a = &mut rgba[(y * w + x) * 4 + 3]; *a = (*a as f32 * (r - d).clamp(0.0, 1.0)) as u8 } } }
    Ok(soak(Picture { w, h, rgba }))
}
/// Colours times opacity, as the shaders expect it.
pub fn soak(mut p: Picture) -> Picture { for c in p.rgba.chunks_mut(4) { let a = c[3] as u32; for v in &mut c[..3] { *v = (*v as u32 * a / 255) as u8 } } p }
/// Your own word in the hub, in the frame of the logo.
pub fn hub(text: &str) -> Picture {
    let f = font(); let mut p = Picture::new(1376, 432); let text = text.trim(); if text.is_empty() { return p }
    let size = (430.0f32).min(430.0 * 1300.0 / width(&f, text, 430.0));
    p.put(&f, text, size, (1376.0 - width(&f, text, size)) / 2.0, 216.0 + size * 0.27); p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_and_odd_titles_fit() {
        for t in ["", "A", "Supercalifragilisticexpialidocious", "Dark Techno / EBM / Dark Clubbing / Hard Techno Mix 'BABA YAGA' and then some more words to be sure", "日本語 ünïcode"] {
            let p = title(1280, 720, t, t); let ink = |x: usize| (0..p.h).any(|y| p.rgba[(y * p.w + x) * 4 + 3] > 0);
            assert!(!ink(0) && !ink(p.w - 1), "{t} touches the edge"); hub(t);
        }
        assert!(clock(1280, 720, "12:45", "AM").rgba.iter().any(|v| *v > 200));
    }
    #[test]
    fn pictures_from_files() {
        let dir = env!("CARGO_MANIFEST_DIR"); let p = file(&format!("{dir}/assets/skull.png"), true).unwrap(); assert!(p.w == p.h && p.w <= 1024 && p.rgba[3] == 0);
        let [w, h] = p.fit(90.0); assert!((w - 180.0).abs() < 2.0 && w == h);
        let v = file(&format!("{dir}/art/mark.svg"), false).unwrap(); assert!(v.w == 1024 && v.rgba.chunks(4).any(|c| c[3] > 200 && c[0] > 200));
        assert!(file("/no/such.png", false).is_err()); assert!(file(&format!("{dir}/Cargo.toml"), false).is_err());
        assert!(Picture { w: 4, h: 4, rgba: vec![0; 64] }.fit(90.0)[0].is_finite());
    }
}
