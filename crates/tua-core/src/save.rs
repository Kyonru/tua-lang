//! Compile-time contracts for the optional LÖVE save runtime. Schema builder
//! calls carry their value type through normal expression and module inference.
#[cfg(test)]
use crate::types::{FunctionParameter, FunctionType};
use crate::types::{TableField, Type};

pub(crate) const MODULE_NAME: &str = "Save";
pub(crate) const RUNTIME_MODULE: &str = "tuasave";
pub(crate) const ISSUE_TYPE: &str = "SaveIssue";
#[cfg(test)]
const BUILTIN_MARKER: &str = "__tua_save_builtin";
#[cfg(test)]
const SCHEMA_VALUE: &str = "__tua_save_value";
#[cfg(test)]
const SCHEMA_OPTIONAL: &str = "__tua_save_optional";
#[cfg(test)]
const CONTRACT_VALUE: &str = "__tua_save_snapshot";

#[cfg(test)]
fn function(parameters: Vec<(&str, Type)>, required: usize, returns: Vec<Type>) -> Type {
    Type::Function(FunctionType::new_signature(
        parameters
            .into_iter()
            .map(|(name, ty)| FunctionParameter::named(name, ty)),
        required,
        None,
        returns,
    ))
}

#[cfg(test)]
fn method(parameters: Vec<(&str, Type)>, required: usize, returns: Vec<Type>) -> TableField {
    let mut with_self = vec![("self", Type::Any)];
    with_self.extend(parameters);
    TableField::required(function(with_self, required + 1, returns))
}

fn field(ty: Type) -> TableField {
    TableField::required(ty)
}

pub(crate) fn issue_type() -> Type {
    Type::table([
        ("code", field(Type::string())),
        ("message", field(Type::string())),
        ("slot", field(Type::string())),
        ("phase", field(Type::string())),
        ("recoverable", field(Type::boolean())),
    ])
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![(ISSUE_TYPE.to_owned(), issue_type())]
}

#[cfg(test)]
pub(crate) fn schema_type(value: Type, optional: bool) -> Type {
    Type::table([
        (SCHEMA_VALUE, field(value)),
        (
            SCHEMA_OPTIONAL,
            field(Type::string_literal(if optional {
                "optional"
            } else {
                "required"
            })),
        ),
    ])
}

#[cfg(test)]
pub(crate) fn shape_type(value: Type) -> Type {
    Type::table([
        ("defaults", field(value.clone())),
        (
            "copy",
            field(function(vec![("value", value.clone())], 1, vec![value])),
        ),
    ])
}

#[cfg(test)]
pub(crate) fn binding_type() -> Type {
    let issue = Type::union([Type::alias(ISSUE_TYPE), Type::nil()]);
    Type::table([
        (
            "update",
            method(
                vec![("dt", Type::number())],
                1,
                vec![Type::boolean(), issue.clone()],
            ),
        ),
        (
            "flush",
            method(vec![], 0, vec![Type::boolean(), issue.clone()]),
        ),
        ("isDirty", method(vec![], 0, vec![Type::boolean()])),
        ("lastIssue", method(vec![], 0, vec![issue])),
        ("markDirty", method(vec![], 0, vec![Type::nil()])),
        ("dispose", method(vec![], 0, vec![Type::nil()])),
    ])
}

#[cfg(test)]
pub(crate) fn contract_type(snapshot: Type) -> Type {
    let issue = Type::union([Type::alias(ISSUE_TYPE), Type::nil()]);
    let maybe_snapshot = Type::union([snapshot.clone(), Type::nil()]);
    let bind = bind_method(snapshot.clone(), Type::Any);
    Type::table([
        (CONTRACT_VALUE, field(snapshot.clone())),
        ("defaults", method(vec![], 0, vec![snapshot.clone()])),
        (
            "load",
            method(vec![], 0, vec![maybe_snapshot, issue.clone()]),
        ),
        (
            "save",
            method(
                vec![("snapshot", snapshot.clone())],
                1,
                vec![Type::boolean(), issue.clone()],
            ),
        ),
        ("bind", field(bind)),
        ("acceptRecovery", method(vec![], 0, vec![Type::boolean()])),
        (
            "reset",
            method(vec![], 0, vec![maybe_snapshot_type(snapshot), issue]),
        ),
    ])
}

