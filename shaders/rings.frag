#version 330 core
// Pass 1: the ring clock. Every ring turns on its own; light and shadow are worked out live so they stay put while it moves.
// Ported from the desktop wallpaper (quickshell/win10/shaders/rotor.frag, v20); draws any camera view of it.
in vec2 pos;                 // 0..1, y down
out vec4 fragColor;
uniform vec2 px, view, focus, turnCam;
uniform vec4 spin;           // radians: outer ring, middle ring, inner ring, hub
uniform vec4 hands;          // radians from 12 o'clock: hours, minutes, seconds; w = how visible they are
uniform float intro, heat, night, gauge, mark, bass;
uniform vec4 wave, wavePow;
uniform sampler2D map;
uniform sampler2D base;
uniform sampler2D logo;
uniform vec2 markSize;       // of the picture in the hub, source units
uniform float markRaw;       // 1 = in its own colours
uniform float kMetal;        // brightness of the plates
const vec2 SIZE = vec2(1280.0, 1440.0), C = vec2(830.0, 620.0);
float come(float r) {                                   // how far the ring at radius r has arrived
    float at = r > 665.0 ? 0.02 : r > 464.0 ? 0.16 : r > 448.0 ? 0.0 : r > 296.0 ? 0.30 : r > 274.0 ? 0.0 : r > 120.0 ? 0.44 : 0.52;
    float x = clamp((intro - at) / 0.22, 0.0, 1.0); return 1.0 - pow(1.0 - x, 3.0);
}
float unit;                  // source units per pixel of the screen
vec3 M(vec2 p, float lod) {
    lod = max(lod, log2(max(unit * 1.39, 1.0)));
    vec2 q = p - C; float r = length(q);
    if (r > 899.0) return textureLod(base, p / SIZE, max(lod - 0.5, 0.0)).rgb;
    float a = r > 665.0 ? spin.x : r > 464.0 ? spin.y : r > 448.0 ? 0.0 : r > 296.0 ? spin.z : r > 274.0 ? 0.0 : r > 120.0 ? spin.w : 0.0;
    float in_ = intro < 1.0 ? come(r) : 1.0;
    a += (1.0 - in_) * (r > 464.0 && r < 665.0 ? -1.9 : 1.9);
    float c = cos(a), s = sin(a);
    vec3 m = textureLod(map, vec2(c * q.x + s * q.y, -s * q.x + c * q.y) / 1840.0 + 0.5, lod).rgb;
    return m * vec3(in_, 1.0, in_);
}
float hand(vec2 q, float r, float a, float tail) {      // arc of 8 px that ends at angle a
    float d = mod(a - atan(q.x, -q.y), 6.2831853), l = length(q), px = max(0.7, unit * 0.7);
    return smoothstep(4.0 + px, 4.0 - px, abs(l - r)) * smoothstep(0.0, px / r, d) * smoothstep(tail, tail - px / r, d);
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main() {
    vec2 v = (pos - 0.5) * view; unit = view.y / px.y;
    vec2 p = focus + vec2(turnCam.x * v.x - turnCam.y * v.y, turnCam.y * v.x + turnCam.x * v.y); vec3 m = M(p, 0.0); float h = m.r;
    float gx = M(p + vec2(0.9, 0), 0.0).r - M(p - vec2(0.9, 0), 0.0).r, gy = M(p + vec2(0, 0.9), 0.0).r - M(p - vec2(0, 0.9), 0.0).r;
    float bevel = clamp((gx + gy) * 1.6, -0.6, 0.9);
    float shade = 0.0;
    for (int i = 0; i < 6; i++) {
        float t = float(i) * 1.0471976; vec2 d = vec2(cos(t), sin(t));
        shade += clamp(M(p - 4.0 + d * 4.0, 1.5).r - h, 0.0, 1.0) * 0.15;
        shade += clamp(M(p - 13.0 + d * 13.0, 3.0).r - h, 0.0, 1.0) * 0.15;
        shade += clamp(M(p - 32.0 + d * 40.0, 4.5).r - h, 0.0, 1.0) * 0.12;
    }
    float lit = 1.18 - 0.62 * clamp(length(p / SIZE - vec2(0.25, 0.35)), 0.0, 1.1);
    vec3 red = vec3(0.91, 0.10, 0.16), deep = vec3(0.62, 0.05, 0.09), bone = vec3(0.89, 0.84, 0.82);
    red *= mix(1.08, 0.62, night); deep *= mix(1.05, 0.60, night); bone *= mix(1.0, 0.66, night); lit *= mix(1.04, 0.80, night);
    vec3 c = m.g * 0.50 * vec3(1.0, 1.02, 1.05) * lit * kMetal * exp(-shade * 1.7);
    c += max(bevel, 0.0) * 0.24 - max(-bevel, 0.0) * 0.13 + (hash(floor(p)) - 0.5) * 0.010;
    c = mix(c, deep * lit, m.b);
    vec2 q = p - C;
    float r = length(q), arrived = intro < 1.0 && r < 899.0 ? come(r) : 1.0;
    c *= mix(0.16, 1.0, arrived);
    c += red * (heat * 0.85) * (exp(-pow(r / 74.0, 2.0)) * 0.75 + exp(-pow((r - 120.0) / 13.0, 2.0)) * 0.55);      // the hub heats up
    if (gauge >= 0.0 && abs(r - 645.0) < 14.0) {      // timer: a scale round the outside of the middle ring, where all of it is on the screen
        float d = mod(atan(q.x, -q.y) - 2.4435, 6.2831853) / 3.4907;                       // from 140 deg clockwise over 200 deg
        if (d < 1.0) {
            float line = smoothstep(5.5, 4.0, abs(r - 645.0));
            c = mix(c, red * mix(0.16, 1.15, step(d, gauge)), line * 0.95);
            c = mix(c, bone, smoothstep(0.0035, 0.002, abs(fract(d * 10.0 + 0.5) - 0.5) / 10.0) * step(abs(r - 645.0), 11.0) * 0.6);
        }
    }
    if (r < 899.0 && bass + wavePow.x + wavePow.y + wavePow.z > 0.003) {      // bass: light floods the gaps between the plates
        // a surge: current races round every channel at once, each its own way, hub first, in hard segments, and breaks up as it dies
        float turn = atan(q.x, -q.y) / 6.2831853 + 0.5, lane = r > 665.0 ? 3.0 : r > 448.0 ? 2.0 : r > 200.0 ? 1.0 : 0.0;
        float n = 20.0 + lane * 16.0, cell = floor(turn * n), t = wave.x / 1300.0;
        float bass = bass * step(lane * 0.055, t) * (1.0 - 0.17 * lane);      // starts at the hub, jumps outwards from channel to channel and loses strength
        float run = fract((mod(lane, 2.0) < 0.5 ? 1.0 : -1.0) * cell / n * 2.0 - t * 2.5 + hash(vec2(lane, wave.w)));
        float on = max(step(0.45, run) * step(hash(vec2(cell + lane * 71.0, wave.w)), bass * 1.6), step(hash(vec2(cell + lane * 31.0, wave.w + floor(t * 12.0))), bass * 0.7));
        float gap = smoothstep(0.17, 0.09, h), light = on * (0.35 + 0.65 * bass) + (1.0 - on) * bass * 0.18;
        float hot = clamp(run * 1.15 - 0.10 + (r > 200.0 ? 0.0 : -0.2), 0.0, 1.0);      // each current: dark tail, red body, white head
        vec3 flowInk = mix(mix(deep * 0.45, red, smoothstep(0.35, 0.80, hot)), bone * 0.95, smoothstep(0.86, 1.0, hot) * smoothstep(0.35, 0.8, bass));
        c = mix(c, flowInk * (0.90 + 0.10 * step(0.5, fract(r / 6.0))), gap * min(light, 1.0));
        c += red * max(bevel, 0.0) * on * bass * 0.9;
    }
    float ownInk = 0.0;      // goes out as 1 - alpha: these pixels keep their colours whatever the palette
    float handsOn = smoothstep(0.62, 0.72, intro), markOn = handsOn; handsOn *= hands.w;
    if (mark > 0.0 && abs(q.x) < markSize.x * 0.5 + 3.0 && abs(q.y) < markSize.y * 0.5 + 3.0) {      // the picture in the hub, inlaid: dark lip on the light's side, bright one opposite
        vec2 s = markSize, u = q / s + 0.5; float k = mark * markOn, fine = max(log2(unit * float(textureSize(logo, 0).x) / s.x), 0.0);      // the level is worked out here: the edge of this branch would spoil the automatic one
        vec4 l = textureLod(logo, u, fine) * step(abs(u.x - 0.5), 0.5) * step(abs(u.y - 0.5), 0.5); float lip = textureLod(logo, u + 1.6 / s, fine).a, glint = textureLod(logo, u - 1.3 / s, fine).a;
        c = mix(c, c * 0.25, max(lip, glint * 0.6) * (1.0 - l.a) * k);
        vec3 full = l.a > 0.0 ? l.rgb / l.a : vec3(0.0); float white = smoothstep(0.35, 0.75, full.g);
        vec3 ink = mix(mix(red, vec3(1.0, 0.50, 0.34), heat * 0.7), bone, white) * (0.90 + 0.25 * heat) * min(max(full.r, max(full.g, full.b)) / 0.8, 1.0);
        ink = mix(ink, full, markRaw);
        ink *= 1.0 - 0.35 * (1.0 - lip) + 0.10 * (1.0 - glint);
        c = mix(c, ink * mix(lit, 1.0, markRaw), l.a * k * 0.96); ownInk = l.a * k * markRaw;
    }
    c = mix(c, red * lit, handsOn * hand(q, 110.0, hands.x, 0.70));
    c = mix(c, red * lit, handsOn * hand(q, 456.0, hands.y, 1.05));
    c = mix(c, bone * lit * 0.95, handsOn * hand(q, 286.0, hands.z, 0.56));
    fragColor = vec4(clamp(c, 0.0, 1.0), 1.0 - ownInk);
}
