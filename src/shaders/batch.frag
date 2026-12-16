#version 330 core
in vec2 uv;
flat in vec2 extent;
flat in vec4 ink, base, shape;
out vec4 color;
void main() {
    if (shape.x < 0.) {
        float y = uv.y * extent.y;
        float trace = mix(shape.y, shape.z, uv.x);
        float slope = (shape.z - shape.y) / extent.x;
        float d = abs(y - trace) * inversesqrt(1. + slope * slope);
        float fill = (y - trace) * (y - shape.w) < 0.
          ? mix(0.05, 0.41, min(1., abs(y - shape.w) / max(0.01, abs(trace - shape.w)))) : 0.;
        float glow = 0.16 * (1. - smoothstep(1., 2.5, d));
        color = ink * mix(fill + glow, 1., 1. - smoothstep(0.2, 1.2, d));
        return;
    }
    color = mix(ink, base, uv.y);
    float radius = min(shape.x, min(extent.x, extent.y) * 0.5);
    if (radius > 0.) {
        vec2 q = (abs(uv - 0.5) - 0.5) * extent + radius;
        float dist = length(max(q, vec2(0))) - radius;
        color *= 1. - smoothstep(-0.75, 0.25, dist);
    }
}
