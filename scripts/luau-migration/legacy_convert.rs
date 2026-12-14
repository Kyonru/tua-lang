//! Standalone, read-only mechanical migration planner.
//! This file is compiled against the explicitly pinned pre-migration parser,
//! never linked into the adopted compiler. It does not infer project types,
//! execute Lua, apply source edits, or introduce runtime requires.
use full_moon::ast::LuaVersion;
use full_moon::tokenizer::{Lexer, LexerResult};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead};
use std::ops::Range;
use std::path::Path;
use tua_core::{parse_tua_source, SourcePosition, SourceSpan, TuaType, TypeAliasKind};

#[derive(Clone)]
struct LexicalToken {
    text: String,
    bytes: Range<usize>,
}

fn byte_at(source: &str, line: usize, column: usize) -> Option<usize> {
    let mut base = 0usize;
    for (index, text) in source.split_inclusive('\n').enumerate() {
        if index + 1 == line {
            let text = text.strip_suffix('\n').unwrap_or(text);
            let text = text.strip_suffix('\r').unwrap_or(text);
            if column == text.chars().count() + 1 {
                return Some(base + text.len());
            }
            return text
                .char_indices()
                .nth(column.checked_sub(1)?)
                .map(|(i, _)| base + i);
        }
        base += text.len();
    }
    if line == source.lines().count() + 1 && column == 1 && source.ends_with('\n') {
        Some(source.len())
    } else {
        None
    }
}

fn lex(source: &str) -> Result<Vec<LexicalToken>, String> {
    let tokens = match Lexer::new(source, LuaVersion::luau().with_luajit()).collect() {
        LexerResult::Ok(tokens) => tokens,
        LexerResult::Recovered(_, errors) | LexerResult::Fatal(errors) => {
            return Err(errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "));
        }
    };
    tokens
        .into_iter()
        .filter(|token| !token.token_type().is_trivia())
        .map(|token| {
            let a = token.start_position();
            let b = token.end_position();
            let start =
                byte_at(source, a.line(), a.character()).ok_or("invalid legacy token start")?;
            let end = byte_at(source, b.line(), b.character()).ok_or("invalid legacy token end")?;
            let text = source
                .get(start..end)
                .ok_or("invalid legacy token span")?
                .to_owned();
            Ok(LexicalToken {
                text,
                bytes: start..end,
            })
        })
        .collect()
}

fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        use std::fmt::Write;
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_ascii_control() => write!(out, "\\{:03}", ch as u32).unwrap(),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_ascii_alphabetic())
        && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
}

/// Render only types whose meaning is directly expressible by standard
/// Luau declarations. A positional tuple, Self, Readonly projection or
/// protocol bound is explicitly left for author review, never approximated.
fn render(ty: &TuaType, native: bool) -> Result<String, String> {
    Ok(match ty {
        TuaType::Named(name) | TuaType::Parameter { name, .. } => {
            if ["Self", "Readonly", "table", "function", "integer"].contains(&name.as_str()) {
                return Err(format!("manual type migration: {name}"));
            }
            name.clone()
        }
        TuaType::Applied {
            name, arguments, ..
        } => {
            if name == "Readonly" {
                return Err("manual readonly projection".into());
            }
            format!(
                "{name}<{}>",
                arguments
                    .iter()
                    .map(|arg| render(arg, native))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(", ")
            )
        }
        TuaType::StringLiteral(value) => quoted(value),
        TuaType::Union(items) => items
            .iter()
            .map(|item| render(item, native))
            .collect::<Result<Vec<_>, _>>()?
            .join(" | "),
        TuaType::Array(item) => {
            let value = render(item, native)?;
            if native {
                format!("{{ {value} }}")
            } else if matches!(item.as_ref(), TuaType::Union(_) | TuaType::Function { .. }) {
                format!("({value})[]")
            } else {
                format!("{value}[]")
            }
        }
        TuaType::Tuple(_) => return Err("manual precise tuple/return-pack migration".into()),
        TuaType::Dictionary { key, value } => format!(
            "{{ [{}]: {} }}",
            render(key, native)?,
            render(value, native)?
        ),
        TuaType::Table(fields) => {
            let mut formatted = Vec::new();
            for field in fields {
                if !identifier(&field.name) {
                    return Err("manual nonidentifier table field".into());
                }
                let value = render(&field.ty, native)?;
                formatted.push(if field.optional && native {
                    format!("{}: ({value})?", field.name)
                } else {
                    format!(
                        "{}{}: {value}",
                        field.name,
                        if field.optional { "?" } else { "" }
                    )
                });
            }
            format!("{{ {} }}", formatted.join(", "))
        }
        TuaType::Function {
            parameters,
            returns,
        } => {
            let mut args = Vec::new();
            for param in parameters {
                let value = render(&param.ty, native)?;
                if param.variadic {
                    args.push(format!("...{value}"));
                } else if param.optional && native {
                    args.push(match &param.name {
                        Some(name) => format!("{name}: ({value})?"),
                        None => format!("({value})?"),
                    });
                } else {
                    args.push(match &param.name {
                        Some(name) => {
                            format!("{name}{}: {value}", if param.optional { "?" } else { "" })
                        }
                        None if param.optional => {
                            return Err("manual unnamed optional callback parameter".into())
                        }
                        None => value,
                    });
                }
            }
            let returns = returns
                .iter()
                .map(|item| render(item, native))
                .collect::<Result<Vec<_>, _>>()?;
            let result = if returns.len() == 1 {
                returns[0].clone()
            } else {
                format!("({})", returns.join(", "))
            };
            format!("({}) -> {result}", args.join(", "))
        }
    })
}

