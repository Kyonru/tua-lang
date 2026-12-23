use crate::types::{FunctionParameter, FunctionType, TableField, Type};

pub(crate) const TYPE_NAME: &str = "Input";

pub(crate) const CONFIG_TYPE_NAME: &str = "InputConfig";

pub(crate) const SOURCE_TYPE_NAME: &str = "InputSource";

pub(crate) const CONSTRUCTOR_NAME: &str = "input";

pub(crate) const RUNTIME_MODULE: &str = "baton";

const BUILTIN_TYPE_NAMES: &[&str] = &[TYPE_NAME, CONFIG_TYPE_NAME, SOURCE_TYPE_NAME];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct InputSpec {
    pub(crate) exact: bool,
    pub(crate) controls: Vec<String>,
    pub(crate) pairs: Vec<String>,
}

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![
        (TYPE_NAME.to_owned(), base_input_type()),
        (CONFIG_TYPE_NAME.to_owned(), config_type()),
        (SOURCE_TYPE_NAME.to_owned(), Type::string()),
    ]
}

pub(crate) const fn detail() -> &'static str {
    "function input(config: InputConfig): Input"
}

pub(crate) const fn documentation() -> &'static str {
    "Create a typed Baton input player whose configured controls, pairs, optional pointer state, and LOVE input sources are available to editor tooling."
}

pub(crate) const fn workflow_snippet() -> &'static str {
    "local ${1:controls} = input({\n  controls = {\n    left = { \"key:left\", \"key:a\", \"axis:leftx-\" },\n    right = { \"key:right\", \"key:d\", \"axis:leftx+\" },\n    up = { \"key:up\", \"key:w\", \"axis:lefty-\" },\n    down = { \"key:down\", \"key:s\", \"axis:lefty+\" },\n    confirm = { \"key:return\", \"button:a\" },\n  },\n  pairs = {\n    move = { \"left\", \"right\", \"up\", \"down\" },\n  },\n  deadzone = ${2:0.25},\n})\n\nfunction love.update(dt: number)\n  ${1:controls}:update()\n  local x, y = ${1:controls}:get(\"move\")\n  ${0}\nend"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/baton.lua")
}

fn config_type() -> Type {
    Type::table([
        ("controls", TableField::optional(Type::Any)),
        ("pairs", TableField::optional(Type::Any)),
        ("joystick", TableField::optional(Type::alias("Joystick"))),
        ("deadzone", TableField::optional(Type::number())),
        ("squareDeadzone", TableField::optional(Type::boolean())),
        ("pointer", TableField::optional(Type::boolean())),
    ])
}

fn base_input_type() -> Type {
    let Type::Table(mut table) = input_type(&InputSpec::default()) else {
        unreachable!("input type is always a table");
    };
    table.insert("config", TableField::required(config_type()));
    Type::Table(table)
}

