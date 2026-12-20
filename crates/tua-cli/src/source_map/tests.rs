use super::*;
use tua_core::emit::luau::{
    apply_luau_plan, extract_luau_operation_plan_with_annotations, LuauEmission,
};

fn emit_luau(source: &str, annotations: bool) -> LuauEmission {
    let plan = extract_luau_operation_plan_with_annotations(source, annotations)
        .expect("standard Luau syntax should produce a target plan");
    apply_luau_plan(source, &plan, &[]).expect("source should emit with provenance")
}

#[test]
fn line_map_keeps_authored_offsets_after_type_erasure_and_lowering() {
    let source = r#"
type Player = {
  hp: number,
}

local player: Player = { hp = 10 }
player.hp += 1
"#;
    let emission = emit_luau(source, false);
    assert!(!emission.lua.code.contains("type Player"));
    assert_eq!(
        line_mappings(&emission.lua.provenance),
        vec![1, 2, 3, 4, 5, 6, 7, 7, 7, 7]
            .into_iter()
            .enumerate()
            .map(|(index, source_line)| LineMapping {
                generated_line: index + 1,
                source_line,
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn line_map_keeps_nullable_parameter_and_default_expression_anchors() {
    let source = r#"local function greet(name: string?): string
  return name or "Ada"
end
"#;
    let emission = emit_luau(source, false);
    assert_eq!(
        emission.lua.code,
        "local function greet(name ) \n  return name or \"Ada\"\nend\n"
    );
    assert_eq!(
        line_mappings(&emission.lua.provenance),
        vec![
            LineMapping {
                generated_line: 1,
                source_line: 1
            },
            LineMapping {
                generated_line: 2,
                source_line: 2
            },
            LineMapping {
                generated_line: 3,
                source_line: 3
            },
        ]
    );
}

#[test]
fn source_map_serializes_static_import_provenance() {
    let source = "local Shared = require(\"./shared\")\nreturn Shared\n";
    let emission = emit_luau(source, false);
    let map = source_map_json(
        Path::new("project"),
        Path::new("project/src/main.tua"),
        Path::new("project/build/main.lua"),
        line_mappings(&emission.lua.provenance),
    );

    assert_eq!(
        map,
        json!({
            "version": 1,
            "generated": "build/main.lua",
            "source": "src/main.tua",
            "lineMappings": [
                { "generatedLine": 1, "sourceLine": 1 },
                { "generatedLine": 2, "sourceLine": 2 },
            ],
        })
    );
}

#[test]
fn debugger_source_map_serializes_standard_v3_mappings() {
    let mappings = vec![
        LineMapping {
            generated_line: 1,
            source_line: 1,
        },
        LineMapping {
            generated_line: 2,
            source_line: 2,
        },
        LineMapping {
            generated_line: 3,
            source_line: 8,
        },
        LineMapping {
            generated_line: 4,
            source_line: 3,
        },
    ];
    let map = debugger_source_map_json(
        Path::new("project"),
        Path::new("project/src/main.tua"),
        Path::new("project/build/main.lua"),
        &mappings,
    );

    assert_eq!(
        map,
        json!({
            "version": 3,
            "file": "main.lua",
            "sourceRoot": "..",
            "sources": ["src/main.tua"],
            "names": [],
            "mappings": "AAAA;AACA;AAMA;AALA",
        })
    );
}

#[test]
fn debugger_source_map_uses_nested_output_depth_for_source_root() {
    let map = debugger_source_map_json(
        Path::new("project"),
        Path::new("project/src/systems/player.tua"),
        Path::new("project/build/systems/player.lua"),
        &[LineMapping {
            generated_line: 1,
            source_line: 5,
        }],
    );

    assert_eq!(map["sourceRoot"], "../..");
    assert_eq!(map["sources"], json!(["src/systems/player.tua"]));
    assert_eq!(map["mappings"], "AAIA");
}

#[test]
fn source_map_serializes_luacats_annotation_provenance() {
    let source = "type Label = string\nlocal title: Label = \"Olá\"\n";
    let emission = emit_luau(source, true);
    let map = source_map_json(
        Path::new("project"),
        Path::new("project/src/main.tua"),
        Path::new("project/build/main.lua"),
        line_mappings(&emission.lua.provenance),
    );

    assert_eq!(
        emission.lua.code,
        "---@alias Label string\n   \n---@type Label\nlocal title  = \"Olá\"\n"
    );
    assert_eq!(
        map,
        json!({
            "version": 1,
            "generated": "build/main.lua",
            "source": "src/main.tua",
            "lineMappings": [
                { "generatedLine": 1, "sourceLine": 1 },
                { "generatedLine": 2, "sourceLine": 1 },
                { "generatedLine": 3, "sourceLine": 2 },
                { "generatedLine": 4, "sourceLine": 2 },
            ],
        })
    );
}

#[test]
fn source_map_keeps_multiline_and_non_ascii_source_lines() {
    let source = r#"type Message = {
  text: string,
}

local greeting: string = "Olá"
"#;
    let emission = emit_luau(source, false);
    let map = source_map_json(
        Path::new("project"),
        Path::new("project/src/main.tua"),
        Path::new("project/build/main.lua"),
        line_mappings(&emission.lua.provenance),
    );

    assert!(emission.lua.code.ends_with("local greeting  = \"Olá\"\n"));
    assert_eq!(
        map,
        json!({
            "version": 1,
            "generated": "build/main.lua",
            "source": "src/main.tua",
            "lineMappings": [
                { "generatedLine": 1, "sourceLine": 1 },
                { "generatedLine": 2, "sourceLine": 2 },
                { "generatedLine": 3, "sourceLine": 3 },
                { "generatedLine": 4, "sourceLine": 4 },
                { "generatedLine": 5, "sourceLine": 5 },
            ],
        })
    );
}

#[test]
fn luau_source_map_v3_columns_and_unmapped_segments_keep_delta_state() {
    use tua_core::emit::luau::LuauDebuggerSourcePoint;
    let point = |generated_line, generated_column, source| LuauDebuggerMappingPoint {
        generated_line,
        generated_column,
        source,
    };
    let original = |line, column| Some(LuauDebuggerSourcePoint { line, column });
    let points = [
        point(1, 0, None),
        point(2, 0, original(1, 0)),
        point(2, 5, original(1, 6)),
        point(2, 9, None),
        point(2, 11, original(3, 2)),
        point(4, 0, original(2, 0)),
    ];
    // Standard V3 one-field segments for generated-only origins, source
    // line/column deltas carried across unmapped pieces and empty lines.
    assert_eq!(debugger_point_mappings(&points), "A;AAAA,KAAM,I,EAEJ;;AADF");
}

#[test]
fn luau_source_map_writer_preserves_existing_traceback_shape_and_exact_debugger_anchors() {
    use std::time::{SystemTime, UNIX_EPOCH};
    use tua_core::emit::luau::{
        apply_luau_operations, LuauEmissionPart, LuauLoweringOperation, LuauOperationKind,
    };

    let source = "-- 🌳\r\nreturn 7\r\n";
    // A generated-only capture prelude is deliberately not attributed to
    // line 1. A generated edit after a non-BMP character uses UTF-16 columns.
    let anchor_start = source.find("🌳").unwrap();
    let anchor_end = anchor_start + "🌳".len();
    let operations = [
        LuauLoweringOperation {
            kind: LuauOperationKind::RuntimePrelude,
            range: 0..0,
            segments: vec![LuauEmissionPart::Generated {
                text: "local __capture = tostring\n".into(),
                anchor: None,
                kind: LuauOperationKind::RuntimePrelude,
            }],
        },
        LuauLoweringOperation {
            kind: LuauOperationKind::StringEscape,
            range: anchor_start..anchor_end,
            segments: vec![LuauEmissionPart::Generated {
                text: "tree".into(),
                anchor: Some(anchor_start..anchor_end),
                kind: LuauOperationKind::StringEscape,
            }],
        },
    ];
    let emission = apply_luau_operations(source, &operations).unwrap();
    assert_eq!(
        emission.lua.code,
        "local __capture = tostring\n-- tree\r\nreturn 7\r\n"
    );

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let cwd = std::env::temp_dir().join(format!(
        "tua-luau-source-map-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&cwd).unwrap();
    let authored = cwd.join("src/main.luau");
    let output = cwd.join("build/nested/main.lua");

    let result = (|| -> Result<(), Diagnostic> {
        write_luau_source_map(&cwd, &cwd, &authored, &output, &emission)?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&cwd);
        panic!("map write failed: {error:?}");
    }
    let traceback: Value =
        serde_json::from_str(&fs::read_to_string(source_map_path_for(&output)).unwrap()).unwrap();
    let debugger: Value =
        serde_json::from_str(&fs::read_to_string(debugger_source_map_path_for(&output)).unwrap())
            .unwrap();
    let loaded = load_traceback_maps(&cwd.join("build")).unwrap();
    fs::remove_dir_all(&cwd).unwrap();

    assert_eq!(
        traceback,
        json!({
            "version":1,"generated":"build/nested/main.lua","source":"src/main.luau",
            "sourceHash": format!("{:x}", Sha256::digest(source.as_bytes())),
            "sourceBytes": source.len(),
            "generatedHash": format!("{:x}", Sha256::digest(emission.lua.code.as_bytes())),
            "lineMappings":[
                {"generatedLine":2,"sourceLine":1},
                {"generatedLine":3,"sourceLine":2}
            ]
        })
    );
    assert_eq!(
        debugger,
        json!({
            "version":3,"file":"main.lua","sourceRoot":"../..","sources":["src/main.luau"],
            "names":[],
            // line 2 generated column 3 anchors original column 3;
            // copied CRLF begins at generated col 7, original UTF-16 col 5.
            "mappings":"A;AAAA,GAAG,IAAE;AACL"
        })
    );
    assert_eq!(loaded[0].lines.get(&1), None);
    assert_eq!(loaded[0].lines[&2], 1);
    assert_eq!(loaded[0].lines[&3], 2);
}
