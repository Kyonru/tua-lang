//! Generated, analysis-only host definitions. The input is the existing
//! authoritative LÖVE API catalog, not a second semantic environment.
//!
//! This first slice generates the complete ordinary LÖVE catalog. Trusted
//! game-domain signatures and target-specific library restrictions are
//! composed separately; their full parity remains a migration gate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::lua::{LuaItem, LuaItemKind, LuaSignature};

const LUAJIT_CDATA_DEFINITION: &str = "declare class TuaLuaJitCdata\nend\n\n";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedLoveDefinitions {
    pub source: String,
    pub function_variants: usize,
    pub classes: usize,
    pub enums: usize,
}

struct Generator {
    names: BTreeSet<&'static str>,
    variants: usize,
}

impl Generator {
    fn ty(&self, label: &str) -> Result<String, String> {
        let mut parts = Vec::new();
        for part in label.split(" | ") {
            let part = match part {
                "table" => "TuaLoveCatalogTable",
                "function" => "TuaLoveCatalogFunction",
                "light userdata" => "TuaLightUserdata",
                "cdata" => "TuaLuaJitCdata",
                "Variant" => "TuaLoveVariant",
                "number" | "string" | "boolean" | "nil" | "any" => part,
                _ if self.names.contains(part) => part,
                _ => return Err(format!("Unrecognized LÖVE catalog type {part:?}")),
            };
            parts.push(part);
        }
        Ok(parts.join(" | "))
    }

    fn parameters(&self, signature: &LuaSignature) -> Result<Vec<String>, String> {
        let mut result = Vec::new();
        for parameter in signature.parameters {
            let (names, label) = parameter
                .label
                .split_once(": ")
                .ok_or_else(|| format!("Invalid LÖVE catalog parameter: {}", parameter.label))?;
            let ty = self.ty(label)?;
            // The catalog includes grouped vector coordinates and one
            // singleton restart argument. Preserve their actual arity.
            if let Some(literal) = names
                .strip_prefix('\'')
                .and_then(|name| name.strip_suffix('\''))
            {
                result.push(format!(
                    "arg{}: {}",
                    result.len() + 1,
                    serde_json::to_string(literal).unwrap()
                ));
                continue;
            }
            for name in names.split(", ") {
                if name == "..." {
                    result.push(format!("...: {ty}"));
                } else {
                    let (name, optional) = name
                        .strip_suffix('?')
                        .map_or((name, false), |name| (name, true));
                    let name = parameter_name(name, result.len());
                    let ty = if optional {
                        format!("({ty})?")
                    } else {
                        ty.clone()
                    };
                    result.push(format!("{name}: {ty}"));
                }
            }
        }
        Ok(result)
    }

    fn returns(&self, label: &str) -> Result<String, String> {
        let Some((_, returns)) = label.rsplit_once("): ") else {
            return Ok("()".into());
        };
        let types = returns
            .split(", ")
            .map(|ty| self.ty(ty))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(if types.len() == 1 {
            types[0].clone()
        } else {
            format!("({})", types.join(", "))
        })
    }

    fn signatures(&mut self, item: LuaItem) -> Result<Vec<(Vec<String>, String)>, String> {
        let signatures = crate::lua::signature_variants(item)
            .ok_or_else(|| format!("Missing authoritative LÖVE signature: {}", item.detail))?;
        self.variants += signatures.len();
        signatures
            .iter()
            .map(|signature| Ok((self.parameters(signature)?, self.returns(signature.label)?)))
            .collect()
    }

    fn module(&mut self, path: &[String], depth: usize, source: &mut String) -> Result<(), String> {
        if depth > 8 {
            return Err("LÖVE module nesting exceeds catalog bound".into());
        }
        let indent = "  ".repeat(depth);
        for item in crate::love_api::field_items(path, "") {
            match item.kind {
                LuaItemKind::Module => {
                    writeln!(source, "{indent}{}: {{", item.label).unwrap();
                    let mut child = path.to_vec();
                    child.push(item.label.to_owned());
                    self.module(&child, depth + 1, source)?;
                    writeln!(source, "{indent}}},").unwrap();
                }
                LuaItemKind::Function => {
                    let mut functions = self.signatures(item)?;
                    if path == ["love", "graphics"] && item.label == "newCanvas" {
                        // The two-argument signature is already included
                        // in the optional settings form. Publishing both
                        // makes a valid stock 11.x call ambiguous.
                        if functions.len() != 4
                            || functions[1].0 != ["width: number", "height: number"]
                            || functions[2].0.len() != 3
                            || !functions[2].0[2].starts_with("settings:")
                            || functions.iter().any(|(_, result)| result != "Canvas")
                        {
                            return Err("Unexpected pinned newCanvas catalog shape".into());
                        }
                        functions.remove(1);
                    }
                    if path == ["love", "graphics"] && item.label == "setBlendMode" {
                        // As above: the one-argument form is the second form
                        // without its optional alpha mode.
                        if functions.len() != 2
                            || functions[0].0.len() != 1
                            || functions[1].0.len() != 2
                            || functions[0].0[0] != functions[1].0[0]
                            || !functions[1].0[1].ends_with(")?")
                            || functions.iter().any(|(_, result)| result != "()")
                        {
                            return Err("Unexpected pinned setBlendMode catalog shape".into());
                        }
                        functions.remove(0);
                    }
                    if path == ["love", "graphics"] && item.label == "newMesh" {
                        // Stock LÖVE 11.5 rejects the 0.9 (vertexcount,
                        // texture, mode) form, and it made newMesh(3)
                        // ambiguous.
                        let old = functions.iter().position(|(params, _)| {
                            params
                                .get(1)
                                .is_some_and(|param| param.starts_with("texture:"))
                        });
                        let (5, Some(old)) = (functions.len(), old) else {
                            return Err("Unexpected pinned newMesh catalog shape".into());
                        };
                        functions.remove(old);
                    }
                    if path == ["love", "graphics"] && item.label == "setCanvas" {
                        // LÖVE reads setCanvas(canvas, n) as a mipmap for a
                        // 2D Canvas and as a slice otherwise. One form with
                        // two optional numbers accepts both calls.
                        let short = functions.iter().position(|(params, _)| {
                            params == &["canvas: Canvas", "mipmap: (number)?"]
                        });
                        let long = functions.iter().position(|(params, _)| {
                            params == &["canvas: Canvas", "slice: number", "mipmap: (number)?"]
                        });
                        let (Some(short), Some(long)) = (short, long) else {
                            return Err("Unexpected pinned setCanvas catalog shape".into());
                        };
                        functions[long].0[1] = "slice: (number)?".into();
                        functions.remove(short);
                    }
                    if path == ["love", "image"] && item.label == "newImageData" {
                        // Stock LÖVE 11.5 accepts (w,h[,format[,bytes]]).
                        // The legacy RGBA-bytes-as-third-argument variant
                        // is no longer accepted by the target (it treats
                        // that argument as a pixel-format string).
                        if functions.len() != 5
                            || functions[0].0 != ["width: number", "height: number"]
                            || functions[1].0.len() != 4
                            || !functions[1].0[2].starts_with("format:")
                            || functions[2].0 != ["width: number", "height: number", "data: string"]
                            || functions.iter().any(|(_, result)| result != "ImageData")
                        {
                            return Err("Unexpected pinned newImageData catalog shape".into());
                        }
                        functions.remove(2);
                        functions.remove(0);
                    }
                    if path == ["love", "graphics"] && item.label == "getCanvasFormats" {
                        // LÖVE reports a PixelFormat-keyed capability table.
                        // The optional readable flag selects a subset; absent
                        // keys are possible and remain optional booleans.
                        if functions.len() != 2
                            || !functions[0].0.is_empty()
                            || functions[1].0 != ["readable: boolean"]
                            || functions
                                .iter()
                                .any(|(_, result)| result != "TuaLoveCatalogTable")
                        {
                            return Err("Unexpected pinned getCanvasFormats catalog shape".into());
                        }
                        writeln!(source, "{indent}getCanvasFormats: ((readable: boolean?) -> {{ [PixelFormat]: boolean? }}),").unwrap();
                        continue;
                    }
                    if path == ["love", "window"] && item.label == "getMode" {
                        if functions.len() != 1
                            || !functions[0].0.is_empty()
                            || functions[0].1 != "(number, number, TuaLoveCatalogTable)"
                        {
                            return Err("Unexpected pinned getMode catalog shape".into());
                        }
                        writeln!(
                            source,
                            "{indent}getMode: (() -> (number, number, LoveWindowFlags)),"
                        )
                        .unwrap();
                        continue;
                    }
                    if path == ["love", "joystick"] && item.label == "getJoysticks" {
                        // The stock API returns the connected Joystick
                        // handles, not a generic map with unknown values.
                        if functions.len() != 1
                            || !functions[0].0.is_empty()
                            || functions[0].1 != "TuaLoveCatalogTable"
                        {
                            return Err("Unexpected pinned getJoysticks catalog shape".into());
                        }
                        writeln!(source, "{indent}getJoysticks: (() -> {{ Joystick }}),").unwrap();
                        continue;
                    }
                    if path == ["love", "keyboard"]
                        && matches!(item.label, "isDown" | "isScancodeDown")
                    {
                        // A single scalar key is already the first case
                        // of the variadic contract. Overlapping declared
                        // overloads lose literal context on the pin.
                        // Stock LÖVE 11.5 also accepts a key/scancode list
                        // as the first argument (including a table
                        // followed by additional valid keys).
                        let (name, ty) = if item.label == "isDown" {
                            ("key", "KeyConstant")
                        } else {
                            ("scancode", "Scancode")
                        };
                        if functions.is_empty()
                            || functions.iter().any(|(_, returns)| returns != "boolean")
                        {
                            return Err(format!(
                                "Unexpected pinned {} keyboard catalog shape",
                                item.label
                            ));
                        }
                        writeln!(
                            source,
                            "{indent}{}: (({name}: {ty} | {{ {ty} }}, ...{ty}) -> boolean),",
                            item.label
                        )
                        .unwrap();
                        continue;
                    }
                    if path == ["love"] && item.label == "conf" {
                        // Use the existing precise host configuration
                        // catalog rather than the upstream generic table
                        // placeholder. Native source projection supplies
                        // the real initial default-table state.
                        writeln!(
                            source,
                            "{indent}conf: ((t: __TuaM1DomainLoveConfig) -> ())?,"
                        )
                        .unwrap();
                        continue;
                    }
                    if path == ["love"] && item.label == "load" {
                        if functions.len() != 1
                            || functions[0].0
                                != [
                                    "arg: TuaLoveCatalogTable",
                                    "unfilteredArg: TuaLoveCatalogTable",
                                ]
                            || functions[0].1 != "()"
                        {
                            return Err("Unexpected pinned love.load catalog shape".into());
                        }
                        // LÖVE passes filtered and raw numeric argument tables.
                        // Looking up an absent argument yields nil in either.
                        functions[0].0 = vec![
                            "arg: { [number]: string? }".into(),
                            "unfilteredArg: { [number]: string? }".into(),
                        ];
                    }
                    if path == ["love"] && item.label == "keypressed" {
                        // The 11.5 host always supplies a scancode followed by
                        // the repeat flag. The catalog also records the older
                        // callback ABI where the repeat flag was second.
                        if functions.len() != 2
                            || functions[0].0
                                != [
                                    "key: KeyConstant",
                                    "scancode: Scancode",
                                    "isrepeat: boolean",
                                ]
                            || functions[1].0 != ["key: KeyConstant", "isrepeat: boolean"]
                            || functions.iter().any(|(_, returns)| returns != "()")
                        {
                            return Err("Unexpected pinned love.keypressed catalog shape".into());
                        }
                        functions.truncate(1);
                    }
                    drop_covered_overloads(&mut functions);
                    let types = functions
                        .into_iter()
                        .map(|(params, returns)| {
                            if params.iter().position(|param| param.starts_with("...: ")).is_some_and(|index| index + 1 != params.len()) {
                                // One authoritative LÖVE overload has a
                                // variadic sequence of colors followed by
                                // optional booleans. Luau's ordinary pack
                                // syntax cannot express a variadic middle.
                                // Its trusted native clear rule validates
                                // the order/count using real operand types.
                                if path == ["love", "graphics"] && item.label == "clear"
                                    && params == [
                                        "color: TuaLoveCatalogTable",
                                        "...: TuaLoveCatalogTable",
                                        "clearstencil: (boolean)?",
                                        "cleardepth: (boolean)?",
                                    ]
                                {
                                    return Ok("((color: TuaLoveCatalogTable, ...(TuaLoveCatalogTable | boolean | number | nil)) -> ())".to_owned());
                                }
                                return Err(format!("Unqualified variadic-middle LÖVE contract: {}", item.detail));
                            }
                            // Function type packs use ...T; declaration
                            // function parameter lists use ...: T.
                            Ok(format!(
                                "(({}) -> {returns})",
                                params
                                    .iter()
                                    .map(|param| {
                                        if let Some(ty) = param.strip_prefix("...: ") {
                                            format!("...{ty}")
                                        } else {
                                            param.clone()
                                        }
                                    })
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ))
                        })
                        .collect::<Result<Vec<_>, String>>()?
                        .join(" & ");
                    let callback = path.len() == 1
                        && path[0] == "love"
                        && crate::love_api::callback_item(item.label).is_some();
                    let types = if callback {
                        format!("({types})?")
                    } else {
                        types
                    };
                    writeln!(source, "{indent}{}: {types},", item.label).unwrap();
                }
                _ => return Err(format!("Unsupported LÖVE catalog item: {}", item.detail)),
            }
        }
        Ok(())
    }

