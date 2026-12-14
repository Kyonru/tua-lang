use super::*;
use proptest::prelude::*;
use std::path::PathBuf;

#[test]
fn rejects_excessive_nesting_and_operator_chains_before_parsing() {
    for source in [
        format!("local x = {}1{}", "(".repeat(1000), ")".repeat(1000)),
        format!("{}print(1){}", "do ".repeat(1000), " end".repeat(1000)),
        format!("local x = {}true", "not ".repeat(1000)),
        format!("local x = 1{}", " +\n 1".repeat(1000)),
        format!("local x = a{}", ".field".repeat(1000)),
    ] {
        let errors = parse_raw_lua_source("limit.lua", &source).unwrap_err();
        assert!(errors[0].message.contains("complexity limit"));
    }
    let source = format!(
        "-- {}\nlocal x = [=[{}]=]\n",
        "(".repeat(1000),
        "function ".repeat(1000)
    );
    assert!(parse_raw_lua_source("literal.lua", source).is_ok());
    // Match the CLI/LSP analysis stack when exercising the accepted boundary.
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let source = format!("local x = {}1{}", "(".repeat(64), ")".repeat(64));
            assert!(parse_raw_lua_source("bounded.lua", source).is_ok());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn accepts_a_leading_utf8_byte_order_mark() {
    let lua = parse_lua_source("module.lua", "\u{feff}return { value = 1 }\n")
        .expect("Lua source with a byte-order mark should parse");
    assert_eq!(lua.source, "return { value = 1 }\n");

    let diagnostics = parse_lua_source("main.lua", "\u{feff}local x = = 1\n")
        .expect_err("invalid source should still fail");
    assert_eq!(
        (diagnostics[0].line, diagnostics[0].column),
        (1, 9),
        "columns should count from the first visible character: {diagnostics:?}"
    );
}

#[test]
fn raw_lua_parse_contains_lua_compatible_syntax_only() {
    let raw = parse_raw_lua_source("src/plain.lua", "local value = 1\n")
        .expect("plain Lua should raw parse");

    assert_eq!(raw.path, PathBuf::from("src/plain.lua"));
    assert_eq!(raw.source, "local value = 1\n");
    assert_eq!(raw.statement_count(), 1);
    assert!(raw.span.is_some());
}

#[test]
fn parses_local_assignments() {
    let parsed = parse_lua_source("src/local.lua", "local x = 1\nlocal y = x + 2\n")
        .expect("locals should parse");

    assert_eq!(parsed.path, PathBuf::from("src/local.lua"));
    assert_eq!(parsed.statement_count(), 2);
    assert!(parsed.span.is_some());
}

#[test]
fn parses_functions_and_returns() {
    let parsed = parse_lua_source(
        "src/function.lua",
        r#"
local function add(a, b)
  return a + b
end
"#,
    )
    .expect("function should parse");

    assert_eq!(parsed.statement_count(), 1);
    assert!(parsed.source.contains("return a + b"));
}

#[test]
fn parses_table_constructors() {
    let parsed = parse_lua_source(
        "src/table.lua",
        r#"
local player = {
  hp = 100,
  alive = true,
}
"#,
    )
    .expect("table should parse");

    assert_eq!(parsed.statement_count(), 1);
    assert!(parsed.source.contains("alive"));
}

#[test]
fn parses_return_statements() {
    let parsed =
        parse_lua_source("src/return.lua", "return { ok = true }\n").expect("return should parse");

    assert_eq!(parsed.statement_count(), 0);
    assert!(parsed.has_return());
}

#[test]
fn parses_require_calls() {
    let parsed = parse_lua_source(
        "src/require.lua",
        r#"
local Player = require("player")
return Player
"#,
    )
    .expect("require should parse");

    assert_eq!(parsed.statement_count(), 1);
    assert!(parsed.has_return());
    assert!(parsed.source.contains("require"));
}

#[test]
fn parses_luahelper_doc_annotations_into_source_model() {
    let parsed = parse_lua_source(
        "src/lua_doc.lua",
        r#"---@class Player : Entity playable character
---@field public hp number current health
---@field name? string optional display name
---@alias PlayerId string|number identifier
---@type { hp: number, alive?: boolean }
---@generic T : Player, U
---@version JIT
---@param player Player target player
---@param amount? number optional amount
---@return Player updated player
local function damage(player, amount)
  return player
end
"#,
    )
    .expect("Lua doc annotations should parse with Tua source");

    assert_eq!(parsed.lua_doc_annotations.len(), 10);

    let LuaDocAnnotationKind::Class(class) = &parsed.lua_doc_annotations[0].kind else {
        panic!("first annotation should be a class");
    };
    assert_eq!(class.name, "Player");
    assert_eq!(class.extends.as_deref(), Some("Entity"));
    assert_eq!(
        parsed.lua_doc_annotations[0].documentation.as_deref(),
        Some("playable character")
    );
    assert_eq!(class.name_span.start.line, 1);

    let LuaDocAnnotationKind::Field(field) = &parsed.lua_doc_annotations[1].kind else {
        panic!("second annotation should be a field");
    };
    assert_eq!(field.name, "hp");
    assert_eq!(field.visibility.as_deref(), Some("public"));
    assert!(!field.optional);
    assert_eq!(field.ty, TuaType::Named("number".to_owned()));
    assert_eq!(
        parsed.lua_doc_annotations[1].documentation.as_deref(),
        Some("current health")
    );

    let LuaDocAnnotationKind::Field(field) = &parsed.lua_doc_annotations[2].kind else {
        panic!("third annotation should be a field");
    };
    assert_eq!(field.name, "name");
    assert!(field.optional);

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[3].kind else {
        panic!("fourth annotation should be an alias");
    };
    assert_eq!(alias.name, "PlayerId");
    assert_eq!(
        alias.ty,
        TuaType::Union(vec![
            TuaType::Named("string".to_owned()),
            TuaType::Named("number".to_owned())
        ])
    );

    let LuaDocAnnotationKind::Type(type_annotation) = &parsed.lua_doc_annotations[4].kind else {
        panic!("fifth annotation should be a type annotation");
    };
    let TuaType::Table(fields) = &type_annotation.ty else {
        panic!("type annotation should contain a table shape");
    };
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].name, "hp");
    assert!(!fields[0].optional);
    assert_eq!(fields[1].name, "alive");
    assert!(fields[1].optional);

    let LuaDocAnnotationKind::Generic(generic) = &parsed.lua_doc_annotations[5].kind else {
        panic!("sixth annotation should be generic");
    };
    assert_eq!(generic.parameters.len(), 2);
    assert_eq!(generic.parameters[0].name, "T");
    assert_eq!(
        generic.parameters[0].bound,
        Some(TuaType::Named("Player".to_owned()))
    );
    assert_eq!(generic.parameters[1].name, "U");

    let LuaDocAnnotationKind::Version(version) = &parsed.lua_doc_annotations[6].kind else {
        panic!("seventh annotation should be version");
    };
    assert_eq!(version.expression, "JIT");

    let LuaDocAnnotationKind::Param(param) = &parsed.lua_doc_annotations[7].kind else {
        panic!("eighth annotation should be a param");
    };
    assert_eq!(param.name, "player");
    assert_eq!(param.ty, TuaType::Named("Player".to_owned()));
    assert!(!param.optional);

    let LuaDocAnnotationKind::Param(param) = &parsed.lua_doc_annotations[8].kind else {
        panic!("ninth annotation should be a param");
    };
    assert_eq!(param.name, "amount");
    assert!(param.optional);

    let LuaDocAnnotationKind::Return(return_annotation) = &parsed.lua_doc_annotations[9].kind
    else {
        panic!("tenth annotation should be return");
    };
    assert_eq!(return_annotation.returns.len(), 1);
    assert_eq!(
        return_annotation.returns[0].ty,
        TuaType::Named("Player".to_owned())
    );
    assert_eq!(
        parsed.lua_doc_annotations[9].documentation.as_deref(),
        Some("updated player")
    );
    assert_eq!(parsed.lua_doc_annotations[9].span.start.line, 10);
    assert_eq!(parsed.lua_doc_annotations[9].tag_span.start.column, 4);
}

