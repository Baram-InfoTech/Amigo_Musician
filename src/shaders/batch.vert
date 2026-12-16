#version 330 core
uniform vec4 view;
layout(location=0) in vec4 bounds;
layout(location=1) in vec4 top_color;
layout(location=2) in vec4 bottom_color;
layout(location=3) in vec4 params;
out vec2 uv;
flat out vec2 extent;
flat out vec4 ink, base, shape;
void main() {
    uv = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    vec2 xy = (bounds.xy + bounds.zw * uv - view.xy) / view.zw;
    gl_Position = vec4(xy * vec2(2,-2) + vec2(-1,1), 0, 1);
    extent = bounds.zw;
    ink = top_color;
    base = bottom_color;
    shape = params;
}