fn contains_conversion(ty: &TuaType) -> bool {
    match ty {
        TuaType::Array(_) => true,
        TuaType::Table(fields) => fields
            .iter()
            .any(|f| f.optional || contains_conversion(&f.ty)),
        TuaType::Union(items) | TuaType::Tuple(items) => items.iter().any(contains_conversion),
        TuaType::Applied { arguments, .. } => arguments.iter().any(contains_conversion),
        TuaType::Dictionary { key, value } => {
            contains_conversion(key) || contains_conversion(value)
        }
        TuaType::Function {
            parameters,
            returns,
        } => {
            parameters
                .iter()
                .any(|p| p.optional || contains_conversion(&p.ty))
                || returns.iter().any(contains_conversion)
        }
        _ => false,
    }
}

fn token_index(tokens: &[LexicalToken], source: &str, position: SourcePosition) -> Option<usize> {
    let at = byte_at(source, position.line, position.column)?;
    tokens
        .binary_search_by_key(&at, |token| token.bytes.start)
        .ok()
}

/// Match the complete canonical legacy token sequence against the actual
/// *original* input tokens. Legacy source spans alone are insufficient:
/// some class/export preprocessing changes their columns. The only ignored
/// token is a trailing record/dictionary comma immediately before '}'.
fn match_type(tokens: &[LexicalToken], start: usize, canonical: &str) -> Option<Range<usize>> {
    let expected = lex(canonical).ok()?;
    let mut j = start;
    for t in &expected {
        if t.text.is_empty() {
            continue;
        }
        if t.text == "}" && tokens.get(j)?.text == "," {
            j += 1;
        }
        if tokens.get(j)?.text != t.text {
            return None;
        }
        j += 1;
    }
    if j == start
        || tokens
            .get(j)
            .is_some_and(|token| matches!(token.text.as_str(), "|" | "[" | "?" | "&" | "<" | "->"))
    {
        return None;
    }
    Some(tokens.get(start)?.bytes.start..tokens.get(j - 1)?.bytes.end)
}

#[derive(Clone)]
struct Edit {
    range: Range<usize>,
    replacement: String,
    reason: String,
}

