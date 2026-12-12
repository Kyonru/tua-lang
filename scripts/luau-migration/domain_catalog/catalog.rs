//! M1-only projection of a small, pinned source-backed domain slice. The
//! legacy general resolver/checker is intentionally never called.
use full_moon::ast::{Expression, LastStmt, Stmt, Var};
use full_moon::node::Node;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use tua_core::{
    parse_config, parse_lua_source, LuaDocAnnotationKind, SourcePosition, SourceSpan, TuaType,
};

// The generated catalog modules contain data and simple lookup functions.
// Reuse them unmodified; these shape-only mirrors supply their private record
// types without linking the old inference path.
#[allow(dead_code)]
mod lua {
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct LuaSignature {
        pub label: &'static str,
        pub documentation: &'static str,
        pub parameters: &'static [LuaSignatureParameter],
    }
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct LuaSignatureParameter {
        pub label: &'static str,
        pub documentation: &'static str,
    }
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct LuaItem {
        pub label: &'static str,
        pub kind: LuaItemKind,
        pub detail: &'static str,
        pub documentation: &'static str,
    }
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum LuaItemKind {
        Function,
        Keyword,
        Module,
        Value,
    }
}
#[allow(dead_code)]
#[path = "../../../crates/tua-core/src/love_api_extra.rs"]
mod love_api_extra;
#[allow(dead_code)]
#[path = "../../../crates/tua-core/src/love_api_signatures.rs"]
mod love_api_signatures;

// Reuse the actual standalone GLSL scanner and include expansion against
// immutable strings. The scanner's disk-read entrypoint is unused here.
#[allow(dead_code)]
mod input_limits {
    pub(crate) fn observe_read(path: &std::path::Path) -> &std::path::Path {
        path
    }
}
#[allow(dead_code)]
#[path = "../../../crates/tua-core/src/asset/shader_includes.rs"]
mod shader_includes;
#[allow(dead_code)]
#[path = "../../../crates/tua-core/src/asset/shader_uniforms.rs"]
mod shader_uniforms;

const SIGNATURES_PATH: &str = "crates/tua-core/src/love_api_signatures.rs";
const EXTRA_PATH: &str = "crates/tua-core/src/love_api_extra.rs";
const SIGNATURES_SOURCE: &str = include_str!("../../../crates/tua-core/src/love_api_signatures.rs");
const EXTRA_SOURCE: &str = include_str!("../../../crates/tua-core/src/love_api_extra.rs");

fn span_json(span: SourceSpan) -> Value {
    json!([
        [span.start.line, span.start.column],
        [span.end.line, span.end.column]
    ])
}

fn source_span(source: &str, start: usize, end: usize) -> Value {
    let position = |offset| {
        let before = &source[..offset];
        json!([
            before.bytes().filter(|&byte| byte == b'\n').count() + 1,
            before.rsplit('\n').next().unwrap_or("").chars().count() + 1
        ])
    };
    json!([position(start), position(end)])
}

fn signature_params(signature: &lua::LuaSignature) -> Vec<String> {
    signature
        .parameters
        .iter()
        .map(|parameter| {
            let (name, ty) = parameter.label.split_once(": ").expect("catalog parameter");
            // Generic table contracts stay open but explicitly unknown at this
            // spike boundary. No known named/primitive type becomes any.
            let ty = if ty == "table" { "CatalogTable" } else { ty };
            if let Some(name) = name.strip_suffix('?') {
                format!("{name}: ({ty})?")
            } else {
                format!("{name}: {ty}")
            }
        })
        .collect()
}

fn signature_returns(signature: &lua::LuaSignature) -> String {
    let Some((_, returns)) = signature.label.rsplit_once("): ") else {
        return "()".into();
    };
    if returns.contains(", ") {
        format!("({returns})")
    } else {
        returns.to_owned()
    }
}

fn catalog_type(signature: &lua::LuaSignature) -> String {
    let params = signature_params(signature).join(", ");
    format!("(({params}) -> {})", signature_returns(signature))
}