#[test]
fn stock_lua_documentation_ignores_tags_inside_strings_and_block_comments() {
    let parsed = parse_lua_source(
        "module.lua",
        r#"local serial = 1ULL
local example = [[
---@generic TextFixture
---@param bad
]]
--[=[
---@generic BlockFixture
---@return
]=]

---@generic Actual
---@param value Actual
---@return Actual
local function identity(value)
  return value
end

return { identity = identity, example = example, serial = serial }
"#,
    )
    .unwrap();
    assert!(parsed.lua_doc_diagnostics.is_empty());
    assert_eq!(parsed.lua_doc_annotations.len(), 3);
    let LuaDocAnnotationKind::Generic(generic) = &parsed.lua_doc_annotations[0].kind else {
        panic!("expected the actual generic tag");
    };
    assert_eq!(generic.parameters[0].name, "Actual");
    assert_eq!(parsed.lua_doc_annotations[0].span.start.line, 11);
}

#[test]
fn parses_lua_doc_string_literal_union_fields_as_literals() {
    let parsed = parse_lua_source(
        "src/lua_doc.lua",
        r#"---@class Enemy
---@field type 'friendly' | 'mad'
local Enemy = {}
"#,
    )
    .expect("Lua doc annotations should parse with Lua source");

    assert_eq!(parsed.lua_doc_annotations.len(), 2);

    let LuaDocAnnotationKind::Field(field) = &parsed.lua_doc_annotations[1].kind else {
        panic!("second annotation should be a field");
    };

    assert_eq!(field.name, "type");
    assert_eq!(
        field.ty,
        TuaType::Union(vec![
            TuaType::StringLiteral("friendly".to_owned()),
            TuaType::StringLiteral("mad".to_owned()),
        ])
    );
}

