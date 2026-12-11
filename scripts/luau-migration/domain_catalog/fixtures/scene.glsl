// A shader with the declarations in an included resource.
#include "shaders/shared.glsl"
vec4 effect(vec4 color, Image tex, vec2 uv, vec2 pixel) {
    return Texel(tex, uv) * color * tint * (active ? gain : 0.0);
}
