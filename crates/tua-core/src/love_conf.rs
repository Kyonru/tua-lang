use crate::types::{TableField, Type};

// LOVE enters love.conf with an enabled window table. Keep its configurable
// fields discoverable while editing even though assigning nil disables creation.
pub(crate) fn completion_config_type() -> Type {
    config_type_with_window(window_type())
}

fn config_type_with_window(window: Type) -> Type {
    Type::table([
        ("audio", TableField::optional(audio_type())),
        ("console", TableField::optional(Type::boolean())),
        ("externalstorage", TableField::optional(Type::boolean())),
        ("gammacorrect", TableField::optional(Type::boolean())),
        ("identity", TableField::optional(Type::string())),
        ("modules", TableField::optional(modules_type())),
        ("version", TableField::optional(Type::string())),
        ("window", TableField::optional(window)),
    ])
}

fn audio_type() -> Type {
    Type::table([
        ("mic", TableField::optional(Type::boolean())),
        ("mixwithsystem", TableField::optional(Type::boolean())),
    ])
}

fn modules_type() -> Type {
    Type::table([
        ("audio", TableField::optional(Type::boolean())),
        ("data", TableField::optional(Type::boolean())),
        ("event", TableField::optional(Type::boolean())),
        ("font", TableField::optional(Type::boolean())),
        ("graphics", TableField::optional(Type::boolean())),
        ("image", TableField::optional(Type::boolean())),
        ("joystick", TableField::optional(Type::boolean())),
        ("keyboard", TableField::optional(Type::boolean())),
        ("math", TableField::optional(Type::boolean())),
        ("mouse", TableField::optional(Type::boolean())),
        ("physics", TableField::optional(Type::boolean())),
        ("sound", TableField::optional(Type::boolean())),
        ("system", TableField::optional(Type::boolean())),
        ("thread", TableField::optional(Type::boolean())),
        ("timer", TableField::optional(Type::boolean())),
        ("touch", TableField::optional(Type::boolean())),
        ("video", TableField::optional(Type::boolean())),
        ("window", TableField::optional(Type::boolean())),
    ])
}

fn window_type() -> Type {
    Type::table([
        ("borderless", TableField::optional(Type::boolean())),
        ("centered", TableField::optional(Type::boolean())),
        ("depth", TableField::optional(Type::number())),
        ("display", TableField::optional(Type::number())),
        ("displayindex", TableField::optional(Type::number())),
        ("fullscreen", TableField::optional(Type::boolean())),
        (
            "fullscreentype",
            TableField::optional(Type::union([
                Type::string_literal("desktop"),
                Type::string_literal("exclusive"),
            ])),
        ),
        ("height", TableField::optional(Type::number())),
        ("highdpi", TableField::optional(Type::boolean())),
        ("icon", TableField::optional(Type::string())),
        ("minheight", TableField::optional(Type::number())),
        ("minwidth", TableField::optional(Type::number())),
        ("msaa", TableField::optional(Type::number())),
        ("resizable", TableField::optional(Type::boolean())),
        ("stencil", TableField::optional(Type::number())),
        ("title", TableField::optional(Type::string())),
        ("usedpiscale", TableField::optional(Type::boolean())),
        ("vsync", TableField::optional(Type::number())),
        ("width", TableField::optional(Type::number())),
        ("x", TableField::optional(Type::number())),
        ("y", TableField::optional(Type::number())),
    ])
}