    fn class(
        &mut self,
        name: &'static str,
        emitted: &mut BTreeSet<&'static str>,
        active: &mut BTreeSet<&'static str>,
        source: &mut String,
    ) -> Result<(), String> {
        if emitted.contains(name) {
            return Ok(());
        }
        if !active.insert(name) {
            return Err(format!("Cyclic LÖVE catalog type inheritance: {name}"));
        }
        let hierarchy = crate::love_api_extra::type_supertypes();
        let supers = hierarchy
            .iter()
            .filter_map(|(child, parent)| (*child == name).then_some(*parent))
            .collect::<Vec<_>>();
        let direct = supers
            .iter()
            .copied()
            .filter(|candidate| {
                !supers
                    .iter()
                    .any(|other| hierarchy.contains(&(*other, *candidate)))
            })
            .collect::<Vec<_>>();
        if direct.len() > 1 {
            return Err(format!("Unqualified multiple LÖVE class parents: {name}"));
        }
        if let Some(parent) = direct.first() {
            self.class(parent, emitted, active, source)?;
            writeln!(source, "declare class {name} extends {parent}").unwrap();
        } else {
            writeln!(source, "declare class {name}").unwrap();
        }
        for item in crate::love_api_extra::type_field_items(name, "") {
            let mut signatures = self.signatures(item)?;
            if name == "Font" && item.label == "getWrap" {
                // Plain and colored text both return an array of wrapped lines.
                if signatures.len() != 2
                    || signatures
                        .iter()
                        .any(|(_, result)| result != "(number, TuaLoveCatalogTable)")
                {
                    return Err("Unexpected pinned Font:getWrap catalog shape".into());
                }
                for (_, result) in &mut signatures {
                    *result = "(number, {string})".into();
                }
            }
            if name == "Mesh" && item.label == "setVertices" {
                if signatures.len() != 3
                    || signatures[0].0
                        != [
                            "vertices: TuaLoveCatalogTable",
                            "startvertex: (number)?",
                            "count: (number)?",
                        ]
                    || signatures[1].0 != ["data: Data", "startvertex: (number)?"]
                    || signatures[2].0 != ["vertices: TuaLoveCatalogTable"]
                {
                    return Err("Unexpected pinned Mesh:setVertices catalog shape".into());
                }
                // Table vertices are numeric component arrays, and the
                // short one-argument variant is already the optional form.
                // Luau can't rule out that a Data object is such a table,
                // so one form takes either. Stock LÖVE 11.5 also accepts a
                // count after Data.
                signatures.truncate(1);
                signatures[0].0[0] = "vertices: { { number } } | Data".into();
            }
            if name == "Shader" && item.label == "send" {
                qualify_shader_send_signatures(&mut signatures)?;
            }
            if name == "ImageData" && item.label == "encode" {
                // Stock LÖVE 11.5 reads the first argument as the format.
                // The 0.9 encode(outFile[, format]) forms fail there.
                if signatures.len() != 3
                    || signatures[0].1 != "FileData"
                    || signatures[1..].iter().any(|(_, returns)| returns != "()")
                {
                    return Err("Unexpected pinned ImageData:encode catalog shape".into());
                }
                signatures.truncate(1);
            }
            if name == "Mesh" && item.label == "getVertex" {
                // Both forms take an index. One lists two results for a
                // custom format, the other the default x, y, u, v, r, g, b,
                // a. Luau can't tell them apart; keep the default format.
                if signatures.len() != 2
                    || signatures[0].0 != signatures[1].0
                    || signatures[1].1.matches("number").count() != 8
                {
                    return Err("Unexpected pinned Mesh:getVertex catalog shape".into());
                }
                signatures.remove(0);
            }
            drop_covered_overloads(&mut signatures);
            for (params, returns) in signatures {
                let params = if params.is_empty() {
                    String::new()
                } else {
                    format!(", {}", params.join(", "))
                };
                writeln!(source, "  function {}(self{params}): {returns}", item.label).unwrap();
            }
        }
        source.push_str("end\n\n");
        active.remove(name);
        emitted.insert(name);
        Ok(())
    }
}

/// Luau rejects a call that more than one overload accepts as ambiguous. The
/// LÖVE catalog lists short forms beside the long form that already accepts
/// them, such as `setBlendMode(mode)` beside `setBlendMode(mode, alphamode?)`.
/// Merge forms that differ only in one optional argument's type, then drop
/// every form that another form with the same results fully accepts.
fn drop_covered_overloads(functions: &mut Vec<(Vec<String>, String)>) {
    loop {
        let mut merged = None;
        'search: for (a, first) in functions.iter().enumerate() {
            for (b, second) in functions.iter().enumerate().skip(a + 1) {
                if let Some(params) = merge_optional_argument(first, second) {
                    merged = Some((a, b, params));
                    break 'search;
                }
            }
        }
        let Some((a, b, params)) = merged else { break };
        functions[a].0 = params;
        functions.remove(b);
    }
    let mut index = 0;
    while index < functions.len() {
        let covered = functions.iter().enumerate().any(|(other, wider)| {
            other != index
                && overload_covers(wider, &functions[index])
                && (other < index || !overload_covers(&functions[index], wider))
        });
        if covered {
            functions.remove(index);
        } else {
            index += 1;
        }
    }
}

/// One parameter's type and how it may be left out.
fn overload_parameter(param: &str) -> (&str, bool, bool) {
    if let Some(ty) = param.strip_prefix("...: ") {
        return (ty, true, true);
    }
    let ty = param.split_once(": ").map_or(param, |(_, ty)| ty);
    match ty.strip_prefix('(').and_then(|ty| ty.strip_suffix(")?")) {
        Some(inner) => (inner, true, false),
        None => (ty, false, false),
    }
}

fn overload_type_accepts(wider: &str, narrower: &str) -> bool {
    wider == narrower
        || crate::love_api_extra::type_supertypes()
            .iter()
            .any(|(child, parent)| *child == narrower && *parent == wider)
}

/// Whether `wider` accepts every argument list that `narrower` accepts.
fn overload_covers(wider: &(Vec<String>, String), narrower: &(Vec<String>, String)) -> bool {
    if wider.1 != narrower.1 {
        return false;
    }
    let mut index = 0;
    for param in &narrower.0 {
        let (ty, optional, variadic) = overload_parameter(param);
        let Some(other) = wider.0.get(index) else {
            return false;
        };
        let (wide, wide_optional, wide_variadic) = overload_parameter(other);
        if !overload_type_accepts(wide, ty)
            || (optional && !wide_optional)
            || (variadic && !wide_variadic)
        {
            return false;
        }
        // A variadic parameter takes every remaining argument.
        if !wide_variadic {
            index += 1;
        }
    }
    wider.0[index..]
        .iter()
        .all(|param| overload_parameter(param).1)
}

/// `(a, b: X?)` and `(a, b: Y?)` become `(a, b: (X | Y)?)`.
fn merge_optional_argument(
    first: &(Vec<String>, String),
    second: &(Vec<String>, String),
) -> Option<Vec<String>> {
    if first.1 != second.1 || first.0.len() != second.0.len() {
        return None;
    }
    let mut differs = first
        .0
        .iter()
        .zip(&second.0)
        .enumerate()
        .filter(|(_, (a, b))| overload_parameter(a) != overload_parameter(b));
    let (index, (a, b)) = differs.next()?;
    if differs.next().is_some() {
        return None;
    }
    let ((left, true, false), (right, true, false)) =
        (overload_parameter(a), overload_parameter(b))
    else {
        return None;
    };
    let name = a.split_once(": ").map_or("value", |(name, _)| name);
    let mut params = first.0.clone();
    params[index] = format!("{name}: ({left} | {right})?");
    Some(params)
}

fn qualify_shader_send_signatures(
    signatures: &mut Vec<(Vec<String>, String)>,
) -> Result<(), String> {
    let expected: [&[&str]; 4] = [
        &["name: string", "number: number", "...: number"],
        &[
            "name: string",
            "vector: TuaLoveCatalogTable",
            "...: TuaLoveCatalogTable",
        ],
        &[
            "name: string",
            "matrix: TuaLoveCatalogTable",
            "...: TuaLoveCatalogTable",
        ],
        &[
            "name: string",
            "matrixlayout: MatrixLayout",
            "matrix: TuaLoveCatalogTable",
            "...: TuaLoveCatalogTable",
        ],
    ];
    for (index, params) in [0, 1, 2, 5].into_iter().zip(expected) {
        if !signatures.get(index).is_some_and(|(actual, result)| {
            actual.iter().map(String::as_str).eq(params.iter().copied()) && result == "()"
        }) {
            return Err("Unexpected pinned Shader:send catalog shape".into());
        }
    }

    // LÖVE's numeric send accepts Lua numeric strings, including mixed
    // numeric arrays. Its matrix send accepts 4×4 Transform values with
    // or without a layout argument. The resolved GLSL contract checks
    // the specific uniform shape, including the matrix dimensions.
    signatures[0].0[1] = "value: number | string".into();
    signatures[0].0[2] = "...: (number | string)".into();
    for (index, value) in [(2, 1), (5, 2)] {
        signatures[index].0[value] = "matrix: TuaLoveCatalogTable | Transform".into();
        signatures[index].0[value + 1] = "...: (TuaLoveCatalogTable | Transform)".into();
    }
    // The numeric overload's string input widens a literal in the pinned
    // solver before overload selection. The retained shader rule validates
    // the layout value alongside the matrix dimensions.
    signatures[5].0[1] = "matrixlayout: string".into();
    // Vector tables are already covered by the table form of the matrix
    // overload. Both forms still have their original catalog documentation.
    signatures.remove(1);
    Ok(())
}

fn parameter_name(name: &str, index: usize) -> String {
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || name.as_bytes()[0].is_ascii_digit()
        || matches!(
            name,
            "and"
                | "break"
                | "do"
                | "else"
                | "elseif"
                | "end"
                | "false"
                | "for"
                | "function"
                | "if"
                | "in"
                | "local"
                | "nil"
                | "not"
                | "or"
                | "repeat"
                | "return"
                | "then"
                | "true"
                | "until"
                | "while"
        )
    {
        format!("arg{}", index + 1)
    } else {
        name.to_owned()
    }
}

/// Use every class/member/enum/signature in the checked-in generated
/// LOVE 11.5 catalog. There is no heuristic type guessing; an unrepresentable
/// catalog item is an explicit generator error.
pub fn generate_love_definitions() -> Result<GeneratedLoveDefinitions, String> {
    let class_names = crate::love_api_extra::type_names();
    let mut enums: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for item in crate::love_api_extra::all_items().filter(|item| item.kind == LuaItemKind::Value) {
        enums.entry(item.detail).or_default().insert(item.label);
    }
    let mut names = class_names.iter().copied().collect::<BTreeSet<_>>();
    names.extend(enums.keys().copied());
    let mut generator = Generator { names, variants: 0 };
    // The native Love domain registers TuaLoveCatalogTable and
    // TuaLoveCatalogFunction as upstream primitive table/function TypeIds.
    // A structural indexer is not a sound replacement for an arbitrary
    // Lua table. Host userdata and domain-specific restrictions remain
    // explicit declarations/rules.
    let mut source = String::from(
        "-- Generated from the pinned Tua LOVE 11.5 API catalogs.\n\n\
         declare class TuaLightUserdata\nend\n",
    );
    source.push_str(LUAJIT_CDATA_DEFINITION);
    for (name, values) in &enums {
        let members = values
            .iter()
            .map(|value| serde_json::to_string(value).unwrap())
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(source, "export type {name} = {members}").unwrap();
    }
    source.push('\n');
    let mut emitted = BTreeSet::new();
    let mut active = BTreeSet::new();
    for name in class_names {
        generator.class(name, &mut emitted, &mut active, &mut source)?;
    }
    // LÖVE's channel/event variants are the ordinary primitive values and
    // transferable host objects/tables, not a new general type engine.
    source.push_str("export type TuaLoveVariant = nil | number | string | boolean | Object | TuaLoveCatalogTable | TuaLightUserdata\n\n");
    generate_love_conf(&mut source)?;
    // Actual stock LÖVE window mode result, separate from the optional
    // configuration input. The game may read and edit this returned table.
    source.push_str(
        "export type LoveWindowFlags = {\n\
         borderless: boolean, centered: boolean, depth: number, display: number,\n\
         fullscreen: boolean, fullscreentype: FullscreenType, highdpi: boolean,\n\
         minheight: number, minwidth: number, msaa: number, refreshrate: number,\n\
         resizable: boolean, stencil: boolean, usedpiscale: boolean, vsync: number,\n\
         x: number, y: number,\n\
         }\n",
    );
    source.push_str("declare love: {\n");
    generator.module(&["love".to_owned()], 1, &mut source)?;
    source.push_str("}\n");
    Ok(GeneratedLoveDefinitions {
        source,
        function_variants: generator.variants,
        classes: emitted.len(),
        enums: enums.len(),
    })
}

/// LÖVE callback entry/write contract is generated from the same catalog
/// as existing Tua configuration intelligence. Initial flow facts remain
/// separate from writable optional fields.
fn generate_love_conf(source: &mut String) -> Result<(), String> {
    let crate::Type::Table(config) = crate::love_conf::completion_config_type() else {
        return Err("LÖVE configuration catalog is not a table".into());
    };
    let substitutions = BTreeMap::new();
    for (field, alias) in [
        ("window", "__TuaM1DomainLoveConfigWindow"),
        ("modules", "__TuaM1DomainLoveConfigModules"),
        ("audio", "__TuaM1DomainLoveConfigAudio"),
    ] {
        let field = config.field(field).ok_or("Missing LÖVE config field")?;
        writeln!(
            source,
            "export type {alias} = {}",
            static_type(&field.ty, &substitutions)?
        )
        .unwrap();
    }
    source.push_str("export type __TuaM1DomainLoveConfig = {\n");
    for (name, field) in config.fields() {
        let ty = match name {
            "window" => "(__TuaM1DomainLoveConfigWindow | false)?".into(),
            "modules" => "__TuaM1DomainLoveConfigModules?".into(),
            "audio" => "__TuaM1DomainLoveConfigAudio?".into(),
            _ => {
                let ty = static_type(&field.ty, &substitutions)?;
                if field.optional {
                    format!("({ty})?")
                } else {
                    ty
                }
            }
        };
        writeln!(source, "  {name}: {ty},").unwrap();
    }
    source.push_str("}\n\n");
    Ok(())
}

