# Ringsurge

A music visualiser for Windows and Linux. A clock made of rings turns to whatever your computer plays: every bass hit splashes out of the middle, the spectrum runs round the rings, and a glitched skull turns up on the drops.

## Install

Get it from [Releases](https://github.com/godspeed-dynamics/Ringsurge/releases).

**Windows 10 or 11:** unzip and run `ringsurge.exe`. The program is not signed, so Windows may warn you the first time: choose *More info*, then *Run anyway*.

**Linux (x86_64):** unpack and run `./install.sh`. It needs `parec` and `pactl` (package `pulseaudio-utils`, or `libpulse` on Arch; PipeWire works too). `playerctl` adds song titles.

Both need a graphics driver with OpenGL 3.3.

## Use

Play some music. The panel on the right changes everything: ten looks to start from, more than 60 sliders, colours, your own logo in the middle, and links that let the music turn a control.

| Key | Does | Key | Does |
|---|---|---|---|
| Tab | show or hide the controls | R | roll a random look |
| F | full screen | Z | back to the look before |
| Space | bass hit | P | save a picture |
| S | skull | T | show the time |
| G | glitch | 1 - 0 | the ten looks |

Your looks are kept in `~/.config/ringsurge` (Linux) or `%APPDATA%\ringsurge` (Windows). `ringsurge --help` lists the options.

If the picture runs ahead of the sound, as with a TV or Bluetooth speakers, raise *Delay* under *Sound*. **Flashing lights:** the picture flickers with the beat; lower *Voltage* under *Splash* if that bothers you.

## Build

    cargo build --release

- `src/audio.rs` 48 bands 60 times a second; finds kicks, ticks and drops
- `src/os_linux.rs`, `src/os_windows.rs` recording, song titles and folders of each system
- `src/sim.rs` what moves; `src/settings.rs` every slider (add a line, pass it on in `gfx.rs`, use it in a shader)
- `src/gfx.rs` + `shaders/` four passes: rings, surge, trail, final. Files in the `shaders` folder next to your looks replace the built-in ones while it runs
- `art/icon.py` draws the icon (`art/icon.svg`) and, with `--mark`, the logo in the rings (`art/mark.svg`)

A tag like `v0.1.0` makes GitHub build both downloads into a draft release.

Apache 2.0. Font: Chakra Petch, SIL Open Font License (`assets/OFL.txt`).
