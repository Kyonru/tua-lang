use crate::types::{FunctionParameter, FunctionType, TableField, Type};

pub(crate) const TYPE_NAME: &str = "Store";

pub(crate) const STATE_TYPE: &str = "StoreState";

pub(crate) const CONSTRUCTOR_NAME: &str = "store";

pub(crate) const RUNTIME_MODULE: &str = "tuastore";

const METHOD_NAMES: &[&str] = &["get", "set", "update", "subscribe", "watch", "revision"];

const BUILTIN_TYPE_NAMES: &[&str] = &[TYPE_NAME, STATE_TYPE];

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![
        (TYPE_NAME.to_owned(), store_type(Type::Any)),
        (STATE_TYPE.to_owned(), Type::empty_table()),
    ]
}

pub(crate) fn store_type(state: Type) -> Type {
    Type::table(METHOD_NAMES.iter().map(|&method| {
        let function = method_signature(method, state.clone());
        (method, TableField::required(Type::Function(function)))
    }))
}

fn method_signature(method: &str, state: Type) -> FunctionType {
    let mut parameters = vec![FunctionParameter::named("self", Type::alias(TYPE_NAME))];
    let unsubscribe = Type::function([], Type::nil());
    let result = match method {
        "get" => state,
        "revision" => Type::number(),
        "set" => {
            parameters.push(FunctionParameter::named("next", state.clone()));
            state
        }
        "update" => {
            let callback = callback_type([("state", state.clone())]);
            parameters.push(FunctionParameter::named("mutator", callback));
            state
        }
        "subscribe" => {
            let listener = callback_type([("state", state.clone()), ("previous", state)]);
            parameters.push(FunctionParameter::named("listener", listener));
            unsubscribe
        }
        "watch" => {
            parameters.push(FunctionParameter::named("key", Type::string()));
            parameters.push(FunctionParameter::named("listener", Type::Any));
            unsubscribe
        }
        _ => unreachable!("unlisted Store method {method}"),
    };
    let required = parameters.len();
    FunctionType::new_signature(parameters, required, None, [result])
}

fn callback_type(parameters: impl IntoIterator<Item = (&'static str, Type)>) -> Type {
    let parameters = parameters
        .into_iter()
        .map(|(name, ty)| FunctionParameter::named(name, ty))
        .collect::<Vec<_>>();

    Type::Function(FunctionType::new_signature(
        parameters.clone(),
        parameters.len(),
        None,
        [Type::nil()],
    ))
}

pub(crate) const fn detail() -> &'static str {
    "function store(initial: StoreState): Store"
}

pub(crate) const fn documentation() -> &'static str {
    "Create an explicit typed runtime-state store with whole-store and keyed subscriptions."
}

pub(crate) const fn workflow_snippet() -> &'static str {
    "local ${1:game} = store({\n  ${2:score} = ${3:0},\n  ${4:paused} = false,\n})\n\n${1:game}:update(function(state)\n  state.${2:score} += ${5:1}\nend)\n${0}"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuastore.lua")
}