/// Translate static Tua library-catalog types, not inferred project types.
/// Unsupported catalog encodings are explicit generator errors.
pub(crate) fn static_type(
    ty: &crate::Type,
    substitutions: &BTreeMap<&str, &str>,
) -> Result<String, String> {
    use crate::Type;
    Ok(match ty {
        Type::Primitive(_) => ty.to_string(),
        Type::Any => "any".to_owned(), // Explicitly dynamic in the source catalog.
        Type::Alias(name) => substitutions
            .get(name.as_str())
            .copied()
            .unwrap_or(name)
            .to_owned(),
        Type::StringLiteral(value) => serde_json::to_string(value).unwrap(),
        Type::GenericParameter { name, .. } => name.clone(),
        Type::Union(types) => types
            .iter()
            .map(|ty| static_type(ty, substitutions))
            .collect::<Result<Vec<_>, _>>()?
            .join(" | "),
        Type::Array(element) => format!("{{ {} }}", static_type(element, substitutions)?),
        Type::Dictionary { key, value } => format!(
            "{{ [{}]: {} }}",
            static_type(key, substitutions)?,
            static_type(value, substitutions)?
        ),
        Type::Function(function) => static_function(function, substitutions)?,
        Type::Table(table) => {
            let fields = table
                .fields()
                .map(|(name, field)| {
                    let ty = static_type(&field.ty, substitutions)?;
                    let ty = if field.optional {
                        format!("({ty})?")
                    } else {
                        ty
                    };
                    Ok(format!("{name}: {ty}"))
                })
                .collect::<Result<Vec<_>, String>>()?;
            format!("{{ {} }}", fields.join(", "))
        }
        _ => return Err(format!("Unqualified static host catalog type: {ty}")),
    })
}

fn static_function(
    function: &crate::FunctionType,
    substitutions: &BTreeMap<&str, &str>,
) -> Result<String, String> {
    let mut variants = Vec::new();
    for function in std::iter::once(function).chain(function.overloads.iter()) {
        if !function.generic_parameters.is_empty() {
            return Err("Unqualified generic host catalog function".into());
        }
        let mut params = Vec::new();
        for (i, param) in function.parameters.iter().enumerate() {
            let name = parameter_name(param.name.as_deref().unwrap_or(""), i);
            let ty = static_type(&param.ty, substitutions)?;
            let ty = if i >= function.required_parameter_count {
                format!("({ty})?")
            } else {
                ty
            };
            params.push(format!("{name}: {ty}"));
        }
        if let Some(vararg) = &function.vararg_type {
            params.push(format!("...{}", static_type(vararg, substitutions)?));
        }
        let returns = static_returns(function, substitutions)?;
        variants.push(format!("(({}) -> {returns})", params.join(", ")));
    }
    Ok(variants.join(" & "))
}

fn static_returns(
    function: &crate::FunctionType,
    substitutions: &BTreeMap<&str, &str>,
) -> Result<String, String> {
    let types = function
        .return_types
        .iter()
        .map(|ty| static_type(ty, substitutions))
        .collect::<Result<Vec<_>, _>>()?;
    // The legacy library catalog uses nil as the no-result contract.
    Ok(match types.as_slice() {
        [] => "()".into(),
        [ty] if ty == "nil" => "()".into(),
        [ty] => ty.clone(),
        _ => format!("({})", types.join(", ")),
    })
}

fn generate_vec2(source: &mut String) -> Result<(), String> {
    let crate::Type::Table(table) = crate::vector::vec2_type() else {
        return Err("Vec2 static catalog is not a record".into());
    };
    let substitutions = BTreeMap::new();
    source.push_str("declare class Vec2\n");
    for (name, field) in table.semantic_fields() {
        let ty = static_type(&field.ty, &substitutions)?;
        writeln!(source, "  {name}: {ty}").unwrap();
    }
    let meta = table
        .metatable_facts()
        .ok_or("Vec2 catalog has no metatable")?;
    for (name, function) in [
        ("__add", &meta.add),
        ("__sub", &meta.sub),
        ("__mul", &meta.mul),
        ("__div", &meta.div),
        ("__unm", &meta.unm),
        ("__eq", &meta.eq),
        ("__len", &meta.len),
        ("__tostring", &meta.tostring),
    ] {
        if let Some(function) = function {
            // Preserve the runtime's true operand types, including
            // scalar-on-left multiplication, from the catalog.
            let ty = static_function(function, &substitutions)?;
            writeln!(source, "  {name}: {ty}").unwrap();
        }
    }
    source.push_str("end\n");
    source.push_str("declare function vec2(x: number, y: number): Vec2\n\n");
    Ok(())
}

/// Busted's test-only upstream environment uses the existing authoritative
/// LuaAssert/test host catalog. The production global scope stays unchanged.
pub(crate) fn generate_busted_definitions() -> Result<String, String> {
    use crate::Type;
    let substitutions = BTreeMap::new();
    let mut source = String::from("-- Test-only Busted and LuaAssert contracts.\n");
    for name in crate::busted::GLOBAL_NAMES {
        let ty = crate::busted::global_type(name)
            .ok_or_else(|| format!("Missing Busted catalog type for {name}"))?;
        if *name == "assert" {
            let Type::Table(table) = ty else {
                return Err("Busted assertion catalog is not a callable table".into());
            };
            // Pinned Luau's declaration-class property resolver does not
            // bind inline function generics. An ordinary named alias keeps
            // the actual generic identity (and call return) intact.
            source.push_str("type TuaBustedAssertCall = <T>(self: TuaBustedAssert, value: T, message: string?) -> T\ndeclare class TuaBustedAssert\n");
            for (name, field) in table.fields() {
                writeln!(
                    source,
                    "  {name}: {}",
                    static_type(&field.ty, &substitutions)?
                )
                .unwrap();
            }
            source
                .push_str("  __call: TuaBustedAssertCall\nend\ndeclare assert: TuaBustedAssert\n");
        } else {
            writeln!(
                source,
                "declare {name}: {}",
                static_type(&ty, &substitutions)?
            )
            .unwrap();
        }
    }
    Ok(source)
}

fn generate_store(source: &mut String) -> Result<(), String> {
    let crate::Type::Table(table) = crate::store::store_type(crate::Type::alias("S")) else {
        return Err("Store static catalog is not a record".into());
    };
    let substitutions = BTreeMap::from([("Store", "Store<S>")]);
    source.push_str("export type Store<S> = {\n");
    for (name, field) in table.fields() {
        if name == "watch" {
            // The actual native early rule supplies the key-dependent
            // callback expectation and checks the resolved listener.
            source.push_str(
                "  watch: (self: Store<S>, key: string, listener: unknown) -> (() -> ()),\n",
            );
        } else {
            let ty = static_type(&field.ty, &substitutions)?;
            writeln!(source, "  {name}: {ty},").unwrap();
        }
    }
    source.push_str("}\ndeclare function store<S>(initial: S): Store<S>\n\n");
    Ok(())
}

fn generate_signal(source: &mut String) -> Result<(), String> {
    let ty = static_type(&crate::signal::signal_bus_type(), &BTreeMap::new())?;
    writeln!(source, "export type SignalBus = {ty}").unwrap();
    source.push_str(
        "export type TuaSignalFactories = { new: () -> SignalBus }\n\
         export type TuaSignalRuntime = setmetatable<TuaSignalFactories, {\n\
           __call: (self: TuaSignalFactories) -> SignalBus,\n\
         }>\n\
         declare function signal(): SignalBus\n\n",
    );
    Ok(())
}

/// Static host modules use their bundled LuaDoc as the authoritative API.
/// Project edits never run the legacy runtime or project semantic solver.
/// A per-process immutable cache also avoids reparsing these trusted
/// bundled contracts when editor snapshots change.
#[derive(Clone, Copy)]
struct GameModuleCatalog {
    global: &'static str,
    aliases: &'static [&'static str],
    root_class: Option<&'static str>,
    ignored_private_exports: &'static [&'static str],
    requires_love: bool,
    experimental_scene: bool,
    qualified: bool,
}

const GAME_MODULE_CATALOGS: &[GameModuleCatalog] = &[
    GameModuleCatalog {
        global: "Tween",
        aliases: &["Tween", "tween"],
        root_class: None,
        ignored_private_exports: &[],
        requires_love: false,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "Camera",
        aliases: &["Camera"],
        root_class: None,
        ignored_private_exports: &[],
        requires_love: false,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "Rot",
        aliases: &["Rot"],
        root_class: Some("Rot"),
        ignored_private_exports: &[],
        requires_love: false,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "Log",
        aliases: &["Log"],
        root_class: Some("TuaLogger"),
        ignored_private_exports: &[],
        requires_love: false,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "PGM",
        aliases: &["PGM"],
        root_class: None,
        ignored_private_exports: &[],
        requires_love: false,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "AudioDesign",
        aliases: &["AudioDesign"],
        root_class: Some("AudioDesignModule"),
        ignored_private_exports: &[],
        requires_love: true,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "ShaderScan",
        aliases: &["ShaderScan"],
        root_class: None,
        ignored_private_exports: &[],
        requires_love: true,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "Shove",
        aliases: &["Shove"],
        root_class: None,
        ignored_private_exports: &[],
        requires_love: true,
        experimental_scene: false,
        qualified: true,
    },
    GameModuleCatalog {
        global: "Scene3D",
        aliases: &["Scene3D"],
        root_class: None,
        ignored_private_exports: &["_meshFormat", "_fitModelBox"],
        requires_love: true,
        experimental_scene: true,
        qualified: true,
    },
];

// This small trusted bundled Tua declaration has a native Luau artifact.
// The drift test below generates it from the existing contract AST; the
// production checker need not parse the obsolete Tua syntax.
const BOUNDED_QUEUE_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuaboundedqueue.contract.d.luau");

const SCOPE_DEFINITION: &str = include_str!("../../../../vendor/runtime/tuascope.contract.d.luau");

const SCREENS_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuascreens.contract.d.luau");

const TIMER_DEFINITION: &str = include_str!("../../../../vendor/runtime/tuatimer.contract.d.luau");
const FIXED_STEP_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuafixedstep.contract.d.luau");
const HEX_DEFINITION: &str = include_str!("../../../../vendor/runtime/tuahex.contract.d.luau");
const LAYOUT_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tualayout.contract.d.luau");

/// Resolve a checked Layout member in the same read-only contract loaded
/// by the frontend. Only direct fields of the declaring record are valid.
pub(crate) fn layout_field_document(
    owner: &str,
    field: &str,
) -> Option<(&'static str, crate::SourceSpan)> {
    if !owner.starts_with("Layout")
        || [owner, field]
            .iter()
            .any(|name| name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric()))
    {
        return None;
    }
    let header = format!("export type {owner} = ");
    let mut lines = LAYOUT_DEFINITION.lines().enumerate();
    lines.find(|(_, line)| {
        (owner == "Layout" && *line == "declare Layout: {")
            || (line.starts_with(&header) && line.ends_with('{'))
    })?;
    for (i, line) in lines.take_while(|(_, line)| *line != "}") {
        let Some((key, _)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim_start();
        if key.strip_prefix("read ").unwrap_or(key) == field {
            let column = line.find(field)? + 1;
            return Some((
                LAYOUT_DEFINITION,
                crate::SourceSpan {
                    start: crate::SourcePosition {
                        line: i + 1,
                        column,
                    },
                    end: crate::SourcePosition {
                        line: i + 1,
                        column: column + field.len(),
                    },
                },
            ));
        }
    }
    None
}

const GRID_DEFINITION: &str = include_str!("../../../../vendor/runtime/tuagrid.contract.d.luau");
const PRIORITY_QUEUE_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuapriorityqueue.contract.d.luau");

const COLLISION_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuacollision.contract.d.luau");

const PHYSICS_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuaphysics.contract.d.luau");

const ASSETS_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuaassets.contract.d.luau");

// The relational Save slots are resolved by the native schema operations;
// the ordinary methods and issue fields are the trusted Save runtime API.
// No per-edit legacy type inference or Lua execution.
const SAVE_DEFINITION: &str = include_str!("../../../../vendor/runtime/tuasave.contract.d.luau");

// The ordinary state-machine catalog and native source-static callback
// relationships are shared by the implicit factory and explicit module.
const STATE_MACHINE_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuastatemachine.contract.d.luau");

// Runtime node/runner ordinary contracts; the native actor relationship
// carries actual TypeIds through composite builders and lifecycle callbacks.
const BEHAVIOR_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuabehavior.contract.d.luau");

const INPUT_DEFINITION: &str = include_str!("../../../../vendor/runtime/baton.contract.d.luau");
const INPUT_JOYSTICK_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/baton-joystick.contract.d.luau");

// Audio's ordinary runtime API plus the trusted constructor/event context.
// The native extension derives configured names from actual upstream facts.
const AUDIO_DEFINITION: &str = include_str!("../../../../vendor/runtime/tuaaudio.contract.d.luau");

pub(super) const SPRITE_DEFINITION: &str =
    include_str!("../../../../vendor/runtime/tuaspritesheet.contract.d.luau");

fn generate_input_enum_definitions() -> Result<String, String> {
    let mut source = String::new();
    let mut suggestions = BTreeSet::from(
        [
            "key:", "sc:", "axis:", "button:", "mouse:", "wheel:", "hat:",
        ]
        .map(str::to_owned),
    );
    for (catalog, alias, prefix) in [
        ("KeyConstant", "TuaInputKey", "key"),
        ("Scancode", "TuaInputScancode", "sc"),
        ("GamepadAxis", "TuaInputAxis", "axis"),
        ("GamepadButton", "TuaInputButton", "button"),
        ("JoystickHat", "TuaInputHat", "hat"),
    ] {
        let values = crate::lua::enum_value_items(catalog, "")
            .into_iter()
            .map(|item| item.label)
            .collect::<BTreeSet<_>>();
        if values.is_empty() {
            return Err(format!("Missing authoritative Baton source enum {catalog}"));
        }
        let alternatives = values
            .iter()
            .map(|value| serde_json::to_string(value).unwrap())
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(source, "export type {alias} = {alternatives}").unwrap();
        for value in values {
            match prefix {
                "axis" => {
                    suggestions.insert(format!("axis:{value}+"));
                    suggestions.insert(format!("axis:{value}-"));
                }
                "hat" => {
                    suggestions.insert(format!("hat:1{value}"));
                }
                _ => {
                    suggestions.insert(format!("{prefix}:{value}"));
                }
            }
        }
    }
    suggestions
        .extend(["up", "down", "left", "right"].map(|direction| format!("wheel:{direction}")));
    suggestions.extend((1..=5).map(|button| format!("mouse:{button}")));
    let suggestions = suggestions
        .iter()
        .map(|value| serde_json::to_string(value).unwrap())
        .collect::<Vec<_>>()
        .join(" | ");
    writeln!(
        source,
        "export type TuaInputSourceSuggestions = {suggestions}"
    )
    .unwrap();
    Ok(source)
}

