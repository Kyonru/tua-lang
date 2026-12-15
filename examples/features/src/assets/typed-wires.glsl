// The matrix and position come from LÖVE's vertex stage.
vec4 position(mat4 transform_projection, vec4 vertex_position)
{
    return transform_projection * vertex_position;
}

// Reconnect Y to X on the vec2 constructor, then undo the change.
vec4 effect(vec4 color, Image texture, vec2 texture_coords, vec2 screen_coords)
{
    vec2 tuaWire1 = texture_coords;
    return Texel(texture, vec2(tuaWire1.x, tuaWire1.y)) * color;
}
