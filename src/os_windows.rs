//! What Ringsurge asks the system for, on Windows: sound by WASAPI loopback, songs by the media controls of Windows.
use cpal::{SampleFormat, traits::{DeviceTrait, HostTrait, StreamTrait}};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use windows::{Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Media, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status}, Win32::System::{Console::{ATTACH_PARENT_PROCESS, AttachConsole}, SystemInformation::{GetLocalTime, GetSystemTime}}};

fn name(d: &cpal::Device) -> String { d.description().map(|n| n.name().to_string()).unwrap_or_else(|_| "Unknown device".into()) }
fn id(d: &cpal::Device) -> Option<String> { d.id().ok().map(|i| i.to_string()) }

/// (name for `record`, name for people)
pub fn devices() -> Vec<(String, String)> {
    let host = cpal::default_host(); let mut all = vec![];
    for d in host.output_devices().into_iter().flatten() { if let Some(i) = id(&d) { all.push((i, format!("Output: {}", name(&d)))) } }
    for d in host.input_devices().into_iter().flatten() { if let Some(i) = id(&d) { all.push((i, name(&d))) } }
    all
}
/// What the default speakers play, as a device for `record`. Empty = there are none.
pub fn speakers() -> String { cpal::default_host().default_output_device().and_then(|d| id(&d)).unwrap_or_default() }

/// Sound being recorded; stops when dropped.
pub struct Recording { _stream: cpal::Stream, ended: Arc<AtomicBool> }
impl Recording { pub fn ended(&mut self) -> bool { self.ended.load(Ordering::Relaxed) } }

/// Any rate and number of channels in, 48 kHz mono out.
struct Mixer { channels: usize, step: f64, at: f64, last: f32 }
impl Mixer {
    fn new(channels: usize, rate: u32) -> Self { Self { channels: channels.max(1), step: rate as f64 / 48000.0, at: 0.0, last: 0.0 } }
    fn mix(&mut self, x: impl ExactSizeIterator<Item = f32>) -> Vec<f32> {
        let mut out = Vec::with_capacity((x.len() / self.channels) + 2); let (mut sum, mut n) = (0.0, 0);
        for v in x {
            sum += v; n += 1; if n < self.channels { continue }
            let now = sum / n as f32; (sum, n) = (0.0, 0);
            while self.at < 1.0 { out.push(self.last + (now - self.last) * self.at as f32); self.at += self.step }
            self.at -= 1.0; self.last = now;
        }
        out
    }
}

/// Mono, 48 kHz, in small pieces, until `take` says false. Recording from an output device gives what it plays.
pub fn record(device: &str, take: impl Fn(Vec<f32>) -> bool + Send + 'static) -> Result<Recording, String> {
    let host = cpal::default_host();
    let d = device.parse().ok().and_then(|i| host.device_by_id(&i)).ok_or("that device is gone")?;
    let c = d.default_output_config().or_else(|_| d.default_input_config()).map_err(|e| e.to_string())?;
    let ended = Arc::new(AtomicBool::new(false)); let (e1, e2) = (ended.clone(), ended.clone());
    let mut mixer = Mixer::new(c.channels() as usize, c.sample_rate());
    let failed = move |e: cpal::Error| { eprintln!("sound: {e}"); if !matches!(e.kind(), cpal::ErrorKind::Xrun) { e2.store(true, Ordering::Relaxed) } };
    let give = move |x: Vec<f32>| if !take(x) { e1.store(true, Ordering::Relaxed) };
    let stream = match c.sample_format() {
        SampleFormat::F32 => d.build_input_stream(c.config(), move |x: &[f32], _: &_| give(mixer.mix(x.iter().copied())), failed, None),
        SampleFormat::I16 => d.build_input_stream(c.config(), move |x: &[i16], _: &_| give(mixer.mix(x.iter().map(|v| *v as f32 / 32768.0))), failed, None),
        SampleFormat::I32 => d.build_input_stream(c.config(), move |x: &[i32], _: &_| give(mixer.mix(x.iter().map(|v| *v as f32 / 2147483648.0))), failed, None),
        f => return Err(format!("this device speaks {f}, which is not supported")),
    }.map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Recording { _stream: stream, ended })
}

/// Title and artist of what plays.
pub fn song() -> Option<(String, String)> {
    let all = Media::RequestAsync().ok()?.join().ok()?.GetSessions().ok()?;
    for s in all {
        if s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).ok() != Some(Status::Playing) { continue }
        let Some(p) = s.TryGetMediaPropertiesAsync().ok().and_then(|p| p.join().ok()) else { continue };
        let t = p.Title().map(|t| t.to_string_lossy()).unwrap_or_default();
        if !t.trim().is_empty() { return Some((t.trim().into(), p.Artist().map(|a| a.to_string_lossy().trim().to_string()).unwrap_or_default())) }
    }
    None
}
/// Seconds local time is ahead of UTC.
pub fn zone() -> i32 {
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) }; let secs = |t: u16, m: u16, s: u16| t as i32 * 3600 + m as i32 * 60 + s as i32;
    let d = secs(l.wHour, l.wMinute, l.wSecond) - secs(u.wHour, u.wMinute, u.wSecond); (d as f32 / 900.0).round() as i32 * 900 // only the time of day matters
}
pub fn open_folder(dir: &std::path::Path) { let _ = std::process::Command::new("explorer").arg(dir).spawn(); }
/// A program with a window has no console of its own: borrow the one it was started from, for --help and friends.
pub fn use_console() { let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }; }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_rate_becomes_48k_mono() {
        for (rate, ch) in [(44100u32, 2usize), (48000, 1), (96000, 6)] {
            let mut m = Mixer::new(ch, rate); let mut out = vec![];
            for block in 0..100 { let n = rate as usize / 100; let x: Vec<f32> = (0..n).flat_map(|i| std::iter::repeat_n((std::f32::consts::TAU * 440.0 * (block * n + i) as f32 / rate as f32).sin(), ch)).collect(); out.extend(m.mix(x.into_iter())) }
            assert!(out.len().abs_diff(48000) < 4, "{} samples from {rate}", out.len());
            let ups = out.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count(); assert!(ups.abs_diff(440) <= 2, "{ups} Hz from {rate}");
        }
    }
}