#[cfg(test)]
fn bind_method(snapshot: Type, state: Type) -> Type {
    let selector = function(vec![("state", state)], 1, vec![snapshot]);
    let options = Type::table([
        ("select", field(selector)),
        ("debounce", TableField::optional(Type::number())),
        ("max_interval", TableField::optional(Type::number())),
    ]);
    method(
        vec![
            ("store", Type::alias(crate::store::TYPE_NAME)),
            ("options", options),
        ],
        2,
        vec![binding_type()],
    )
    .ty
}

#[cfg(test)]
fn maybe_snapshot_type(snapshot: Type) -> Type {
    Type::union([snapshot, Type::nil()])
}

#[cfg(test)]
pub(crate) fn builtin_locals() -> Vec<(String, Type)> {
    let broad_schema = schema_type(Type::Any, false);
    let builders = Type::table([
        (BUILTIN_MARKER, field(Type::string_literal("builtin"))),
        (
            "number",
            field(function(
                vec![("default", Type::number())],
                0,
                vec![schema_type(Type::number(), false)],
            )),
        ),
        (
            "string",
            field(function(
                vec![("default", Type::string())],
                0,
                vec![schema_type(Type::string(), false)],
            )),
        ),
        (
            "boolean",
            field(function(
                vec![("default", Type::boolean())],
                0,
                vec![schema_type(Type::boolean(), false)],
            )),
        ),
        (
            "optional",
            field(function(
                vec![("child", Type::Any)],
                1,
                vec![schema_type(Type::Any, true)],
            )),
        ),
        (
            "array",
            field(function(
                vec![("child", Type::Any), ("default", Type::Any)],
                1,
                vec![schema_type(Type::array(Type::Any), false)],
            )),
        ),
        (
            "record",
            field(function(
                vec![("fields", Type::Any)],
                1,
                vec![broad_schema.clone()],
            )),
        ),
        (
            "enum",
            field(function(
                vec![
                    ("values", Type::array(Type::string())),
                    ("default", Type::string()),
                ],
                1,
                vec![schema_type(Type::string(), false)],
            )),
        ),
        (
            "shape",
            field(function(
                vec![("schema", Type::Any)],
                1,
                vec![shape_type(Type::Any)],
            )),
        ),
        (
            "contract",
            field(function(
                vec![(
                    "options",
                    Type::table([
                        ("slot", field(Type::string())),
                        ("version", field(Type::number())),
                        ("schema", field(Type::Any)),
                        ("migrations", TableField::optional(Type::Any)),
                        ("migration_schemas", TableField::optional(Type::Any)),
                        ("max_bytes", TableField::optional(Type::number())),
                    ]),
                )],
                1,
                vec![contract_type(Type::Any)],
            )),
        ),
    ]);
    vec![(MODULE_NAME.to_owned(), builders)]
}

pub(crate) fn builder_documentation(name: &str) -> Option<&'static str> {
    Some(match name {
        "contract" => "Create a versioned save slot from a record schema. `load()` validates both slots; optional `migration_schemas` validate old payloads before migration. Writes use read-back verification. Set a stable LÖVE save identity first.",
        "record" => "Describe a JSON object with named fields. Every required child needs a default; optional children may be omitted.",
        "array" => "Describe a dense JSON array. Supply a child schema and a default array; optional elements are unsupported.",
        "number" => "Describe a finite number. A required record field needs a default.",
        "string" => "Describe a UTF-8 string. A required record field needs a default.",
        "boolean" => "Describe a boolean. A required record field needs a default.",
        "optional" => "Allow a record field to be absent. `nil` omits the field from JSON.",
        "enum" => "Describe one of the listed UTF-8 strings. Supply a listed default for a required field.",
        _ => return None,
    })
}

pub(crate) fn contract_method_documentation(name: &str) -> Option<&'static str> {
    Some(match name {
        "defaults" => "Return a fresh, deep-copied snapshot from schema defaults.",
        "load" => "Read and validate both save slots. Returns snapshot or nil, then a SaveIssue or nil; recovery and future-version errors block writes.",
        "save" => "Write an explicit checkpoint synchronously to the inactive slot, then read it back and verify before reporting success.",
        "bind" => "Bind a store without loading or mutating it. `select(state)` projects only persistent data; update(dt) polls the store revision and schedules synchronous writes.",
        "acceptRecovery" => "After informing the player that another save slot is damaged, accept the selected valid snapshot so writes may resume. The damaged slot's generation may be unknown. Returns false for other blocked states.",
        "reset" => "Explicitly remove both slot files and return fresh defaults. This discards saved progress and is intended for a player-approved recovery choice.",
        _ => return None,
    })
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuasave.lua")
}

pub(crate) fn json_runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuasave_json.lua")
}
