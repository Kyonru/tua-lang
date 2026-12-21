// LÖVE supplies both inputs. Red increases across the canvas, green down it.
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 fraction = screen / love_ScreenSize.xy;
    return vec4(fraction, 0.25, 1.0) * color;
}