#[derive(Default)]
struct Planner {
    edits: Vec<Edit>,
    manual: Vec<Value>,
}
impl Planner {
    fn review(&mut self, kind: &str, name: &str, span: Option<SourceSpan>, reason: &str) {
        self.manual.push(json!({"kind":kind,"name":name,"span":span.map(|s|[s.start.line,s.start.column,s.end.line,s.end.column]),"reason":reason}));
    }
    fn edit(
        &mut self,
        source: &str,
        range: Range<usize>,
        replacement: String,
        reason: &str,
    ) -> Result<(), String> {
        let old = source.get(range.clone()).ok_or("invalid authored range")?;
        // Exact trivia is preserved outside the replacement; comments inside
        // a converted type/enum require a manual edit instead of deletion.
        if old.contains("--") {
            return Err("comment inside conversion range".into());
        }
        if old != replacement {
            self.edits.push(Edit {
                range,
                replacement,
                reason: reason.into(),
            });
        }
        Ok(())
    }
    fn annotated(
        &mut self,
        source: &str,
        tokens: &[LexicalToken],
        name: &str,
        ty: &TuaType,
        span: Option<SourceSpan>,
        optional: bool,
    ) {
        if !contains_conversion(ty) && !optional {
            return;
        }
        let attempt = (|| -> Result<(), String> {
            // Optional parameter metadata already includes the nil
            // alternative introduced by the legacy parser. Match the actual
            // authored type (full union or the uniquely stripped form).
            let full_legacy = render(ty, false)?;
            let full_native = render(ty, true)?;
            let mut index = span
                .and_then(|s| token_index(tokens, source, s.start))
                .ok_or("unqualified annotation name")?;
            let first = tokens.get(index).ok_or("missing annotation name")?;
            if first.text != name {
                return Err("legacy annotation identity differs from authored token".into());
            }
            index += 1;
            let marker = optional
                .then(|| tokens.get(index).map(|t| t.bytes.start))
                .flatten();
            if optional {
                if tokens.get(index).map(|t| t.text.as_str()) != Some("?") {
                    return Err("missing exact optional marker".into());
                }
                index += 1;
            }
            if tokens.get(index).map(|t| t.text.as_str()) != Some(":") {
                return Err("missing exact annotation colon".into());
            }
            index += 1;
            let mut native = full_native;
            let range = if let Some(range) = match_type(tokens, index, &full_legacy) {
                range
            } else if optional {
                let TuaType::Union(items) = ty else {
                    return Err("legacy optional type mismatch".into());
                };
                let mut explicit = items
                    .iter()
                    .filter(|item| !matches!(item, TuaType::Named(name) if name == "nil"))
                    .cloned()
                    .collect::<Vec<_>>();
                if explicit.len() == items.len() || explicit.is_empty() {
                    return Err("legacy optional type mismatch".into());
                }
                let explicit = if explicit.len() == 1 {
                    explicit.remove(0)
                } else {
                    TuaType::Union(explicit)
                };
                native = render(&explicit, true)?;
                match_type(tokens, index, &render(&explicit, false)?)
                    .ok_or("legacy optional type token sequence mismatch")?
            } else {
                return Err("legacy type token sequence does not match authored source".into());
            };
            if optional {
                self.edit(
                    source,
                    marker.unwrap()..range.end,
                    format!(": ({native})?"),
                    "optional parameter",
                )
            } else {
                self.edit(source, range, native, "standard Luau type")
            }
        })();
        if let Err(reason) = attempt {
            self.review("annotation", name, span, &reason);
        }
    }
}

