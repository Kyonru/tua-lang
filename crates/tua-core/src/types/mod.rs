mod assignability;
mod environment;
#[cfg(test)]
mod format;
mod inference;
mod model;

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

pub use assignability::{
    is_assignable, AssignabilityFailure, AssignabilityFailureKind, AssignabilityPathSegment,
    TypeContext,
};
pub use environment::{
    build_type_environment, TypeEnvironment, TypedFunction, TypedFunctionOverload, TypedParameter,
};
pub(crate) use environment::{
    build_type_environment_with_diagnostics, build_type_environment_with_domain_registry,
    inferred_function_type_from_body, inferred_function_type_from_body_with_locals,
    lua_doc_required_parameter_count, resolve_chained_call_returns, substitute_type_parameters,
};
#[cfg(test)]
pub(crate) use format::{format_named_function_pretty, format_type_with_prefix};
pub(crate) use inference::{
    instantiate_generic_function, instantiate_generic_function_from_context,
    GenericInferenceFailure, GenericInferenceFailureKind, MAX_GENERIC_CALL_INSTANTIATIONS_PER_FILE,
};
pub use model::{
    FunctionParameter, FunctionType, GenericAliasDefinition, GenericAliasReference, IndexFallback,
    MetatableFacts, NewIndexRule, PrimitiveType, TableField, TableShape, Type, TypeAlias,
};

pub(crate) fn protocol_nominal_identity(module_path: &std::path::Path, name: &str) -> String {
    format!(
        "{}::protocol::{name}",
        crate::normalize_path(module_path).to_string_lossy()
    )
}

/// Lua's `or` returns the left value when it is truthy, otherwise the right
/// value. Keep a possible `false` (modeled as boolean), but discard `nil` from
/// the left arm before joining it with the fallback.
pub(crate) fn infer_or_type(left: &Type, right: &Type) -> Type {
    if matches!(left, Type::Any) || matches!(right, Type::Any) {
        return Type::Any;
    }

    fn can_be_falsy(ty: &Type) -> bool {
        match ty {
            Type::Primitive(PrimitiveType::Nil | PrimitiveType::Boolean)
            | Type::Any
            | Type::Alias(_)
            | Type::GenericParameter { .. } => true,
            Type::Union(types) => types.iter().any(can_be_falsy),
            _ => false,
        }
    }

    if !can_be_falsy(left) {
        return left.clone();
    }

    fn push_type(ty: &Type, result: &mut Vec<Type>, omit_nil: bool) {
        match ty {
            Type::Primitive(PrimitiveType::Nil) if omit_nil => {}
            Type::Union(types) => {
                for ty in types {
                    push_type(ty, result, omit_nil);
                }
            }
            _ if !result.contains(ty) => result.push(ty.clone()),
            _ => {}
        }
    }

    let mut result = Vec::new();
    push_type(left, &mut result, true);
    push_type(right, &mut result, false);
    match result.len() {
        0 => Type::nil(),
        1 => result.remove(0),
        _ => Type::union(result),
    }
}

/// A callback may be optional, but competing callable contracts are ambiguous.
pub(crate) fn contextual_function_type(ty: Type) -> Option<FunctionType> {
    fn collect(ty: Type, callback: &mut Option<FunctionType>) -> bool {
        match ty {
            Type::Primitive(PrimitiveType::Nil) => true,
            Type::Function(function) => match callback {
                Some(existing) => *existing == function,
                None => {
                    *callback = Some(function);
                    true
                }
            },
            Type::Union(types) => types.into_iter().all(|ty| collect(ty, callback)),
            _ => false,
        }
    }
    let mut callback = None;
    collect(ty, &mut callback).then_some(callback).flatten()
}

