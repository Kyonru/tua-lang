use super::*;
use crate::parse_lua_source;

#[test]
fn lowers_simple_returned_exports_from_stock_lua() {
    let parsed = parse_lua_source(
        "src/main.lua",
        r#"
local Player = require("player")

local M = {}

function M.new()
  return Player.new()
end

return {
  new = M,
  dynamic = Player.new(),
}
"#,
    )
    .expect("source should parse");

    let module = lower_parsed_source(&parsed);

    let simple = module
        .exports
        .iter()
        .find(|export| export.name == "new")
        .expect("simple export should exist");
    assert!(matches!(simple.value, HirExportValue::Symbol(_)));

    let dynamic = module
        .exports
        .iter()
        .find(|export| export.name == "dynamic")
        .expect("dynamic export should exist");
    assert_eq!(dynamic.value, HirExportValue::Unknown);
}

#[test]
fn resolves_nearest_same_file_value_definition() {
    let parsed = parse_lua_source(
        "src/main.lua",
        r#"
local value = 1

local function run(value)
  return value
end
"#,
    )
    .expect("source should parse");

    let module = lower_parsed_source(&parsed);
    let symbol = module
        .definition_for_value(
            "value",
            SourcePosition {
                line: 5,
                column: 10,
            },
        )
        .expect("parameter should be nearest value");

    assert_eq!(symbol.kind, HirSymbolKind::Parameter);
    assert_eq!(symbol.name_span.start.line, 4);
}

#[test]
fn dynamic_return_expression_remains_unknown() {
    let parsed = parse_lua_source(
        "src/main.lua",
        r#"
local M = {}
return {
  value = get_value().field,
}
"#,
    )
    .expect("source should parse");

    let module = lower_parsed_source(&parsed);

    assert_eq!(module.exports[0].value, HirExportValue::Unknown);
}
