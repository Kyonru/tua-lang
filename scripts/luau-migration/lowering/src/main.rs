use darklua_core::{process, Configuration, Options, Resources};
use full_moon::ast::LuaVersion;
use std::{env, fs, path::Path};
use stylua_lib::{CallParenType, Config, IndentType, OutputVerification, QuoteStyle};

fn lower(source: &str, extension: &str, generator: &str) -> Result<String, String> {
    let path = format!("input/main.{extension}");
    let output = "output/main.lua";
    let resources = Resources::from_memory();
    resources
        .write(&path, source)
        .map_err(|error| format!("{error:?}"))?;
    // Explicitly opt both extensions into Luau, with no project discovery or
    // default transforms. Run only one source per invocation.
    let configuration: Configuration = serde_json::from_value(serde_json::json!({
        "generator": generator,
        "loaders": {
            "**/*.tua": "luau",
            "**/*.luau": "luau",
        },
        "rules": [
            "remove_types",
            "remove_attribute",
            "remove_compound_assignment",
            "remove_continue",
            "remove_floor_division",
            "remove_if_expression",
            "remove_interpolated_string",
            "convert_luau_number"
        ]
    }))
    .map_err(|error| error.to_string())?;

    process(
        &resources,
        Options::new(&path)
            .with_configuration(configuration)
            .with_output(output),
    )
    .map_err(|error| error.to_string())?
    .result()
    .map_err(|errors| format!("{errors:?}"))?;
    resources.get(output).map_err(|error| format!("{error:?}"))
}

fn validate_lua(output: &str) {
    full_moon::parse_fallible(output, LuaVersion::lua51())
        .into_result()
        .expect("lowered output must parse as Lua 5.1");
}

fn format(source: &str, syntax: stylua_lib::LuaVersion) -> Result<String, stylua_lib::Error> {
    stylua_lib::format_code(
        source,
        Config {
            syntax,
            indent_type: IndentType::Spaces,
            indent_width: 2,
            column_width: 100,
            quote_style: QuoteStyle::AutoPreferDouble,
            call_parentheses: CallParenType::Input,
            ..Config::default()
        },
        None,
        OutputVerification::Full,
    )
}

fn main() {
    let destination = env::args_os()
        .nth(1)
        .expect("usage: tua-luau-lowering-probe <evidence-directory>");
    let destination = Path::new(&destination);
    fs::create_dir_all(destination).unwrap();

    let sources = [
        (
            "type_import_main",
            include_str!("../fixtures/type_imports/luau/main.luau"),
        ),
        (
            "type_import_effects",
            include_str!("../fixtures/type_imports/luau/effects.tua"),
        ),
        ("conformance", include_str!("../fixtures/conformance.luau")),
        ("compound", include_str!("../fixtures/compound.tua")),
        ("love_main", include_str!("../fixtures/love_main.luau")),
        (
            "windward_flight",
            include_str!("../fixtures/windward_flight.tua"),
        ),
        (
            "windward_upgrades",
            include_str!("../fixtures/windward_upgrades.luau"),
        ),
    ];
    for (name, source) in sources {
        let tua = lower(source, "tua", "retain_lines").unwrap();
        let luau = lower(source, "luau", "retain_lines").unwrap();
        assert_eq!(tua, luau, "extension changed output for {name}");
        assert_ne!(tua, source, "{name} was copied, not lowered");
        validate_lua(&tua);
        fs::write(destination.join(format!("{name}.lua")), &tua).unwrap();
        let readable = lower(source, "luau", "readable").unwrap();
        validate_lua(&readable);
        fs::write(destination.join(format!("{name}.readable.lua")), &readable).unwrap();
        let formatted = format(source, stylua_lib::LuaVersion::Luau).unwrap();
        assert_eq!(
            formatted, source,
            "{name}: authored Luau fixture is not formatted"
        );
        assert_eq!(
            formatted,
            format(&formatted, stylua_lib::LuaVersion::Luau).unwrap(),
            "{name}: formatting not idempotent"
        );
        fs::write(
            destination.join(format!("{name}.formatted.luau")),
            formatted,
        )
        .unwrap();
        println!(
            "{name}: typed extensions equal; Lua 5.1 parse and Luau formatter idempotence passed"
        );
    }

    // Generalized iteration has no portable Lua 5.1 meaning even though its
    // emitted syntax parses. This sample must be rejected by Tua before lowering.
    let generalized = lower(
        "local item = {1, 2}\nfor i, v in item do print(i, v) end\n",
        "luau",
        "retain_lines",
    )
    .unwrap();
    validate_lua(&generalized);
    fs::write(
        destination.join("unsupported-generalized-iteration.lua"),
        generalized,
    )
    .unwrap();

    // This valid Luau source detects a behavioral limitation independent of
    // parsing: multiple elseif branches must preserve predicate order.
    let multiple_branches = lower(
        include_str!("../fixtures/multiple_branches.luau"),
        "luau",
        "retain_lines",
    )
    .unwrap();
    validate_lua(&multiple_branches);
    fs::write(destination.join("multiple_branches.lua"), multiple_branches).unwrap();

    let comments = include_str!("../fixtures/comments.luau");
    for generator in ["retain_lines", "readable"] {
        let lowered = lower(comments, "luau", generator).unwrap();
        validate_lua(&lowered);
        fs::write(
            destination.join(format!("comments.{generator}.lua")),
            lowered,
        )
        .unwrap();
    }

    let luajit_hex = "local value=0x1.fp3\nreturn value\n";
    match format(luajit_hex, stylua_lib::LuaVersion::LuaJIT) {
        Ok(output) => fs::write(destination.join("formatter.hex.upstream.lua"), output).unwrap(),
        Err(error) => println!("LuaJIT hex fraction format error: {error}"),
    }

    let formatter_source = include_str!("../fixtures/formatter.lua");
    match format(formatter_source, stylua_lib::LuaVersion::LuaJIT) {
        Ok(formatted) => {
            println!(
                "LuaJIT formatting idempotence: {}",
                format(&formatted, stylua_lib::LuaVersion::LuaJIT)
                    .is_ok_and(|second| second == formatted)
            );
            fs::write(destination.join("formatter.upstream.lua"), formatted).unwrap();
        }
        Err(error) => println!("LuaJIT format error: {error}"),
    }
}