#[test]
fn parses_lua_doc_luacats_type_forms() {
    let parsed = parse_lua_source(
        "src/lua_doc.lua",
        r#"---@alias MaybeName string?
---@alias Images Image[]
---@alias Point [number, number]
---@alias Sources { [string]: Source }
---@alias ImageMap table<string, Image>
---@alias Loader fun(path: string, cache?: boolean): Image
"#,
    )
    .expect("Lua doc annotations should parse with Lua source");

    assert_eq!(parsed.lua_doc_annotations.len(), 6);

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[0].kind else {
        panic!("first annotation should be alias");
    };
    assert_eq!(
        alias.ty,
        TuaType::Union(vec![
            TuaType::Named("string".to_owned()),
            TuaType::Named("nil".to_owned()),
        ])
    );

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[1].kind else {
        panic!("second annotation should be alias");
    };
    assert_eq!(
        alias.ty,
        TuaType::Array(Box::new(TuaType::Named("Image".to_owned())))
    );

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[2].kind else {
        panic!("third annotation should be alias");
    };
    assert_eq!(
        alias.ty,
        TuaType::Tuple(vec![
            TuaType::Named("number".to_owned()),
            TuaType::Named("number".to_owned()),
        ])
    );

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[3].kind else {
        panic!("fourth annotation should be alias");
    };
    assert_eq!(
        alias.ty,
        TuaType::Dictionary {
            key: Box::new(TuaType::Named("string".to_owned())),
            value: Box::new(TuaType::Named("Source".to_owned())),
        }
    );

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[4].kind else {
        panic!("fifth annotation should be alias");
    };
    assert_eq!(
        alias.ty,
        TuaType::Dictionary {
            key: Box::new(TuaType::Named("string".to_owned())),
            value: Box::new(TuaType::Named("Image".to_owned())),
        }
    );

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[5].kind else {
        panic!("sixth annotation should be alias");
    };
    let TuaType::Function {
        parameters,
        returns,
    } = &alias.ty
    else {
        panic!("function alias should parse as function type");
    };
    assert_eq!(parameters.len(), 2);
    assert_eq!(parameters[0].name.as_deref(), Some("path"));
    assert_eq!(parameters[0].ty, TuaType::Named("string".to_owned()));
    assert_eq!(parameters[1].name.as_deref(), Some("cache"));
    assert!(parameters[1].optional);
    assert_eq!(returns, &vec![TuaType::Named("Image".to_owned())]);
}