fn append_input_definitions(
    source: &mut String,
    config: &crate::ProjectConfig,
) -> Result<(), String> {
    // These immutable catalog strings are cached per process, not reparsed
    // or rediscovered from authored input after every editor revision.
    static ENUMS: std::sync::OnceLock<Result<String, String>> = std::sync::OnceLock::new();
    source.push_str(
        ENUMS
            .get_or_init(generate_input_enum_definitions)
            .as_ref()
            .map_err(Clone::clone)?,
    );
    if crate::ProjectTarget::parse(&config.target)
        .love_version
        .is_some()
    {
        source.push_str("export type TuaInputJoystick = Joystick\n");
    } else {
        source.push_str(INPUT_JOYSTICK_DEFINITION);
    }
    source.push_str(INPUT_DEFINITION);
    source.push('\n');
    Ok(())
}

fn generate_object_pool_definition() -> Result<String, String> {
    // The methods and receiver come from the existing static library
    // catalog, not inferred authored project types. The factory result is
    // supplied by the qualified contextual native rule.
    let substitutions = BTreeMap::from([("ObjectPool", "ObjectPool<T>")]);
    let pool = static_type(
        &crate::object_pool::pool_type(crate::Type::alias("T")),
        &substitutions,
    )?;
    let crate::Type::Table(options) = crate::object_pool::options_type() else {
        return Err("ObjectPool options catalog is not a record".into());
    };
    let mut source =
        format!("export type ObjectPool<T> = {pool}\nexport type ObjectPoolOptions<T> = {{\n");
    for (name, field) in options.fields() {
        let ty = match (name, &field.ty) {
            ("create", crate::Type::Function(function))
                if !field.optional
                    && function.parameters.is_empty()
                    && function.return_types == [crate::Type::Any] =>
            {
                "() -> T".to_owned()
            }
            ("reset" | "dispose", crate::Type::Function(function))
                if field.optional
                    && function.parameters.len() == 1
                    && function.parameters[0].ty == crate::Type::Any
                    && function.return_types == [crate::Type::nil()] =>
            {
                "((T) -> ())?".to_owned()
            }
            ("initial", ty) if field.optional && *ty == crate::Type::number() => {
                "number?".to_owned()
            }
            _ => {
                return Err(format!(
                    "Unqualified ObjectPool option catalog change: {name}"
                ));
            }
        };
        writeln!(source, "  read {name}: {ty},").unwrap();
    }
    source.push_str(
        "}\ndeclare function objectPool<T>(options: ObjectPoolOptions<T>): ObjectPool<T>\n\n",
    );
    Ok(source)
}

/// The adopted editor's read-only schema page is the actual same generated
/// generic definition consumed by the native checker.
pub(crate) fn luau_object_pool_field_document(field: &str) -> Option<(String, crate::SourceSpan)> {
    if !matches!(field, "create" | "reset" | "dispose" | "initial") {
        return None;
    }
    let source = format!(
        "-- Tua builtin schema: generated standard Luau definitions\n\n{}",
        generate_object_pool_definition().ok()?
    );
    let marker = format!("  read {field}:");
    let (index, _) = source
        .lines()
        .enumerate()
        .find(|(_, line)| line.starts_with(&marker))?;
    let span = crate::SourceSpan {
        start: crate::SourcePosition {
            line: index + 1,
            column: 8,
        },
        end: crate::SourcePosition {
            line: index + 1,
            column: 8 + field.len(),
        },
    };
    Some((source, span))
}

fn game_module_definitions(catalog: GameModuleCatalog) -> Result<String, String> {
    use super::luau_luacats::project_builtin_luacats_definitions;
    use std::path::Path;
    let module = crate::builtin_module::module(catalog.global)
        .ok_or_else(|| format!("unknown builtin helper {}", catalog.global))?;
    project_builtin_luacats_definitions(
        Path::new(module.runtime).with_extension("lua").as_path(),
        module.source,
        catalog.aliases,
        catalog.root_class,
        catalog.ignored_private_exports,
    )
    .map_err(|issue| format!("{} static LuaDoc contract: {issue:?}", catalog.global))
}

fn game_catalogs() -> &'static BTreeMap<&'static str, Result<String, String>> {
    static CATALOGS: std::sync::OnceLock<BTreeMap<&'static str, Result<String, String>>> =
        std::sync::OnceLock::new();
    CATALOGS.get_or_init(|| {
        GAME_MODULE_CATALOGS
            .iter()
            .map(|catalog| (catalog.global, game_module_definitions(*catalog)))
            .collect()
    })
}

fn enabled_game_catalog(catalog: &GameModuleCatalog, config: &crate::ProjectConfig) -> bool {
    catalog.qualified
        && (!catalog.requires_love
            || crate::ProjectTarget::parse(&config.target)
                .love_version
                .is_some())
        && (!catalog.experimental_scene || config.scene3d.enabled)
}

/// An analysis-only interface for a built-in bundled runtime. Explicit
/// authored require and the preferred implicit global share this type, but
/// runtime packaging keeps the canonical key and honors project overrides.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauGameRuntimeModule {
    pub canonical_runtime_key: &'static str,
    pub analysis_path: std::path::PathBuf,
    pub analysis_source: String,
    pub global_names: &'static [&'static str],
    /// Actual require returns the full documented module contract. False
    /// means only the implicit callable/global authoring contract is proven;
    /// never publish the narrower virtual source as an explicit import.
    pub explicit_qualified: bool,
}

fn game_runtime_interface(
    key: &'static str,
    names: &'static [&'static str],
    explicit_qualified: bool,
) -> LuauGameRuntimeModule {
    LuauGameRuntimeModule {
        canonical_runtime_key: key,
        analysis_path: std::path::PathBuf::from(format!("@tua-host-modules/{key}.luau")),
        // typeof is the upstream type operator, not a runtime global
        // read. This stub is never emitted or executed.
        analysis_source: format!(
            "--!strict\nlocal function __TuaGameModule(): typeof({})\n  error(\"analysis-only bundled runtime interface\")\nend\nreturn __TuaGameModule()\n",
            names[0]
        ),
        global_names: names,
        explicit_qualified,
    }
}

