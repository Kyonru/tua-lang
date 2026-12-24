//! Analysis-only interfaces for stock native Lua/LuaJIT/LÖVE modules.
//!
//! Availability is exclusively driven by the measured target manifest.
//! Signatures come from the existing Lua catalog where present and the
//! stock extension/manual contracts otherwise. No require, native library
//! loading, C declaration evaluation, or runtime code runs here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::PathBuf;

use crate::lua::{self, LuaItem, LuaItemKind};
use crate::{LuauRuntimeCapabilities, ProjectTarget};

const PREFIX: &str = "__TuaHost";
const LUA51_MANUAL: &str = "https://www.lua.org/manual/5.1/manual.html";
const LUAJIT_EXTENSIONS: &str = "https://luajit.org/extensions.html";
const LUAJIT_JIT: &str = "https://luajit.org/ext_jit.html";
const LUAJIT_JIT_SOURCE: &str = "https://github.com/LuaJIT/LuaJIT/blob/v2.1/src/lib_jit.c";
const LUAJIT_FFI: &str = "https://luajit.org/ext_ffi_api.html";
const LUAJIT_FFI_SOURCE: &str = "https://github.com/LuaJIT/LuaJIT/blob/v2.1/src/lib_ffi.c";
const LUAJIT_BUFFER: &str = "https://luajit.org/ext_buffer.html";
const LOVE_UTF8: &str = "https://love2d.org/wiki/utf8";
const LUA53_UTF8: &str = "https://www.lua.org/manual/5.3/manual.html#6.5";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauHostContractOrigin {
    Catalog {
        detail: String,
    },
    StockApi {
        url: String,
        catalog_detail: Option<String>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauHostMember {
    pub name: String,
    pub runtime_kind: String,
    pub ty: String,
    pub documentation: String,
    pub origin: LuauHostContractOrigin,
    /// Only genuinely dynamic host contracts use an explicit boundary.
    /// Known argument/return/member types remain precise around it.
    pub dynamic_boundary: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LuauHostNativeHook {
    /// table.new must produce a fresh unsealed upstream table TypeId, not
    /// a sealed empty table or an unknown/any return approximation.
    FreshTable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauHostModule {
    /// Actual Lua package.loaded / require key. Never rewrite this to the
    /// analysis identity or generate a replacement runtime file.
    pub canonical_runtime_key: String,
    /// Reserved, owned analysis identity. The project resolver must keep
    /// this out of authored files and runtime output.
    pub analysis_path: PathBuf,
    pub analysis_source: String,
    pub type_alias: String,
    pub runtime_kind: String,
    /// Present only when the measured runtime also supplies this global.
    pub global_binding: Option<String>,
    pub members: BTreeMap<String, LuauHostMember>,
    pub root_contract: Option<LuauHostMember>,
    /// Hook registration is a requirement, not a permissive fallback.
    /// Do not expose this module as qualified when the hook is absent.
    pub required_native_hook: Option<LuauHostNativeHook>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LuauHostAugmentationKind {
    /// Install the global type only if no upstream binding exists.
    MissingGlobal,
    /// Add only absent members to the actual upstream library, or install
    /// the complete measured library if absent. Never overwrite an
    /// existing precise member with a weaker catalog signature.
    MissingLibraryMembers,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauHostAugmentation {
    pub global: String,
    pub alias: String,
    pub kind: LuauHostAugmentationKind,
    pub members: BTreeMap<String, LuauHostMember>,
    pub root_contract: Option<LuauHostMember>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauHostModules {
    /// Analysis-only host type declarations. Includes shared module type
    /// aliases, actual measured global bit/jit, and augmentation type
    /// aliases for later binding-aware installation.
    pub definitions: String,
    pub modules: BTreeMap<String, LuauHostModule>,
    pub unavailable_modules: BTreeSet<String>,
    pub augmentations: Vec<LuauHostAugmentation>,
    /// A measured stock member with no qualified type contract is explicit
    /// work, never an invented any-valued signature.
    pub unqualified_augmentations: Vec<String>,
}

fn stock(
    name: &str,
    kind: &str,
    ty: &str,
    documentation: &str,
    url: &str,
    dynamic: Option<&str>,
) -> LuauHostMember {
    LuauHostMember {
        name: name.into(),
        runtime_kind: kind.into(),
        ty: ty.into(),
        documentation: documentation.into(),
        origin: LuauHostContractOrigin::StockApi {
            url: url.into(),
            catalog_detail: None,
        },
        dynamic_boundary: dynamic.map(str::to_owned),
    }
}

fn function(name: &str, ty: &str, documentation: &str, url: &str) -> LuauHostMember {
    stock(name, "function", ty, documentation, url, None)
}

fn dynamic_function(
    name: &str,
    ty: &str,
    documentation: &str,
    url: &str,
    boundary: &str,
) -> LuauHostMember {
    stock(name, "function", ty, documentation, url, Some(boundary))
}

fn value(name: &str, kind: &str, ty: &str, documentation: &str, url: &str) -> LuauHostMember {
    stock(name, kind, ty, documentation, url, None)
}

fn alias_name(key: &str) -> String {
    // Only known measured stock keys feed this. The result never derives
    // from an arbitrary authored require or filesystem path.
    let name = key
        .split(['.', '_'])
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<String>();
    format!("{PREFIX}{name}Module")
}

fn interface_source(alias: &str, exports: &[(&str, &str)]) -> String {
    let mut source = "--!strict\n-- Stock host interface; analysis only.\n\n".to_owned();
    for (name, ty) in exports {
        writeln!(source, "export type {name} = {ty}").unwrap();
    }
    if !exports.is_empty() {
        source.push('\n');
    }
    writeln!(source, "local function {PREFIX}Module(): {alias}").unwrap();
    source.push_str("  error(\"analysis-only stock native interface\")\nend\n\n");
    writeln!(source, "return {PREFIX}Module()").unwrap();
    source
}

fn record_alias(source: &mut String, alias: &str, fields: &BTreeMap<String, LuauHostMember>) {
    writeln!(source, "export type {alias} = {{").unwrap();
    for (name, member) in fields {
        writeln!(source, "  {name}: {},", member.ty).unwrap();
    }
    source.push_str("}\n\n");
}

/// The bit catalog already has complete textual signatures. This narrow
/// conversion preserves its parameter, optional, vararg and return forms;
/// an unexpected metadata shape is an explicit generation error.
fn bit_catalog_member(item: LuaItem) -> Result<LuauHostMember, String> {
    if item.kind != LuaItemKind::Function {
        return Err(format!("unexpected bit catalog member: {}", item.detail));
    }
    let detail = item
        .detail
        .strip_prefix("function bit.")
        .ok_or_else(|| format!("invalid bit catalog declaration: {}", item.detail))?;
    let (name, arguments) = detail
        .split_once('(')
        .ok_or_else(|| format!("invalid bit catalog declaration: {}", item.detail))?;
    if name != item.label {
        return Err(format!("bit catalog identity mismatch: {}", item.detail));
    }
    let (arguments, returns) = arguments
        .split_once("): ")
        .ok_or_else(|| format!("invalid bit catalog return: {}", item.detail))?;
    let mut parameters = Vec::new();
    for parameter in arguments
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (name, ty) = parameter
            .split_once(':')
            .ok_or_else(|| format!("untyped bit catalog parameter: {parameter}"))?;
        let ty = ty.trim();
        if !matches!(ty, "number" | "string") {
            return Err(format!("unexpected bit catalog type: {ty}"));
        }
        if name == "..." {
            parameters.push(format!("...{ty}"));
        } else if let Some(name) = name.strip_suffix('?') {
            parameters.push(format!("{name}: {ty}?"));
        } else {
            parameters.push(format!("{name}: {ty}"));
        }
    }
    if !matches!(returns, "number" | "string") {
        return Err(format!("unexpected bit catalog return: {returns}"));
    }
    Ok(LuauHostMember {
        name: item.label.into(),
        runtime_kind: "function".into(),
        ty: format!("({}) -> {returns}", parameters.join(", ")),
        documentation: item.documentation.into(),
        origin: LuauHostContractOrigin::Catalog {
            detail: item.detail.into(),
        },
        dynamic_boundary: None,
    })
}

fn bit_members() -> Result<Vec<LuauHostMember>, String> {
    lua::field_items(&["bit".into()], "")
        .into_iter()
        .map(bit_catalog_member)
        .collect()
}

fn jit_members() -> Vec<LuauHostMember> {
    let control = "((target: true?, recursive: boolean?) -> ()) & (<A..., R...>(target: (A...) -> R..., recursive: boolean?) -> ())";
    vec![
        value(
            "arch",
            "string",
            "string",
            "Target CPU architecture.",
            LUAJIT_JIT,
        ),
        dynamic_function(
            "attach",
            "(callback: (...any) -> ...any, event: string?) -> ()",
            "Attach or detach a VM event callback.",
            LUAJIT_JIT_SOURCE,
            "VM event arguments depend on the selected native event protocol.",
        ),
        function(
            "flush",
            &format!("{control} & ((trace: number) -> ())"),
            "Flush compiled code.",
            LUAJIT_JIT,
        ),
        function("off", control, "Disable compilation.", LUAJIT_JIT),
        function("on", control, "Enable compilation.", LUAJIT_JIT),
        value(
            "opt",
            "table",
            "{ start: (...(number | string)) -> () }",
            "JIT optimization controls.",
            LUAJIT_JIT,
        ),
        value(
            "os",
            "string",
            "string",
            "Target operating system.",
            LUAJIT_JIT,
        ),
        function(
            "security",
            "(mode: string) -> number",
            "Read the selected VM security mode.",
            LUAJIT_JIT_SOURCE,
        ),
        function(
            "status",
            "() -> (boolean, ...string)",
            "Compiler status and enabled feature names.",
            LUAJIT_JIT,
        ),
        value(
            "version",
            "string",
            "string",
            "LuaJIT version string.",
            LUAJIT_JIT,
        ),
        value(
            "version_num",
            "number",
            "number",
            "Legacy numeric version identifier.",
            LUAJIT_JIT,
        ),
    ]
}

const FFI_CDATA: &str = "__TuaHostFfiCData";
const FFI_CTYPE: &str = "__TuaHostFfiCType";
const FFI_NAMESPACE: &str = "__TuaHostFfiNamespace";
const FFI_SPEC: &str = "__TuaHostFfiTypeSpec";
const FFI_DYNAMIC: &str = "C declarations, native ABI values, ctype constructors and symbol types need a runtime C contract; no such type is invented by static analysis.";

fn ffi_members() -> Vec<LuauHostMember> {
    vec![
        stock("C", "userdata", FFI_NAMESPACE, "Process C symbol namespace.", LUAJIT_FFI, Some(FFI_DYNAMIC)),
        function("abi", "(feature: string) -> boolean", "Test a target ABI feature.", LUAJIT_FFI),
        function("alignof", "(ct: __TuaHostFfiTypeSpec) -> number", "Alignment of a native type.", LUAJIT_FFI),
        value("arch", "string", "string", "Target CPU architecture.", LUAJIT_FFI),
        dynamic_function("cast", "(ct: __TuaHostFfiTypeSpec, value: unknown) -> __TuaHostFfiCData", "Convert to a native type.", LUAJIT_FFI, FFI_DYNAMIC),
        dynamic_function("cdef", "(declarations: string, ...unknown) -> ()", "Describe C declarations.", LUAJIT_FFI, FFI_DYNAMIC),
        function("copy", "((destination: __TuaHostFfiCData, source: string) -> ()) & ((destination: __TuaHostFfiCData, source: string | __TuaHostFfiCData, length: number) -> ())", "Copy native byte data.", LUAJIT_FFI),
        function("errno", "(value: number?) -> number", "Read or replace the native error number.", LUAJIT_FFI),
        function("fill", "(destination: __TuaHostFfiCData, length: number, byte: number?) -> ()", "Fill native byte data.", LUAJIT_FFI),
        dynamic_function("gc", "<T>(value: T, finalizer: ((T) -> ())?) -> T", "Associate a finalizer and retain the value identity.", LUAJIT_FFI, FFI_DYNAMIC),
        function("istype", "(ct: __TuaHostFfiTypeSpec, value: unknown) -> boolean", "Check a native type identity.", LUAJIT_FFI),
        dynamic_function("load", "(name: string, global: boolean?) -> __TuaHostFfiNamespace", "Obtain a native symbol namespace.", LUAJIT_FFI, FFI_DYNAMIC),
        dynamic_function("metatype", "(ct: __TuaHostFfiTypeSpec, metatable: { [any]: any }) -> __TuaHostFfiCType", "Associate a native type metatable.", LUAJIT_FFI, FFI_DYNAMIC),
        dynamic_function("new", "(ct: __TuaHostFfiTypeSpec, ...unknown) -> __TuaHostFfiCData", "Construct a native value.", LUAJIT_FFI, FFI_DYNAMIC),
        function("offsetof", "(ct: __TuaHostFfiTypeSpec, field: string) -> (number?, number?, number?)", "Field offset and optional bit-field information.", LUAJIT_FFI),
        value("os", "string", "string", "Target operating system.", LUAJIT_FFI),
        function("sizeof", "(ct: __TuaHostFfiTypeSpec, elements: number?) -> number?", "Native byte size when known.", LUAJIT_FFI),
        function("string", "(value: __TuaHostFfiCData, length: number?) -> string", "Convert native data to a Lua string.", LUAJIT_FFI),
        function("typeinfo", "(id: number) -> { info: number, size: number?, sib: number?, name: string? }?", "Internal native type metadata, when present.", LUAJIT_FFI_SOURCE),
        dynamic_function("typeof", "(ct: __TuaHostFfiTypeSpec, ...unknown) -> __TuaHostFfiCType", "Construct a native type object.", LUAJIT_FFI, FFI_DYNAMIC),
    ]
}

fn ffi_definitions(source: &mut String) {
    // Ordinary Luau has no CData/ctype reflection type. Keep this dynamic
    // boundary explicit and narrowly named rather than widening known
    // numeric/string/boolean FFI results.
    for alias in [FFI_CDATA, FFI_CTYPE, FFI_NAMESPACE] {
        writeln!(source, "export type {alias} = any").unwrap();
    }
    writeln!(
        source,
        "export type {FFI_SPEC} = string | {FFI_CTYPE} | {FFI_CDATA}\n"
    )
    .unwrap();
}

const BUFFER_TYPE: &str = "__TuaHostStringBuffer";
const BUFFER_OPTIONS: &str = "__TuaHostStringBufferOptions";

fn buffer_members() -> Vec<LuauHostMember> {
    vec![
        dynamic_function("decode", "(encoded: string) -> unknown", "Decode a serialized Lua object.", LUAJIT_BUFFER, "The decoded object shape depends on the serialized data."),
        dynamic_function("encode", "(object: unknown) -> string", "Encode a serializable Lua object.", LUAJIT_BUFFER, "Serializability depends on the actual object graph and native values."),
        function("new", "(sizeOrOptions: (number | __TuaHostStringBufferOptions)?, options: __TuaHostStringBufferOptions?) -> __TuaHostStringBuffer", "Allocate a reusable string buffer.", LUAJIT_BUFFER),
    ]
}

fn buffer_definitions(source: &mut String) {
    writeln!(source, "export type {BUFFER_OPTIONS} = {{ read dict: {{string | false}}?, read metatable: {{{{}} | false}}? }}").unwrap();
    source.push_str("declare class __TuaHostStringBuffer\n");
    source.push_str("  __len: (__TuaHostStringBuffer) -> number\n");
    source.push_str("  __concat: (__TuaHostStringBuffer | string | number, __TuaHostStringBuffer | string | number) -> string\n");
    source.push_str("  __tostring: (__TuaHostStringBuffer) -> string\n");
    source.push_str("  reset: (__TuaHostStringBuffer) -> __TuaHostStringBuffer\n");
    source.push_str("  free: (__TuaHostStringBuffer) -> __TuaHostStringBuffer\n");
    source.push_str("  put: (__TuaHostStringBuffer, ...(string | number | __TuaHostStringBuffer)) -> __TuaHostStringBuffer\n");
    source.push_str(
        "  putf: (__TuaHostStringBuffer, format: string, ...unknown) -> __TuaHostStringBuffer\n",
    );
    source.push_str("  putcdata: (__TuaHostStringBuffer, data: __TuaHostFfiCData, length: number) -> __TuaHostStringBuffer\n");
    source.push_str("  set: ((__TuaHostStringBuffer, data: string) -> __TuaHostStringBuffer) & ((__TuaHostStringBuffer, data: __TuaHostFfiCData, length: number) -> __TuaHostStringBuffer)\n");
    source.push_str(
        "  reserve: (__TuaHostStringBuffer, size: number) -> (__TuaHostFfiCData, number)\n",
    );
    source.push_str("  commit: (__TuaHostStringBuffer, used: number) -> __TuaHostStringBuffer\n");
    source.push_str("  skip: (__TuaHostStringBuffer, length: number) -> __TuaHostStringBuffer\n");
    // The trusted host BufferGet magic function projects the exact
    // result pack from upstream's resolved argument pack. The declaration
    // checks all arguments and describes truly dynamic length packs.
    source.push_str("  get: (__TuaHostStringBuffer, ...number?) -> (string, ...string)\n");
    source.push_str("  tostring: (__TuaHostStringBuffer) -> string\n");
    source.push_str("  ref: (__TuaHostStringBuffer) -> (__TuaHostFfiCData, number)\n");
    source
        .push_str("  encode: (__TuaHostStringBuffer, object: unknown) -> __TuaHostStringBuffer\n");
    source.push_str("  decode: (__TuaHostStringBuffer) -> unknown\n");
    source.push_str("end\n\n");
}

fn utf8_members() -> Vec<LuauHostMember> {
    vec![
        function(
            "char",
            "(...number) -> string",
            "Encode Unicode codepoints.",
            LUA53_UTF8,
        ),
        value(
            "charpattern",
            "string",
            "string",
            "UTF-8 character pattern.",
            LOVE_UTF8,
        ),
        function(
            "codepoint",
            "(text: string, first: number?, last: number?) -> ...number",
            "Decode codepoints in a byte range.",
            LUA53_UTF8,
        ),
        function(
            "codes",
            "(text: string) -> ((string, number) -> (number, number), string, number)",
            "Iterate byte positions and codepoints.",
            LUA53_UTF8,
        ),
        function(
            "len",
            "(text: string, first: number?, last: number?) -> (number?, number?)",
            "Count codepoints or report an invalid byte position.",
            LUA53_UTF8,
        ),
        function(
            "offset",
            "(text: string, count: number, initial: number?) -> number?",
            "Locate a character's byte offset, if present.",
            LUA53_UTF8,
        ),
    ]
}

fn measured_members(
    key: &str,
    measured: &BTreeMap<String, String>,
    contracts: Vec<LuauHostMember>,
) -> Result<BTreeMap<String, LuauHostMember>, String> {
    let mut contracts = contracts
        .into_iter()
        .map(|contract| (contract.name.clone(), contract))
        .collect::<BTreeMap<_, _>>();
    let mut result = BTreeMap::new();
    for (name, kind) in measured {
        let contract = contracts
            .remove(name)
            .ok_or_else(|| format!("unqualified measured host member {key}.{name}"))?;
        if contract.runtime_kind != *kind {
            return Err(format!(
                "host member kind mismatch {key}.{name}: measured {kind}, contract {}",
                contract.runtime_kind
            ));
        }
        result.insert(name.clone(), contract);
    }
    Ok(result)
}

fn build_module(
    key: &str,
    kind: &str,
    capabilities: &LuauRuntimeCapabilities,
    source: &mut String,
) -> Result<LuauHostModule, String> {
    let alias = alias_name(key);
    let global = if matches!(key, "bit" | "jit") && capabilities.has_global(key) {
        Some(key.to_owned())
    } else {
        None
    };
    let mut required_native_hook = None;
    let mut root_contract = None;
    let mut exports = Vec::new();
    let members = match key {
        "bit" | "jit" | "ffi" | "string.buffer" | "utf8" => {
            if kind != "table" {
                return Err(format!("measured host module {key} is not a table"));
            }
            let measured = capabilities
                .require_members
                .get(key)
                .ok_or_else(|| format!("missing measured members for {key}"))?;
            if global.is_some() && capabilities.members.get(key) != Some(measured) {
                return Err(format!(
                    "global and require member contracts differ for {key}"
                ));
            }
            let contracts = match key {
                "bit" => bit_members()?,
                "jit" => jit_members(),
                "ffi" => {
                    exports.extend([("CData", FFI_CDATA), ("CType", FFI_CTYPE)]);
                    ffi_members()
                }
                "string.buffer" => {
                    exports.extend([("Buffer", BUFFER_TYPE), ("Options", BUFFER_OPTIONS)]);
                    buffer_members()
                }
                "utf8" => utf8_members(),
                _ => unreachable!(),
            };
            measured_members(key, measured, contracts)?
        }
        "table.new" | "table.clear" => {
            if kind != "function" {
                return Err(format!("measured host module {key} is not a function"));
            }
            let contract = if key == "table.new" {
                required_native_hook = Some(LuauHostNativeHook::FreshTable);
                function(
                    key,
                    "(arrayCapacity: number, hashCapacity: number) -> {}",
                    "Allocate a fresh table with reserved capacity.",
                    LUAJIT_EXTENSIONS,
                )
            } else {
                function(
                    key,
                    "(table: {}) -> ()",
                    "Clear an existing table.",
                    LUAJIT_EXTENSIONS,
                )
            };
            writeln!(source, "export type {alias} = {}\n", contract.ty).unwrap();
            root_contract = Some(contract);
            BTreeMap::new()
        }
        _ => return Err(format!("unqualified measured native module {key}")),
    };
    if kind == "table" {
        record_alias(source, &alias, &members);
    }
    if let Some(name) = &global {
        writeln!(source, "declare {name}: {alias}\n").unwrap();
    }
    Ok(LuauHostModule {
        canonical_runtime_key: key.into(),
        analysis_path: PathBuf::from(format!("@tua-host-modules/{key}.luau")),
        analysis_source: interface_source(&alias, &exports),
        type_alias: alias,
        runtime_kind: kind.into(),
        global_binding: global,
        members,
        root_contract,
        required_native_hook,
    })
}

// Stock library augmentations: these are candidate type aliases, never
// direct declarations over upstream globals. The native environment merge
// owns the binding decision and must preserve any existing TypeId.
const FILE_TYPE: &str = "__TuaHostLuaFile";
const CHUNK_TYPE: &str = "__TuaHostDynamicChunk";
const ENV_TYPE: &str = "__TuaHostDynamicEnvironment";
const READ_FORMAT: &str = "__TuaHostLuaReadFormat";
const DEBUG_INFO: &str = "__TuaHostDebugInfo";
const UPVALUE_ID: &str = "__TuaHostUpvalueId";
const IO_RESULT: &str = "(boolean?, string?, number?)";

fn read_signature(receiver: Option<&str>, jit: bool) -> String {
    let receiver = receiver
        .map(|receiver| format!("self: {receiver}, "))
        .unwrap_or_default();
    // Keep singleton discriminants separate. An intersection branch taking
    // a union of literals widens the expected argument in the pinned solver
    // and can select the wrong branch even for a source literal.
    let zero_args = receiver.trim_end_matches(", ");
    let mut overloads = vec![
        format!("(({zero_args}) -> string?)"),
        format!("(({receiver}format: \"*n\") -> number?)"),
        format!("(({receiver}format: \"*a\") -> string?)"),
        format!("(({receiver}format: \"*l\") -> string?)"),
        format!("(({receiver}format: number) -> string?)"),
    ];
    if jit {
        overloads.push(format!("(({receiver}format: \"*L\") -> string?)"));
    }
    overloads.push(format!("(({receiver}first: {READ_FORMAT}, second: {READ_FORMAT}, ...{READ_FORMAT}) -> ...(string | number | nil))"));
    overloads.join(" & ")
}

fn std_definitions(source: &mut String, jit: bool, capabilities: &LuauRuntimeCapabilities) {
    writeln!(source, "export type {CHUNK_TYPE} = (...any) -> ...any").unwrap();
    writeln!(source, "export type {ENV_TYPE} = {{ [string]: any }}").unwrap();
    let read = if jit {
        "number | \"*n\" | \"*a\" | \"*l\" | \"*L\""
    } else {
        "number | \"*n\" | \"*a\" | \"*l\""
    };
    writeln!(source, "export type {READ_FORMAT} = {read}\n").unwrap();
    writeln!(source, "declare class {FILE_TYPE}").unwrap();
    writeln!(source, "  close: ({FILE_TYPE}) -> {IO_RESULT}").unwrap();
    writeln!(source, "  flush: ({FILE_TYPE}) -> {IO_RESULT}").unwrap();
    writeln!(source, "  lines: ({FILE_TYPE}) -> (() -> string?)").unwrap();
    writeln!(source, "  read: {}", read_signature(Some(FILE_TYPE), jit)).unwrap();
    writeln!(source, "  seek: ({FILE_TYPE}, whence: (\"set\" | \"cur\" | \"end\")?, offset: number?) -> (number?, string?, number?)").unwrap();
    writeln!(source, "  setvbuf: ({FILE_TYPE}, mode: \"no\" | \"full\" | \"line\", size: number?) -> {IO_RESULT}").unwrap();
    writeln!(
        source,
        "  write: ({FILE_TYPE}, ...(string | number)) -> {IO_RESULT}"
    )
    .unwrap();
    source.push_str("end\n\n");
    writeln!(source, "export type {DEBUG_INFO} = {{").unwrap();
    source.push_str(
        "  name: string?, namewhat: string?, what: string?, source: string?, short_src: string?,\n",
    );
    source.push_str(
        "  currentline: number?, linedefined: number?, lastlinedefined: number?, nups: number?,\n",
    );
    writeln!(source, "  func: ({CHUNK_TYPE})?,").unwrap();
    if jit {
        source.push_str("  nparams: number?, isvararg: boolean?,\n");
    }
    source.push_str("}\n\n");
    if capabilities.has_member("debug", "upvalueid") {
        writeln!(source, "declare class {UPVALUE_ID}\nend\n").unwrap();
    }
    source.push_str("export type __TuaHostDateInput = { year: number, month: number, day: number, hour: number?, min: number?, sec: number?, isdst: boolean? }\n");
    source.push_str("export type __TuaHostDateResult = { year: number, month: number, day: number, hour: number, min: number, sec: number, wday: number, yday: number, isdst: boolean }\n\n");
}

fn io_members(jit: bool) -> Vec<LuauHostMember> {
    vec![
        function(
            "close",
            &format!("(file: {FILE_TYPE}?) -> {IO_RESULT}"),
            "Close a file.",
            LUA51_MANUAL,
        ),
        function(
            "flush",
            &format!("() -> {IO_RESULT}"),
            "Flush the current output file.",
            LUA51_MANUAL,
        ),
        function(
            "input",
            &format!("(file: (string | {FILE_TYPE})?) -> {FILE_TYPE}"),
            "Get or set the default input.",
            LUA51_MANUAL,
        ),
        function(
            "lines",
            "(filename: string?) -> (() -> string?)",
            "Iterate a file's lines.",
            LUA51_MANUAL,
        ),
        function(
            "open",
            &format!("(filename: string, mode: string?) -> ({FILE_TYPE}?, string?, number?)"),
            "Open a file or return an error.",
            LUA51_MANUAL,
        ),
        function(
            "output",
            &format!("(file: (string | {FILE_TYPE})?) -> {FILE_TYPE}"),
            "Get or set the default output.",
            LUA51_MANUAL,
        ),
        function(
            "popen",
            &format!("(command: string, mode: string?) -> ({FILE_TYPE}?, string?, number?)"),
            "Open a process stream.",
            LUA51_MANUAL,
        ),
        function(
            "read",
            &read_signature(None, jit),
            "Read using the selected file formats.",
            LUA51_MANUAL,
        ),
        value(
            "stderr",
            "userdata",
            FILE_TYPE,
            "Standard error stream.",
            LUA51_MANUAL,
        ),
        value(
            "stdin",
            "userdata",
            FILE_TYPE,
            "Standard input stream.",
            LUA51_MANUAL,
        ),
        value(
            "stdout",
            "userdata",
            FILE_TYPE,
            "Standard output stream.",
            LUA51_MANUAL,
        ),
        function(
            "tmpfile",
            &format!("() -> ({FILE_TYPE}?, string?, number?)"),
            "Create a temporary file.",
            LUA51_MANUAL,
        ),
        function(
            "type",
            "(value: unknown) -> (\"file\" | \"closed file\")?",
            "Classify a file handle.",
            LUA51_MANUAL,
        ),
        function(
            "write",
            &format!("(...(string | number)) -> {IO_RESULT}"),
            "Write to the current output.",
            LUA51_MANUAL,
        ),
    ]
}

fn package_members() -> Vec<LuauHostMember> {
    vec![
        value("config", "string", "string", "Package configuration.", LUA51_MANUAL),
        value("cpath", "string", "string", "Native module search path.", LUA51_MANUAL),
        stock("loaded", "table", "{ [string]: any }", "Runtime module cache.", LUA51_MANUAL, Some("Loaded modules have arbitrary runtime identities and export shapes.")),
        stock("loaders", "table", "{ (name: string) -> (__TuaHostDynamicChunk | string | nil) }", "Runtime module searchers.", LUA51_MANUAL, Some("A loader's returned module depends on the selected runtime package.")),
        dynamic_function("loadlib", "(library: string, symbol: string) -> (__TuaHostDynamicChunk?, string?)", "Load a native module function.", LUA51_MANUAL, "Native function signature depends on the runtime library."),
        value("path", "string", "string", "Lua module search path.", LUA51_MANUAL),
        stock("preload", "table", "{ [string]: (name: string) -> ...any }", "Registered runtime module loaders.", LUA51_MANUAL, Some("Each loader supplies its own arbitrary module export contract.")),
        function("searchpath", "(name: string, path: string, separator: string?, replacement: string?) -> (string?, string?)", "Find a module file in a path.", LUAJIT_EXTENSIONS),
        function("seeall", "(module: {}) -> ()", "Configure a Lua 5.1 module environment.", LUA51_MANUAL),
    ]
}

fn debug_members(jit: bool) -> Vec<LuauHostMember> {
    let local = if jit {
        "((level: number | __TuaHostDynamicChunk, index: number) -> (string?, any)) & ((thread: thread, level: number, index: number) -> (string?, any))"
    } else {
        "((level: number, index: number) -> (string?, any)) & ((thread: thread, level: number, index: number) -> (string?, any))"
    };
    vec![
        function("debug", "() -> ()", "Enter the runtime debug prompt.", LUA51_MANUAL),
        dynamic_function("getfenv", "(value: unknown) -> __TuaHostDynamicEnvironment", "Read a runtime environment.", LUA51_MANUAL, "Runtime environments contain arbitrary bindings."),
        dynamic_function("gethook", "(thread: thread?) -> (((string, number?) -> ()) | string | nil, string?, number?)", "Get runtime debug hook state.", LUA51_MANUAL, "The runtime may install an external hook."),
        function("getinfo", "((target: number | __TuaHostDynamicChunk, what: string?) -> __TuaHostDebugInfo?) & ((thread: thread, target: number | __TuaHostDynamicChunk, what: string?) -> __TuaHostDebugInfo?)", "Get selected function and stack information.", LUA51_MANUAL),
        dynamic_function("getlocal", local, "Read a local stack value.", LUA51_MANUAL, "Stack values depend on the inspected runtime frame."),
        function("getmetatable", "(value: unknown) -> {}?", "Read a value's actual metatable.", LUA51_MANUAL),
        dynamic_function("getregistry", "() -> { [any]: any }", "Get the runtime registry.", LUA51_MANUAL, "Native libraries store arbitrary keys and values in the registry."),
        dynamic_function("getupvalue", "(fn: __TuaHostDynamicChunk, index: number) -> (string?, any)", "Read a captured runtime value.", LUA51_MANUAL, "Captured value shape depends on the inspected runtime function."),
        dynamic_function("setfenv", "<T>(value: T, environment: __TuaHostDynamicEnvironment) -> T", "Replace a runtime environment.", LUA51_MANUAL, "Runtime environments contain arbitrary bindings."),
        function("sethook", "((hook: ((event: string, line: number?) -> ())?, mask: string?, count: number?) -> ()) & ((thread: thread, hook: ((event: string, line: number?) -> ())?, mask: string?, count: number?) -> ())", "Configure a debug hook callback.", LUA51_MANUAL),
        function("setlocal", "((level: number, index: number, value: unknown) -> string?) & ((thread: thread, level: number, index: number, value: unknown) -> string?)", "Replace a local stack value.", LUA51_MANUAL),
        function("setmetatable", "(value: unknown, metatable: {}?) -> boolean", "Replace a value's actual metatable.", LUA51_MANUAL),
        function("setupvalue", "(fn: __TuaHostDynamicChunk, index: number, value: unknown) -> string?", "Replace a captured runtime value.", LUA51_MANUAL),
        function("traceback", "((message: string?, level: number?) -> string) & ((thread: thread, message: string?, level: number?) -> string)", "Create a stack traceback.", LUA51_MANUAL),
        function("upvalueid", "(fn: __TuaHostDynamicChunk, index: number) -> __TuaHostUpvalueId", "Return an opaque upvalue identity.", LUAJIT_EXTENSIONS),
        function("upvaluejoin", "(first: __TuaHostDynamicChunk, firstIndex: number, second: __TuaHostDynamicChunk, secondIndex: number) -> ()", "Join runtime upvalue identities.", LUAJIT_EXTENSIONS),
    ]
}

fn os_members() -> Vec<LuauHostMember> {
    vec![
        function("clock", "() -> number", "Process CPU time.", LUA51_MANUAL),
        function("date", "((format: \"*t\" | \"!*t\", time: number?) -> __TuaHostDateResult) & ((format: string?, time: number?) -> string | __TuaHostDateResult)", "Format a date/time or return its fields.", LUA51_MANUAL),
        function("difftime", "(first: number, second: number) -> number", "Difference between timestamps.", LUA51_MANUAL),
        function("execute", "(command: string?) -> number", "Return the host command status.", LUA51_MANUAL),
        function("exit", "(code: number?) -> never", "Terminate the Lua process.", LUA51_MANUAL),
        function("getenv", "(name: string) -> string?", "Read an environment variable.", LUA51_MANUAL),
        function("remove", "(filename: string) -> (boolean?, string?, number?)", "Remove a file.", LUA51_MANUAL),
        function("rename", "(oldname: string, newname: string) -> (boolean?, string?, number?)", "Rename a file.", LUA51_MANUAL),
        function("setlocale", "(locale: string?, category: string?) -> string?", "Get or change locale.", LUA51_MANUAL),
        function("time", "(date: __TuaHostDateInput?) -> number?", "Get a timestamp if representable.", LUA51_MANUAL),
        function("tmpname", "() -> string", "Choose a temporary filename.", LUA51_MANUAL),
    ]
}

fn global_candidates(jit: bool) -> Vec<LuauHostMember> {
    let mut garbage = vec![
        "(() -> number)".to_owned(),
        "((option: \"step\", argument: number?) -> boolean)".to_owned(),
    ];
    // Luau retains literal discriminants with distinct singleton overloads.
    // A broad union of the number-returning options incorrectly also matches
    // the boolean options during pinned solver overload selection.
    for option in [
        "collect",
        "stop",
        "restart",
        "count",
        "setpause",
        "setstepmul",
    ] {
        garbage.push(format!(
            "((option: \"{option}\", argument: number?) -> number)"
        ));
    }
    if jit {
        garbage.push("((option: \"isrunning\") -> boolean)".to_owned());
    }
    let garbage = garbage.join(" & ");
    let load = if jit {
        "(reader: string | (() -> string?), chunkName: string?, mode: string?, environment: __TuaHostDynamicEnvironment?) -> (__TuaHostDynamicChunk?, string?)"
    } else {
        "(reader: () -> string?, chunkName: string?) -> (__TuaHostDynamicChunk?, string?)"
    };
    let loadfile = if jit {
        "(filename: string?, mode: string?, environment: __TuaHostDynamicEnvironment?) -> (__TuaHostDynamicChunk?, string?)"
    } else {
        "(filename: string?) -> (__TuaHostDynamicChunk?, string?)"
    };
    vec![
        value(
            "arg",
            "table",
            "{ [number]: string? }",
            "Runtime command-line arguments.",
            LUA51_MANUAL,
        ),
        function(
            "collectgarbage",
            &garbage,
            "Garbage collector controls.",
            LUA51_MANUAL,
        ),
        dynamic_function(
            "dofile",
            "(filename: string?) -> ...any",
            "Run a Lua chunk at runtime.",
            LUA51_MANUAL,
            "The executed runtime chunk determines its own arbitrary return pack.",
        ),
        dynamic_function(
            "load",
            load,
            "Load a runtime Lua chunk.",
            LUA51_MANUAL,
            "Dynamic source determines the returned function signature.",
        ),
        dynamic_function(
            "loadfile",
            loadfile,
            "Load a runtime file chunk.",
            LUA51_MANUAL,
            "Dynamic source determines the returned function signature.",
        ),
        dynamic_function(
            "module",
            "(name: string, ...(({}) -> ())) -> ()",
            "Configure a Lua 5.1 module.",
            LUA51_MANUAL,
            "Runtime module environment mutation is not a general static type source.",
        ),
    ]
}

fn add_catalog_provenance(library: Option<&str>, contract: &mut LuauHostMember) {
    let parts = library
        .into_iter()
        .map(str::to_owned)
        .chain(std::iter::once(contract.name.clone()))
        .collect::<Vec<_>>();
    if let Some(item) = lua::hover_item(&parts) {
        // Keep the existing editor/catalog documentation as well as the
        // precise stock signature's primary source.
        contract.documentation = item.documentation.to_owned();
        if let LuauHostContractOrigin::StockApi { url, .. } = &contract.origin {
            contract.origin = LuauHostContractOrigin::StockApi {
                url: url.clone(),
                catalog_detail: Some(item.detail.into()),
            };
        }
    }
}

fn add_augmentations(
    result: &mut LuauHostModules,
    capabilities: &LuauRuntimeCapabilities,
) -> Result<(), String> {
    let jit = capabilities.jit.is_some();
    std_definitions(&mut result.definitions, jit, capabilities);
    for mut contract in global_candidates(jit) {
        if capabilities.globals.get(&contract.name) != Some(&contract.runtime_kind) {
            continue;
        }
        add_catalog_provenance(None, &mut contract);
        let alias = format!(
            "{PREFIX}Global{}",
            alias_name(&contract.name)
                .trim_start_matches(PREFIX)
                .trim_end_matches("Module")
        );
        writeln!(
            result.definitions,
            "export type {alias} = {}\n",
            contract.ty
        )
        .unwrap();
        result.augmentations.push(LuauHostAugmentation {
            global: contract.name.clone(),
            alias,
            kind: LuauHostAugmentationKind::MissingGlobal,
            members: BTreeMap::new(),
            root_contract: Some(contract),
        });
    }
    let string_dump = if jit {
        "(fn: __TuaHostDynamicChunk, strip: boolean?) -> string"
    } else {
        "(fn: __TuaHostDynamicChunk) -> string"
    };
    for (library, candidates, full) in [
        ("io", io_members(jit), true),
        ("package", package_members(), true),
        ("debug", debug_members(jit), true),
        ("os", os_members(), true),
        (
            "math",
            vec![function(
                "mod",
                "(first: number, second: number) -> number",
                "Floating remainder.",
                LUA51_MANUAL,
            )],
            false,
        ),
        (
            "string",
            vec![
                function(
                    "dump",
                    string_dump,
                    "Dump a Lua function as bytecode.",
                    LUA51_MANUAL,
                ),
                function(
                    "gfind",
                    "(text: string, pattern: string) -> (() -> ...string)",
                    "Compatibility pattern iterator.",
                    LUA51_MANUAL,
                ),
            ],
            false,
        ),
        (
            "coroutine",
            vec![function(
                "isyieldable",
                "() -> boolean",
                "Whether the active coroutine can yield.",
                LUAJIT_EXTENSIONS,
            )],
            false,
        ),
    ] {
        if !capabilities.has_global(library) {
            continue;
        }
        let measured = capabilities
            .members
            .get(library)
            .ok_or_else(|| format!("missing measured stock library {library}"))?;
        let mut members = BTreeMap::new();
        for mut contract in candidates {
            if measured.get(&contract.name) != Some(&contract.runtime_kind) {
                continue;
            }
            add_catalog_provenance(Some(library), &mut contract);
            members.insert(contract.name.clone(), contract);
        }
        if full {
            for name in measured.keys() {
                if !members.contains_key(name) {
                    result
                        .unqualified_augmentations
                        .push(format!("{library}.{name}"));
                }
            }
        }
        if members.is_empty() {
            continue;
        }
        let alias = format!(
            "{PREFIX}Std{}",
            alias_name(library)
                .trim_start_matches(PREFIX)
                .trim_end_matches("Module")
        );
        record_alias(&mut result.definitions, &alias, &members);
        result.augmentations.push(LuauHostAugmentation {
            global: library.into(),
            alias,
            kind: LuauHostAugmentationKind::MissingLibraryMembers,
            members,
            root_contract: None,
        });
    }
    Ok(())
}

/// Build the exact target's available native module interfaces. Unknown
/// external modules are not stock host capabilities, and unavailable stock
/// keys are recorded separately for the shared resolver/target validator.
pub fn generate_luau_host_modules(target: &ProjectTarget) -> Result<LuauHostModules, String> {
    let capabilities = target
        .luau_runtime_capabilities()
        .ok_or_else(|| format!("unqualified stock runtime target {:?}", target.raw))?;
    let mut result = LuauHostModules {
        definitions: "-- Stock native Lua/LÖVE interfaces; analysis only.\n\n".into(),
        modules: BTreeMap::new(),
        unavailable_modules: capabilities
            .unavailable_require_modules
            .iter()
            .cloned()
            .collect(),
        augmentations: Vec::new(),
        unqualified_augmentations: Vec::new(),
    };
    if capabilities.known_require_module("ffi") == Some(true) {
        ffi_definitions(&mut result.definitions);
    }
    if capabilities.known_require_module("string.buffer") == Some(true) {
        if capabilities.known_require_module("ffi") != Some(true) {
            return Err("unqualified measured string.buffer without FFI contracts".into());
        }
        buffer_definitions(&mut result.definitions);
    }
    for (key, kind) in &capabilities.require_modules {
        let module = build_module(key, kind, capabilities, &mut result.definitions)?;
        result.modules.insert(key.clone(), module);
    }
    add_augmentations(&mut result, capabilities)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generated(target: &str) -> LuauHostModules {
        generate_luau_host_modules(&ProjectTarget::parse(target)).unwrap()
    }

    #[test]
    fn luau_host_modules_exact_measured_target_keys_and_global_distinction() {
        for target in ["lua51", "luajit", "love11-luajit"] {
            let project = ProjectTarget::parse(target);
            let capabilities = project.luau_runtime_capabilities().unwrap();
            let catalog = generate_luau_host_modules(&project).unwrap();
            assert_eq!(
                catalog.modules.keys().collect::<Vec<_>>(),
                capabilities.require_modules.keys().collect::<Vec<_>>()
            );
            assert_eq!(
                catalog.unavailable_modules,
                capabilities
                    .unavailable_require_modules
                    .iter()
                    .cloned()
                    .collect()
            );
            for (key, module) in &catalog.modules {
                assert_eq!(&module.canonical_runtime_key, key);
                assert_eq!(
                    module.analysis_path,
                    PathBuf::from(format!("@tua-host-modules/{key}.luau"))
                );
                assert_eq!(module.runtime_kind, capabilities.require_modules[key]);
                assert!(module
                    .analysis_source
                    .contains("analysis-only stock native interface"));
                assert!(!module.analysis_source.contains("require("));
                assert_eq!(
                    module.members.keys().collect::<Vec<_>>(),
                    capabilities
                        .require_members
                        .get(key)
                        .map(|members| members.keys().collect::<Vec<_>>())
                        .unwrap_or_default()
                );
                assert_eq!(
                    module.global_binding.as_deref(),
                    matches!(key.as_str(), "bit" | "jit").then_some(key.as_str())
                );
            }
            assert_eq!(
                catalog.definitions.contains("declare bit:"),
                capabilities.has_global("bit")
            );
            assert_eq!(
                catalog.definitions.contains("declare jit:"),
                capabilities.has_global("jit")
            );
            for name in [
                "ffi", "utf8", "buffer", "string", "table", "io", "package", "debug",
            ] {
                assert!(
                    !catalog.definitions.contains(&format!("declare {name}:")),
                    "{target}: {name}"
                );
            }
            assert!(
                catalog.unqualified_augmentations.is_empty(),
                "{target}: {:?}",
                catalog.unqualified_augmentations
            );
        }
        let lua = generated("lua51");
        assert!(lua.modules.is_empty());
        let jit = generated("luajit");
        assert!(!jit.modules.contains_key("utf8"));
        assert!(generated("love11-luajit").modules.contains_key("utf8"));
        assert!(generate_luau_host_modules(&ProjectTarget::parse("love12-luajit")).is_err());
    }

    #[test]
    fn luau_host_modules_catalog_precision_and_explicit_native_boundaries() {
        let catalog = generated("love11-luajit");
        let bit = &catalog.modules["bit"];
        assert_eq!(bit.members["band"].ty, "(...number) -> number");
        assert_eq!(bit.members["tohex"].ty, "(x: number, n: number?) -> string");
        assert!(matches!(
            bit.members["band"].origin,
            LuauHostContractOrigin::Catalog { .. }
        ));
        let ffi = &catalog.modules["ffi"];
        assert_eq!(ffi.members["abi"].ty, "(feature: string) -> boolean");
        assert!(ffi.members["sizeof"].ty.ends_with("-> number?"));
        assert!(ffi.members["C"].dynamic_boundary.is_some());
        assert!(ffi.members["new"].dynamic_boundary.is_some());
        assert!(ffi.members["typeinfo"].ty.contains("info: number"));
        let buffer = &catalog.modules["string.buffer"];
        assert_eq!(buffer.members["decode"].ty, "(encoded: string) -> unknown");
        assert!(buffer.members["decode"].dynamic_boundary.is_some());
        assert!(catalog
            .definitions
            .contains("declare class __TuaHostStringBuffer"));
        let utf8 = &catalog.modules["utf8"];
        assert!(utf8.members["offset"].ty.ends_with("-> number?"));
        assert!(utf8.members["codes"].ty.contains("(number, number)"));
        assert_eq!(
            catalog.modules["table.new"].required_native_hook,
            Some(LuauHostNativeHook::FreshTable),
        );
        assert_eq!(
            catalog.modules["table.new"]
                .root_contract
                .as_ref()
                .unwrap()
                .ty,
            "(arrayCapacity: number, hashCapacity: number) -> {}"
        );
        assert_eq!(
            catalog.modules["table.clear"]
                .root_contract
                .as_ref()
                .unwrap()
                .ty,
            "(table: {}) -> ()"
        );
        assert_eq!(catalog.modules["table.clear"].required_native_hook, None);
    }

    #[test]
    fn luau_host_modules_augmentation_is_target_specific_and_nonoverwriting() {
        let lua = generated("lua51");
        let jit = generated("luajit");
        let find = |catalog: &LuauHostModules, name: &str| {
            catalog
                .augmentations
                .iter()
                .find(|augmentation| augmentation.global == name)
                .unwrap()
                .clone()
        };
        for catalog in [&lua, &jit] {
            let io = find(catalog, "io");
            assert_eq!(io.kind, LuauHostAugmentationKind::MissingLibraryMembers);
            assert!(io.members["open"]
                .ty
                .contains("(__TuaHostLuaFile?, string?, number?)"));
            assert!(io.members["write"]
                .ty
                .ends_with("-> (boolean?, string?, number?)"));
            assert!(matches!(
                io.members["open"].origin,
                LuauHostContractOrigin::StockApi {
                    catalog_detail: Some(_),
                    ..
                }
            ));
            assert_eq!(
                find(catalog, "arg").kind,
                LuauHostAugmentationKind::MissingGlobal
            );
            assert!(!catalog.definitions.contains("declare io:"));
            assert!(!catalog.definitions.contains("declare debug:"));
            assert!(!catalog.definitions.contains("declare os:"));
        }
        assert!(!find(&lua, "package").members.contains_key("searchpath"));
        assert!(find(&jit, "package").members.contains_key("searchpath"));
        assert!(!find(&lua, "debug").members.contains_key("upvalueid"));
        assert!(find(&jit, "debug").members.contains_key("upvalueid"));
        assert!(!find(&lua, "collectgarbage")
            .root_contract
            .unwrap()
            .ty
            .contains("isrunning"));
        assert!(find(&jit, "collectgarbage")
            .root_contract
            .unwrap()
            .ty
            .contains("isrunning"));
        assert!(!find(&lua, "io").members["read"].ty.contains("\"*L\""));
        assert!(find(&jit, "io").members["read"].ty.contains("\"*L\""));
    }

    #[test]
    fn luau_host_modules_actual_native_signatures_and_require_identity() {
        use crate::analysis::luau_spike::{
            LuauHostEnvironment, LuauHostModuleSource, LuauModuleEdge, LuauProjectInput, LuauQuery,
            LuauSession, LuauSettings, LuauStatus,
        };
        use crate::vfs::{VfsSourceKind, VirtualFileSystem};
        use std::path::Path;
        use std::sync::Arc;

        let catalog = generated("love11-luajit");
        let source = r#"--!strict
local Bit = require("bit")
local Jit = require("jit")
local Ffi = require("ffi")
local Buffer = require("string.buffer")
local clear = require("table.clear")
local new = require("table.new")
local Utf8 = require("utf8")
local mask = Bit.band(7, 3)
local hex = bit.tohex(mask)
local running, feature = Jit.status()
local abi = Ffi.abi("64bit")
local size = Ffi.sizeof("int")
if size then
  local actual: number = size
  print(actual)
end
local info = Ffi.typeinfo(1)
if info then
  local flags: number = info.info
  print(flags)
end
local b = Buffer.new({ dict = { "x", false }, metatable = { {}, false } })
local length = #b
local left, right = b:put("x", 2):get(1, 2)
local all = b:get()
local concatenated = "prefix" .. b
local decoded = Buffer.decode(Buffer.encode({ x = 1 }))
local allocated = new(4, 0)
allocated[1] = 7
local first = allocated[1]
local keyed = new(0, 4)
keyed.hp = 9
local health = keyed.hp
clear({ hp = 4 })
local file = io.tmpfile()
if file then
  local data = file:read("*a")
  if data then
    local payload: string = data
    print(payload)
  end
  local numeric = file:read("*n")
  if numeric then
    local value: number = numeric
    print(value)
  end
end
local searchPath = package.path
local gcRunning = collectgarbage("isrunning")
local details = debug.getinfo(1, "n")
if details and details.name then
  local name: string = details.name
  print(name)
end
local offset = Utf8.offset("café", 1)
if offset then
  local index: number = offset
  print(index)
end
for position, code in Utf8.codes("café") do
  local p: number = position
  local c: number = code
  print(p, c)
end
local text = Utf8.char(65)
return { mask, hex, running, feature, abi, length, left, right, concatenated, decoded, text, first, health, searchPath, gcRunning, all }
"#;
        let main = "src/main.tua";
        let mut vfs = VirtualFileSystem::default();
        vfs.set_disk_file(main, source, VfsSourceKind::Tua);
        let hosts = catalog
            .modules
            .values()
            .map(|module| LuauHostModuleSource {
                module: module.analysis_path.clone(),
                analysis_source: Arc::from(module.analysis_source.as_str()),
            })
            .collect::<Vec<_>>();
        let edges = [
            "bit",
            "jit",
            "ffi",
            "string.buffer",
            "table.clear",
            "table.new",
            "utf8",
        ]
        .map(|key| LuauModuleEdge {
            importer: main.into(),
            literal: key.into(),
            target: catalog.modules[key].analysis_path.clone(),
        });
        let query = |id: &str, needle: &str, offset: usize, complete| {
            let before = &source[..source.find(needle).unwrap() + offset];
            LuauQuery {
                id: id.into(),
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
                operation: None,
                options: None,
                complete,
            }
        };
        let queries = [
            query("mask", "mask, hex", 1, false),
            query("hex", "mask, hex", "mask, h".len(), false),
            query("running", "running, feature, abi", 1, false),
            query(
                "feature",
                "running, feature, abi",
                "running, f".len(),
                false,
            ),
            query("abi", "feature, abi", "feature, a".len(), false),
            query("length", "length, left", 1, false),
            query("left", "left, right, concatenated", 1, false),
            query("right", "left, right, concatenated", "left, r".len(), false),
            query("concat", "right, concatenated", "right, c".len(), false),
            query("decoded", "decoded, text", 1, false),
            query("text", "decoded, text", "decoded, t".len(), false),
            query("info", "info.info", "info.".len(), true),
            query("b", "b:put", 0, false),
            query("first", "first, health", 1, false),
            query("health", "first, health", "first, h".len(), false),
            query("path", "searchPath, gcRunning", 1, false),
            query("gc", "searchPath, gcRunning", "searchPath, g".len(), false),
            query("all", "gcRunning, all", "gcRunning, a".len(), false),
            query("keyed", "keyed.hp", "keyed.".len(), true),
        ];
        let target = ProjectTarget::parse("love11-luajit");
        let capabilities = target.luau_runtime_capabilities().unwrap();
        let settings = LuauSettings {
            host_environment: Some(LuauHostEnvironment {
                globals: capabilities.globals.keys().cloned().collect(),
                preferred_game_modules: BTreeSet::new(),
                runtime_replacements: BTreeMap::new(),
                builtin_helpers: BTreeSet::new(),
                members: capabilities
                    .members
                    .iter()
                    .map(|(name, members)| (name.clone(), members.keys().cloned().collect()))
                    .collect(),
                unavailable_globals: ["buffer", "vector", "bit32", "typeof", "utf8"]
                    .into_iter()
                    .filter(|name| !capabilities.has_global(name))
                    .map(str::to_owned)
                    .collect(),
                augmentations: catalog
                    .augmentations
                    .iter()
                    .map(|augmentation| (augmentation.global.clone(), augmentation.alias.clone()))
                    .collect(),
                fresh_table_alias: Some(catalog.modules["table.new"].type_alias.clone()),
                test_environment: None,
            }),
            ..LuauSettings::default()
        };
        let mut session = LuauSession::new();
        let paths = [PathBuf::from(main)];
        let mut analyze = |revision, vfs: &VirtualFileSystem, queries: &[LuauQuery]| {
            session
                .analyze(
                    LuauProjectInput {
                        revision,
                        snapshot: &vfs.snapshot(),
                        source_paths: &paths,
                        source_overrides: &[],
                        host_modules: &hosts,
                        allow_incomplete: false,
                        edges: &edges,
                        unresolved_requires: &[],
                        definitions: &catalog.definitions,
                        settings: &settings,
                        entry: Path::new(main),
                        queries,
                    },
                    None,
                )
                .unwrap()
        };
        let result = analyze(1, &vfs, &queries);
        assert_eq!(result.status, LuauStatus::Checked, "{result:?}");
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        for query in &result.queries {
            let expected = match query.id.as_str() {
                "running" | "abi" | "gc" => "boolean",
                "mask" | "length" | "info" | "first" | "health" | "keyed" => "number",
                "decoded" => "unknown",
                "b" => BUFFER_TYPE,
                _ => "string",
            };
            assert_eq!(query.ty.as_deref(), Some(expected), "{query:?}");
        }
        assert_eq!(result.imports["Bit"], catalog.modules["bit"].analysis_path);
        assert_eq!(
            result.imports["Buffer"],
            catalog.modules["string.buffer"].analysis_path
        );
        assert_eq!(
            result.imports["Utf8"],
            catalog.modules["utf8"].analysis_path
        );
        assert_eq!(
            result.imports["new"],
            catalog.modules["table.new"].analysis_path
        );
        // The checker reports excessive assignment cardinality from a
        // finite return pack, while Lua itself would fill missing values
        // with nil. Test this upstream checker contract separately from
        // the valid, annotation-free consumer.
        let too_many = source
            .replace("local left, right = ", "local left, right, missing = ")
            .replace("local all = b:get()", "local all, nothing = b:get()");
        vfs.open_file(main, &too_many, VfsSourceKind::Tua);
        let result = analyze(2, &vfs, &[]);
        assert_eq!(result.status, LuauStatus::Checked, "{result:?}");
        assert_eq!(result.diagnostics.len(), 2, "{:?}", result.diagnostics);
        assert!(result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("only returns 2 values")));
        assert!(result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("only returns 1 value")));

        let negative = source
            .replace("Bit.band(7, 3)", "Bit.band(false)")
            .replace("Ffi.abi(\"64bit\")", "Ffi.abi(false)")
            .replace("false }, metatable", "true }, metatable")
            .replace("clear({ hp = 4 })", "clear(3)")
            .replace("b:get()", "b:get(false)")
            .replace("new(4, 0)", "new(false, 0)")
            .replace("Utf8.offset(\"café\", 1)", "Utf8.offset(\"café\", false)");
        vfs.open_file(main, &negative, VfsSourceKind::Tua);
        let result = analyze(3, &vfs, &[]);
        assert_eq!(result.status, LuauStatus::Checked, "{result:?}");
        assert!(result.diagnostics.len() >= 5, "{:?}", result.diagnostics);
        assert!(result
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.module == Path::new(main)));
    }
}