#[test]
fn parses_lua_doc_overload_vararg_and_identifier_type() {
    let parsed = parse_lua_source(
        "src/lua_doc.lua",
        r#"---@overload fun(path: identifier): Image path overload
---@vararg identifier extra names
local function load(path, ...)
end
"#,
    )
    .expect("LuaDoc overload and vararg annotations should parse");

    assert_eq!(parsed.lua_doc_annotations.len(), 2);

    let LuaDocAnnotationKind::Overload(overload) = &parsed.lua_doc_annotations[0].kind else {
        panic!("first annotation should be overload");
    };
    let TuaType::Function {
        parameters,
        returns,
    } = &overload.ty
    else {
        panic!("overload should parse as a function type");
    };
    assert_eq!(parameters.len(), 1);
    assert_eq!(parameters[0].name.as_deref(), Some("path"));
    assert_eq!(parameters[0].ty, TuaType::Named("string".to_owned()));
    assert_eq!(returns, &vec![TuaType::Named("Image".to_owned())]);
    assert_eq!(
        parsed.lua_doc_annotations[0].documentation.as_deref(),
        Some("path overload")
    );
    assert_eq!(overload.type_span.start.line, 1);

    let LuaDocAnnotationKind::Vararg(vararg) = &parsed.lua_doc_annotations[1].kind else {
        panic!("second annotation should be vararg");
    };
    assert_eq!(vararg.ty, TuaType::Named("string".to_owned()));
    assert_eq!(
        parsed.lua_doc_annotations[1].documentation.as_deref(),
        Some("extra names")
    );
    assert_eq!(vararg.type_span.start.line, 2);
}

#[test]
fn parses_lua_doc_functions_with_optional_parameters_and_return_packs() {
    let parsed = parse_lua_source(
        "src/callbacks.lua",
        r#"---@alias EventHandler fun(player: Player, damage: number, ...: string): boolean, string
---@alias Hooks { onHit: EventHandler, format: fun(value?: number): string }
return {}
"#,
    )
    .expect("native function types should parse");

    let alias_type = |name: &str| {
        parsed
            .lua_doc_annotations
            .iter()
            .find_map(|annotation| match &annotation.kind {
                LuaDocAnnotationKind::Alias(alias) if alias.name == name => Some(&alias.ty),
                _ => None,
            })
            .expect("LuaCATS alias should exist")
    };
    let handler = alias_type("EventHandler");
    let TuaType::Function {
        parameters,
        returns,
    } = handler
    else {
        panic!("handler alias should be a function type");
    };

    assert_eq!(parameters.len(), 3);
    assert_eq!(parameters[0].name.as_deref(), Some("player"));
    assert_eq!(parameters[0].ty, TuaType::Named("Player".to_owned()));
    assert_eq!(parameters[1].name.as_deref(), Some("damage"));
    assert_eq!(parameters[1].ty, TuaType::Named("number".to_owned()));
    assert!(parameters[2].variadic);
    assert_eq!(parameters[2].ty, TuaType::Named("string".to_owned()));
    assert_eq!(
        returns,
        &vec![
            TuaType::Named("boolean".to_owned()),
            TuaType::Named("string".to_owned()),
        ]
    );

    let TuaType::Table(fields) = alias_type("Hooks") else {
        panic!("hooks should be a table type");
    };
    let TuaType::Function { parameters, .. } = &fields[1].ty else {
        panic!("format field should be a function type");
    };
    assert!(parameters[0].optional);
}

