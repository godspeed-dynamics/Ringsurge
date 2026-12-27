#version 330 core
// Pass 3: trails. The last picture comes back a little larger, turned and darker, and the new one lies on top.
in vec2 pos;
out vec4 fragColor;
uniform sampler2D now;
uniform sampler2D past;
uniform vec2 px, hub;        // hub = where the rings' centre is on the screen, 0..1
uniform float keep, zoom, spin, ripple, time;
void main() {
    vec4 n = texture(now, pos); vec3 c = n.rgb;
    if (keep > 0.001) {
        vec2 q = (pos - hub) * vec2(px.x / px.y, 1.0); float r = length(q), a = -spin;
        q = mat2(cos(a), sin(a), -sin(a), cos(a)) * q * (1.0 - zoom);
        q += normalize(q + 1e-5) * sin(r * 34.0 - time * 5.0) * ripple * 0.012;
        vec2 uv = q / vec2(px.x / px.y, 1.0) + hub;
        vec3 old = texture(past, uv).rgb * step(abs(uv.x - 0.5), 0.5) * step(abs(uv.y - 0.5), 0.5);
        c = max(c, old * keep - 0.0015);
    }
    fragColor = vec4(c, n.a);
}