fn plan(path: &Path, source: String) -> Value {
    let parsed = match parse_tua_source(path, source.clone()) {
        Ok(v) => v,
        Err(errors) => {
            return json!({"path":path,"diagnostics":errors.iter().map(|d|d.format_cli()).collect::<Vec<_>>(),"edits":[],"manual":[]})
        }
    };
    let tokens = match lex(&source) {
        Ok(v) => v,
        Err(error) => return json!({"path":path,"diagnostics":[error],"edits":[],"manual":[]}),
    };
    let mut planner = Planner::default();
    for alias in &parsed.type_aliases {
        if !contains_conversion(&alias.ty) && alias.kind != TypeAliasKind::Enum {
            continue;
        }
        let attempt = (|| -> Result<(), String> {
            if alias
                .generic_parameters
                .iter()
                .any(|p| p.protocol_bound.is_some() || p.protocol_bound_error.is_some())
            {
                return Err("manual generic protocol bound".into());
            }
            let mut index = alias
                .span
                .and_then(|s| token_index(&tokens, &source, s.start))
                .ok_or("unqualified alias start")?;
            let start = tokens[index].bytes.start;
            if alias.exported {
                if tokens.get(index).map(|t| t.text.as_str()) != Some("export") {
                    return Err("missing export token".into());
                }
                index += 1;
            }
            let kind = if alias.kind == TypeAliasKind::Enum {
                "enum"
            } else {
                "type"
            };
            if tokens.get(index).map(|t| t.text.as_str()) != Some(kind)
                || tokens.get(index + 1).map(|t| t.text.as_str()) != Some(&alias.name)
            {
                return Err("alias identity differs from authored tokens".into());
            }
            index += 2;
            if alias.kind == TypeAliasKind::Enum {
                let values = match &alias.ty {
                    TuaType::Union(v) => v.as_slice(),
                    single => std::slice::from_ref(single),
                };
                for value in values {
                    let TuaType::StringLiteral(value) = value else {
                        return Err("nonliteral erased enum".into());
                    };
                    if tokens.get(index).map(|t| t.text.as_str()) != Some(&quoted(value)) {
                        return Err("enum token mismatch".into());
                    }
                    index += 1;
                }
                let end = tokens
                    .get(index)
                    .filter(|t| t.text == "end")
                    .ok_or("missing enum terminator")?
                    .bytes
                    .end;
                return planner.edit(
                    &source,
                    start..end,
                    format!(
                        "{}type {} = {}",
                        if alias.exported { "export " } else { "" },
                        alias.name,
                        render(&alias.ty, true)?
                    ),
                    "erased enum to literal union",
                );
            }
            if !alias.generic_parameters.is_empty() {
                if tokens.get(index).map(|t| t.text.as_str()) != Some("<") {
                    return Err("missing generic binder".into());
                }
                index += 1;
                for (i, parameter) in alias.generic_parameters.iter().enumerate() {
                    if i != 0 {
                        if tokens.get(index).map(|t| t.text.as_str()) != Some(",") {
                            return Err("generic binder mismatch".into());
                        }
                        index += 1;
                    }
                    if tokens.get(index).map(|t| t.text.as_str()) != Some(&parameter.name) {
                        return Err("generic binder mismatch".into());
                    }
                    index += 1;
                }
                if tokens.get(index).map(|t| t.text.as_str()) != Some(">") {
                    return Err("missing generic terminator".into());
                }
                index += 1;
            }
            if tokens.get(index).map(|t| t.text.as_str()) != Some("=") {
                return Err("missing alias assignment".into());
            }
            let range = match_type(&tokens, index + 1, &render(&alias.ty, false)?)
                .ok_or("alias type token sequence mismatch")?;
            planner.edit(
                &source,
                range,
                render(&alias.ty, true)?,
                "standard Luau alias",
            )
        })();
        if let Err(reason) = attempt {
            planner.review(kind_name(alias.kind), &alias.name, alias.span, &reason);
        }
    }
    for local in &parsed.local_annotations {
        planner.annotated(
            &source,
            &tokens,
            &local.name,
            &local.ty,
            local.name_span,
            false,
        );
    }
    for function in &parsed.function_annotations {
        for parameter in &function.parameters {
            let optional = function
                .optional_parameters
                .iter()
                .any(|p| p.name == parameter.name);
            let has_default = function
                .default_parameters
                .iter()
                .any(|p| p.name == parameter.name);
            if !has_default {
                planner.annotated(
                    &source,
                    &tokens,
                    &parameter.name,
                    &parameter.ty,
                    parameter.name_span,
                    optional,
                );
            }
        }
        for param in &function.default_parameters {
            planner.review(
                "default_parameter",
                &param.name,
                param.span,
                "preserve nil-only evaluation order in function body",
            );
        }
        if function
            .return_type
            .as_ref()
            .is_some_and(contains_conversion)
        {
            planner.review(
                "return_type",
                function.name.as_deref().unwrap_or("<anonymous>"),
                function.span,
                "manual return-pack/type conversion",
            );
        }
    }
    for import in &parsed.type_imports {
        planner.review(
            if import.reexport {
                "type_reexport"
            } else {
                "type_import"
            },
            &import.module,
            Some(import.span),
            "preserve erased runtime absence and project dependency identity",
        );
    }
    planner.edits.sort_by_key(|edit| edit.range.start);
    if planner
        .edits
        .windows(2)
        .any(|pair| pair[0].range.end > pair[1].range.start)
    {
        return json!({"path":path,"diagnostics":["overlapping mechanical edits; no candidate produced"],"edits":[],"manual":planner.manual});
    }
    let mut candidate = source.clone();
    for edit in planner.edits.iter().rev() {
        candidate.replace_range(edit.range.clone(), &edit.replacement);
    }
    json!({"path":path,"diagnostics":[],"edits":planner.edits.iter().map(|edit|json!({
        "start":edit.range.start,"end":edit.range.end,"before":&source[edit.range.clone()],
        "after":edit.replacement,"reason":edit.reason
    })).collect::<Vec<_>>(),"manual":planner.manual,"candidate":candidate})
}
fn kind_name(kind: TypeAliasKind) -> &'static str {
    if kind == TypeAliasKind::Enum {
        "enum"
    } else {
        "type_alias"
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in io::stdin().lock().lines() {
        let path = path?;
        let source = fs::read_to_string(&path)?;
        println!("{}", plan(Path::new(&path), source));
    }
    Ok(())
}
