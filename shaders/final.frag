#version 330 core
// Pass 4: mirrors, colours and screen effects.
in vec2 pos;
out vec4 fragColor;
uniform sampler2D now;       // has mip levels while bloom is on
uniform vec2 px, hub;
uniform float time, punch;
uniform float folds, mirror, foldSpin, pixel, chroma, bloom, scan, grain, vignette, bright, contrast, satur, negative, poster;
uniform vec3 red0, bone0;    // the two inks the other passes draw with
uniform vec3 red1, bone1;    // and what they become
uniform float flip;
const float TAU = 6.28318531;
float rnd(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233)) + time) * 43758.5453); }
vec2 fold(vec2 uv) {
    float asp = px.x / px.y;
    if (pixel > 1.0) uv = (floor(uv * px / pixel) + 0.5) * pixel / px;
    if (mirror > 0.5) uv.x = hub.x + (hub.x > 0.5 ? -1.0 : 1.0) * abs(uv.x - 0.5);
    if (mirror > 1.5) uv.y = hub.y + (hub.y > 0.5 ? -1.0 : 1.0) * abs(uv.y - 0.5);
    if (folds > 1.5) {
        vec2 q = (uv - 0.5) * vec2(asp, 1.0); float n = TAU / floor(folds), a = atan(q.y, q.x) + foldSpin;
        a = abs(mod(a, n) - n * 0.5) - foldSpin * 0.5;
        uv = hub + vec2(cos(a), sin(a)) * length(q) / vec2(asp, 1.0);
        uv = 1.0 - abs(1.0 - mod(uv, 2.0));      // off the edge: the picture goes on mirrored
    }
    return uv;
}
void main() {
    vec2 at = vec2(pos.x, flip > 0.5 ? 1.0 - pos.y : pos.y), uv = fold(at);
    vec3 c = texture(now, uv).rgb;
    if (bloom > 0.003) { vec3 b = vec3(0.0); for (int i = 2; i < 7; i++) b += max(textureLod(now, uv, float(i)).rgb - 0.18, 0.0); c += b * bloom * 0.28; }
    // every colour is so much red ink plus so much bone: swap the inks, keep the amounts
    float det = red0.r * bone0.g - bone0.r * red0.g, e = max((c.r * bone0.g - c.g * bone0.r) / det, 0.0), w = max((red0.r * c.g - red0.g * c.r) / det, 0.0);
    c = max(c + (e * (red1 - red0) + w * (bone1 - bone0)) * texture(now, uv).a, 0.0);      // alpha 0 = a picture in its own colours
    if (chroma > 0.003) {
        vec2 d = (at - 0.5) * chroma * 0.03; float r = dot(texture(now, fold(at + d)).rgb, vec3(0.4)), b = dot(texture(now, fold(at - d)).rgb, vec3(0.4)), g = dot(texture(now, uv).rgb, vec3(0.4));
        c += (r - g) * red1 * 1.3 + (b - g) * bone1 * 0.5; c = max(c, 0.0);
    }
    if (poster > 1.5) c = floor(c * poster + 0.5) / poster;
    c = (c - 0.18) * contrast + 0.18; c *= bright;
    float l = dot(c, vec3(0.299, 0.587, 0.114)); c = max(mix(vec3(l), c, satur), 0.0);
    c = mix(c, vec3(1.0) - min(c, 1.0), negative);
    vec2 g = at * px;
    c *= 1.0 - scan * 0.55 * step(0.5, fract(g.y / 4.0));
    c += (rnd(floor(g / 2.0)) - 0.5) * grain * 0.22;
    vec2 v = at - 0.5; c *= 1.0 - vignette * smoothstep(0.12, 0.62, dot(v, v) * 1.5);
    fragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