/// Bind a protocol method's `Self` references to the protocol view. A
/// conforming class can then return itself covariantly, while function
/// assignability still rejects parameters narrowed to one concrete class.
pub(crate) fn bind_protocol_self(ty: &Type, protocol_name: &str) -> Type {
    match ty {
        Type::Readonly(inner) => Type::readonly(bind_protocol_self(inner, protocol_name)),
        Type::Alias(name) if name == "Self" => Type::alias(protocol_name),
        Type::GenericAliasApplication {
            reference,
            arguments,
            span,
        } => Type::GenericAliasApplication {
            reference: reference.clone(),
            arguments: arguments
                .iter()
                .map(|argument| bind_protocol_self(argument, protocol_name))
                .collect(),
            span: *span,
        },
        Type::GenericClassApplication {
            identity,
            name,
            arguments,
            span,
        } => Type::GenericClassApplication {
            identity: identity.clone(),
            name: name.clone(),
            arguments: arguments
                .iter()
                .map(|argument| bind_protocol_self(argument, protocol_name))
                .collect(),
            span: *span,
        },
        Type::Union(types) => Type::union(
            types
                .iter()
                .map(|item| bind_protocol_self(item, protocol_name)),
        ),
        Type::Function(function) => {
            let mut function = function.clone();
            for parameter in &mut function.parameters {
                parameter.ty = bind_protocol_self(&parameter.ty, protocol_name);
            }
            function.vararg_type = function
                .vararg_type
                .as_deref()
                .map(|ty| Box::new(bind_protocol_self(ty, protocol_name)));
            let return_types = function.return_types_or_any().to_vec();
            function.return_types = return_types
                .iter()
                .map(|ty| bind_protocol_self(ty, protocol_name))
                .collect();
            function.return_type = Box::new(function.return_types[0].clone());
            function.guarded_return_types = function.guarded_return_types.as_ref().map(|types| {
                types
                    .iter()
                    .map(|ty| bind_protocol_self(ty, protocol_name))
                    .collect()
            });
            function.overloads = function
                .overloads
                .iter()
                .map(|overload| {
                    match bind_protocol_self(&Type::Function(overload.clone()), protocol_name) {
                        Type::Function(function) => function,
                        _ => unreachable!("binding Self preserves function types"),
                    }
                })
                .collect();
            Type::Function(function)
        }
        Type::Table(table) => {
            let mut bound = TableShape::from_fields(table.fields().map(|(name, field)| {
                (
                    name.to_owned(),
                    TableField {
                        ty: bind_protocol_self(&field.ty, protocol_name),
                        optional: field.optional,
                    },
                )
            }));
            bound.copy_semantic_metadata_from(table);
            Type::Table(bound)
        }
        Type::Array(item) => Type::array(bind_protocol_self(item, protocol_name)),
        Type::Tuple(items) => Type::tuple(
            items
                .iter()
                .map(|item| bind_protocol_self(item, protocol_name)),
        ),
        Type::Dictionary { key, value } => Type::dictionary(
            bind_protocol_self(key, protocol_name),
            bind_protocol_self(value, protocol_name),
        ),
        Type::Primitive(_)
        | Type::Any
        | Type::Alias(_)
        | Type::GenericParameter { .. }
        | Type::StringLiteral(_) => ty.clone(),
    }
}

/// Remove duplicate inferred types without repeatedly comparing every deeply
/// nested type with every type already seen. Generated table literals can
/// contain thousands of structurally large records; the previous Vec::contains
/// loop made array inference quadratic in both item count and type size.
pub(crate) fn deduplicate_inferred_types(types: Vec<Type>) -> Vec<Type> {
    let mut unique: Vec<Type> = Vec::new();
    let mut buckets: HashMap<u64, Vec<usize>> = HashMap::new();

    for ty in types {
        let mut hasher = DefaultHasher::new();
        ty.hash(&mut hasher);
        let fingerprint = hasher.finish();
        let bucket = buckets.entry(fingerprint).or_default();

        if bucket.iter().any(|index| unique[*index] == ty) {
            continue;
        }

        bucket.push(unique.len());
        unique.push(ty);
    }

    unique
}

