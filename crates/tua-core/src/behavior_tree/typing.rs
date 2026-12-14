//! Context contracts for the existing behavior runtime. This specializes shared
//! call signatures; no runtime fields or source rewrites are introduced.
use crate::ast_utils::field_chain_before_first_call;
use crate::types::{FunctionParameter, FunctionType, TableField, TableShape, Type};
use full_moon::ast::{Expression, FunctionArgs, FunctionCall};

const CONTEXT: &str = "$tua_behavior_context";

pub(crate) fn is_internal_field(table: &TableShape, name: &str) -> bool {
    table.field(CONTEXT).is_some() && name == CONTEXT
}

fn function(
    parameters: impl IntoIterator<Item = (&'static str, Type)>,
    required: usize,
    result: Type,
) -> FunctionType {
    FunctionType::new_signature(
        parameters
            .into_iter()
            .map(|(name, ty)| FunctionParameter::named(name, ty)),
        required,
        None,
        [result],
    )
}

fn status() -> Type {
    Type::union(["success", "failure", "running"].map(|value| Type::StringLiteral(value.into())))
}

fn node(context: Type) -> Type {
    // A private invariant witness preserves the callback contract through
    // imports and collections. It is optional so dynamic LuaDoc nodes (for
    // example an extracted constructor) retain their existing permissive API.
    let witness = Type::Function(function([("context", context.clone())], 1, context));
    let table = TableShape::from_fields([
        ("kind", TableField::required(Type::string())),
        (CONTEXT, TableField::optional(witness)),
    ]);
    Type::Table(table)
}

fn context(ty: &Type) -> Option<Type> {
    match ty {
        Type::Table(table) if table.field(CONTEXT).is_some() => {
            witness_context(&table.field(CONTEXT)?.ty)
        }
        Type::Array(item) => context(item),
        Type::Tuple(items) | Type::Union(items) => {
            items.iter().filter_map(context).find(|ty| *ty != Type::Any)
        }
        _ => None,
    }
}

fn witness_context(ty: &Type) -> Option<Type> {
    match ty {
        Type::Function(witness) => Some(witness.return_type.as_ref().clone()),
        Type::Union(types) => types
            .iter()
            .filter_map(witness_context)
            .find(|ty| *ty != Type::Any),
        _ => None,
    }
}

fn callback_context(ty: &Type) -> Option<Type> {
    let Type::Function(callback) = ty else {
        return None;
    };
    callback
        .parameters
        .first()
        .map(|parameter| parameter.ty.clone())
}

fn runner(context: Type) -> Type {
    Type::table([
        ("context", TableField::required(context)),
        ("maxSteps", TableField::required(Type::number())),
        ("maxDepth", TableField::required(Type::number())),
        (
            "update",
            TableField::required(Type::Function(function(
                [("self", Type::Any), ("dt", Type::number())],
                2,
                status(),
            ))),
        ),
        (
            "reset",
            TableField::required(Type::Function(function(
                [("self", Type::Any)],
                1,
                Type::nil(),
            ))),
        ),
        (
            "cancel",
            TableField::required(Type::Function(function(
                [("self", Type::Any)],
                1,
                Type::nil(),
            ))),
        ),
    ])
}

fn definition(context: Type) -> Type {
    Type::table([
        (
            "instance",
            TableField::required(Type::Function(function(
                [("self", Type::Any), ("context", context.clone())],
                2,
                runner(context.clone()),
            ))),
        ),
        (
            "setRoot",
            TableField::required(Type::Function(function(
                [("self", Type::Any), ("root", node(context))],
                2,
                Type::Any,
            ))),
        ),
    ])
}

/// Cheap prefilter before a caller resolves a potentially expensive receiver.
pub(crate) fn is_constructor(method: &str) -> bool {
    matches!(
        method,
        "action"
            | "condition"
            | "sequence"
            | "selector"
            | "reactiveSequence"
            | "reactiveSelector"
            | "parallelAll"
            | "parallelAny"
            | "invert"
            | "new"
            | "repeatN"
            | "wait"
    )
}

/// All consumers (inference, checking and editor signatures) use this contract.
/// Identity is structural, so local module aliases work and unrelated methods
/// with the same names are not treated as behavior constructors.
pub(crate) fn specialized_call(
    receiver: &Type,
    call: &FunctionCall,
    mut resolve: impl FnMut(&Expression) -> Option<Type>,
) -> Option<FunctionType> {
    let parts = field_chain_before_first_call(call)?;
    let method = parts.last()?.as_str();
    if !is_constructor(method)
        || !crate::builtin_module::matches_module_type(
            receiver,
            &crate::builtin_module::BEHAVIOR_TREE,
        )
    {
        return None;
    }
    let mut argument = |index: usize| {
        call.suffixes().find_map(|suffix| {
            match crate::ast_utils::anonymous_suffix_arguments(suffix) {
                Some(FunctionArgs::Parentheses { arguments, .. }) => {
                    arguments.iter().nth(index).and_then(&mut resolve)
                }
                Some(FunctionArgs::TableConstructor(table)) if index == 0 => {
                    resolve(&Expression::TableConstructor(table.clone()))
                }
                _ => None,
            }
        })
    };
    Some(match method {
        "action" | "condition" => {
            let count = if method == "action" { 3 } else { 1 };
            let actor = (0..count)
                .filter_map(|index| argument(index).as_ref().and_then(callback_context))
                .find(|ty| *ty != Type::Any)
                .unwrap_or(Type::Any);
            let tick = Type::Function(function(
                [("context", actor.clone()), ("dt", Type::number())],
                2,
                if method == "condition" {
                    Type::boolean()
                } else {
                    status()
                },
            ));
            if method == "condition" {
                function([("test", tick)], 1, node(actor))
            } else {
                let enter = Type::union([
                    Type::nil(),
                    Type::Function(function([("context", actor.clone())], 1, Type::nil())),
                ]);
                let exit = Type::union([
                    Type::nil(),
                    Type::Function(function(
                        [("context", actor.clone()), ("reason", Type::string())],
                        2,
                        Type::nil(),
                    )),
                ]);
                function(
                    [("tick", tick), ("enter", enter), ("exit", exit)],
                    1,
                    node(actor),
                )
            }
        }
        "sequence" | "selector" | "reactiveSequence" | "reactiveSelector" | "parallelAll"
        | "parallelAny" => {
            let actor = argument(0).as_ref().and_then(context).unwrap_or(Type::Any);
            function(
                [("children", Type::array(node(actor.clone())))],
                1,
                node(actor),
            )
        }
        "invert" | "new" => {
            let actor = argument(0).as_ref().and_then(context).unwrap_or(Type::Any);
            function(
                [("root", node(actor.clone()))],
                usize::from(method != "new"),
                if method == "new" {
                    definition(actor)
                } else {
                    node(actor)
                },
            )
        }
        "repeatN" => {
            let actor = argument(1).as_ref().and_then(context).unwrap_or(Type::Any);
            function(
                [("count", Type::number()), ("child", node(actor.clone()))],
                2,
                node(actor),
            )
        }
        "wait" => function([("seconds", Type::number())], 1, node(Type::Any)),
        _ => return None,
    })
}