#[test]
fn parses_additional_luals_annotation_tags() {
    let parsed = parse_lua_source(
        "src/lua_doc.lua",
        r#"---@meta love.graphics
---@module 'graphics'
---@enum BlendMode
---@diagnostic disable-next-line: undefined-global
---@cast value +Player
---@as Player
---@deprecated use newPlayer
---@nodiscard
"#,
    )
    .expect("Lua doc annotations should parse with Lua source");

    assert_eq!(parsed.lua_doc_annotations.len(), 8);
    assert!(matches!(
        parsed.lua_doc_annotations[0].kind,
        LuaDocAnnotationKind::Meta(_)
    ));
    assert!(matches!(
        parsed.lua_doc_annotations[1].kind,
        LuaDocAnnotationKind::Module(_)
    ));
    assert!(matches!(
        parsed.lua_doc_annotations[2].kind,
        LuaDocAnnotationKind::Enum(_)
    ));
    assert!(matches!(
        parsed.lua_doc_annotations[3].kind,
        LuaDocAnnotationKind::Diagnostic(_)
    ));
    assert!(matches!(
        parsed.lua_doc_annotations[4].kind,
        LuaDocAnnotationKind::Cast(_)
    ));
    assert!(matches!(
        parsed.lua_doc_annotations[5].kind,
        LuaDocAnnotationKind::As(_)
    ));
    assert!(matches!(
        parsed.lua_doc_annotations[6].kind,
        LuaDocAnnotationKind::Deprecated(_)
    ));
    assert_eq!(
        parsed.lua_doc_annotations[6].documentation.as_deref(),
        Some("use newPlayer")
    );
    assert!(matches!(
        parsed.lua_doc_annotations[7].kind,
        LuaDocAnnotationKind::NoDiscard(_)
    ));
}