pub fn qualified_game_runtime_modules(config: &crate::ProjectConfig) -> Vec<LuauGameRuntimeModule> {
    let mut signal = game_runtime_interface(
        crate::signal::RUNTIME_MODULE,
        &[crate::signal::CONSTRUCTOR_NAME],
        true,
    );
    signal.analysis_source = "--!strict\nlocal function __TuaGameModule(): TuaSignalRuntime\n  error(\"analysis-only bundled runtime interface\")\nend\nreturn __TuaGameModule()\n".to_owned();
    let mut modules = vec![
        game_runtime_interface(
            crate::vector::RUNTIME_MODULE,
            &[crate::vector::CONSTRUCTOR_NAME],
            false,
        ),
        signal,
        game_runtime_interface(
            crate::store::RUNTIME_MODULE,
            &[crate::store::CONSTRUCTOR_NAME],
            true,
        ),
    ];
    if config.ecs.enabled {
        modules.push(game_runtime_interface(
            crate::ecs::RUNTIME_MODULE,
            &[crate::ecs::PREFERRED_MODULE_NAME, crate::ecs::MODULE_NAME],
            true,
        ));
    }
    if config.i18n.enabled {
        modules.push(game_runtime_interface(
            crate::i18n::RUNTIME_MODULE,
            &[crate::i18n::MODULE_NAME],
            true,
        ));
    }
    modules.push(game_runtime_interface(
        crate::save::RUNTIME_MODULE,
        &[crate::save::MODULE_NAME],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::DIALOGUE.runtime,
        &[crate::builtin_module::DIALOGUE.name],
        true,
    ));
    // Unlike callable runtime helpers, tuastatemachine returns its full
    // method table. Its create member is typeof(stateMachine), retaining
    // the same resolved native constructor hook.
    let mut state_machine = game_runtime_interface(
        crate::state_machine::RUNTIME_MODULE,
        &[crate::state_machine::CONSTRUCTOR_NAME],
        true,
    );
    state_machine.analysis_source = "--!strict\nlocal function __TuaGameModule(): StateMachineRuntime\n  error(\"analysis-only bundled runtime interface\")\nend\nreturn __TuaGameModule()\n".to_owned();
    modules.push(state_machine);
    let mut input = game_runtime_interface(
        crate::input::RUNTIME_MODULE,
        &[crate::input::CONSTRUCTOR_NAME],
        true,
    );
    input.analysis_source = "--!strict\nlocal function __TuaGameModule(): BatonRuntime\n  error(\"analysis-only bundled runtime interface\")\nend\nreturn __TuaGameModule()\n".to_owned();
    modules.push(input);
    if crate::ProjectTarget::parse(&config.target)
        .love_version
        .is_some()
    {
        modules.push(game_runtime_interface(
            crate::audio::RUNTIME_MODULE,
            &[crate::audio::CONSTRUCTOR_NAME],
            true,
        ));
        modules.push(game_runtime_interface(
            "tuaspritesheet",
            &[crate::sprite::HELPER_NAME],
            false,
        ));
    }
    modules.push(game_runtime_interface(
        crate::builtin_module::BEHAVIOR_TREE.runtime,
        &[crate::builtin_module::BEHAVIOR_TREE.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::object_pool::RUNTIME_MODULE,
        &[crate::object_pool::CONSTRUCTOR_NAME],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::BOUNDED_QUEUE.runtime,
        &[crate::builtin_module::BOUNDED_QUEUE.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::SCOPE.runtime,
        &[crate::builtin_module::SCOPE.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::SCREENS.runtime,
        &[crate::builtin_module::SCREENS.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::TIMER.runtime,
        &[crate::builtin_module::TIMER.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::FIXED_STEP.runtime,
        &[crate::builtin_module::FIXED_STEP.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::HEX.runtime,
        &[crate::builtin_module::HEX.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::LAYOUT.runtime,
        &[crate::builtin_module::LAYOUT.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::GRID.runtime,
        &[crate::builtin_module::GRID.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::PRIORITY_QUEUE.runtime,
        &[crate::builtin_module::PRIORITY_QUEUE.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::MOTION.runtime,
        &[crate::builtin_module::MOTION.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::IK.runtime,
        &[crate::builtin_module::IK.name],
        true,
    ));
    modules.push(game_runtime_interface(
        crate::builtin_module::COLLISION.runtime,
        &[crate::builtin_module::COLLISION.name],
        true,
    ));
    if crate::ProjectTarget::parse(&config.target)
        .love_version
        .is_some()
    {
        modules.push(game_runtime_interface(
            crate::builtin_module::PHYSICS.runtime,
            &[crate::builtin_module::PHYSICS.name],
            true,
        ));
        modules.push(game_runtime_interface(
            crate::builtin_module::ASSETS.runtime,
            &[crate::builtin_module::ASSETS.name],
            true,
        ));
    }
    modules.extend(
        GAME_MODULE_CATALOGS
            .iter()
            .filter(|catalog| enabled_game_catalog(catalog, config))
            .map(|catalog| {
                let module =
                    crate::builtin_module::module(catalog.global).expect("trusted bundled runtime");
                game_runtime_interface(module.runtime, catalog.aliases, true)
            }),
    );
    modules
}

/// Single qualification gate for automatic host import injection and
/// explicit runtime module resolution. A recognized but unqualified
/// game-domain helper is never treated as an arbitrary dynamic fallback.
pub fn qualified_game_runtime(config: &crate::ProjectConfig, global: &str) -> Option<&'static str> {
    match global {
        crate::vector::CONSTRUCTOR_NAME => Some(crate::vector::RUNTIME_MODULE),
        crate::signal::CONSTRUCTOR_NAME => Some(crate::signal::RUNTIME_MODULE),
        crate::store::CONSTRUCTOR_NAME => Some(crate::store::RUNTIME_MODULE),
        crate::object_pool::CONSTRUCTOR_NAME => Some(crate::object_pool::RUNTIME_MODULE),
        crate::save::MODULE_NAME => Some(crate::save::RUNTIME_MODULE),
        "Dialogue" => Some(crate::builtin_module::DIALOGUE.runtime),
        crate::state_machine::CONSTRUCTOR_NAME => Some(crate::state_machine::RUNTIME_MODULE),
        crate::input::CONSTRUCTOR_NAME => Some(crate::input::RUNTIME_MODULE),
        crate::i18n::MODULE_NAME if config.i18n.enabled => Some(crate::i18n::RUNTIME_MODULE),
        crate::audio::CONSTRUCTOR_NAME
            if crate::ProjectTarget::parse(&config.target)
                .love_version
                .is_some() =>
        {
            Some(crate::audio::RUNTIME_MODULE)
        }
        crate::sprite::HELPER_NAME
            if crate::ProjectTarget::parse(&config.target)
                .love_version
                .is_some() =>
        {
            Some("tuaspritesheet")
        }
        "BehaviorTree" => Some(crate::builtin_module::BEHAVIOR_TREE.runtime),
        "BoundedQueue" => Some(crate::builtin_module::BOUNDED_QUEUE.runtime),
        "Scope" => Some(crate::builtin_module::SCOPE.runtime),
        "Screens" => Some(crate::builtin_module::SCREENS.runtime),
        "Timer" => Some(crate::builtin_module::TIMER.runtime),
        "FixedStep" => Some(crate::builtin_module::FIXED_STEP.runtime),
        "Hex" => Some(crate::builtin_module::HEX.runtime),
        "Layout" => Some(crate::builtin_module::LAYOUT.runtime),
        "Grid" => Some(crate::builtin_module::GRID.runtime),
        "PriorityQueue" => Some(crate::builtin_module::PRIORITY_QUEUE.runtime),
        "Motion" => Some(crate::builtin_module::MOTION.runtime),
        "IK" => Some(crate::builtin_module::IK.runtime),
        "Collision" => Some(crate::builtin_module::COLLISION.runtime),
        "Physics"
            if crate::ProjectTarget::parse(&config.target)
                .love_version
                .is_some() =>
        {
            Some(crate::builtin_module::PHYSICS.runtime)
        }
        "Assets"
            if crate::ProjectTarget::parse(&config.target)
                .love_version
                .is_some() =>
        {
            Some(crate::builtin_module::ASSETS.runtime)
        }
        crate::ecs::PREFERRED_MODULE_NAME | crate::ecs::MODULE_NAME if config.ecs.enabled => {
            Some(crate::ecs::RUNTIME_MODULE)
        }
        _ => GAME_MODULE_CATALOGS
            .iter()
            .find(|catalog| {
                enabled_game_catalog(catalog, config) && catalog.aliases.contains(&global)
            })
            .and_then(|catalog| crate::builtin_module::module(catalog.global))
            .map(|module| module.runtime),
    }
}

fn append_qualified_game_definitions(
    source: &mut String,
    config: &crate::ProjectConfig,
) -> Result<(), String> {
    source.push_str(&generate_object_pool_definition()?);
    source.push_str(BOUNDED_QUEUE_DEFINITION);
    source.push('\n');
    source.push_str(SCOPE_DEFINITION);
    source.push('\n');
    source.push_str(SCREENS_DEFINITION);
    source.push('\n');
    source.push_str(TIMER_DEFINITION);
    source.push('\n');
    source.push_str(FIXED_STEP_DEFINITION);
    source.push('\n');
    source.push_str(HEX_DEFINITION);
    source.push('\n');
    source.push_str(LAYOUT_DEFINITION);
    source.push('\n');
    source.push_str(GRID_DEFINITION);
    source.push('\n');
    source.push_str(PRIORITY_QUEUE_DEFINITION);
    source.push('\n');
    source.push_str(include_str!(
        "../../../../vendor/runtime/tuamotion.contract.d.luau"
    ));
    source.push('\n');
    source.push_str(include_str!(
        "../../../../vendor/runtime/tuaik.contract.d.luau"
    ));
    source.push('\n');
    source.push_str(COLLISION_DEFINITION);
    source.push('\n');
    source.push_str(SAVE_DEFINITION);
    source.push('\n');
    source.push_str(include_str!(
        "../../../../vendor/runtime/tuadialogue.contract.d.luau"
    ));
    source.push('\n');
    source.push_str(STATE_MACHINE_DEFINITION);
    source.push('\n');
    source.push_str(BEHAVIOR_DEFINITION);
    source.push('\n');
    append_input_definitions(source, config)?;
    if config.i18n.enabled {
        source.push_str(include_str!(
            "../../../../vendor/runtime/tuai18n.contract.d.luau"
        ));
        source.push('\n');
    }
    if crate::ProjectTarget::parse(&config.target)
        .love_version
        .is_some()
    {
        source.push_str(include_str!(
            "../../../../scripts/love_replay/context.d.luau"
        ));
        source.push('\n');
        source.push_str(AUDIO_DEFINITION);
        source.push('\n');
        source.push_str(SPRITE_DEFINITION);
        source.push('\n');
        source.push_str(PHYSICS_DEFINITION);
        source.push('\n');
        source.push_str(ASSETS_DEFINITION);
        source.push('\n');
        source.push_str(super::luau_project::resources::DEFAULT_DECLARATION);
        source.push('\n');
    }
    for catalog in GAME_MODULE_CATALOGS
        .iter()
        .filter(|catalog| enabled_game_catalog(catalog, config))
    {
        source.push_str(
            game_catalogs()[catalog.global]
                .as_ref()
                .map_err(Clone::clone)?,
        );
    }
    Ok(())
}

// Test/build-time migration only: the legacy declaration parser is reused
// for an immutable trusted contract artifact, never for authored Luau or
// editor snapshots. Remove this drift check when the original Tua
// declaration is retired in M7.

#[cfg(test)]
#[test]
fn luau_game_catalog_save_contract_artifact_matches_static_fields() {
    use crate::Type;
    let fields = |ty: Type, alias: &str| {
        let Type::Table(record) = ty else {
            panic!("Save catalog {alias} is not a table");
        };
        let prefix = format!("export type {alias} = {{\n");
        let section = SAVE_DEFINITION
            .split_once(&prefix)
            .expect("native Save alias")
            .1
            .split_once("\n}")
            .expect("native Save fields")
            .0;
        let actual = section
            .lines()
            .map(|line| line.trim().split_once(':').expect("native Save field").0)
            .collect::<BTreeSet<_>>();
        let expected = record
            .fields()
            .map(|(name, _)| name)
            .filter(|name| !name.starts_with("__tua_save_"))
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected, "Save catalog {alias}");
    };
    fields(crate::save::issue_type(), "SaveIssue");
    fields(crate::save::shape_type(Type::alias("T")), "SaveShape<T>");
    fields(crate::save::binding_type(), "SaveBinding");
    fields(
        crate::save::contract_type(Type::alias("T")),
        "SaveContract<T>",
    );
    let Type::Table(issue) = crate::save::issue_type() else {
        unreachable!()
    };
    for (name, field) in issue.fields() {
        assert!(SAVE_DEFINITION.contains(&format!(
            "  {name}: {},",
            static_type(&field.ty, &BTreeMap::new()).unwrap()
        )));
    }
    let builtins = crate::save::builtin_locals();
    let Type::Table(builders) = &builtins[0].1 else {
        unreachable!()
    };
    for (name, _) in builders
        .fields()
        .filter(|(name, _)| !name.starts_with("__tua_save_"))
    {
        assert!(SAVE_DEFINITION.contains(&format!("  {name}: (")), "{name}");
    }
    let config = crate::ProjectConfig::default();
    assert_eq!(qualified_game_runtime(&config, "Save"), Some("tuasave"));
    assert!(qualified_game_runtime_modules(&config)
        .iter()
        .any(|module| { module.canonical_runtime_key == "tuasave" && module.explicit_qualified }));
}

#[test]
fn luau_game_catalog_state_machine_contract_matches_static_catalog() {
    for (alias, ty) in crate::state_machine::builtin_aliases() {
        let crate::Type::Table(record) = ty else {
            continue; // the callback itself is a function signature
        };
        let prefix = format!("export type {alias} = {{\n");
        let section = STATE_MACHINE_DEFINITION
            .split_once(&prefix)
            .expect("native state-machine alias")
            .1
            .split_once("\n}")
            .expect("native state-machine fields")
            .0;
        let actual = section
            .lines()
            .map(|line| {
                line.trim()
                    .trim_start_matches("read ")
                    .split_once(':')
                    .unwrap()
                    .0
            })
            .collect::<BTreeSet<_>>();
        let expected = record
            .fields()
            .map(|(name, _)| name)
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected, "state-machine alias {alias}");
    }
    let config = crate::ProjectConfig::default();
    assert_eq!(
        qualified_game_runtime(&config, "stateMachine"),
        Some("tuastatemachine")
    );
    let modules = qualified_game_runtime_modules(&config);
    let runtime = modules
        .iter()
        .find(|module| module.canonical_runtime_key == "tuastatemachine")
        .unwrap();
    assert!(runtime.explicit_qualified);
    assert!(runtime.analysis_source.contains("StateMachineRuntime"));
    assert!(STATE_MACHINE_DEFINITION.contains("create: typeof(stateMachine)"));
}

#[test]
fn luau_game_catalog_behavior_tree_artifact_matches_runtime_methods() {
    let mut runtime = crate::builtin_module::BEHAVIOR_TREE.source.lines();
    assert!(runtime.any(|line| line == "---@class BehaviorTree"));
    let lua_doc = runtime.take_while(|line| line.starts_with("---@field "));
    let expected = lua_doc
        .map(|line| {
            line.trim_start_matches("---@field ")
                .split_whitespace()
                .next()
                .unwrap()
        })
        .collect::<BTreeSet<_>>();
    let host = BEHAVIOR_DEFINITION
        .split_once("declare BehaviorTree: {\n")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    let actual = host
        .lines()
        .map(|line| line.trim().split_once(':').unwrap().0)
        .collect::<BTreeSet<_>>();
    assert_eq!(actual, expected);
    let config = crate::ProjectConfig::default();
    assert_eq!(
        qualified_game_runtime(&config, "BehaviorTree"),
        Some("tuabehavior")
    );
    assert!(qualified_game_runtime_modules(&config)
        .iter()
        .any(|module| {
            module.canonical_runtime_key == "tuabehavior"
                && module.explicit_qualified
                && module.analysis_source.contains("typeof(BehaviorTree)")
        }));
}

#[test]
fn luau_game_catalog_audio_static_runtime_contract() {
    for (alias, ty) in crate::audio::builtin_aliases() {
        let crate::Type::Table(record) = ty else {
            continue;
        };
        let prefix = format!("export type {alias} = {{");
        let section = AUDIO_DEFINITION.split_once(&prefix).unwrap().1;
        let fields = section
            .split_once("\nexport type")
            .map_or(section, |(before, _)| before);
        for (name, _) in record
            .fields()
            .filter(|(name, _)| !name.starts_with("__tuaAudio"))
        {
            assert!(
                fields.contains(&format!("{name}:")),
                "Missing Audio contract field {alias}.{name}"
            );
        }
    }
    for method in [
        "update",
        "play",
        "setBusVolume",
        "setBusMuted",
        "pauseBus",
        "resumeBus",
        "stopBus",
        "setMusicState",
        "setMusicLayer",
        "setListenerPosition",
        "setListenerVelocity",
        "setListenerOrientation",
        "on",
        "once",
        "off",
        "subscribe",
        "snapshot",
        "requestAnalysis",
    ] {
        assert!(crate::audio::runtime_source().contains(&format!("function Audio:{method}(")));
    }
    let bare = crate::ProjectConfig {
        target: "luajit".into(),
        ..crate::ProjectConfig::default()
    };
    let love = crate::ProjectConfig {
        target: "love11-luajit".into(),
        ..crate::ProjectConfig::default()
    };
    assert_eq!(qualified_game_runtime(&bare, "audioSystem"), None);
    assert!(!generate_project_definitions(&bare)
        .unwrap()
        .contains("declare function audioSystem("));
    assert_eq!(
        qualified_game_runtime(&love, "audioSystem"),
        Some("tuaaudio")
    );
    assert!(generate_project_definitions(&love)
        .unwrap()
        .contains(AUDIO_DEFINITION));
    assert!(qualified_game_runtime_modules(&love)
        .iter()
        .any(|module| module.canonical_runtime_key == "tuaaudio"
            && module.explicit_qualified
            && module.analysis_source.contains("typeof(audioSystem)")));
}

#[test]
fn luau_game_catalog_input_source_enum_and_runtime_contract() {
    for (alias, ty) in crate::input::builtin_aliases() {
        let crate::Type::Table(record) = ty else {
            continue;
        };
        let prefix = format!("export type {alias} = {{\n");
        let section = INPUT_DEFINITION
            .split_once(&prefix)
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let actual = section
            .lines()
            .map(|line| {
                line.trim()
                    .trim_start_matches("read ")
                    .split_once(':')
                    .unwrap()
                    .0
            })
            .collect::<BTreeSet<_>>();
        let expected = record
            .fields()
            .map(|(name, _)| name)
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected, "Input alias {alias}");
    }
    let enums = generate_input_enum_definitions().unwrap();
    assert_eq!(enums, generate_input_enum_definitions().unwrap());
    for value in [
        "key:return",
        "sc:w",
        "axis:leftx-",
        "button:a",
        "mouse:5",
        "wheel:up",
        "wheel:down",
        "wheel:left",
        "wheel:right",
        "hat:1u",
    ] {
        assert!(enums.contains(&format!("\"{value}\"")), "{value}");
    }
    let bare = crate::ProjectConfig {
        target: "luajit".into(),
        ..crate::ProjectConfig::default()
    };
    let love = crate::ProjectConfig {
        target: "love11-luajit".into(),
        ..crate::ProjectConfig::default()
    };
    let bare_definitions = generate_project_definitions(&bare).unwrap();
    let love_definitions = generate_project_definitions(&love).unwrap();
    assert!(bare_definitions.contains("export type TuaInputJoystick = {"));
    assert!(love_definitions.contains("export type TuaInputJoystick = Joystick"));
    assert!(love_definitions.contains("getJoysticks: (() -> { Joystick })"));
    assert!(love_definitions
        .contains("isDown: ((key: KeyConstant | { KeyConstant }, ...KeyConstant) -> boolean)"));
    assert_eq!(qualified_game_runtime(&bare, "input"), Some("baton"));
    assert!(qualified_game_runtime_modules(&bare).iter().any(|module| {
        module.canonical_runtime_key == "baton"
            && module.explicit_qualified
            && module.analysis_source.contains("BatonRuntime")
    }));
}

#[test]
fn luau_game_catalog_source_contracts() {
    let mut failed = Vec::new();
    for catalog in GAME_MODULE_CATALOGS {
        let generated = &game_catalogs()[catalog.global];
        match generated {
            Ok(source) => {
                assert_eq!(
                    source,
                    &game_module_definitions(*catalog).unwrap(),
                    "nondeterministic {}",
                    catalog.global
                );
                for alias in catalog.aliases {
                    assert!(source.contains(&format!("declare {alias}: ")), "{source}");
                }
                if let Some(dir) = std::env::var_os("TUA_LUAU_GAME_DEFINITIONS_EVIDENCE") {
                    std::fs::write(
                        std::path::Path::new(&dir).join(format!("{}.d.luau", catalog.global)),
                        source,
                    )
                    .unwrap();
                }
            }
            Err(reason) => failed.push(reason.clone()),
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

// Typed handles and the receiver/list-dependent callback slots are part of
// the trusted native ECS extension interface. They must be attached to the
// resolved function TypeIds, not to a name spelling in the editor.
const ECS_NATIVE_CONTRACT: &str = r#"
export type EcsComponent<P> = {
  read name: string,
  read schema: { [string]: string },
  read __tuaEcsComponent: number,
}
export type EntityId = number
export type EcsQuery = {
  each: (self: EcsQuery, visit: unknown) -> (),
  count: (self: EcsQuery) -> number,
}
export type EcsSystem = {
  query: EcsQuery,
  update: (self: EcsSystem, dt: number) -> (),
  enabled: boolean,
}
export type EcsWorld = {
  query: (self: EcsWorld, components: { EcsComponent<unknown> }) -> EcsQuery,
  destroy: (self: EcsWorld, entity: EntityId) -> (),
  has: (self: EcsWorld, entity: EntityId, component: EcsComponent<unknown>) -> boolean,
  clear: (self: EcsWorld) -> (),
  create: (self: EcsWorld) -> EntityId,
  get: (self: EcsWorld, entity: EntityId, component: EcsComponent<unknown>) -> unknown,
  add: (self: EcsWorld, entity: EntityId, component: EcsComponent<unknown>, value: unknown) -> unknown,
  remove: (self: EcsWorld, entity: EntityId, component: EcsComponent<unknown>) -> unknown,
  reader: (self: EcsWorld, component: EcsComponent<unknown>) -> (EntityId) -> unknown,
}
export type EcsModule = {
  system: (world: EcsWorld, components: { EcsComponent<unknown> }, update: unknown) -> EcsSystem,
  component: (name: string, schema: { [string]: string }?) -> EcsComponent<unknown>,
  world: () -> EcsWorld,
}
declare ECS: EcsModule
declare ecs: EcsModule
"#;

fn generate_asset_helper_definitions(source: &mut String) -> Result<(), String> {
    let substitutions = BTreeMap::new();
    for kind in crate::asset::IMPLICIT_ASSET_LOADERS {
        let types = kind.parameter_types();
        let names = kind.parameter_names();
        let mut params = Vec::new();
        for (index, (name, ty)) in names.iter().zip(types.iter()).enumerate() {
            let ty = static_type(ty, &substitutions)?;
            let ty = if index >= kind.required_argument_count() {
                format!("({ty})?")
            } else {
                ty
            };
            params.push(format!("{name}: {ty}"));
        }
        writeln!(
            source,
            "declare function {}({}): {}",
            kind.name(),
            params.join(", "),
            kind.return_type_name()
        )
        .unwrap();
    }
    Ok(())
}

/// Shared host definitions for the first M2 native vertical slice. Other
/// domain catalogs are added before their public parity gates can pass.
pub fn generate_project_definitions(config: &crate::ProjectConfig) -> Result<String, String> {
    let target = crate::ProjectTarget::parse(&config.target);
    let mut source = if let Some(love) = target.love_version {
        if love.major != 11 || love.minor.is_some_and(|minor| minor != 5) {
            return Err(format!(
                "LÖVE target not yet qualified by the generated 11.5 catalog: {}",
                config.target
            ));
        }
        let mut source = generate_love_definitions()?.source;
        generate_asset_helper_definitions(&mut source)?;
        source
    } else if target.lua_version == crate::project_model::LuaVersion::LuaJit {
        LUAJIT_CDATA_DEFINITION.to_owned()
    } else {
        String::new()
    };
    source.push_str(&crate::game_math::native_definition()?);
    generate_vec2(&mut source)?;
    generate_store(&mut source)?;
    generate_signal(&mut source)?;
    if config.ecs.enabled {
        source.push_str(ECS_NATIVE_CONTRACT);
    }
    append_qualified_game_definitions(&mut source, config)?;
    Ok(source)
}

pub fn project_luau_settings(config: &crate::ProjectConfig) -> super::luau_spike::LuauSettings {
    use super::luau_spike::{LuauDomainProjection, LuauNativeDomain, LuauSettings};
    let mut native_domains = BTreeSet::from([LuauNativeDomain::Store, LuauNativeDomain::Game]);
    if config.ecs.enabled {
        native_domains.insert(LuauNativeDomain::Ecs);
    }
    if crate::ProjectTarget::parse(&config.target)
        .love_version
        .is_some()
    {
        native_domains.insert(LuauNativeDomain::Love);
        native_domains.insert(LuauNativeDomain::LoveConfig);
    }
    LuauSettings {
        native_domains,
        diagnostic_policy: super::luau_diagnostic_policy::project_policy(&config.diagnostics),
        domain_projection: LuauDomainProjection::SignalsIndex,
        ..LuauSettings::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn love_catalog_generation_covers_the_authoritative_items() {
        let generated = generate_love_definitions().unwrap();
        assert_eq!(generated.classes, crate::love_api_extra::type_names().len());
        assert!(generated.function_variants > 1000);
        assert!(generated.enums > 40);
        assert!(generated
            .source
            .contains("declare class Image extends Texture"));
        assert!(generated.source.contains("export type FilterMode = "));
        assert!(generated.source.contains("getDimensions: "));
        assert!(!generated.source.contains("function love."));
        assert_eq!(generated, generate_love_definitions().unwrap());
    }

    #[test]
    fn project_definitions_use_native_domain_contracts_and_catalog_gates() {
        let mut config = crate::ProjectConfig {
            language: crate::ProjectLanguage::Luau,
            ..Default::default()
        };
        let source = generate_project_definitions(&config).unwrap();
        assert!(source.contains("declare class Vec2"));
        assert!(source.contains("revision: "));
        assert!(source.contains("declare function signal(): SignalBus"));
        assert!(source.contains("declare ECS: EcsModule"));
        config.ecs.enabled = false;
        config.target = "luajit".into();
        let source = generate_project_definitions(&config).unwrap();
        assert!(!source.contains("declare ECS"));
        assert!(!source.contains("declare love:"));
    }

    #[test]
    fn luau_game_catalog_native_ordinary_helpers() {
        use crate::analysis::luau_spike::{LuauDiagnosticSeverity, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-game-catalog");
        let mut config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        config.scene3d.enabled = true;
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let source = r#"--!strict
local target = { x = 0 }
local animation = Tween.to(target, 1, { x = 3 }):ease("quadout")
animation:after(1, { x = 4 })
animation:after(target, 1, { x = 5 })
local group = Tween.group()
local grouped = group:to(target, 2, { x = 8 })
local camera = Camera.new({ style = "platformer", smoothing = 8 })
local x, y = camera:toWorld(8, 9)
camera:draw(function()
  print(x, y)
end)
local rng = Rot.Rng.stream(12, "items")
local item = rng:choice({ { hp = 1 }, { hp = 2 } })
local shuffled = rng:shuffle({ { name = "a" }, { name = "b" } })
local total, dice = Rot.Dice.roll("2d6", rng)
local grid = Rot.Map.generate(8, 8, "arena", rng)
local visible = Rot.FOV.compute(8, 8, 2, 2, 3, function(px, py)
  return grid:get(px, py)
end)
local logger = Log.scope("game")
logger.info("hp", item.hp)
Log.setScopeLevel("game", "debug")
if logger.isEnabled("debug") then
  logger.event("debug", "item.health", { hp = item.hp, enabled = true })
end
Log.event("info", "game.ready")
Log.setScopeLevel("game")
local scan = ShaderScan.new(Log.scope("shaders"))
scan:update(0)
Log.configure({ screen = { lines = 6 } })
local raster = PGM.decode("P2")
local cue = AudioDesign.render({ waveform = "noise", duration = 0.1 })
Shove.setResolution(320, 180, { fitMethod = "aspect" })
local inside, vx, vy = Shove.screenToViewport(2, 3)
local world = Scene3D.world()
world:addBox({ center = { x = 0, y = 1, z = 0 }, size = { x = 1, y = 1, z = 1 } })
local hit = world:raycast({ origin = { x = 0, y = 5, z = 0 }, direction = { x = 0, y = -1, z = 0 } }, 8)
local queue = BoundedQueue.new(8, { { amount = 1 } })
queue.drain(8, function(event)
  print(event.amount + 1)
end)
local pending = queue.pop()
if pending then
  local amount: number = pending.amount
  print(amount)
end
return { grouped, camera, item, shuffled, total, dice, visible, raster, cue, inside, vx, vy, hit }
"#;
        host.set_file(&main, source);
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            std::slice::from_ref(&main),
            &project_luau_settings(&config),
        )
        .unwrap();
        let first = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(first.analysis.status, LuauStatus::Checked);
        assert!(
            first.analysis.diagnostics.is_empty(),
            "{:?}",
            first.analysis.diagnostics
        );

        let negative = source
            .replace(
                "Tween.to(target, 1, { x = 3 })",
                "Tween.to(target, 1, { x = \"wrong\" })",
            )
            .replace(
                "animation:after(1, { x = 4 })",
                "animation:after(1, { x = false })",
            )
            .replace(
                "animation:after(target, 1, { x = 5 })",
                "animation:after(target, 1, { x = \"wrong\" })",
            )
            .replace(
                "group:to(target, 2, { x = 8 })",
                "group:to(target, 2, { x = false })",
            )
            .replace("style = \"platformer\"", "style = \"invalid\"")
            .replace(
                "Log.configure({ screen = { lines = 6 } })",
                "Log.configure({ screen = { lines = false } })",
            )
            .replace(
                "logger.event(\"debug\", \"item.health\", { hp = item.hp, enabled = true })",
                "logger.event(\"invalid\", \"item.health\", { hp = item.hp })",
            )
            .replace(
                "Log.setScopeLevel(\"game\", \"debug\")",
                "Log.setScopeLevel(\"game\", \"invalid\")",
            )
            .replace("PGM.decode(\"P2\")", "PGM.decode(false)")
            .replace("waveform = \"noise\"", "waveform = \"invalid\"")
            .replace("fitMethod = \"aspect\"", "fitMethod = \"invalid\"")
            .replace(
                "center = { x = 0, y = 1, z = 0 }",
                "center = { x = 0, y = false, z = 0 }",
            )
            .replace("print(event.amount + 1)", "event.amount = \"wrong\"");
        host.set_file(&main, &negative);
        let edited = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(edited.analysis.status, LuauStatus::Checked);
        let errors = edited
            .analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == LuauDiagnosticSeverity::Error)
            .collect::<Vec<_>>();
        for needle in [
            "Tween.to(target",
            "animation:after(1",
            "animation:after(target",
            "group:to",
            "Camera.new",
            "Log.configure",
            "logger.event",
            "Log.setScopeLevel",
            "PGM.decode",
            "AudioDesign.render",
            "Shove.setResolution",
            "world:addBox",
            "event.amount =",
        ] {
            let expected_line = negative[..negative.find(needle).unwrap()]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count() as u32;
            assert!(
                errors.iter().any(|diagnostic| diagnostic.module == main
                    && diagnostic.span.start.0 == expected_line),
                "missing original-span type error on {needle}: {errors:?}"
            );
        }
    }

    #[test]
    fn luau_game_catalog_object_pool_actual_context_and_cross_module_overlay() {
        use crate::analysis::luau_spike::{LuauQuery, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-object-pool");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let factory = root.join("src/factory.luau");
        let source = include_str!(
            "../../../../scripts/luau-migration/domains/object_pool/fixtures/cross-main.luau"
        )
        .replace(
            "local makePool = objectPool",
            r#"local makePool = require("tuaobjectpool")"#,
        );
        host.set_file(&main, &source);
        host.set_file(
            &factory,
            include_str!(
                "../../../../scripts/luau-migration/domains/object_pool/fixtures/factory.luau"
            ),
        );
        let definitions = generate_project_definitions(&config).unwrap();
        let query = |id: &str, needle: &str| {
            let offset = source.find(needle).unwrap() + "item.".len();
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation: None,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let queries = [
            query("callback", "item.hp +="),
            query("label", "item.label"),
            query("acquired", "item.hp\nreturn"),
        ];
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), factory.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let checked = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        let types = checked
            .analysis
            .queries
            .iter()
            .map(|query| (query.id.as_str(), query.ty.as_deref()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(types["callback"], Some("number"));
        assert_eq!(types["label"], Some("string"));
        assert_eq!(types["acquired"], Some("number"));
        assert!(checked
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "tuaobjectpool"));
        host.set_file(&factory, include_str!("../../../../scripts/luau-migration/domains/object_pool/fixtures/factory-edited.luau"));
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(edited.analysis.status, LuauStatus::Checked);
        let types = edited
            .analysis
            .queries
            .iter()
            .map(|query| (query.id.as_str(), query.ty.as_deref()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(types["callback"], Some("string"));
        assert_eq!(types["label"], Some("string"));
        assert_eq!(types["acquired"], Some("string"));
        let diagnostics = &edited.analysis.diagnostics;
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.module == main));
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.message.contains("number")));
        let metrics = edited
            .analysis
            .metrics
            .as_ref()
            .expect("native session metrics");
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");
    }

    #[test]
    fn luau_game_catalog_save_actual_context_and_historical_overlay() {
        use crate::analysis::luau_spike::{LuauQuery, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-save");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let schema = root.join("src/schema.luau");
        let definitions = generate_project_definitions(&config).unwrap();

        let query = |source: &str, id: &str, needle: &str| {
            let offset = source.find(needle).unwrap() + needle.find('.').unwrap() + 1;
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation: None,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), schema.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let profile = include_str!(
            "../../../../scripts/luau-migration/domains/save/fixtures/profile-main.luau"
        );
        host.set_file(&main, profile);
        let provider =
            include_str!("../../../../scripts/luau-migration/domains/save/fixtures/profile.luau")
                .replace("--!strict", "--!strict\nlocal Save = require(\"tuasave\")");
        host.set_file(&schema, provider);
        let queries = [
            query(profile, "state", "state.temp"),
            query(profile, "mode", "data.mode"),
            query(profile, "score", "data.score"),
            query(profile, "note", "data.note"),
        ];
        let checked = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        let types = checked
            .analysis
            .queries
            .iter()
            .map(|query| (query.id.as_str(), query.ty.as_deref()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(types["state"], Some("number"));
        assert_eq!(types["mode"], Some("\"ready\" | \"waiting\""));
        assert_eq!(types["score"], Some("number"));
        assert_eq!(types["note"], Some("string?"));
        assert!(checked
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "tuasave"));

        let history = include_str!(
            "../../../../scripts/luau-migration/domains/save/fixtures/history-main.luau"
        );
        host.set_file(&main, history);
        host.set_file(
            &schema,
            include_str!("../../../../scripts/luau-migration/domains/save/fixtures/history.luau"),
        );
        let queries = [query(history, "points", "old.points")];
        let first = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(first.analysis.status, LuauStatus::Checked);
        assert!(
            first.analysis.diagnostics.is_empty(),
            "{:?}",
            first.analysis.diagnostics
        );
        assert_eq!(first.analysis.queries[0].ty.as_deref(), Some("number"));
        host.set_file(
            &schema,
            include_str!(
                "../../../../scripts/luau-migration/domains/save/fixtures/history-edited.luau"
            ),
        );
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(edited.analysis.status, LuauStatus::Checked);
        assert_eq!(edited.analysis.queries[0].ty.as_deref(), Some("string"));
        let diagnostics = &edited.analysis.diagnostics;
        assert!(diagnostics.len() >= 2, "{diagnostics:?}");
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.module == main));
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("number")));
        let metrics = edited
            .analysis
            .metrics
            .as_ref()
            .expect("native session metrics");
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");
    }

    #[test]
    fn luau_game_catalog_state_machine_actual_context_and_overlay() {
        use crate::analysis::luau_spike::{
            LuauEditorOperation, LuauQuery, LuauQueryDetails, LuauStatus,
        };
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-state-machine");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let provider = root.join("src/machine.luau");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), provider.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let query = |source: &str, id: &str, needle: &str, relative: usize, operation| {
            let offset = source.find(needle).unwrap() + relative;
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let conditional = include_str!(
            "../../../../scripts/luau-migration/domains/state_machine/fixtures/conditional-import.luau"
        );
        host.set_file(&main, conditional);
        host.set_file(&provider, "return {}\n");
        let queries = [
            query(conditional, "from", "from ==", 1, None),
            query(conditional, "to", "to ==", 1, None),
        ];
        let context = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(context.analysis.status, LuauStatus::Checked);
        assert!(
            context.analysis.diagnostics.is_empty(),
            "{:?}",
            context.analysis.diagnostics
        );
        for answer in &context.analysis.queries {
            assert_eq!(answer.ty.as_deref(), Some("\"closed\" | \"open\""));
        }
        assert!(context
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "tuastatemachine"));

        let static_methods = include_str!(
            "../../../../scripts/luau-migration/domains/state_machine/fixtures/module-method.luau"
        );
        host.set_file(&main, static_methods);
        let queries = [query(
            static_methods,
            "destination",
            "return result, canOpen, destination",
            26,
            None,
        )];
        let methods = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert!(
            methods.analysis.diagnostics.is_empty(),
            "{:?}",
            methods.analysis.diagnostics
        );
        assert_eq!(
            methods.analysis.queries[0].ty.as_deref(),
            Some("(\"closed\" | \"open\")?")
        );

        let cross = include_str!(
            "../../../../scripts/luau-migration/domains/state_machine/fixtures/cross-main.luau"
        );
        let authored_provider = include_str!(
            "../../../../scripts/luau-migration/domains/state_machine/fixtures/machine.luau"
        );
        host.set_file(&main, cross);
        host.set_file(&provider, authored_provider);
        let queries = [
            query(cross, "current", "machine.current", 8, None),
            query(
                cross,
                "origin",
                "machine:start",
                9,
                Some(LuauEditorOperation::Definition),
            ),
        ];
        let initial = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(initial.analysis.status, LuauStatus::Checked);
        assert!(
            initial.analysis.diagnostics.is_empty(),
            "{:?}",
            initial.analysis.diagnostics
        );
        assert_eq!(
            initial.analysis.queries[0].ty.as_deref(),
            Some("\"idle\" | \"running\"")
        );
        let Some(LuauQueryDetails::Definition { locations, .. }) =
            &initial.analysis.queries[1].details
        else {
            panic!(
                "missing derived event definition: {:?}",
                initial.analysis.queries[1]
            );
        };
        assert!(
            locations.iter().any(|location| {
                let crate::analysis::luau_spike::LuauBytePosition(line, col) = location.span.start;
                let crate::analysis::luau_spike::LuauBytePosition(end_line, end_col) =
                    location.span.end;
                location.module == provider
                    && line == end_line
                    && authored_provider
                        .lines()
                        .nth(line as usize)
                        .and_then(|line| line.get(col as usize..end_col as usize))
                        == Some("\"start\"")
            }),
            "{locations:?}"
        );
        host.set_file(
            &provider,
            include_str!(
            "../../../../scripts/luau-migration/domains/state_machine/fixtures/machine-edited.luau"
        ),
        );
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(edited.analysis.status, LuauStatus::Checked);
        assert_eq!(
            edited.analysis.queries[0].ty.as_deref(),
            Some("\"idle\" | \"playing\"")
        );
        assert_eq!(
            edited.analysis.diagnostics.len(),
            2,
            "{:?}",
            edited.analysis.diagnostics
        );
        assert!(edited
            .analysis
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.module == main));
        let metrics = edited
            .analysis
            .metrics
            .as_ref()
            .expect("native session metrics");
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");
    }

    #[test]
    fn luau_game_catalog_behavior_tree_actual_context_ecs_and_overlay() {
        use crate::analysis::luau_spike::{LuauQuery, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-behavior");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let provider = root.join("src/brain.luau");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), provider.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let query = |source: &str, id: &str, needle: &str, relative: usize| {
            let offset = source.find(needle).unwrap() + relative;
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation: None,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let hooks = include_str!(
            "../../../../scripts/luau-migration/domains/behavior_tree/fixtures/hooks-main.luau"
        );
        host.set_file(&main, hooks);
        host.set_file(
            &provider,
            include_str!(
                "../../../../scripts/luau-migration/domains/behavior_tree/fixtures/hooks.luau"
            ),
        );
        let queries = [
            query(hooks, "actor", "actor.health -=", 7),
            query(hooks, "exit", "actor.label", 7),
            query(hooks, "runner", "runner.context.health", 16),
        ];
        let checked = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        let types = checked
            .analysis
            .queries
            .iter()
            .map(|query| (query.id.as_str(), query.ty.as_deref()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(types["actor"], Some("number"));
        assert_eq!(types["exit"], Some("string"));
        assert_eq!(types["runner"], Some("number"));
        assert!(checked
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "tuabehavior"));
        host.set_file(
            &provider,
            include_str!(
            "../../../../scripts/luau-migration/domains/behavior_tree/fixtures/hooks-edited.luau"
        ),
        );
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(edited.analysis.status, LuauStatus::Checked);
        let types = edited
            .analysis
            .queries
            .iter()
            .map(|query| (query.id.as_str(), query.ty.as_deref()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(types["actor"], Some("string"));
        assert_eq!(types["runner"], Some("string"));
        assert_eq!(
            edited.analysis.diagnostics.len(),
            2,
            "{:?}",
            edited.analysis.diagnostics
        );
        let metrics = edited
            .analysis
            .metrics
            .as_ref()
            .expect("native session metrics");
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");

        let ecs = include_str!(
            "../../../../scripts/luau-migration/domains/behavior_tree/fixtures/ecs.luau"
        );
        host.set_file(&main, ecs);
        let queries = [
            query(ecs, "health", "brain.context.health", 15),
            query(ecs, "label", "brain.runner.context.label", 22),
        ];
        let combination = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(combination.analysis.status, LuauStatus::Checked);
        assert!(
            combination.analysis.diagnostics.is_empty(),
            "{:?}",
            combination.analysis.diagnostics
        );
        assert_eq!(
            combination.analysis.queries[0].ty.as_deref(),
            Some("number")
        );
        assert_eq!(
            combination.analysis.queries[1].ty.as_deref(),
            Some("string")
        );
    }

    #[test]
    fn luau_game_catalog_input_actual_names_packs_and_overlay() {
        use crate::analysis::luau_spike::{
            LuauEditorOperation, LuauQuery, LuauQueryDetails, LuauStatus,
        };
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-input");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: "luajit".into(),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let provider = root.join("src/bindings.luau");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), provider.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let query = |source: &str, id: &str, needle: &str, relative: usize, operation| {
            let offset = source.find(needle).unwrap() + relative;
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let basic =
            include_str!("../../../../scripts/luau-migration/domains/input/fixtures/basic.luau");
        host.set_file(&main, basic);
        host.set_file(&provider, "return {}\n");
        let queries = [
            query(basic, "source", "\"key:left\"", 5, None),
            query(basic, "pair", "\"left\", \"right\"", 2, None),
            query(
                basic,
                "signature",
                "controls:get(\"move\")",
                15,
                Some(LuauEditorOperation::Signature),
            ),
        ];
        let checked = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        let source = &checked.analysis.queries[0].completions;
        assert!(
            source.keys().any(|name| name.contains("key:right")),
            "{source:?}"
        );
        let pair = &checked.analysis.queries[1].completions;
        assert!(pair.keys().any(|name| name.contains("right")), "{pair:?}");
        let Some(LuauQueryDetails::Signature { signatures, .. }) =
            &checked.analysis.queries[2].details
        else {
            panic!(
                "missing actual Input signatures: {:?}",
                checked.analysis.queries[2]
            );
        };
        assert_eq!(signatures.len(), 3, "{signatures:?}");
        assert!(
            signatures
                .iter()
                .any(|signature| signature.label.contains("number, number")),
            "{signatures:?}"
        );

        let cross = include_str!(
            "../../../../scripts/luau-migration/domains/input/fixtures/cross-main.luau"
        );
        host.set_file(&main, cross);
        host.set_file(
            &provider,
            include_str!("../../../../scripts/luau-migration/domains/input/fixtures/bindings.luau"),
        );
        let queries = [query(cross, "y", "number = y", 9, None)];
        let initial = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert!(
            initial.analysis.diagnostics.is_empty(),
            "{:?}",
            initial.analysis.diagnostics
        );
        assert_eq!(initial.analysis.queries[0].ty.as_deref(), Some("number"));
        assert!(initial
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "baton"));
        host.set_file(
            &provider,
            include_str!(
                "../../../../scripts/luau-migration/domains/input/fixtures/bindings-edited.luau"
            ),
        );
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(edited.analysis.status, LuauStatus::Checked);
        assert_eq!(edited.analysis.queries[0].ty.as_deref(), Some("nil"));
        assert_eq!(
            edited.analysis.diagnostics.len(),
            3,
            "{:?}",
            edited.analysis.diagnostics
        );
        let metrics = edited
            .analysis
            .metrics
            .as_ref()
            .expect("native session metrics");
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");
    }

    #[test]
    fn luau_game_catalog_love_keyboard_and_input_joystick_actual_contracts() {
        use crate::analysis::luau_spike::LuauStatus;
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        let root = std::path::PathBuf::from("fixture/native-love-input");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: "love11-luajit".into(),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            std::slice::from_ref(&main),
            &project_luau_settings(&config),
        )
        .unwrap();
        host.set_file(
            &main,
            r#"local first: boolean = love.keyboard.isDown("left")
local multi: boolean = love.keyboard.isDown("left", "right", "space")
local keys: boolean = love.keyboard.isDown({ "left", "right" })
local scans: boolean = love.keyboard.isScancodeDown({ "w", "s" })
local joysticks = love.joystick.getJoysticks()
local controls = input({ controls = { confirm = { "button:a" } }, joystick = joysticks[1] })
controls:keypressed("return", "return", false)
controls:keyreleased("return", "return")
controls:keypressed("space")
controls:keyreleased("space")
controls:attach()
controls:detach()
controls:mousepressed(1)
controls:mousereleased(1)
controls:gamepadpressed(joysticks[1], "a")
controls:gamepadreleased(joysticks[1], "a")
controls:joystickpressed(joysticks[1], 1)
controls:joystickreleased(joysticks[1], 1)
local scroll = input({ controls = { zoom = { "wheel:up", "wheel:down", "wheel:left", "wheel:right" } } })
scroll:wheelmoved(0, 0.25)
local dx: number, dy: number = scroll:wheelDelta()
return first, multi, keys, scans, controls:get("confirm")
"#,
        );
        let checked = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        host.set_file(
            &main,
            r#"love.keyboard.isDown("notARealKey")
love.keyboard.isDown("left", "notARealKey")
love.keyboard.isDown({ "left", "notARealKey" })
love.keyboard.isDown(3)
love.keyboard.isScancodeDown("notAScancode")
input({ controls = { confirm = { "button:a" } }, joystick = 42 })
local controls = input({ controls = { confirm = { "key:space" } } })
controls:keypressed("space", "space", 1)
controls:keyreleased(false)
controls:mousepressed("1")
controls:gamepadpressed(love.joystick.getJoysticks()[1], 1)
controls:joystickreleased(1, 2)
controls:wheelmoved(1, false)
input({ controls = { zoom = { "wheel:sideways" } } })
"#,
        );
        let invalid = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(invalid.analysis.status, LuauStatus::Checked);
        assert_eq!(
            invalid.analysis.diagnostics.len(),
            13,
            "{:?}",
            invalid.analysis.diagnostics
        );
    }

    #[test]
    fn luau_game_catalog_stock_overloads_and_read_only_scene_inputs() {
        use crate::analysis::luau_spike::{LuauDiagnosticOrigin, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-stock-options");
        let mut config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        config.scene3d.enabled = true;
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            std::slice::from_ref(&main),
            &project_luau_settings(&config),
        )
        .unwrap();
        let source = r#"local canvas = love.graphics.newCanvas(16, 16)
local canvasWithSettings = love.graphics.newCanvas(16, 16, { dpiscale = 1 })
love.graphics.setBlendMode("add")
love.graphics.setBlendMode("add", "premultiplied")
local batch = love.graphics.newSpriteBatch(love.graphics.newImage(love.image.newImageData(1, 1)))
local quads = love.graphics.newMesh(4)
quads:setVertices(love.data.newByteData(128), 1, 2)
quads:setVertex(1, 0, 0, 0, 0)
local vx, vy, vu, vv = quads:getVertex(1)
local encoded: FileData = love.image.newImageData(1, 1):encode("png")
love.graphics.setCanvas(canvas, 1)
love.graphics.points({ 0, 0 })
print(batch, vx + vy + vu + vv, encoded)
local pixels = love.image.newImageData(2, 2)
local typedPixels = love.image.newImageData(2, 2, "rgba8", string.rep("\0", 16))
local _, _, flags = love.window.getMode()
local vsync: number = flags.vsync
local formats = love.graphics.getCanvasFormats()
local depth: boolean? = formats.depth24
local mesh = love.graphics.newMesh(3, "triangles", "dynamic")
mesh:setVertices({ { 0, 0 }, { 1, 0 }, { 1, 1 } })
function love.load(arguments, unfilteredArguments)
  local first: string? = arguments[1]
  local executable: string? = unfilteredArguments[0]
  if first and executable then
    print(first:upper(), executable:lower())
  end
end
function love.update(dt)
  print(dt * 60)
end
local material = { color = { 1, 0, 0 }, ditherLevels = 5 }
local box = {
  center = { x = 0, y = 1, z = 0 },
  size = { x = 1, y = 2, z = 1 },
  material = material,
  layer = "crate",
  visible = false,
  yaw = 0,
}
local world = Scene3D.world()
local emptyWorld = Scene3D.world({})
local daylightWorld = Scene3D.world({ lighting = "daylight" })
local provided: SceneWorldOptions = { particleLimit = 16 }
local typedWorld = Scene3D.world(provided)
provided.particleLimit = 32
local field = world:addParticleField({
  position = { x = 0, y = 0, z = 0 },
  count = 3,
  lifetime = 1,
  size = 1,
})
field:setPosition({ x = 1, y = 0, z = 0 })
world:addBox(box)
local function draw(model: SceneStaticModel, frame: SceneFrame)
  local pose = model:fitBox(box)
  pose.yaw = 1 -- Returned pose remains mutable.
  model:draw(frame, pose)
  local inferredPose = { position = { x = 2, y = 0, z = 1 }, yaw = 0 }
  model:draw(frame, inferredPose)
end
return canvas, canvasWithSettings, pixels, typedPixels, vsync, draw
"#;
        host.set_file(&main, source);
        let checked = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        let invalid_source = source
            .replace("first: string?", "first: boolean")
            .replace("executable: string?", "executable: string")
            .replace("print(dt * 60)", "local wrong: string = dt")
            .replace("\"rgba8\"", "\"not-a-pixel-format\"")
            .replace("color = { 1, 0, 0 }", "color = { false, 0, 0 }")
            .replace("pose.yaw = 1", "pose.yaw = false")
            .replace("lighting = \"daylight\"", "lighting = \"invalid\"")
            .replace("count = 3", "count = false");
        host.set_file(&main, invalid_source);
        let invalid = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(invalid.analysis.status, LuauStatus::Checked);
        assert!(
            invalid
                .analysis
                .diagnostics
                .iter()
                .filter(|error| error.origin == LuauDiagnosticOrigin::Type)
                .count()
                >= 8,
            "{:?}",
            invalid.analysis.diagnostics
        );
    }

    #[test]
    fn luau_game_catalog_audio_actual_context_and_overlay() {
        use crate::analysis::luau_spike::{LuauQuery, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        let root = std::path::PathBuf::from("fixture/native-audio");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: "love11-luajit".into(),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let provider = root.join("src/factory.luau");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), provider.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let query = |source: &str, id: &str, needle: &str, relative: usize| {
            let offset = source.find(needle).unwrap() + relative;
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation: None,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let cross = include_str!(
            "../../../../scripts/luau-migration/domains/audio/fixtures/cross-main.luau"
        );
        let explicit = |source: &str| {
            source.replace(
                "return audioSystem(",
                "local create = require(\"tuaaudio\")\nreturn create(",
            )
        };
        host.set_file(&main, cross);
        host.set_file(
            &provider,
            explicit(include_str!(
                "../../../../scripts/luau-migration/domains/audio/fixtures/factory.luau"
            )),
        );
        let queries = [
            query(cross, "event", "event.voice", 2),
            query(cross, "cue", "\"jump\"", 2),
            query(cross, "bus", "\"sfx\"", 2),
        ];
        let initial = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(initial.analysis.status, LuauStatus::Checked);
        assert!(
            initial.analysis.diagnostics.is_empty(),
            "{:?}",
            initial.analysis.diagnostics
        );
        assert_eq!(
            initial.analysis.queries[0].ty.as_deref(),
            Some("AudioVoiceStartedEvent")
        );
        assert!(initial
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "tuaaudio"));
        assert!(
            initial.analysis.queries[1]
                .completions
                .keys()
                .any(|name| name.contains("jump")),
            "{:?}",
            initial.analysis.queries[1]
        );
        assert!(
            initial.analysis.queries[2]
                .completions
                .keys()
                .any(|name| name.contains("sfx")),
            "{:?}",
            initial.analysis.queries[2]
        );

        host.set_file(
            &provider,
            explicit(include_str!(
                "../../../../scripts/luau-migration/domains/audio/fixtures/factory-edited.luau"
            )),
        );
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(
            edited.analysis.diagnostics.len(),
            5,
            "{:?}",
            edited.analysis.diagnostics
        );
        assert_eq!(
            edited.analysis.queries[0].ty.as_deref(),
            Some("AudioVoiceStartedEvent")
        );
        let metrics = edited.analysis.metrics.as_ref().unwrap();
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");

        for (source, expected) in [
            (
                include_str!("../../../../scripts/luau-migration/domains/audio/fixtures/main.luau"),
                0,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/negative.luau"
                ),
                14,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/arity-negative.luau"
                ),
                7,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/computed-options.luau"
                ),
                0,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/computed-fade-negative.luau"
                ),
                1,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/dynamic.luau"
                ),
                0,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/union.luau"
                ),
                0,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/audio/fixtures/union-negative.luau"
                ),
                4,
            ),
        ] {
            host.set_file(&main, source);
            let checked = host
                .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
                .unwrap();
            assert_eq!(checked.analysis.status, LuauStatus::Checked);
            assert_eq!(
                checked.analysis.diagnostics.len(),
                expected,
                "{source}\n{:?}",
                checked.analysis.diagnostics
            );
        }
    }

    #[test]
    fn luau_game_catalog_shaderscan_actual_callbacks_and_nullable_overlay() {
        use crate::analysis::luau_spike::{LuauQuery, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        let root = std::path::PathBuf::from("fixture/native-shaderscan");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: "love11-luajit".into(),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        assert_eq!(
            qualified_game_runtime(&config, "ShaderScan"),
            Some(crate::builtin_module::SHADER_SCAN.runtime)
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let provider = root.join("src/scanner.luau");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), provider.clone()],
            &project_luau_settings(&config),
        )
        .unwrap();
        let query = |source: &str, id: &str, needle: &str, relative: usize| {
            let offset = source.find(needle).unwrap() + relative;
            let before = &source[..offset];
            LuauQuery {
                id: id.to_owned(),
                complete: true,
                operation: None,
                options: None,
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
            }
        };
        let cross = include_str!(
            "../../../../scripts/luau-migration/domains/shaderscan/fixtures/import-main.luau"
        );
        host.set_file(&main, cross);
        host.set_file(
            &provider,
            "local Scanner = require(\"tuashaderscan\")\nreturn Scanner.new()\n",
        );
        let queries = [
            query(cross, "name", "print(name", 7),
            query(cross, "replacement", "replacement:send", 4),
            query(cross, "previous", "if previous", 6),
        ];
        let checked = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        assert_eq!(checked.analysis.queries[0].ty.as_deref(), Some("string"));
        assert_eq!(checked.analysis.queries[1].ty.as_deref(), Some("Shader"));
        assert_eq!(checked.analysis.queries[2].ty.as_deref(), Some("Shader?"));
        assert!(checked
            .requires
            .iter()
            .any(|edge| edge.module.canonical_runtime_key == "tuashaderscan"));
        host.set_file(
            &provider,
            include_str!(
                "../../../../scripts/luau-migration/domains/shaderscan/fixtures/scanner-shadow.luau"
            ),
        );
        let edited = host
            .luau_project_analysis(&workspace, &main, &queries, &definitions, &effective, None)
            .unwrap();
        assert_eq!(
            edited.analysis.diagnostics.len(),
            3,
            "{:?}",
            edited.analysis.diagnostics
        );
        let metrics = edited
            .analysis
            .metrics
            .as_ref()
            .expect("retained native session metrics");
        assert!(!metrics.frontend_rebuilt, "{metrics:?}");
        assert_eq!(metrics.received_sources, 1, "{metrics:?}");

        host.set_file(
            &provider,
            include_str!(
                "../../../../scripts/luau-migration/domains/shaderscan/fixtures/scanner.luau"
            ),
        );
        let lookup = r#"local scanner = require("scanner")
local wave = scanner.s.wave
if wave then
  print(wave:hasUniform("time"))
  ShaderScan.safe_send(wave, "optional", 1)
end
return wave
"#;
        host.set_file(&main, lookup);
        let checked = host
            .luau_project_analysis(
                &workspace,
                &main,
                &[query(lookup, "lookup", "return wave", 8)],
                &definitions,
                &effective,
                None,
            )
            .unwrap();
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        assert_eq!(checked.analysis.queries[0].ty.as_deref(), Some("Shader?"));

        let preload = include_str!(
            "../../../../scripts/luau-migration/domains/shaderscan/fixtures/preload.luau"
        );
        host.set_file(&main, preload);
        let checked = host
            .luau_project_analysis(
                &workspace,
                &main,
                &[query(preload, "state", "state.completed", 2)],
                &definitions,
                &effective,
                None,
            )
            .unwrap();
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );
        assert_eq!(
            checked.analysis.queries[0].ty.as_deref(),
            Some("ShaderScanPreloadJob")
        );
        for (source, expected) in [
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/shaderscan/fixtures/negative.luau"
                ),
                4,
            ),
            (
                include_str!(
                    "../../../../scripts/luau-migration/domains/shaderscan/fixtures/preload-negative.luau"
                ),
                3,
            ),
        ] {
            host.set_file(&main, source);
            let invalid = host
                .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
                .unwrap();
            assert_eq!(
                invalid.analysis.diagnostics.len(),
                expected,
                "{:?}",
                invalid.analysis.diagnostics
            );
        }
    }

    #[test]
    fn luau_project_checks_generated_catalog_with_actual_native_engine() {
        use crate::analysis::luau_spike::LuauStatus;
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::{Path, PathBuf};

        let root = PathBuf::from("fixture/native-catalog");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let components = root.join("src/components.luau");
        host.set_file(
            &components,
            r#"local Position = ECS.component("Position", { x = "number" })
return { Position = Position }
"#,
        );
        host.set_file(
            &main,
            r#"local components = require("./components")
local image = love.graphics.newImage("test.png")
local width: number = image:getWidth()
local point = vec2(1, 2) + vec2(3, 4)
local length: number = point.length
local world = ECS.world()
local entity = world:create()
world:add(entity, components.Position, { x = length })
local value = world:get(entity, components.Position)
if value then
  value.x += width
end
local game = store({ score = 0 })
game:watch("score", function(score, previous, state)
  local sum: number = score + previous + state.score
  print(sum)
end)
local bus = signal()
bus:emit("changed", width)
bus:on("changed", function(amount)
  local count: number = amount
  print(count)
end)
return point
"#,
        );
        let settings = project_luau_settings(&config);
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &[main.clone(), components.clone()],
            &settings,
        )
        .unwrap();
        let definitions = generate_project_definitions(&config).unwrap();
        if let Some(path) = std::env::var_os("TUA_LUAU_DEFINITIONS_EVIDENCE") {
            std::fs::write(path, &definitions)
                .expect("write requested generated-definition evidence");
        }
        let facts = host
            .luau_project_analysis(
                &workspace,
                Path::new(&main),
                &[],
                &definitions,
                &effective,
                None,
            )
            .unwrap();
        assert_eq!(
            facts.analysis.status,
            LuauStatus::Checked,
            "{:#?}",
            facts.analysis.diagnostics
        );
        assert!(
            facts.analysis.diagnostics.is_empty(),
            "{:#?}",
            facts.analysis.diagnostics
        );
        assert_eq!(facts.requires.len(), 1);
        assert_eq!(facts.requires[0].module.canonical_runtime_key, "components");
        let warm = host
            .luau_project_analysis(
                &workspace,
                Path::new(&main),
                &[],
                &definitions,
                &effective,
                None,
            )
            .unwrap();
        assert_eq!(warm.analysis.diagnostics, facts.analysis.diagnostics);
        assert_eq!(warm.requires, facts.requires);
    }
    #[test]
    fn luau_game_catalog_love_conf_actual_initial_state_and_disable() {
        use crate::analysis::luau_spike::{LuauQuery, LuauStatus};
        use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};
        use std::path::PathBuf;

        let root = PathBuf::from("fixture/native-love-conf");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: "love11-luajit".into(),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let path = root.join("src/conf.tua");
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = crate::analysis::luau_project_config::effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            std::slice::from_ref(&path),
            &project_luau_settings(&config),
        )
        .unwrap();
        let good = r#"local defaults = { title = "Demo", mic = false }
