use crate::types::{FunctionParameter, FunctionType, TableField, Type};
use crate::SourceSpan;
use std::path::PathBuf;

pub(crate) const TYPE_NAME: &str = "ObjectPool";

pub(crate) const OPTIONS_TYPE: &str = "ObjectPoolOptions";

pub(crate) const CONSTRUCTOR_NAME: &str = "objectPool";

pub(crate) const RUNTIME_MODULE: &str = "tuaobjectpool";

const METHOD_NAMES: &[&str] = &[
    "acquire",
    "release",
    "prewarm",
    "clear",
    "owns",
    "activeCount",
    "availableCount",
    "capacity",
];

const BUILTIN_TYPE_NAMES: &[&str] = &[TYPE_NAME, OPTIONS_TYPE];

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![
        (TYPE_NAME.to_owned(), pool_type(Type::Any)),
        (OPTIONS_TYPE.to_owned(), options_type()),
    ]
}

pub(crate) fn options_type() -> Type {
    options_type_for_item(Type::Any)
}

fn options_type_for_item(item: Type) -> Type {
    Type::table([
        (
            "create",
            TableField::required(Type::Function(FunctionType::new([], Type::Any))),
        ),
        (
            "reset",
            TableField::optional(Type::Function(FunctionType::new(
                [item.clone()],
                Type::nil(),
            ))),
        ),
        (
            "dispose",
            TableField::optional(Type::Function(FunctionType::new(
                [item.clone()],
                Type::nil(),
            ))),
        ),
        ("initial", TableField::optional(Type::number())),
    ])
}

pub(crate) fn pool_type(item: Type) -> Type {
    Type::table(METHOD_NAMES.iter().map(|&method| {
        let function = method_signature(method, item.clone());
        (method, TableField::required(Type::Function(function)))
    }))
}

fn method_signature(method: &str, item: Type) -> FunctionType {
    let mut parameters = vec![FunctionParameter::named("self", Type::alias(TYPE_NAME))];
    let result = match method {
        "acquire" => item,
        "release" | "owns" => {
            parameters.push(FunctionParameter::named("object", item));
            Type::boolean()
        }
        "prewarm" => {
            parameters.push(FunctionParameter::named("count", Type::number()));
            Type::number()
        }
        "clear" => Type::nil(),
        "activeCount" | "availableCount" | "capacity" => Type::number(),
        _ => unreachable!("unlisted ObjectPool method {method}"),
    };
    let required = parameters.len();
    FunctionType::new_signature(parameters, required, None, [result])
}

pub(crate) const fn detail() -> &'static str {
    "function objectPool(options: ObjectPoolOptions): ObjectPool"
}

pub(crate) const fn documentation() -> &'static str {
    "Create a reusable object pool for allocation-heavy gameplay objects such as bullets, particles, and temporary effects."
}

pub(crate) const fn workflow_snippet() -> &'static str {
    "type ${1:Bullet} = { x: number, y: number, active: boolean }\n\nlocal ${2:bulletPool} = objectPool({\n  create = function(): ${1:Bullet}\n    return { x = ${3:0}, y = ${4:0}, active = false }\n  end,\n  reset = function(object: ${1:Bullet})\n    object.active = false\n  end,\n  initial = ${5:64},\n})\n\nlocal ${6:bullet} = ${2:bulletPool}:acquire()\n${0}"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuaobjectpool.lua")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectPoolOperationKind {
    Acquire,
    Release,
    Clear,
    Prewarm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectPoolInsightKind {
    UnreleasedAcquire,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ObjectPoolGraph {
    pub pools: Vec<ObjectPoolGraphPool>,
    pub operations: Vec<ObjectPoolGraphOperation>,
    pub insights: Vec<ObjectPoolGraphInsight>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectPoolGraphPool {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub item_type_label: String,
    pub span: SourceSpan,
    pub name_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectPoolGraphOperation {
    pub id: String,
    pub path: PathBuf,
    pub pool_id: Option<String>,
    pub pool_name: String,
    pub kind: ObjectPoolOperationKind,
    pub item_name: Option<String>,
    pub span: SourceSpan,
    pub item_span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectPoolGraphInsight {
    pub id: String,
    pub kind: ObjectPoolInsightKind,
    pub title: String,
    pub message: String,
    pub path: PathBuf,
    pub span: SourceSpan,
    pub pool_id: String,
    pub acquire_operation_id: String,
    pub item_name: String,
}