#[test]
fn parses_lua_doc_annotations_without_requiring_valid_lua() {
    let result = parse_lua_doc_annotations(
        "src/broken.lua",
        r#"---@class Broken
local value =
"#,
    );

    assert_eq!(result.annotations.len(), 1);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn malformed_lua_doc_annotations_are_diagnostic_only_when_enabled() {
    let source = r#"---@class
---@field hp
---@param value
---@return
"#;
    let quiet = parse_lua_doc_annotations("src/bad_doc.lua", source);
    let noisy = parse_lua_doc_annotations_with_options(
        "src/bad_doc.lua",
        source,
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );

    assert_eq!(quiet.annotations.len(), 0);
    assert!(quiet.diagnostics.is_empty());
    assert_eq!(noisy.diagnostics.len(), 4);
    assert!(noisy.diagnostics.iter().all(|diagnostic| {
        diagnostic.code == Some(DiagnosticCode::SYNTAX_DOC_ANNOTATION)
            && diagnostic.severity == crate::DiagnosticSeverity::Warning
    }));
}

#[test]
fn keeps_type_syntax_out_of_lua_compatible_parser() {
    let diagnostics = parse_lua_source("src/typed.lua", "local score: number = 0\n")
        .expect_err("plain Lua parser should reject erased type syntax");

    assert_eq!(diagnostics[0].code, Some(DiagnosticCode::SYNTAX_PARSE));
}

#[test]
fn syntax_errors_produce_tl000x_diagnostics_with_locations() {
    let diagnostics =
        parse_lua_source("src/broken.lua", "local x = \n").expect_err("invalid Lua should fail");

    assert!(!diagnostics.is_empty());

    let first = &diagnostics[0];

    assert_eq!(first.file, PathBuf::from("src/broken.lua"));
    assert_eq!(first.severity, crate::DiagnosticSeverity::Error);
    assert_eq!(first.code, Some(DiagnosticCode::SYNTAX_PARSE));
    assert!(first.line >= 1);
    assert!(first.column >= 1);
    assert!(first.format_cli().contains("error TL0001"));
}

#[test]
fn stock_lua_rejects_backtick_tokens_and_keeps_backtick_payloads() {
    for (source, column) in [("`", 1), ("\"\"`", 3), ("return `value`", 8)] {
        let errors = parse_raw_lua_source("src/plain.lua", source).unwrap_err();
        assert_eq!((errors[0].line, errors[0].column), (1, column));
        assert!(errors[0].message.contains("backtick interpolation"));
    }
    for source in ["return '`'", "return [[`]]", "-- `\nreturn 1"] {
        parse_raw_lua_source("src/plain.lua", source).unwrap();
    }
}

#[test]
fn parses_multiline_lua_doc_alias_members() {
    let parsed = parse_lua_source(
        "src/lua_doc.lua",
        r#"---@alias DrawMode
---| "fill" # solid shape
---|> "line"
---| number

---@alias Single
---| "only"
local value = 1
"#,
    )
    .expect("multi-line aliases should parse with Lua source");

    assert_eq!(parsed.lua_doc_annotations.len(), 2);

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[0].kind else {
        panic!("first annotation should be an alias");
    };
    assert_eq!(alias.name, "DrawMode");
    assert_eq!(
        alias.ty,
        TuaType::Union(vec![
            TuaType::StringLiteral("fill".to_owned()),
            TuaType::StringLiteral("line".to_owned()),
            TuaType::Named("number".to_owned()),
        ])
    );
    assert_eq!(alias.type_span.start.line, 2);
    assert_eq!(alias.type_span.end.line, 4);

    let LuaDocAnnotationKind::Alias(alias) = &parsed.lua_doc_annotations[1].kind else {
        panic!("second annotation should be an alias");
    };
    assert_eq!(alias.name, "Single");
    assert_eq!(alias.ty, TuaType::StringLiteral("only".to_owned()));
}

#[test]
fn bare_lua_doc_alias_without_members_still_reports_its_missing_type() {
    let parsed = parse_lua_doc_annotations_with_options(
        "src/lua_doc.lua",
        "---@alias Missing\nlocal value = 1\n",
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );

    assert!(parsed.annotations.is_empty());
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
}

#[test]
fn lua_doc_multiple_returns_preserve_nested_types_and_description() {
    let source =
        "---@return number, { x: number, y: number }, [string, boolean] Dimensions and metadata.\n";
    let parsed = parse_lua_doc_annotations_with_options(
        "api.lua",
        source,
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let annotation = &parsed.annotations[0];
    let LuaDocAnnotationKind::Return(result) = &annotation.kind else {
        panic!("return annotation")
    };
    assert_eq!(result.returns.len(), 3);
    assert_eq!(result.returns[0].ty, TuaType::Named("number".to_owned()));
    assert!(matches!(&result.returns[1].ty, TuaType::Table(fields) if fields.len() == 2));
    assert!(matches!(&result.returns[2].ty, TuaType::Tuple(items) if items.len() == 2));
    assert_eq!(
        annotation.documentation.as_deref(),
        Some("Dimensions and metadata.")
    );
    for malformed in ["---@return number,", "---@return number,, string"] {
        assert!(!parse_lua_doc_annotations_with_options(
            "api.lua",
            malformed,
            LuaDocParseOptions {
                diagnostics_enabled: true
            }
        )
        .diagnostics
        .is_empty());
    }
}

#[test]
fn lua_doc_field_function_preserves_multiple_returns_and_description() {
    let parsed = parse_lua_doc_annotations_with_options(
        "api.lua",
        "---@class Camera\n---@field toWorld fun(self: Camera, x: number): number, number world coordinates\n",
        LuaDocParseOptions { diagnostics_enabled: true },
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let field = &parsed.annotations[1];
    let LuaDocAnnotationKind::Field(field_type) = &field.kind else {
        panic!("field annotation")
    };
    assert!(
        matches!(&field_type.ty, TuaType::Function { returns, .. } if returns == &vec![TuaType::Named("number".to_owned()), TuaType::Named("number".to_owned())])
    );
    assert_eq!(field.documentation.as_deref(), Some("world coordinates"));
}

#[test]
fn lua_source_dialect_accepts_luajit_hex_floats_and_suffixes() {
    for literal in ["0x1.fp3", "0x1p-2", "1LL", "1ULL", "1i"] {
        let source = format!("return {literal}\n");
        assert!(parse_lua_source("legacy.lua", &source).is_ok(), "{literal}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        max_shrink_iters: 1_024,
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_unicode_returns_recoverable_syntax_results(
        characters in proptest::collection::vec(any::<char>(), 0..=512),
    ) {
        let source: String = characters.into_iter().collect();
        let _ = parse_raw_lua_source("fuzz/input.lua", &source);
        let _ = crate::formatter::format_luau_source("fuzz/input.tua", &source, &crate::FormatOptions::default());
    }
}