function love.conf(t)
  t.window.title = defaults.title
  t.window.icon = nil
  t.audio.mic = defaults["mic"]
  t.audio.mixwithsystem = false
  t.window.width = 640
  t.window.height = 480
  t.modules.audio = false
  local width: number = t.window.width
  t.window = false
end
"#;
        host.set_file(&path, good);
        let checked = host
            .luau_project_analysis(&workspace, &path, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        assert!(
            checked.analysis.diagnostics.is_empty(),
            "{:?}",
            checked.analysis.diagnostics
        );

        let bad = "function love.conf(t)\n  t.window.msaa = \"12\"\n  t.window.fullscreentype = \"borderless\"\n  local disabled: boolean = false\n  t.window = disabled\n  t.window = false\n  t.window.title = \"bad\"\nend\n";
        host.set_file(&path, bad);
        let checked = host
            .luau_project_analysis(&workspace, &path, &[], &definitions, &effective, None)
            .unwrap();
        for line in [1, 2, 4, 6] {
            assert!(
                checked
                    .analysis
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.module == path && diagnostic.span.start.0 == line),
                "{:?}",
                checked.analysis.diagnostics
            );
        }
        for (before, expected) in [
            ("", true),
            ("  t.window = false\n", false),
            ("  t.window = nil\n", false),
        ] {
            let source = format!("function love.conf(t)\n{before}  local width = t.window.\nend\n");
            let line = source
                .lines()
                .position(|line| line.ends_with("window."))
                .unwrap();
            host.set_file(&path, &source);
            let query = LuauQuery {
                id: "window".into(),
                position: crate::SourcePosition {
                    line: line + 1,
                    column: source.lines().nth(line).unwrap().chars().count() + 1,
                },
                complete: true,
                operation: None,
                options: None,
            };
            let result = host
                .luau_editor_analysis(&workspace, &path, &[query], &definitions, &effective, None)
                .unwrap();
            assert_eq!(
                result.analysis.status,
                LuauStatus::Checked,
                "{:?}",
                result.analysis
            );
            assert_eq!(
                result.analysis.queries[0].completions.contains_key("width"),
                expected,
                "{:?}",
                result.analysis.queries
            );
        }
    }
}

#[test]
fn layout_field_navigation_uses_exact_declaring_records() {
    for (owner, field) in [
        ("Layout", "inspect"),
        ("LayoutEntry", "width"),
        ("LayoutNode", "arrange"),
    ] {
        let (doc, span) = layout_field_document(owner, field).unwrap();
        let line = doc.lines().nth(span.start.line - 1).unwrap();
        assert_eq!(&line[span.start.column - 1..span.end.column - 1], field);
    }
    assert!(layout_field_document("LayoutGrid", "arrange").is_none());
    assert!(layout_field_document("Layout", "ins").is_none());
    assert!(layout_field_document("Layout", "../inspect").is_none());
}
