use super::*;

const STOCK: &str = r#"local Player = {}

function Player.make(name)
  return { name = name }
end

local function reset(player, score)
  player.score = score
end

return { Player = Player, reset = reset }
"#;

fn symbols() -> Vec<DocumentSymbol> {
    let parsed = crate::parse_lua_source("src/player.lua", STOCK).unwrap();
    document_symbols_parsed_source(&parsed)
}

#[test]
fn stock_lua_outline_keeps_functions_parameters_and_export_fields() {
    let symbols = symbols();
    assert_eq!(
        symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect::<Vec<_>>(),
        ["Player.make", "reset", "exports"]
    );
    assert_eq!(symbols[0].kind, DocumentSymbolKind::Function);
    assert_eq!(symbols[0].children[0].kind, DocumentSymbolKind::Parameter);
    assert_eq!(symbols[0].children[0].name, "name");
    assert_eq!(symbols[1].children[0].name, "player");
    assert_eq!(symbols[1].children[1].name, "score");
    assert_eq!(symbols[2].kind, DocumentSymbolKind::ModuleExports);
    assert_eq!(symbols[2].children[0].name, "Player");
    assert_eq!(symbols[2].children[1].name, "reset");
}

#[test]
fn selection_ranges_are_contained_in_full_ranges() {
    fn check(symbol: &DocumentSymbol) {
        assert!(position_key(symbol.range.start) <= position_key(symbol.selection_range.start));
        assert!(position_key(symbol.selection_range.end) <= position_key(symbol.range.end));
        for child in &symbol.children {
            check(child);
        }
    }
    for symbol in &symbols() {
        check(symbol);
    }
}