/// Rows of an array literal that are all plain records, such as
/// `{ { id = "a" }, { id = "b", level = 1 } }`, merge into one record type. A
/// field missing from some rows becomes optional, so reading it yields
/// `T | nil` instead of failing on a union of row shapes. Other items keep
/// their distinct types.
pub(crate) fn merge_record_rows(items: Vec<Type>) -> Vec<Type> {
    let rows = deduplicate_inferred_types(items);
    if rows.len() < 2 || !rows.iter().all(is_plain_record) {
        return rows;
    }

    let mut fields = BTreeMap::<String, (Vec<Type>, usize, bool)>::new();
    for row in &rows {
        let Type::Table(shape) = row else {
            unreachable!("every row was checked to be a record");
        };
        for (name, field) in shape.fields() {
            let (types, present, optional) = fields.entry(name.to_owned()).or_default();
            types.push(field.ty.clone());
            *present += 1;
            *optional |= field.optional;
        }
    }

    let merged = fields
        .into_iter()
        .map(|(name, (types, present, optional))| {
            let mut types = merge_record_rows(types);
            let ty = if types.len() == 1 {
                types.remove(0)
            } else {
                Type::union(types)
            };
            let field = if optional || present < rows.len() {
                TableField::optional(ty)
            } else {
                TableField::required(ty)
            };
            (name, field)
        });

    vec![Type::table(merged)]
}

fn is_plain_record(ty: &Type) -> bool {
    let Type::Table(shape) = ty else {
        return false;
    };

    shape.fields().next().is_some()
        && !shape.has_index_signature()
        && shape.metatable_facts().is_none()
        && !shape.has_self_index()
        && shape.constructor_methods().next().is_none()
        && shape.nominal_identity().is_none()
}

use crate::parser::{FunctionTypeParameter as ParsedFunctionTypeParameter, TuaType};
use crate::parser::{LuaDocAnnotationKind, ParsedSource};
use full_moon::ast;

/// Whether a statement begins immediately after a LuaDoc `---@type` contract.
/// Blank lines and adjacent LuaDoc lines remain part of the same documentation
/// group, matching the environment's LuaDoc lowering behavior.
pub(crate) fn has_leading_lua_doc_type(parsed: &ParsedSource, line: usize) -> bool {
    let Some(annotation) = parsed.lua_doc_annotations.iter().rev().find(|annotation| {
        annotation.span.end.line < line && matches!(annotation.kind, LuaDocAnnotationKind::Type(_))
    }) else {
        return false;
    };

    parsed
        .source
        .lines()
        .enumerate()
        .skip(annotation.span.end.line)
        .take(line.saturating_sub(annotation.span.end.line + 1))
        .all(|(_, source)| {
            let source = source.trim_start();
            source.is_empty() || source.starts_with("---")
        })
}

