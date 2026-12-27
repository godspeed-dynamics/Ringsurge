#version 330 core
// Pass 2: what the music does to the picture of the rings. Ported from the desktop wallpaper (quickshell/win10/shaders/reactive.frag, v20).
// Everything called k... is a control of the panel; its neutral value is the look of the wallpaper.
in vec2 pos;                 // 0..1, y down
out vec4 fragColor;
uniform sampler2D src;       // the rings (pass 1), same view as this pass
uniform sampler2D wordTex;
uniform sampler2D skullTex;  // 4 x 4: 8 head angles, jaw shut then open. r = light, g = there, b = eyes
uniform float glow, beat, level, glitch, seed, hour, flow, sound, punch, mid, high, midTick, highTick, tickSeed;
uniform vec2 px, mouse;
uniform vec2 view;           // source units across the screen
uniform vec2 focus;          // source point in the middle of the screen
uniform vec2 turnCam;        // cos, sin of the camera's roll
uniform vec4 accent, accent2;
uniform vec4 wave, wavePow, waveAge;      // up to three hits in flight; wave.w = seed of the newest, wavePow.w = of the one before
uniform float bands[48];     // low to high: 0-10 bass, 11-33 mids, 34-47 highs
uniform float skull, skullSeed, skullTurn;
uniform vec4 skullBox;       // middle x, y (0..1), height (share of the screen), 1 = mirrored
uniform float kReach, kDrops, kSharp, kArms, kSwirl, kShatter, kDrag, kSplash, kPush, kVolt;
uniform float kHeight, kSpan, kBars, kTicks, kEdges, kPulse, kSplit;
uniform int kStyle;          // 0 mixed, 1 slabs, 2 stacks, 3 hairs
uniform int kInk;            // 0 mixed, 1 liquid, 2 torn picture, 3 data
const vec2 center = vec2(830.0, 620.0);
vec2 roll(vec2 v) { return vec2(turnCam.x * v.x - turnCam.y * v.y, turnCam.y * v.x + turnCam.x * v.y); }
vec2 unroll(vec2 v) { return vec2(turnCam.x * v.x + turnCam.y * v.y, -turnCam.y * v.x + turnCam.x * v.y); }
float hash(float n) { return fract(sin(n * 91.345 + seed * 7.13) * 47453.5453); }
vec3 pic(vec2 uv) { return texture(src, uv).rgb; }
float band(int i) { return bands[clamp(i, 0, 47)]; }
// black -> deep red -> red -> bone. White comes in as a raster over the red, so the way there is never pink
vec3 ramp(float t, vec2 g) {
    vec3 c = mix(accent.rgb * 0.07, accent.rgb * 0.50, smoothstep(0.0, 0.34, t));
    c = mix(c, accent.rgb * 1.12, smoothstep(0.28, 0.60, t));
    ivec2 k = ivec2(mod(floor(g / 2.0), 4.0)); int a = k.x ^ k.y;
    float b = (float(((a & 1) << 3) | ((k.y & 1) << 2) | (a & 2) | ((k.y & 2) >> 1)) + 0.5) / 16.0, w = smoothstep(0.56, 1.0, t);
    return mix(c, accent2.rgb, mix(w * w, step(b, w), 0.62));
}
float sweep(vec2 p, float n) { return 0.5 + 0.5 * sin((p.x * 0.8 - p.y) * n - flow * 6.2831853); }      // slow bands of light, moving with the music
float h1(float n) { return fract(sin(n * 12.9898 + tickSeed * 4.77) * 43758.5453); }
const float PI = 3.14159265;
#define SPAN kSpan      // how far the scale runs up both sides from the bottom; 2.234 = 128 degrees
float h2(float n) { return fract(sin(n * 78.233 + wave.w * 3.17) * 43758.5453); }
// A bass hit is a power surge that splashes out of the hub ring like water, in every direction: tongues shoot out along the radius,
// the sheet lets go of the ring and tears, drops fly on ahead. It is made of broken picture. The hub itself stays whole.
const float RIM = 132.0;                                         // the ring round the logo, in source units
const float TAU = 6.28318531;
vec2 fromHub(vec2 s) { return focus + roll((s - 0.5) * view) - center; }
float hs(float n, float sd) { return fract(sin(n * 78.233 + sd * 3.17) * 43758.5453); }
float around(float turn, float n, float sd) {                    // smooth noise round the circle, n bumps, no seam
    float x = turn * n, i = min(floor(x), n - 1.0), f = x - i, j = i > n - 1.5 ? 0.0 : i + 1.0;      // no mod(): mod(n, n) is not always 0 on real hardware
    return mix(hs(i + n * 7.0, sd), hs(j + n * 7.0, sd), f * f * (3.0 - 2.0 * f));
}
// x = liquid here (0..1), y = its bright edge, z = random number of this shard, w = how far the picture is dragged outwards
vec4 splash(vec2 q, float age, float force, float sd) {
    float r = length(q) - RIM; if (r < 0.0 || force <= 0.0 || age >= 1.0) return vec4(0.0);
    float turn = fract(atan(q.y, q.x) / TAU + 0.5 + kSwirl * r / 900.0), t = floor(age * 12.0), sec = floor(turn * 56.0);
    if (hs(sec + 900.0 + t * 61.0, sd) < 0.22 * kShatter) r += (hs(sec + 1300.0 + t * 61.0, sd) - 0.5) * 70.0 * max(kShatter, 0.3);      // glitch: some sectors slip along the radius
    float thrown = 1.0 - exp(-age * 5.5), hard = 0.45 + 0.55 * force;
    float big = around(turn, max(3.0, floor(7.0 * kArms + 0.5)), sd), mid_ = around(turn, max(5.0, floor(19.0 * kArms + 0.5)), sd), fine = around(turn, max(9.0, floor(47.0 * kArms + 0.5)), sd);
    float len = (34.0 + 560.0 * pow(big * 0.45 + mid_ * 0.55, kSharp) + 230.0 * pow(fine, 4.0)) * thrown * hard * kReach;
    float foot = len * smoothstep(0.22, 0.95, age) * (0.75 + 0.35 * mid_);                               // the sheet lets go of the ring
    float hole = around(turn, 61.0, sd + floor(r / 17.0) * 1.7) * 0.6 + around(turn, 131.0, sd + floor(r / 7.0) * 2.3) * 0.4;
    float body = step(foot, r) * step(r, len) * step(age * 0.85 + 0.25 * r / max(len, 1.0) - 0.08, hole);
    float edge = body * smoothstep(9.0, 2.0, len - r);
    for (int j = 0; j < 3; j++) {                                // drops, drawn out along their way
        float n = j == 0 ? 30.0 : j == 1 ? 52.0 : 84.0, x = turn * n, id = floor(x) + float(j) * 200.0 + 40.0;
        if (hs(id, sd) > 0.70 * kDrops) continue;
        float v = hs(id + 0.31, sd), at_ = (70.0 + 760.0 * v * v) * thrown * hard * kReach, fat = mix(2.0, j == 0 ? 11.0 : 6.0, hs(id + 0.57, sd)) * (1.0 - 0.75 * age) * (0.7 + 0.3 * kDrops);
        float side = (fract(x) - 0.5 - (hs(id + 0.77, sd) - 0.5) * 0.4) * TAU / n * (r + RIM), ahead = r - at_;
        float d = length(vec2(side, ahead / (ahead < 0.0 ? 1.5 + 7.0 * (1.0 - age) : 1.2)));
        if (d < fat) { body = 1.0; edge = max(edge, step(ahead, fat) * smoothstep(-fat, fat, ahead)); }
    }
    return vec4(body, edge, hs(floor(turn * 72.0) + floor(r / 26.0) * 91.0 + t * 13.0, sd), (30.0 + 0.35 * r) * (1.0 - age));
}
float h3(float n) { return fract(sin(n * 45.164 + skullSeed * 9.71) * 43758.5453); }
vec3 head(vec2 a, float turn, float lod) {
    if (a.x < 0.004 || a.y < 0.004 || a.x > 0.996 || a.y > 0.996) return vec3(0.0);
    float f = clamp(floor(turn + 0.5), 0.0, 7.0), open = step(0.30, punch);          // the jaw falls open on the kick
    return textureLod(skullTex, (vec2(mod(f, 4.0), floor(f / 4.0) + 2.0 * open) + a) / 4.0, lod).rgb;
}
float inFront = 0.0;                                             // how much the skull covers here
vec3 bones(vec3 c, vec2 uv) {
    vec2 g = pos * px; float loose = 1.0 - skull;
    vec2 p = (uv - skullBox.xy) * px / (px.y * skullBox.z);
    if (abs(p.x) > 0.95 || abs(p.y) > 0.5) return c;
    float row = floor(p.y * 30.0), fine = floor(p.y * 140.0), slab = floor(p.y * 9.0 + h3(7.0));
    // it slips apart in rows, more so while it comes and goes; some slabs show the head from another side
    p.x += (h3(row) - 0.5) * (step(0.86 - 0.60 * loose, h3(row + 50.0)) * (0.06 + 0.60 * loose) + punch * 0.02) + (h3(fine + 200.0) - 0.5) * step(0.970, h3(fine + 400.0)) * 0.5;
    float turn = skullTurn + step(0.80 - 0.4 * loose, h3(slab + 20.0)) * (h3(slab + 30.0) - 0.5) * 7.0;
    if (skullBox.w > 0.5) p.x = -p.x;
    vec2 a = vec2(p.x / 0.8, p.y) + 0.5, e = vec2(0.012 + 0.03 * punch, 0.0);
    vec3 s = head(a, turn, 0.0); float ghost = head(a + e, turn, 0.0).g, halo = head(a, turn, 4.0).g;
    float there = step(h3(row + 90.0), skull * 1.15), v = s.g > 0.02 ? s.r / s.g : 0.0;
    vec3 red = accent.rgb, bone = accent2.rgb; inFront = s.g * there;
    c *= 1.0 - 0.80 * skull * halo;
    c = mix(c, ramp(0.30 + 0.35 * sweep(p + 0.2, 4.5), g), ghost * (1.0 - s.g) * there * 0.8);
    float rise = (0.5 - p.y) - waveAge.x * 1.9, kick = exp(-rise * rise * 60.0) * wavePow.x;       // a white edge runs up the bone with every kick
    float dots = smoothstep(0.10, -0.10, length(fract(g / 5.0) - 0.5) - (0.16 + 0.72 * max(v, kick * step(0.12, v))));      // print raster: the light on the bone as dot size
    float tone = v * (0.62 + 0.62 * sweep(p, 4.5)) + 0.10 * (0.5 - p.y) + kick * (0.25 + 0.75 * v);
    vec3 ink = ramp(tone, g);
    c = mix(c, mix(red * 0.05, ink, dots), s.g * there);
    c = mix(c, mix(red * 1.15, vec3(1.0, 0.93, 0.90), punch), min(s.b * 1.3, 1.0) * there);      // eyes
    return c * (1.0 - 0.18 * step(0.5, fract(g.y / 4.0)) * s.g * there);
}
vec3 spectrum(vec3 c, vec2 q, float px1) {
    float r = length(q); float tall_ = 138.0 * kHeight; if (r < 268.0 || r > max(474.0, 312.0 + tall_)) return c;
    float a = PI - abs(atan(q.x, -q.y)), along = a / SPAN; vec3 red = accent.rgb, bone = accent2.rgb;
    if (r < 296.0) {                                             // highs: hairs on the seconds' track
        float n = a / PI * 120.0, id = floor(n), w = abs(fract(n) - 0.5) * PI / 120.0 * r;
        float on = step(h1(id), high * 0.55 + highTick * 0.65);
        return mix(c, bone, smoothstep(0.8 + px1, 0.8, w) * step(abs(r - 286.0), 6.0 + 4.0 * highTick) * on * sound * kTicks * (0.35 + 0.65 * highTick));
    }
    if (r > 448.0 && r < 474.0) {                                             // mids: ticks on the minutes' track
        float n = a / PI * 45.0, id = floor(n), w = abs(fract(n) - 0.5) * PI / 45.0 * r;
        float on = step(h1(id + 300.0), mid * 0.45 + midTick * 0.75);
        c = mix(c, red * 1.15, smoothstep(2.2 + px1, 2.2, w) * step(abs(r - 457.0), 5.0 + 6.0 * midTick) * on * sound * kTicks * (0.35 + 0.65 * midTick));
    }
    if (along >= 1.0) return c;
    float f = along * 48.0; int i = int(f); float mitte = (float(i) + 0.5) / 48.0;
    vec3 d = (vec3(mitte) - waveAge.xyz * 1.7) * 5.0;            // a hit runs from the bass end through the whole scale
    float surge = min(1.0, dot(wavePow.xyz, exp(-d * d)) * 0.55 + punch * 0.34);
    float v = band(i), full = clamp(v * (0.80 - 0.18 * punch) + surge * (0.45 + 0.55 * v), 0.0, 1.0);
    float slot = SPAN / 48.0 * r, w = abs(fract(f) - 0.5) * slot, y = r - 301.0, top = 4.0 + full * tall_, m, tip; int kind = kStyle == 0 ? (i < 11 ? 0 : i < 34 ? 1 : 2) : kStyle - 1;
    vec3 ink;
    if (kind == 0) {                                                // bass: solid slabs
        m = smoothstep(slot * 0.43 + px1, slot * 0.43, w) * smoothstep(top + px1, top, y);
        ink = ramp(0.22 + 0.62 * y / max(top, 30.0) + 0.22 * y / 142.0, pos * px); tip = smoothstep(top - 7.0 - px1, top - 7.0, y);
    } else if (kind == 1) {                                         // mids: stacked ticks
        float row = floor(y / 8.0);
        m = smoothstep(slot * 0.27 + px1, slot * 0.27, w) * smoothstep(2.6 + px1, 2.6, abs(fract(y / 8.0) - 0.5) * 8.0) * step(row * 8.0, top - 4.0);
        ink = ramp(0.30 + 0.22 * along + 0.48 * y / max(top, 24.0) + 0.18 * midTick, pos * px); tip = step(top - 12.0, row * 8.0);
    } else {                                                     // highs: two hairs per band with a loose head
        float w2 = abs(fract(f * 2.0) - 0.5) * slot * 0.5, j = h1(floor(f * 2.0) + 70.0) * 22.0 * highTick * step(0.05, v);
        m = smoothstep(0.9 + px1, 0.9, w2) * (smoothstep(top - 9.0 + px1, top - 9.0, y) * 0.45 + smoothstep(3.5 + px1, 3.5, abs(y - top - j)));
        ink = ramp(0.42 + 0.60 * y / max(top, 1.0), pos * px); tip = step(top - 6.0, y);
    }
    ink = mix(ink, bone, max(tip * step(0.06, full), min(surge * surge * 1.1, 0.8)));
    return mix(c, ink, clamp(m, 0.0, 1.0) * step(0.0, y) * sound * kBars);
}
float luma(vec2 uv) { return dot(pic(uv), vec3(0.299, 0.587, 0.114)); }
void main() {
    vec2 uv = pos, o = 1.0 / px;
    // glitch: torn blocks that slide, smear, split their colours or drop to one ink. `glitch` = how many and how far
    vec2 own = view, hub = fromHub(pos), dir = unroll(hub / max(length(hub), 1.0)), way = vec2(1.0, 0.0);      // own: source units per uv
    vec4 wet = vec4(0.0); vec2 drag = vec2(0.0);
    float volt = 1.0, near_ = 0.0;                               // near_: 1 at the hub ring, fading outwards
    if (punch > 0.003 || wavePow.x + wavePow.y > 0.003) {
        if (kSplash > 0.003) wet = splash(hub, waveAge.x, kSplash * wavePow.x / max(1.0 - waveAge.x, 0.01), wave.w);
        if (kSplash > 0.003 && wet.x < 0.5) wet = splash(hub, waveAge.y, kSplash * wavePow.y / max(1.0 - waveAge.y, 0.01), wavePow.w);      // the one before is still in the air
        near_ = exp(-max(length(hub) - RIM, 0.0) / 190.0);
        float sector = floor((atan(hub.y, hub.x) / TAU + 0.5) * 40.0), t = floor(waveAge.x * 12.0);
        uv -= dir * (6.0 + 26.0 * h2(sector + t * 7.0)) * punch * punch * near_ * step(RIM, length(hub)) * kPush / own;      // the plates are pushed outwards
        if (wet.x > 0.5) { drag = dir * wet.w * (0.6 + 0.8 * wet.z) * kDrag / own; if (kInk > 0) wet.z = kInk == 1 ? 0.5 : kInk == 2 ? 0.1 : 0.8; uv -= drag; }
        way = dir;
        volt = 1.0 + (waveAge.x < 0.07 ? -0.45 * wavePow.x : 0.75 * punch * punch) * near_ * kVolt;
    }
    float split = beat * 1.2 + punch * 5.0 * near_ + wet.x * 8.0; split *= kSplit; float ink = 0.0, bars = 0.0, scan = 0.0; vec3 inkCol = vec3(0.0);
    if (glitch > 0.0) {
        for (int i = 0; i < 14; i++) {
            float n = float(i) * 9.0;
            if (hash(n) > glitch * 0.85) continue;
            vec2 size = vec2(mix(0.05, 0.55, pow(hash(n + 1.0), 2.0)), mix(3.0, 90.0, pow(hash(n + 2.0), 2.5)) / px.y);
            vec2 at = vec2(hash(n + 3.0) * 1.2 - 0.1, hash(n + 4.0)), e = abs(pos - at);
            if (e.x > size.x * 0.5 || e.y > size.y * 0.5) continue;
            float kind = hash(n + 5.0), push = (hash(n + 6.0) - 0.5) * (0.05 + 0.16 * glitch);
            uv.x += push; split += 3.0 + 11.0 * hash(n + 7.0) * glitch; scan = 1.0;
            if (kind < 0.22) uv.x = floor(uv.x * 26.0) / 26.0;                                   // smear
            else if (kind < 0.46) { ink = 0.85; float k = hash(n + 8.0); inkCol = k < 0.60 ? accent.rgb : k < 0.75 ? accent2.rgb : vec3(0.60, 0.04, 0.08); }
            else if (kind < 0.56) bars = 1.0;                                                    // data strip
        }
        float line = floor(uv.y * px.y / 3.0);                                                   // hair-thin tears
        if (hash(line + 300.0) > 1.0 - 0.035 * glitch) { uv.x += (hash(line + 700.0) - 0.5) * 0.12; split += 6.0; }
    }
    split *= o.x;
    vec3 c = split > 0.0 ? vec3(pic(uv + way * vec2(split, split * px.x / px.y)).r * 1.15, pic(uv - way * vec2(split, split * px.x / px.y)).gb) : pic(uv);      // only red comes loose
    vec4 here = texture(src, uv);
    if (split > 0.0) c.gb = min(c.gb, max(vec2(c.r * 1.03), here.gb * (1.0 - here.a)));      // and what it leaves behind goes dark, not cyan
    if (sound * kBars + sound * kTicks > 0.003) c = spectrum(c, fromHub(uv), own.x * o.x);
    c *= volt;
    if (wet.x > 0.5) {
        float grey = dot(c, vec3(0.299, 0.587, 0.114)), k = wet.z; vec3 red = accent.rgb;
        if (k < 0.24) c = c * 1.5 + red * 0.16;                                                        // the picture, dragged along
        else if (k < 0.76) c = ramp(0.36 + 0.26 * smoothstep(0.03, 0.22, grey) + 0.42 * wet.y + 0.40 * exp(-max(length(hub) - RIM, 0.0) / 120.0), pos * px);              // red ink
        else if (k < 0.88) { vec2 g = floor(pos * px / 6.0); float d = h2(g.x * 1.7 + g.y * 31.0); c = d > 0.90 ? accent2.rgb : d > 0.50 ? red : c * 0.25; }      // data
        else c *= 0.15;                                                                                // dropout
        c *= 1.0 - 0.30 * step(0.5, fract(length(hub) / 3.0));                                         // raster runs round the ring
        c = mix(c, accent2.rgb, wet.y * 0.85);
    }
    if (skull > 0.003) c = bones(c / volt, uv + drag) * volt;      // in front of the splash, and not bent by it
    if (ink > 0.0) c = mix(c, inkCol * smoothstep(0.01, 0.20, dot(c, vec3(0.299, 0.587, 0.114))) * 0.95, ink);
    if (bars > 0.0) { vec2 g = floor(pos * px / vec2(5.0, 6.0)); c = mix(c * 0.5, accent.rgb, step(0.62, hash(g.x * 1.7 + g.y * 31.0))); }
    if (hour > 0.0) {                         // the hour, torn by the same blocks as the picture
        float there = step(hash(floor(pos.y * 60.0) + 500.0), hour);
        float ghost = max(split, 5.0 * o.x);
        vec4 word = textureLod(wordTex, uv, 0.0); float second = word.a > 0.0 ? step(word.r / word.a, 0.5) : 0.0;      // cyan parts take the second ink
        float t0 = word.a, t1 = textureLod(wordTex, uv + vec2(ghost, 0), 0.0).a, t2 = textureLod(wordTex, uv - vec2(ghost, 0), 0.0).a;
        c *= 1.0 - 0.45 * hour * exp(-pow((pos.y - 0.43) * 5.0, 2.0));      // the metal dims behind it
        c = mix(c, vec3(0.45, 0.02, 0.05), t1 * there * 0.9);
        c = mix(c, accent2.rgb, t2 * there * 0.55);
        c = mix(c, mix(ramp(0.44 + 0.50 * sweep((pos - 0.5) * vec2(1.6, 1.0), 5.0) * smoothstep(0.10, 0.75, pos.y + 0.15), pos * px), accent2.rgb, second) * (0.84 + 0.16 * step(0.5, fract(pos.y * px.y / 6.0))) * vec3(1.0), t0 * there);
    }
    c *= 1.0 - scan * 0.28 * step(0.5, fract(pos.y * px.y / 4.0));
    float d = length((pos - mouse) * px) / 300.0;
    float near = glow * exp(-d * d);
    float hi = max(c.r, max(c.g, c.b)), sat = hi > 0.0 ? (hi - min(c.r, min(c.g, c.b))) / hi : 0.0;
    float lamp = smoothstep(0.45, 0.75, sat) * smoothstep(0.18, 0.45, hi);          // the picture's own coloured parts
    float run = fract((pos.x * px.x - pos.y * px.y) / 760.0 - flow);
    float pulse = smoothstep(0.78, 0.97, run) * smoothstep(1.0, 0.97, run);         // light travelling along them with the sound
    c += c * lamp * (near * 0.5 + beat * 0.35 + pulse * kPulse * min(level * 2.5, 1.0) * 0.9) + lamp * pulse * kPulse * min(level * 2.5, 1.0) * 0.18;
    float lit = near * 0.55 + beat * 0.40;
    if ((lit + punch) * kEdges > 0.004) {
        vec2 e = o * 1.5;
        float gx = luma(uv + vec2(e.x, 0)) - luma(uv - vec2(e.x, 0)), gy = luma(uv + vec2(0, e.y)) - luma(uv - vec2(0, e.y));
        float edge = smoothstep(0.05, 0.40, length(vec2(gx, gy)));
        edge *= (1.0 - inFront) * kEdges;
        c += edge * lit * mix(accent.rgb, accent2.rgb, clamp(pos.y * 0.8 + level * 0.3, 0.0, 1.0)) + edge * punch * 0.55 * near_ * accent.rgb;
    }
    c += (c * 0.35 + accent.rgb * 0.015) * near;      // mostly the picture itself getting lighter, hardly any tint
    fragColor = vec4(min(c, 1.0), wet.x > 0.5 ? 1.0 : max(here.a, inFront));
}