fn catalog_origin(target: &str, signature: &lua::LuaSignature) -> Value {
    let arm = format!("r\"{target}\" => ");
    let arm_start = SIGNATURES_SOURCE.find(&arm).expect("catalog arm");
    let label = format!("r\"{}\"", signature.label);
    let label_start = arm_start
        + SIGNATURES_SOURCE[arm_start..]
            .find(&label)
            .expect("signature");
    json!({
        "target": target,
        "label": signature.label,
        "documentation": signature.documentation,
        "parameters": signature.parameters.iter().map(|p| json!({"label": p.label, "documentation": p.documentation})).collect::<Vec<_>>(),
        "source": SIGNATURES_PATH,
        "span": source_span(SIGNATURES_SOURCE, label_start + 2, label_start + label.len() - 1),
        "virtual_uri": format!("tua:/builtins/{}.tua", target.replace(':', ".")),
    })
}

fn catalog_signatures(target: &str, origins: &mut Vec<Value>) -> &'static [lua::LuaSignature] {
    let signatures =
        love_api_signatures::signatures_for_target(target).expect("fixture catalog entry");
    origins.extend(
        signatures
            .iter()
            .map(|signature| catalog_origin(target, signature)),
    );
    signatures
}

fn properties(target: &str, origins: &mut Vec<Value>) -> String {
    catalog_signatures(target, origins)
        .iter()
        .map(catalog_type)
        .collect::<Vec<_>>()
        .join(" & ")
}

fn enum_type(name: &str, origins: &mut Vec<Value>) -> String {
    let values = love_api_extra::enum_value_items(name, "");
    assert!(!values.is_empty());
    for item in &values {
        let marker = format!("type_name: r\"{name}\"");
        let label = format!("label: r\"{}\"", item.label);
        let start = EXTRA_SOURCE
            .match_indices(&marker)
            .find_map(|(offset, _)| {
                let remaining = &EXTRA_SOURCE[offset..];
                let end = remaining.find("},").unwrap();
                remaining[..end]
                    .find(&label)
                    .map(|label_offset| offset + label_offset + "label: r\"".len())
            })
            .expect("enum value anchor");
        origins.push(json!({
            "type": name,
            "value": item.label,
            "source": EXTRA_PATH,
            "span": source_span(EXTRA_SOURCE, start, start + item.label.len()),
            "documentation": item.documentation,
        }));
    }
    format!(
        "export type {name} = {}",
        values
            .iter()
            .map(|v| json!(v.label).to_string())
            .collect::<Vec<_>>()
            .join(" | ")
    )
}

fn parent(name: &str) -> Option<&'static str> {
    let hierarchy = love_api_extra::type_supertypes();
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
    assert!(direct.len() <= 1, "non-single inheritance not qualified");
    direct.first().copied()
}

fn catalog_class(name: &str, methods: &[&str], definitions: &mut String, origins: &mut Vec<Value>) {
    assert!(
        love_api_extra::type_names().contains(&name),
        "unknown class"
    );
    definitions.push_str(&format!("declare class {name}"));
    if let Some(base) = parent(name) {
        definitions.push_str(&format!(" extends {base}"));
        let marker = format!("(r\"{name}\", r\"{base}\")");
        let start = EXTRA_SOURCE.find(&marker).unwrap();
        origins.push(json!({"class":name, "parent":base, "source":EXTRA_PATH, "span":source_span(EXTRA_SOURCE,start,start + marker.len())}));
    }
    definitions.push('\n');
    for method in methods {
        let target = format!("{name}:{method}");
        for signature in catalog_signatures(&target, origins) {
            let params = signature_params(signature);
            let extra = if params.is_empty() {
                String::new()
            } else {
                format!(", {}", params.join(", "))
            };
            definitions.push_str(&format!(
                "  function {method}(self{extra}): {}\n",
                signature_returns(signature)
            ));
        }
    }
    definitions.push_str("end\n");
}

fn shader_value_type(glsl: &str) -> Option<&'static str> {
    match glsl {
        "number" | "float" | "int" | "uint" => Some("number"),
        "bool" => Some("boolean"),
        "vec2" | "vec3" | "vec4" | "ivec2" | "ivec3" | "ivec4" | "uvec2" | "uvec3" | "uvec4" => {
            Some("{number}")
        }
        "bvec2" | "bvec3" | "bvec4" => Some("{boolean}"),
        "mat2" | "mat3" => Some("{number} | {{number}}"),
        "mat4" => Some("{number} | {{number}} | Transform"),
        "Image" | "sampler2D" => Some("Image | Canvas"),
        _ => None,
    }
}

