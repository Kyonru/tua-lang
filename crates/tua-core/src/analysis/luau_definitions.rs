//! Generated, analysis-only host definitions. The input is the existing
//! authoritative LÖVE API catalog, not a second semantic environment.
//!
//! This first slice generates the complete ordinary LÖVE catalog. Trusted
//! game-domain signatures and target-specific library restrictions are
//! composed separately; their full parity remains a migration gate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::lua::{LuaItem, LuaItemKind, LuaSignature};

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
                    let functions = self.signatures(item)?;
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
            for (params, returns) in self.signatures(item)? {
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
         declare class TuaLightUserdata\nend\n\
         declare class TuaLuaJitCdata\nend\n\n",
    );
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

/// Translate static Tua library-catalog types, not inferred project types.
/// Unsupported catalog encodings are explicit generator errors.
fn static_type(ty: &crate::Type, substitutions: &BTreeMap<&str, &str>) -> Result<String, String> {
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
    source.push_str("declare function signal(): SignalBus\n\n");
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
        qualified: false,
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
        analysis_source: format!("--!strict\nlocal function __TuaGameModule(): typeof({})\n  error(\"analysis-only bundled runtime interface\")\nend\nreturn __TuaGameModule()\n", names[0]),
        global_names: names,
        explicit_qualified,
    }
}

pub fn qualified_game_runtime_modules(config: &crate::ProjectConfig) -> Vec<LuauGameRuntimeModule> {
    let mut modules = vec![
        game_runtime_interface(
            crate::vector::RUNTIME_MODULE,
            &[crate::vector::CONSTRUCTOR_NAME],
            false,
        ),
        game_runtime_interface(
            crate::signal::RUNTIME_MODULE,
            &[crate::signal::CONSTRUCTOR_NAME],
            false,
        ),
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
    modules.push(game_runtime_interface(
        crate::builtin_module::BOUNDED_QUEUE.runtime,
        &[crate::builtin_module::BOUNDED_QUEUE.name],
        true,
    ));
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
        "BoundedQueue" => Some(crate::builtin_module::BOUNDED_QUEUE.runtime),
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
    source.push_str(BOUNDED_QUEUE_DEFINITION);
    source.push('\n');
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
fn native_contract_type(ty: &crate::TuaType) -> Result<String, String> {
    use crate::TuaType;
    fn void_callbacks(ty: &mut TuaType) {
        match ty {
            TuaType::Function {
                parameters,
                returns,
            } => {
                for parameter in parameters {
                    void_callbacks(&mut parameter.ty);
                }
                if matches!(returns.as_slice(), [TuaType::Named(name)] if name == "nil") {
                    returns.clear();
                } else {
                    for value in returns {
                        void_callbacks(value);
                    }
                }
            }
            TuaType::Applied { arguments, .. }
            | TuaType::Union(arguments)
            | TuaType::Tuple(arguments) => {
                for argument in arguments {
                    void_callbacks(argument);
                }
            }
            TuaType::Array(element) => void_callbacks(element),
            TuaType::Dictionary { key, value } => {
                void_callbacks(key);
                void_callbacks(value);
            }
            TuaType::Table(fields) => {
                for field in fields {
                    void_callbacks(&mut field.ty);
                }
            }
            _ => {}
        }
    }
    let mut ty = ty.clone();
    void_callbacks(&mut ty);
    super::luau_luacats::render_type(&ty, None, 0)
}

#[cfg(test)]
fn native_contract_function(function: &crate::FunctionAnnotation) -> Result<String, String> {
    let generics = if function.generic_parameters.is_empty() {
        String::new()
    } else {
        if function
            .generic_parameters
            .iter()
            .any(|parameter| parameter.protocol_bound.is_some())
        {
            return Err("vendor contract uses unsupported generic protocol constraint".into());
        }
        format!(
            "<{}>",
            function
                .generic_parameters
                .iter()
                .map(|parameter| parameter.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let parameters = function
        .signature_parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let ty = native_contract_type(
                parameter
                    .ty
                    .as_ref()
                    .ok_or("untyped vendor contract parameter")?,
            )?;
            Ok(if index >= function.required_parameter_count {
                format!("{}: ({ty})?", parameter.name)
            } else {
                format!("{}: {ty}", parameter.name)
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let ret = function
        .return_type
        .as_ref()
        .ok_or("missing vendor contract return")?;
    let returns = if matches!(ret, crate::TuaType::Named(name) if name == "nil") {
        "()".into()
    } else {
        native_contract_type(ret)?
    };
    Ok(format!(
        "{generics}({}) -> {returns}",
        parameters.join(", ")
    ))
}

#[cfg(test)]
#[test]
fn luau_game_catalog_bounded_queue_artifact_has_no_contract_drift() {
    let old = crate::parse_tua_source(
        "tuaboundedqueue.contract.tua",
        include_str!("../../../../vendor/runtime/tuaboundedqueue.contract.tua"),
    )
    .unwrap();
    let constructor = old
        .function_annotations
        .iter()
        .find(|function| function.name.as_deref() == Some("new"))
        .unwrap();
    let generated = format!("-- Generated from tuaboundedqueue.contract.tua; analysis only.\ndeclare BoundedQueue: {{\n  new: {},\n}}\n", native_contract_function(constructor).unwrap());
    assert_eq!(generated, BOUNDED_QUEUE_DEFINITION);
}

#[cfg(test)]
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
        generate_love_definitions()?.source
    } else {
        String::new()
    };
    generate_vec2(&mut source)?;
    generate_store(&mut source)?;
    generate_signal(&mut source)?;
    if config.ecs.enabled {
        source.push_str(ECS_NATIVE_CONTRACT);
    }
    append_qualified_game_definitions(&mut source, config)?;
    Ok(source)
}

#[cfg(feature = "luau-migration-spike")]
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
    }
    LuauSettings {
        native_domains,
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
        let mut config = crate::ProjectConfig::default();
        config.language = crate::ProjectLanguage::Luau;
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

    #[cfg(feature = "luau-migration-spike")]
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
}
