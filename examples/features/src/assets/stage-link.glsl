// Drag gradient to the uv input of band, then review and apply the stage wire.
#ifdef VERTEX
vec4 position(mat4 transform, vec4 pos)
{
    vec2 gradient = VertexTexCoord.xy * vec2(0.73, 0.47) + vec2(0.08, 0.21);
    float height = gradient.y;
    return transform * pos;
}
#endif

#ifdef PIXEL
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 band = uv;
    float blue = 0.25;
    return vec4(band, blue, 1.0) * color;
}
#endif