fn shader_projection(request: &Value, definitions: &mut String) -> Value {
    let name = request["class"].as_str().unwrap();
    let model;
    let mut sources: BTreeMap<PathBuf, Value> = BTreeMap::new();
    let inline = request.get("inline_origin");
    let root = Path::new("@immutable-shader-snapshot");
    let entry = request["entry"].as_str().unwrap();
    if inline.is_some() {
        model = shader_uniforms::shader_uniforms(request["source"].as_str().unwrap())
            .expect("supported inline fixture");
    } else {
        for (relative, file) in request["files"].as_object().unwrap() {
            sources.insert(root.join(relative), file.clone());
        }
        let source = sources[&root.join(entry)]["source"].as_str().unwrap();
        let expanded =
            shader_includes::expand_shader_includes(root, Path::new(entry), source, |path| {
                sources
                    .get(path)
                    .and_then(|file| file["source"].as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| "not in immutable snapshot".to_owned())
            })
            .expect("confined shader fixture");
        model = shader_uniforms::shader_uniforms(&expanded.source).expect("supported GLSL fixture");
        let mut uniforms = Vec::new();
        definitions.push_str(&format!("declare class {name} extends Shader\n"));
        for uniform in model.uniforms.values() {
            project_uniform(uniform, definitions);
            let origins = uniform.declarations.iter().map(|span| {
                let start = &expanded.source_map[span.start.line - 1];
                let end = &expanded.source_map[span.end.line - 1];
                assert_eq!(start.path, end.path);
                json!({"path": sources[&start.path]["path"], "span":[[start.line,span.start.column],[end.line,span.end.column]]})
            }).collect::<Vec<_>>();
            uniforms.push(uniform_fact(uniform, origins));
        }
        definitions.push_str("end\n");
        return json!({"class":name,"entry":entry,"uniforms":uniforms});
    }
    let origin = inline.unwrap();
    let line = origin["line"].as_u64().unwrap() as usize;
    let column = origin["column"].as_u64().unwrap() as usize;
    let map = |position: SourcePosition| {
        json!([
            line + position.line - 1,
            position.column + if position.line == 1 { column - 1 } else { 0 }
        ])
    };
    definitions.push_str(&format!("declare class {name} extends Shader\n"));
    let mut uniforms = Vec::new();
    for uniform in model.uniforms.values() {
        project_uniform(uniform, definitions);
        let origins = uniform
            .declarations
            .iter()
            .map(|span| {
                json!({
                    "path":origin["path"], "span":[map(span.start),map(span.end)],
                })
            })
            .collect();
        uniforms.push(uniform_fact(uniform, origins));
    }
    definitions.push_str("end\n");
    json!({"class":name,"entry":entry,"uniforms":uniforms})
}

fn project_uniform(uniform: &shader_uniforms::ShaderUniform, output: &mut String) {
    let ty = shader_value_type(&uniform.glsl_type).expect("supported fixture GLSL shape");
    let name = json!(&uniform.name);
    let variadic = if uniform.array_len.is_some() {
        format!(", ...: {ty}")
    } else {
        String::new()
    };
    output.push_str(&format!(
        "  function send(self, name: {name}, value: {ty}{variadic}): ()\n"
    ));
    if matches!(uniform.glsl_type.as_str(), "vec3" | "vec4") {
        output.push_str(&format!(
            "  function sendColor(self, name: {name}, value: {{number}}): ()\n"
        ));
    }
}

fn uniform_fact(uniform: &shader_uniforms::ShaderUniform, origins: Vec<Value>) -> Value {
    json!({
        "name":uniform.name,
        "glsl_type":uniform.glsl_type,
        "array_len":uniform.array_len,
        "array_suffix":uniform.array_suffix,
        "declaration":uniform.declaration,
        "read":uniform.read,
        "initialized":uniform.initialized,
        "lua_value":uniform.lua_value(),
        "origins":origins,
    })
}

fn to_luau(ty: &TuaType) -> String {
    match ty {
        TuaType::Named(name) if name != "any" => name.clone(),
        TuaType::Union(items) => items.iter().map(to_luau).collect::<Vec<_>>().join(" | "),
        TuaType::Array(item) => format!("{{{}}}", to_luau(item)),
        TuaType::StringLiteral(value) => json!(value).to_string(),
        _ => panic!("unqualified LuaCATS fixture type: {ty:?}"),
    }
}

