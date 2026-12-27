//! What Ringsurge asks the system for, on Linux: sound by `parec`, songs by `playerctl`.
use std::{io::Read, process::{Child, Command, Stdio}, thread};

fn ask(program: &str, args: &[&str]) -> String { Command::new(program).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }

/// (name for `record`, name for people)
pub fn devices() -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&ask("pactl", &["-f", "json", "list", "sources"])) else { return vec![] };
    let text = |s: &serde_json::Value, k: &str| s[k].as_str().unwrap_or_default().to_string();
    v.as_array().map(|a| a.iter().map(|s| (text(s, "name"), text(s, "description").replacen("Monitor of ", "Output: ", 1))).collect()).unwrap_or_default()
}
/// What the default speakers play, as a device for `record`. Empty = there are none.
pub fn speakers() -> String { let s = ask("pactl", &["get-default-sink"]); if s.is_empty() { s } else { s + ".monitor" } }

/// Sound being recorded; stops when dropped.
pub struct Recording(Child);
impl Recording { pub fn ended(&mut self) -> bool { !matches!(self.0.try_wait(), Ok(None)) } }
impl Drop for Recording { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

/// Mono, 48 kHz, in small pieces, until `take` says false.
pub fn record(device: &str, take: impl Fn(Vec<f32>) -> bool + Send + 'static) -> Result<Recording, String> {
    let mut c = Command::new("parec").args(["--format=float32le", "--rate=48000", "--channels=2", "--latency-msec=12", "--client-name=ringsurge", "-d", device])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("cannot start parec ({e}); it is in the package pulseaudio-utils or libpulse"))?;
    let mut pipe = c.stdout.take().unwrap();
    thread::spawn(move || {
        let (mut buf, mut have) = ([0u8; 8192], 0);
        while let Ok(n) = pipe.read(&mut buf[have..]) {
            if n == 0 { break }
            have += n; let whole = have / 8 * 8;
            let f = |i: usize| f32::from_le_bytes(buf[i..i + 4].try_into().unwrap());
            if !take((0..whole / 8).map(|i| (f(i * 8) + f(i * 8 + 4)) * 0.5).collect()) { break }
            buf.copy_within(whole..have, 0); have -= whole;
        }
    });
    Ok(Recording(c))
}

/// Title and artist of what plays.
pub fn song() -> Option<(String, String)> {
    ask("playerctl", &["-a", "metadata", "--format", "{{status}}\t{{title}}\t{{artist}}"]).lines().find_map(|l| {
        let mut p = l.split('\t'); (p.next()? == "Playing").then_some(())?; let t = p.next()?.trim();
        (!t.is_empty()).then(|| (t.to_string(), p.next().unwrap_or("").trim().to_string()))
    })
}
/// Seconds local time is ahead of UTC.
pub fn zone() -> i32 { let z: i32 = ask("date", &["+%z"]).parse().unwrap_or(0); (z / 100 * 60 + z % 100) * 60 }
pub fn open_folder(dir: &std::path::Path) { let _ = Command::new("xdg-open").arg(dir).spawn(); }
pub fn use_console() {}
