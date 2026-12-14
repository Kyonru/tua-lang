use std::collections::{BTreeMap, BTreeSet};

use crate::types::{FunctionParameter, FunctionType, TableField, Type};

pub(crate) const TYPE_NAME: &str = "StateMachine";

pub(crate) const OPTIONS_TYPE: &str = "StateMachineOptions";

pub(crate) const EVENT_TYPE: &str = "StateMachineEvent";

pub(crate) const CALLBACK_TYPE: &str = "StateMachineCallback";

pub(crate) const CONSTRUCTOR_NAME: &str = "stateMachine";

pub(crate) const RUNTIME_MODULE: &str = "tuastatemachine";

const BUILTIN_TYPE_NAMES: &[&str] = &[TYPE_NAME, OPTIONS_TYPE, EVENT_TYPE, CALLBACK_TYPE];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StateMachineTransition {
    pub(crate) name: String,
    pub(crate) from: Vec<String>,
    pub(crate) wildcard_from: bool,
    pub(crate) to: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct StateMachineSpec {
    has_dynamic_initial: bool,
    pub(crate) states: Vec<String>,
    pub(crate) events: Vec<String>,
    pub(crate) transitions: Vec<StateMachineTransition>,
}

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![
        (TYPE_NAME.to_owned(), base_machine_type()),
        (OPTIONS_TYPE.to_owned(), options_type()),
        (EVENT_TYPE.to_owned(), event_type()),
        (CALLBACK_TYPE.to_owned(), callback_type()),
    ]
}

pub(crate) const fn detail() -> &'static str {
    "function stateMachine(options: StateMachineOptions): StateMachine"
}

pub(crate) const fn documentation() -> &'static str {
    "Create a typed finite state machine whose configured states, events, callbacks, and event methods are available to editor tooling."
}

pub(crate) const fn workflow_snippet() -> &'static str {
    "local ${1:machine} = stateMachine({\n  initial = \"${2:idle}\",\n  events = {\n    { name = \"${3:start}\", from = \"${2:idle}\", to = \"${4:running}\" },\n    { name = \"${5:stop}\", from = \"${4:running}\", to = \"${2:idle}\" },\n  },\n  callbacks = {\n    onenter${4:running} = function(self, event, from, to)\n      ${0}\n    end,\n  },\n})"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuastatemachine.lua")
}

fn options_type() -> Type {
    Type::table([
        ("initial", TableField::optional(Type::string())),
        (
            "events",
            TableField::required(Type::array(Type::alias(EVENT_TYPE))),
        ),
        ("callbacks", TableField::optional(Type::Any)),
    ])
}

fn event_type() -> Type {
    Type::table([
        ("name", TableField::required(Type::string())),
        (
            "from",
            TableField::required(Type::union([Type::string(), Type::array(Type::string())])),
        ),
        ("to", TableField::required(Type::string())),
    ])
}

fn callback_type() -> Type {
    Type::Function(FunctionType::new_signature(
        [
            FunctionParameter::named("self", Type::alias(TYPE_NAME)),
            FunctionParameter::named("event", Type::string()),
            FunctionParameter::named("from", Type::string()),
            FunctionParameter::named("to", Type::string()),
        ],
        4,
        Some(Type::Any),
        [callback_return_type()],
    ))
}

fn base_machine_type() -> Type {
    machine_type(&StateMachineSpec::default())
}

