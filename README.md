# Ringsurge

Music visualiser made from the ring clock wallpaper: the same shaders (v20), its own spectrum analysis, and a panel to change everything.

    cargo build --release && install -m755 target/release/ringsurge ~/.local/bin/
    ringsurge            # listens to what the speakers play
    ringsurge --help     # options and keys

Tab panel, F full screen, Space hit, S skull, G glitch, T time, R dice, Z back, P picture, 1-0 presets.

- `src/audio.rs` records with `parec`, 48 bands 60 times a second, finds kicks, ticks and drops
- `src/sim.rs` what moves; `src/settings.rs` every slider (one line each: add a line, pass it on in `gfx.rs`, use it in a shader)
- `src/gfx.rs` + `shaders/` four passes: rings, surge, trail, final
- `~/.config/ringsurge/` last look, `presets/`, and `shaders/` (files there replace the built-in ones live)
- the middle of the rings: `assets/mark.png` (`python3 art/icon.py --mark`), or anything you pick under "Logo and words"
- `art/icon.py` draws the icon: `python3 art/icon.py > art/icon.svg`, then `rsvg-convert -w 256 art/icon.svg -o assets/ringsurge.png`

Needs `parec` and `pactl` (libpulse); `playerctl` for song titles. Font: Chakra Petch, see assets/OFL.txt.