fn input_type(spec: &InputSpec) -> Type {
    let exact = spec.exact;
    let name_type = literal_union_for_names(
        &spec
            .controls
            .iter()
            .chain(&spec.pairs)
            .cloned()
            .collect::<Vec<_>>(),
        exact,
    );
    let second_number = if exact && spec.pairs.is_empty() {
        None
    } else {
        Some(Type::union([Type::number(), Type::nil()]))
    };
    let mut get_returns = vec![Type::number()];
    get_returns.extend(second_number);
    let config = Type::table([
        (
            "controls",
            TableField::required(named_config_table(
                &spec.controls,
                Type::array(Type::string()),
            )),
        ),
        (
            "pairs",
            TableField::required(named_config_table(&spec.pairs, Type::array(Type::string()))),
        ),
        ("joystick", TableField::optional(Type::alias("Joystick"))),
        ("deadzone", TableField::required(Type::number())),
        ("squareDeadzone", TableField::required(Type::boolean())),
        ("pointer", TableField::required(Type::boolean())),
    ]);

    Type::table([
        ("config", TableField::required(config)),
        ("update", method_field([("self", Type::Any)], [Type::nil()])),
        ("keypressed", key_event_method(true)),
        ("keyreleased", key_event_method(false)),
        (
            "mousepressed",
            method_field(
                [("self", Type::Any), ("button", Type::number())],
                [Type::nil()],
            ),
        ),
        (
            "mousereleased",
            method_field(
                [("self", Type::Any), ("button", Type::number())],
                [Type::nil()],
            ),
        ),
        (
            "gamepadpressed",
            method_field(
                [
                    ("self", Type::Any),
                    ("joystick", Type::alias("Joystick")),
                    ("button", Type::string()),
                ],
                [Type::nil()],
            ),
        ),
        (
            "gamepadreleased",
            method_field(
                [
                    ("self", Type::Any),
                    ("joystick", Type::alias("Joystick")),
                    ("button", Type::string()),
                ],
                [Type::nil()],
            ),
        ),
        (
            "joystickpressed",
            method_field(
                [
                    ("self", Type::Any),
                    ("joystick", Type::alias("Joystick")),
                    ("button", Type::number()),
                ],
                [Type::nil()],
            ),
        ),
        (
            "joystickreleased",
            method_field(
                [
                    ("self", Type::Any),
                    ("joystick", Type::alias("Joystick")),
                    ("button", Type::number()),
                ],
                [Type::nil()],
            ),
        ),
        (
            "wheelmoved",
            method_field(
                [
                    ("self", Type::Any),
                    ("x", Type::number()),
                    ("y", Type::number()),
                ],
                [Type::nil()],
            ),
        ),
        (
            "wheelDelta",
            method_field([("self", Type::Any)], [Type::number(), Type::number()]),
        ),
        ("attach", method_field([("self", Type::Any)], [Type::nil()])),
        ("detach", method_field([("self", Type::Any)], [Type::nil()])),
        (
            "get",
            method_field(
                [("self", Type::Any), ("name", name_type.clone())],
                get_returns.clone(),
            ),
        ),
        (
            "getRaw",
            method_field(
                [("self", Type::Any), ("name", name_type.clone())],
                get_returns,
            ),
        ),
        (
            "down",
            method_field(
                [("self", Type::Any), ("name", name_type.clone())],
                [Type::boolean()],
            ),
        ),
        (
            "pressed",
            method_field(
                [("self", Type::Any), ("name", name_type.clone())],
                [Type::boolean()],
            ),
        ),
        (
            "released",
            method_field(
                [("self", Type::Any), ("name", name_type)],
                [Type::boolean()],
            ),
        ),
        (
            "getActiveDevice",
            method_field(
                [("self", Type::Any)],
                [Type::union([
                    Type::string_literal("kbm"),
                    Type::string_literal("joy"),
                    Type::string_literal("none"),
                ])],
            ),
        ),
        (
            "pointer",
            method_field([("self", Type::Any)], [Type::number(), Type::number()]),
        ),
        (
            "pointerDelta",
            method_field([("self", Type::Any)], [Type::number(), Type::number()]),
        ),
    ])
}

fn named_config_table(names: &[String], value_type: Type) -> Type {
    Type::table(
        names
            .iter()
            .map(|name| (name.clone(), TableField::required(value_type.clone()))),
    )
}

fn key_event_method(press: bool) -> TableField {
    let mut parameters = vec![
        FunctionParameter::named("self", Type::Any),
        FunctionParameter::named("key", Type::string()),
        FunctionParameter::named("scancode", Type::union([Type::string(), Type::nil()])),
    ];
    if press {
        parameters.push(FunctionParameter::named(
            "repeated",
            Type::union([Type::boolean(), Type::nil()]),
        ));
    }
    TableField::required(Type::Function(FunctionType::new_signature(
        parameters,
        2,
        None,
        [Type::nil()],
    )))
}

fn method_field(
    parameters: impl IntoIterator<Item = (&'static str, Type)>,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    let parameters = parameters
        .into_iter()
        .map(|(name, ty)| FunctionParameter::named(name, ty))
        .collect::<Vec<_>>();

    TableField::required(Type::Function(FunctionType::new_signature(
        parameters.clone(),
        parameters.len(),
        None,
        returns,
    )))
}

fn literal_union_or_string(values: &[String]) -> Type {
    match values {
        [] => Type::string(),
        [value] => Type::string_literal(value),
        _ => Type::union(values.iter().cloned().map(Type::string_literal)),
    }
}

fn literal_union_for_names(values: &[String], exact: bool) -> Type {
    if exact && values.is_empty() {
        Type::union([])
    } else {
        literal_union_or_string(values)
    }
}