fn machine_type(spec: &StateMachineSpec) -> Type {
    let state_type = if spec.has_dynamic_initial {
        Type::string()
    } else {
        literal_union_or_string(&spec.states)
    };
    let event_type = literal_union_or_string(&spec.events);
    // The receiver is hidden at colon call sites. Keeping it permissive avoids
    // recursively comparing a specialized machine against its generic alias.
    let self_type = Type::Any;
    let mut fields = BTreeMap::from([
        (
            "current".to_owned(),
            TableField::required(state_type.clone()),
        ),
        (
            "currentTransitioningEvent".to_owned(),
            TableField::optional(event_type.clone()),
        ),
        (
            "asyncState".to_owned(),
            TableField::required(Type::string()),
        ),
        (
            "events".to_owned(),
            TableField::required(Type::dictionary(event_type.clone(), Type::Any)),
        ),
        (
            "options".to_owned(),
            TableField::required(Type::alias(OPTIONS_TYPE)),
        ),
        (
            "NONE".to_owned(),
            TableField::required(Type::string_literal("none")),
        ),
        (
            "ASYNC".to_owned(),
            TableField::required(Type::string_literal("async")),
        ),
        (
            "is".to_owned(),
            function_field(
                [
                    FunctionParameter::named("self", self_type.clone()),
                    FunctionParameter::named("state", state_type.clone()),
                ],
                2,
                None,
                [Type::boolean()],
            ),
        ),
        (
            "can".to_owned(),
            function_field(
                [
                    FunctionParameter::named("self", self_type.clone()),
                    FunctionParameter::named("event", event_type.clone()),
                ],
                2,
                None,
                [
                    Type::boolean(),
                    Type::union([state_type.clone(), Type::nil()]),
                ],
            ),
        ),
        (
            "cannot".to_owned(),
            function_field(
                [
                    FunctionParameter::named("self", self_type.clone()),
                    FunctionParameter::named("event", event_type.clone()),
                ],
                2,
                None,
                [Type::boolean()],
            ),
        ),
        (
            "todot".to_owned(),
            function_field(
                [
                    FunctionParameter::named("self", self_type.clone()),
                    FunctionParameter::named("filename", Type::string()),
                ],
                2,
                None,
                [Type::nil()],
            ),
        ),
        (
            "transition".to_owned(),
            function_field(
                [
                    FunctionParameter::named("self", self_type.clone()),
                    FunctionParameter::named("event", event_type.clone()),
                ],
                2,
                None,
                [Type::union([Type::boolean(), Type::nil()])],
            ),
        ),
        (
            "cancelTransition".to_owned(),
            function_field(
                [
                    FunctionParameter::named("self", self_type.clone()),
                    FunctionParameter::named("event", event_type.clone()),
                ],
                2,
                None,
                [Type::nil()],
            ),
        ),
    ]);

    for event in &spec.events {
        fields.insert(
            event.clone(),
            function_field(
                [FunctionParameter::named("self", self_type.clone())],
                1,
                Some(Type::Any),
                [Type::boolean()],
            ),
        );
    }

    for callback in callback_names(spec) {
        fields.insert(
            callback,
            TableField::optional(Type::Function(callback_function_type(
                state_type.clone(),
                event_type.clone(),
            ))),
        );
    }

    Type::table(fields)
}

fn callback_function_type(state_type: Type, event_type: Type) -> FunctionType {
    FunctionType::new_signature(
        [
            FunctionParameter::named("self", Type::alias(TYPE_NAME)),
            FunctionParameter::named("event", event_type),
            FunctionParameter::named("from", state_type.clone()),
            FunctionParameter::named("to", state_type),
        ],
        4,
        Some(Type::Any),
        [callback_return_type()],
    )
}

fn callback_return_type() -> Type {
    Type::union([Type::boolean(), Type::string_literal("async"), Type::nil()])
}

fn function_field(
    parameters: impl IntoIterator<Item = FunctionParameter>,
    required_parameter_count: usize,
    vararg_type: Option<Type>,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    TableField::required(Type::Function(FunctionType::new_signature(
        parameters,
        required_parameter_count,
        vararg_type,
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

fn without_nil(ty: Type) -> Type {
    let Type::Union(types) = ty else {
        return ty;
    };
    let types = types
        .into_iter()
        .filter(|ty| *ty != Type::nil())
        .collect::<Vec<_>>();

    match types.as_slice() {
        [] => Type::string(),
        [ty] => ty.clone(),
        _ => Type::union(types),
    }
}

fn callback_names(spec: &StateMachineSpec) -> Vec<String> {
    let mut names = BTreeSet::from(["onstatechange".to_owned()]);

    for event in &spec.events {
        names.insert(format!("onbefore{event}"));
        names.insert(format!("onafter{event}"));
        names.insert(format!("on{event}"));
    }
    for state in &spec.states {
        names.insert(format!("onleave{state}"));
        names.insert(format!("onenter{state}"));
        names.insert(format!("on{state}"));
    }

    names.into_iter().collect()
}