/// Widen newly authored literals, not contracts obtained from another value.
/// A call/member read can carry a declared union deep inside a returned record;
/// recursively widening that record destroys its writable and callable contract.
pub(crate) fn widen_inferred_expression_type(
    ty: &Type,
    expression: &full_moon::ast::Expression,
) -> Type {
    use full_moon::ast::{Expression, Field};
    match expression {
        Expression::String(_) => widen_inferred_type(ty),
        Expression::Parentheses { expression, .. } => {
            widen_inferred_expression_type(ty, expression)
        }
        Expression::TableConstructor(constructor) => match ty {
            Type::Table(table) => {
                let values = constructor
                    .fields()
                    .iter()
                    .filter_map(|field| match field {
                        Field::NameKey { key, value, .. } => {
                            Some((key.token().to_string().trim().to_owned(), value))
                        }
                        Field::ExpressionKey { key, value, .. } => {
                            let Expression::String(key) = key.as_ref() else {
                                return None;
                            };
                            Some((environment::unquote_string(&key.token().to_string()), value))
                        }
                        _ => None,
                    })
                    .collect::<BTreeMap<_, _>>();
                let mut result = TableShape::from_fields(table.fields().map(|(name, field)| {
                    let ty = values.get(name).map_or_else(
                        || field.ty.clone(),
                        |value| widen_inferred_expression_type(&field.ty, value),
                    );
                    (
                        name.to_owned(),
                        TableField {
                            ty,
                            optional: field.optional,
                        },
                    )
                }));
                result.copy_semantic_metadata_from(table);
                Type::Table(result)
            }
            Type::Array(item) => {
                let items = constructor
                    .fields()
                    .iter()
                    .filter_map(|field| match field {
                        Field::ExpressionKey { value, .. } => {
                            Some(widen_inferred_expression_type(item, value))
                        }
                        Field::NoKey(value) => Some(widen_inferred_expression_type(item, value)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let mut items = deduplicate_inferred_types(items);
                match items.len() {
                    0 => ty.clone(),
                    1 => Type::array(items.remove(0)),
                    _ => Type::array(Type::union(items)),
                }
            }
            Type::Union(members) => Type::union(
                members
                    .iter()
                    .map(|member| widen_inferred_expression_type(member, expression)),
            ),
            _ => widen_inferred_type(ty),
        },
        _ => ty.clone(),
    }
}

pub(crate) fn widen_inferred_type(ty: &Type) -> Type {
    match ty {
        // A borrowed view is an existing contract, not a fresh mutable literal.
        Type::Readonly(_) => ty.clone(),
        Type::StringLiteral(_) => Type::string(),
        // Widening can make members equal, as with `"a" | "b"` or records that
        // differ only in literal values; keep one of each.
        Type::Union(types) => {
            let mut widened =
                deduplicate_inferred_types(types.iter().map(widen_inferred_type).collect());
            if widened.len() == 1 {
                widened.remove(0)
            } else {
                Type::union(widened)
            }
        }
        // Parameter types are never inferred from values: a literal there
        // is an annotated contract such as `---@param mode "fill" | "line"`,
        // and widening it would accept arguments the contract rejects.
        Type::Function(function) => Type::Function(
            FunctionType::new_signature(
                function.parameters.iter().cloned(),
                function.required_parameter_count,
                function.vararg_type.as_deref().cloned(),
                function
                    .return_types_or_any()
                    .iter()
                    .map(widen_inferred_type),
            )
            .with_generic_parameters(function.generic_parameters.clone())
            .with_guarded_return_types(
                function
                    .guarded_return_types
                    .as_ref()
                    .map(|types| types.iter().map(widen_inferred_type).collect()),
            )
            .with_overloads(function.overloads.iter().map(|overload| {
                let Type::Function(overload) =
                    widen_inferred_type(&Type::Function(overload.clone()))
                else {
                    unreachable!()
                };
                overload
            })),
        ),
        Type::Table(table) => {
            let mut widened = TableShape::from_fields(table.fields().map(|(name, field)| {
                let ty = if name.starts_with("__") {
                    field.ty.clone()
                } else {
                    widen_inferred_type(&field.ty)
                };

                (
                    name.to_owned(),
                    TableField {
                        ty,
                        optional: field.optional,
                    },
                )
            }));
            widened.copy_semantic_metadata_from(table);

            Type::Table(widened)
        }
        Type::Array(item) => Type::array(widen_inferred_type(item)),
        Type::Tuple(items) => Type::tuple(items.iter().map(widen_inferred_type)),
        Type::Dictionary { key, value } => {
            Type::dictionary(widen_inferred_type(key), widen_inferred_type(value))
        }
        Type::Primitive(_)
        | Type::Any
        | Type::Alias(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => ty.clone(),
    }
}

pub(crate) fn type_from_tua_type(ty: &TuaType) -> Type {
    match ty {
        TuaType::Named(name) => Type::named(name),
        TuaType::Parameter { id, name } => Type::GenericParameter {
            id: id.clone(),
            name: name.clone(),
        },
        TuaType::Applied {
            name, arguments, ..
        } if name == "Readonly" && arguments.len() == 1 => {
            Type::readonly(type_from_tua_type(&arguments[0]))
        }
        TuaType::Applied {
            name,
            arguments,
            name_span,
            span,
        } => Type::GenericAliasApplication {
            reference: GenericAliasReference::Imported {
                source_module: PathBuf::new(),
                name: name.clone(),
                span: *name_span,
            },
            arguments: arguments.iter().map(type_from_tua_type).collect(),
            span: *span,
        },
        TuaType::StringLiteral(value) => Type::string_literal(value),
        TuaType::Union(types) => Type::union(types.iter().map(type_from_tua_type)),
        TuaType::Table(fields) => Type::table(fields.iter().map(|field| {
            let ty = type_from_tua_type(&field.ty);
            let table_field = if field.optional {
                TableField::optional(ty)
            } else {
                TableField::required(ty)
            };

            (field.name.clone(), table_field)
        })),
        TuaType::Array(item) => Type::array(type_from_tua_type(item)),
        TuaType::Tuple(items) => Type::tuple(items.iter().map(type_from_tua_type)),
        TuaType::Dictionary { key, value } => {
            Type::dictionary(type_from_tua_type(key), type_from_tua_type(value))
        }
        TuaType::Function {
            parameters,
            returns,
        } => Type::Function(function_type_from_tua_signature(
            parameters,
            returns,
            |ty| Some(type_from_tua_type(ty)),
        )),
    }
}

pub(crate) fn function_type_from_tua_signature(
    parameters: &[ParsedFunctionTypeParameter],
    returns: &[TuaType],
    mut resolve: impl FnMut(&TuaType) -> Option<Type>,
) -> FunctionType {
    let fixed_parameters = parameters
        .iter()
        .filter(|parameter| !parameter.variadic)
        .collect::<Vec<_>>();
    let required_parameter_count = fixed_parameters
        .iter()
        .take_while(|parameter| !parameter.optional)
        .count();
    let vararg_type = parameters
        .iter()
        .find(|parameter| parameter.variadic)
        .and_then(|parameter| resolve(&parameter.ty));
    let parameters = fixed_parameters
        .into_iter()
        .filter_map(|parameter| {
            let ty = resolve(&parameter.ty)?;
            let ty = if parameter.optional {
                Type::union([ty, Type::nil()])
            } else {
                ty
            };

            Some(if let Some(name) = parameter.name.as_deref() {
                FunctionParameter::named(name, ty)
            } else {
                FunctionParameter::anonymous(ty)
            })
        })
        .collect::<Vec<_>>();
    let returns = returns.iter().filter_map(resolve).collect::<Vec<_>>();

    FunctionType::new_signature(parameters, required_parameter_count, vararg_type, returns)
}

/// Apply source-level optional/default arity to the syntax-backed signature.
pub(crate) fn function_type_from_body_with_metadata(
    parsed: &crate::ParsedSource,
    body: &ast::FunctionBody,
) -> Type {
    use full_moon::node::Node;
    let mut ty = function_type_from_body(body);
    let span = body
        .range()
        .map(|(start, end)| crate::SourceSpan::from_range(start, end));
    if let Type::Function(function) = &mut ty {
        if let Some(annotation) = parsed
            .function_annotations
            .iter()
            .find(|annotation| annotation.span == span)
        {
            function.required_parameter_count = annotation.required_parameter_count;
        }
    }
    ty
}

pub(crate) fn function_type_from_body(body: &ast::FunctionBody) -> Type {
    let mut parameters = Vec::new();
    let mut vararg_type = None;

    // Plain Lua ASTs have parameters but no type-specifier entries. Zipping
    // the lists would erase both named parameters and an untyped `...`.
    let mut specifiers = body.type_specifiers();
    for parameter in body.parameters() {
        let ty = specifiers
            .next()
            .flatten()
            .map(|specifier| {
                type_from_tua_type(&crate::parser::tua_type_from_type_info(
                    specifier.type_info(),
                ))
            })
            .unwrap_or(Type::Any);

        match parameter {
            ast::Parameter::Name(name) => {
                parameters.push(FunctionParameter::named(name.to_string().trim(), ty))
            }
            ast::Parameter::Ellipsis(_) => vararg_type = Some(ty),
            _ => {}
        }
    }

    let return_types = body
        .return_type()
        .map(|specifier| crate::parser::tua_type_from_type_info(specifier.type_info()))
        .map(|ty| match ty {
            TuaType::Tuple(types) => types
                .into_iter()
                .map(|ty| type_from_tua_type(&ty))
                .collect(),
            ty => vec![type_from_tua_type(&ty)],
        })
        .unwrap_or_else(|| vec![Type::Any]);
    let required_parameter_count = parameters.len();

    Type::Function(FunctionType::new_signature(
        parameters,
        required_parameter_count,
        vararg_type,
        return_types,
    ))
}

#[cfg(test)]
mod tests;