fn node_span(node: &impl Node) -> SourceSpan {
    let (start, end) = node.range().expect("authored AST range");
    SourceSpan {
        start: SourcePosition {
            line: start.line(),
            column: start.character(),
        },
        end: SourcePosition {
            line: end.line(),
            column: end.character(),
        },
    }
}

// Declaration file is an immutable source input. Parse tags and source-backed
// declared function shapes; never infer bodies, execute Lua or walk unknown
// modules. This first projection intentionally rejects unfamiliar structures.
fn luacats(request: &Value) -> Value {
    let declaration = request["declaration_path"].as_str().unwrap();
    let source = request["declaration"].as_str().unwrap();
    let parsed = parse_lua_source(declaration, source).expect("baseline LuaCATS parse");
    assert!(parsed.lua_doc_diagnostics.is_empty());
    let config =
        parse_config(request["config"].as_str().unwrap()).expect("baseline project config");
    let library = config
        .type_libraries
        .first()
        .expect("mapped declaration library");
    let meta = parsed
        .lua_doc_annotations
        .iter()
        .find_map(|a| match &a.kind {
            LuaDocAnnotationKind::Meta(meta) => meta.expression.as_deref(),
            _ => None,
        })
        .expect("meta identity");
    let suffix = meta
        .strip_prefix(&library.declaration_prefix)
        .expect("mapped prefix");
    assert!(suffix.is_empty() || suffix.starts_with('.'));
    let runtime_key = format!("{}{suffix}", library.runtime_prefix);

    let mut classes: BTreeMap<String, Vec<(&str, String, Value)>> = BTreeMap::new();
    let mut class = "";
    let mut origins = Vec::new();
    for annotation in &parsed.lua_doc_annotations {
        match &annotation.kind {
            LuaDocAnnotationKind::Class(record) => {
                class = &record.name;
                classes.entry(class.into()).or_default();
            }
            LuaDocAnnotationKind::Field(field) => {
                let ty = to_luau(&field.ty);
                let ty = if field.optional {
                    format!("({ty})?")
                } else {
                    ty
                };
                let fact = json!({"class":class,"field":field.name,"type":ty,"path":declaration,"span":span_json(field.name_span),"type_span":span_json(field.type_span)});
                classes
                    .get_mut(class)
                    .unwrap()
                    .push((&field.name, ty, fact));
            }
            _ => {}
        }
    }
    let Some(LastStmt::Return(returned)) = parsed.ast.nodes().last_stmt() else {
        panic!("expected authored module return")
    };
    let values = returned.returns().iter().collect::<Vec<_>>();
    let [Expression::Var(Var::Name(module))] = values.as_slice() else {
        panic!("expected returned named module")
    };
    let module = module.token().to_string();
    let mut text = String::new();
    for (name, fields) in classes {
        if fields.is_empty() {
            continue;
        }
        text.push_str(&format!("export type {name} = {{\n"));
        for (field, ty, fact) in fields {
            text.push_str(&format!("  {field}: {ty},\n"));
            origins.push(fact);
        }
        text.push_str("}\n");
    }
    let mut exports = Vec::new();
    for stmt in parsed.ast.nodes().stmts() {
        let Stmt::FunctionDeclaration(function) = stmt else {
            continue;
        };
        let names = function
            .name()
            .names()
            .iter()
            .map(|n| n.token().to_string())
            .collect::<Vec<_>>();
        let [receiver, name] = names.as_slice() else {
            panic!("fixture declaration function shape")
        };
        assert_eq!(receiver, &module);
        let origin = node_span(function);
        // Only the contiguous annotation block ending before this declaration
        // belongs to this function; do not attach tags from another method.
        let mut tags = Vec::new();
        let mut line = origin.start.line;
        for annotation in parsed.lua_doc_annotations.iter().rev() {
            if annotation.span.end.line >= line {
                continue;
            }
            if annotation.span.end.line + 1 != line {
                break;
            }
            tags.push(annotation);
            line = annotation.span.start.line;
        }
        let mut parameters = Vec::new();
        for parameter in function.body().parameters().iter() {
            let full_moon::ast::Parameter::Name(parameter) = parameter else {
                panic!("fixture parameter shape")
            };
            let param_name = parameter.token().to_string();
            let tag = tags
                .iter()
                .find_map(|annotation| match &annotation.kind {
                    LuaDocAnnotationKind::Param(param) if param.name == param_name => Some(param),
                    _ => None,
                })
                .expect("every fixture declaration parameter has a LuaCATS contract");
            parameters.push(format!("{param_name}: {}", to_luau(&tag.ty)));
        }
        let returns = tags
            .iter()
            .find_map(|annotation| match &annotation.kind {
                LuaDocAnnotationKind::Return(ret) => Some(
                    ret.returns
                        .iter()
                        .map(|r| to_luau(&r.ty))
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .unwrap_or_default();
        let returns = if returns.len() == 1 {
            returns[0].clone()
        } else {
            format!("({})", returns.join(", "))
        };
        // An analysis-only module, never emitted. A bottom-returning body
        // avoids fabricating a value, any, or a type cast.
        text.push_str(&format!(
            "local function {name}({}): {returns}\n  error(\"analysis-only declaration\")\nend\n",
            parameters.join(", ")
        ));
        let member_span = node_span(function.name().names().iter().last().unwrap());
        origins.push(json!({"member":name,"path":declaration,"span":span_json(member_span),"parameters":parameters,"returns":returns}));
        exports.push(name.clone());
    }
    assert!(!exports.is_empty());
    text.push_str("return {\n");
    for name in exports {
        text.push_str(&format!("  {name} = {name},\n"));
    }
    text.push_str("}\n");
    json!({"runtime_key":runtime_key,"identity":request["runtime_path"],"source":text,"origins":origins})
}

fn project(input: &Value) -> Value {
    let mut definitions =
        String::from("export type CatalogTable = { [string | number]: unknown }\n");
    let mut origins = Vec::new();
    for name in ["FilterMode", "MatrixLayout"] {
        definitions.push_str(&enum_type(name, &mut origins));
        definitions.push('\n');
    }
    for (name, methods) in [
        ("Object", &["release", "typeOf"][..]),
        ("Drawable", &[]),
        ("Texture", &["getDimensions", "getWidth", "setFilter"]),
        ("Image", &["isCompressed"]),
        ("Canvas", &[]),
        ("Data", &[]),
        ("FileData", &[]),
        ("ImageData", &[]),
        ("CompressedImageData", &[]),
        ("File", &[]),
        ("Quad", &[]),
        ("Transform", &[]),
        ("Shader", &["hasUniform", "send", "sendColor"]),
    ] {
        catalog_class(name, methods, &mut definitions, &mut origins);
    }
    let mut shaders = Vec::new();
    let mut helper = Vec::new();
    let mut native = Vec::new();
    for request in input["shaders"].as_array().unwrap() {
        let facts = shader_projection(request, &mut definitions);
        let class = facts["class"].as_str().unwrap();
        let literal = json!(request["literal"]);
        let signature = format!("(({literal}) -> {class})");
        if request["native"].as_bool().unwrap() {
            native.push(signature);
        } else {
            helper.push(signature);
        }
        shaders.push(facts);
    }
    // Baseline asset-helper signature, derived from its public loader identity.
    assert_eq!(
        tua_core::AssetLoaderKind::Shader.return_type_name(),
        "Shader"
    );
    helper.push("((path: string) -> Shader)".into());
    definitions.push_str(&format!("declare shader: {}\n", helper.join(" & ")));
    native.push(properties("love.graphics.newShader", &mut origins));
    definitions.push_str("declare love: {\n  graphics: {\n");
    for name in ["newImage", "newCanvas", "newQuad", "draw"] {
        definitions.push_str(&format!(
            "    {name}: {},\n",
            properties(&format!("love.graphics.{name}"), &mut origins)
        ));
    }
    definitions.push_str(&format!("    newShader: {},\n  }},\n", native.join(" & ")));
    let files = properties("love.filesystem.newFileData", &mut origins);
    definitions.push_str(&format!("  filesystem: {{ newFileData: {files} }},\n"));
    let callback = catalog_signatures("love.update", &mut origins);
    assert_eq!(callback.len(), 1);
    definitions.push_str(&format!("  update: {}?,\n}}\n", catalog_type(&callback[0])));
    json!({
        "definitions":definitions,
        "catalog_origins":origins,
        "callbacks":{"update":signature_params(&callback[0])},
        "luacats":luacats(&input["luacats"]),
        "shaders":shaders,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut request = String::new();
    io::stdin().read_to_string(&mut request)?;
    println!("{}", project(&serde_json::from_str(&request)?));
    Ok(())
}
