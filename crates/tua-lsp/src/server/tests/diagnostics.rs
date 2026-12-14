use super::*;

struct ProtocolSignatureMismatchCase {
    protocol: &'static str,
    class: &'static str,
    method: &'static str,
    required_params: &'static str,
    required_return: &'static str,
    actual_params: &'static str,
    actual_return: &'static str,
    detail: &'static str,
}

const PROTOCOL_SIGNATURE_MISMATCH_CASES: &[ProtocolSignatureMismatchCase] = &[
    ProtocolSignatureMismatchCase {
        protocol: "InputContract",
        class: "NarrowInput",
        method: "visit",
        required_params: "value: number",
        required_return: "nil",
        actual_params: "value: string",
        actual_return: "nil",
        detail: "incompatible parameter `value` 1",
    },
    ProtocolSignatureMismatchCase {
        protocol: "ReturnContract",
        class: "BroadReturn",
        method: "read",
        required_params: "",
        required_return: "number",
        actual_params: "",
        actual_return: "number | string",
        detail: "incompatible return value 1",
    },
    ProtocolSignatureMismatchCase {
        protocol: "ArityContract",
        class: "ExtraRequired",
        method: "apply",
        required_params: "value: number",
        required_return: "nil",
        actual_params: "value: number, extra: string",
        actual_return: "nil",
        detail: "implementation requires 2 required arguments",
    },
    ProtocolSignatureMismatchCase {
        protocol: "VarargContract",
        class: "NoVarargs",
        method: "write",
        required_params: "...: string",
        required_return: "nil",
        actual_params: "",
        actual_return: "nil",
        detail: "protocol requires variadic arguments",
    },
    ProtocolSignatureMismatchCase {
        protocol: "ReturnCountContract",
        class: "ShortReturn",
        method: "decode",
        required_params: "",
        required_return: "(number, string)",
        actual_params: "",
        actual_return: "number",
        detail: "protocol declares 2 return values",
    },
];

#[test]
#[cfg(feature = "luau-migration-spike")]
fn parse_error_after_a_prototype_points_to_the_original_document_line() {
    let uri = "file:///tmp/prototype-followed-by-incomplete-edit.luau";
    let source = r#"local Agent = {}
Agent.__index = Agent
function Agent:update()
  print("update")
end
local current =
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        text_document_diagnostic_request(2, uri),
    ]);
    let diagnostics = response_with_id(&output, 2)["result"]["items"]
        .as_array()
        .expect("pull diagnostics should return items");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["code"], "TL0001");
    assert_eq!(
        diagnostics[0]["range"],
        json!({"start": {"line": 6, "character": 0}, "end": {"line": 6, "character": 0}})
    );
}

#[test]
fn diagnostic_severities_round_trip_through_lsp() {
    for (severity, expected) in [
        (DiagnosticSeverity::Error, 1),
        (DiagnosticSeverity::Warning, 2),
        (DiagnosticSeverity::Info, 3),
        (DiagnosticSeverity::Hint, 4),
    ] {
        let diagnostic = Diagnostic::new("src/main.tua", 3, 5, severity, "sample");
        let lsp = protocol::lsp_diagnostic_from_core(diagnostic, "");

        assert_eq!(lsp["severity"], expected);

        let round_tripped = protocol::core_diagnostic_from_lsp(Path::new("src/main.tua"), &lsp, "")
            .expect("diagnostic should round-trip");

        assert_eq!(round_tripped.severity, severity);
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn closed_audio_snapshot_field_error_reaches_pull_diagnostics() {
    let temp = TempProject::new("closed-audio-snapshot-field");
    let source = "local audio = audioSystem({})\nlocal snapshot = audio:snapshot()\nprint(snapshot.musicState)\n";
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        text_document_diagnostic_request(2, &uri),
    ]);
    let diagnostics = response_with_id(&output, 2)["result"]["items"]
        .as_array()
        .expect("pull diagnostics should return items");
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("musicState"))
                && range_text(source, &diagnostic["range"]) == "snapshot.musicState"
        }),
        "{diagnostics:#?}"
    );
}

#[test]
fn diagnostic_ranges_round_trip_through_lsp() {
    let diagnostic =
        Diagnostic::error("tua.toml", 2, 3, "unknown config key").with_range(2, 3, 2, 18);
    let lsp = protocol::lsp_diagnostic_from_core(diagnostic, "");

    assert_eq!(lsp["range"]["start"]["line"], 1);
    assert_eq!(lsp["range"]["start"]["character"], 2);
    assert_eq!(lsp["range"]["end"]["line"], 1);
    assert_eq!(lsp["range"]["end"]["character"], 17);

    let round_tripped = protocol::core_diagnostic_from_lsp(Path::new("tua.toml"), &lsp, "")
        .expect("diagnostic should round-trip");

    assert_eq!(round_tripped.line, 2);
    assert_eq!(round_tripped.column, 3);
    assert_eq!(round_tripped.end_line, 2);
    assert_eq!(round_tripped.end_column, 18);
}

#[test]
fn related_diagnostic_ranges_use_utf16_columns() {
    let source = "-- 😀 update";
    let path = std::env::temp_dir().join("related-utf16.tua");
    let diagnostic = Diagnostic::error(&path, 1, 1, "method does not satisfy protocol")
        .with_related_information(tua_core::DiagnosticRelatedInformation {
            file: path.clone(),
            span: tua_core::SourceSpan {
                start: SourcePosition { line: 1, column: 6 },
                end: SourcePosition {
                    line: 1,
                    column: 12,
                },
            },
            message: "protocol requirement `Updatable.update` is declared here".to_owned(),
        });
    let lsp = protocol::lsp_diagnostic_from_core(diagnostic, source);

    assert_eq!(
        lsp["relatedInformation"][0]["location"]["range"]["start"]["character"],
        6
    );
    assert_eq!(
        lsp["relatedInformation"][0]["location"]["range"]["end"]["character"],
        12
    );

    let round_tripped = protocol::core_diagnostic_from_lsp(&path, &lsp, source)
        .expect("related diagnostic should round-trip");
    assert_eq!(round_tripped.related_information.len(), 1);
    assert_eq!(
        round_tripped.related_information[0].span,
        tua_core::SourceSpan {
            start: SourcePosition { line: 1, column: 6 },
            end: SourcePosition {
                line: 1,
                column: 12,
            },
        }
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_diagnostics_underline_complete_identifier_tokens() {
    let project = TempProject::new("full-diagnostic-range");
    let source = "local unusedPlayer = 1\nprint(missingPlayer)\n";
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n[diagnostics]\nunused_locals = true\n");
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);
    let unused = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "TL4005")
        .expect("unused local warning should be published");
    let undefined = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "TL1100")
        .expect("undefined variable error should be published");

    assert_eq!(unused["severity"], 2);
    assert_eq!(range_text(source, &unused["range"]), "unusedPlayer");
    assert_eq!(undefined["severity"], 1);
    assert_eq!(range_text(source, &undefined["range"]), "missingPlayer");
}

#[cfg(feature = "luau-migration-spike")]
fn adopted_diagnostic_project(name: &str, source: &str) -> (TempProject, String) {
    let project = TempProject::new(name);
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    (project, uri)
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_matching_core_diagnostics() {
    let source = "local hp: number = \"full\"\nprint(hp)\n";
    let (project, uri) = adopted_diagnostic_project("core-diagnostics", source);
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
    ]);

    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert_eq!(diagnostics[0]["source"], "tua");
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "\"full\"");
    assert!(diagnostics[0]["message"]
        .as_str()
        .expect("diagnostic message should be a string")
        .contains("Type 'string' could not be converted into 'number'"));
}

#[test]
fn did_open_publishes_actionable_module_scope_diagnostic_for_nested_protocol() {
    let uri = "file:///tmp/nested-protocol.tua";
    let output = run_messages(vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }),
        did_open(
            uri,
            "local function build()\n  protocol Hidden {\n    run(): nil\n  }\nend\n",
        ),
    ]);

    let diagnostics = published_diagnostics(&output, uri);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["code"], "TL0001");
    assert_eq!(diagnostics[0]["range"]["start"]["line"], 1);
    assert_eq!(diagnostics[0]["range"]["start"]["character"], 2);
    assert_eq!(
        diagnostics[0]["message"],
        "protocol `Hidden` must be declared at module scope"
    );
}

#[test]
fn did_open_reports_missing_protocol_parameter_annotations_without_cascade() {
    let uri = "file:///tmp/protocol-parameter-annotations.tua";
    let output = run_messages(vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }),
        did_open(
            uri,
            "protocol MissingType {\n  decode(input): nil\n}\nprotocol EmptyType {\n  decode(input:): nil\n}\n",
        ),
    ]);

    let diagnostics = published_diagnostics(&output, uri);
    assert_eq!(diagnostics.len(), 2, "{diagnostics:#?}");
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic["code"] == "TL0001"));
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic["message"].as_str().is_some_and(|message| {
            message.contains("parameter `input` must declare an explicit type")
        })
    }));
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic["message"]
            .as_str()
            .is_some_and(|message| message.contains("parameter `input` must have a non-empty type"))
    }));
    assert!(diagnostics.iter().all(|diagnostic| {
        diagnostic["code"] != "TL1008"
            && !diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("does not satisfy protocol"))
    }));
}

#[test]
fn imported_protocol_conformance_diagnostics_are_published_in_implementing_file() {
    let temp = TempProject::new("cross-file-protocol-conformance");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write(
        "src/contracts.tua",
        "export protocol Updatable {\n  update(dt: number): nil\n}\n",
    );
    let actors = r#"import type { Updatable } from "./contracts"
final class Valid implements Updatable {
  update(dt: number): nil {
  }
}
final class Missing implements Updatable {
}
final class Bad implements Updatable {
  update(dt: string): nil {
  }
}
"#;
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(
            &contracts_uri,
            "export protocol Updatable {\n  update(dt: number): nil\n}\n",
        ),
        did_open(&actors_uri, actors),
    ]);
    let diagnostics = last_published_diagnostics(&output, &actors_uri);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("Missing") && message.contains("missing method `update`")
            })
        }),
        "missing protocol method should be published on the implementing file: {diagnostics:#?}"
    );
    let bad = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("Bad.update") && message.contains("does not satisfy protocol")
            })
        })
        .expect("incompatible protocol signature should be published on the implementing file");
    let related = bad["relatedInformation"]
        .as_array()
        .expect("protocol diagnostics should link to the contract requirement");
    assert_eq!(related.len(), 1, "{related:#?}");
    assert_eq!(related[0]["location"]["uri"], contracts_uri);
    assert_eq!(related[0]["location"]["range"]["start"]["line"], 1);
    assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["line"], 1);
    assert_eq!(related[0]["location"]["range"]["end"]["character"], 8);
    assert!(related[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("Updatable.update")));
    assert!(
        !diagnostics.iter().any(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("Valid") && message.contains("does not satisfy protocol")
            })
        }),
        "valid protocol conformance should remain accepted: {diagnostics:#?}"
    );
}

#[test]
fn imported_generic_protocol_bound_diagnostics_use_project_conformance() {
    let temp = TempProject::new("imported-generic-protocol-bound");
    temp.write("tua.toml", "source = \"src\"\n");
    let contracts = "export protocol Updatable {\n  update(dt: number): nil\n}\n";
    let relay = "export type { Updatable } from \"./contracts\"\n";
    let api = "import type { Updatable } from \"./relay\"\nlocal function tick<T: Updatable>(value: T): T\n  value:update(1)\n  return value\nend\nreturn { tick = tick }\n";
    let actors = "import type { Updatable } from \"./contracts\"\nfinal class Actor implements Updatable {\n  update(dt: number): nil { return nil }\n}\nreturn { Actor = Actor }\n";
    let lookalikes = "final class Lookalike {\n  update(dt: number): nil { return nil }\n}\nreturn { Lookalike = Lookalike }\n";
    temp.write("src/contracts.d.tua", contracts);
    temp.write("src/relay.tua", relay);
    temp.write("src/api.tua", api);
    temp.write("src/actors.tua", actors);
    temp.write("src/lookalike.tua", lookalikes);
    let main = "local api = require(\"api\")\nlocal actors = require(\"actors\")\nlocal lookalikes = require(\"lookalike\")\nlocal actor = actors.Actor.new()\nlocal _valid = api.tick(actor)\nlocal _invalid = api.tick(lookalikes.Lookalike.new())\n";
    temp.write("src/main.tua", main);

    let contracts_uri = temp.uri_for("src/contracts.d.tua");
    let relay_uri = temp.uri_for("src/relay.tua");
    let api_uri = temp.uri_for("src/api.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let lookalikes_uri = temp.uri_for("src/lookalike.tua");
    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&contracts_uri, contracts),
        did_open(&relay_uri, relay),
        did_open(&api_uri, api),
        did_open(&actors_uri, actors),
        did_open(&lookalikes_uri, lookalikes),
        did_open(&main_uri, main),
        text_document_diagnostic_request(2, &main_uri),
    ]);
    let diagnostics = response_with_id(&output, 2)["result"]["items"]
        .as_array()
        .expect("pull diagnostics should return items");
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1015"
                && diagnostic["message"].as_str().is_some_and(|message| {
                    message.contains("Lookalike") && message.contains("Updatable")
                })
        }),
        "the project-aware pass should retain the nonconforming class diagnostic: {diagnostics:#?}"
    );
    assert!(
        !diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1015"
                && diagnostic["message"].as_str().is_some_and(|message| {
                    message.contains("Actor") && message.contains("Updatable")
                })
        }),
        "the fast file-only diagnostic should not reject the imported explicit conformer: {diagnostics:#?}"
    );
}

#[test]
fn inherited_protocol_override_diagnostics_link_to_the_requirement() {
    let temp = TempProject::new("inherited-protocol-override-related-info");
    temp.write("tua.toml", "source = \"src\"\n");
    let source = r#"protocol Updatable {
  update(dt: number): nil
}
open class Actor implements Updatable {
  update(dt: number): nil {}
}
final class Panel extends Actor {
  override update(dt: string): nil {}
}
"#;
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("inherited protocol requirement `Updatable.update`")
            })
        })
        .expect("the broken inherited conformance should be diagnosed");

    assert_eq!(diagnostic["range"]["start"]["line"], 7);
    assert_eq!(diagnostic["range"]["start"]["character"], 11);
    let related = diagnostic["relatedInformation"]
        .as_array()
        .expect("the override error should link to the inherited requirement");
    assert_eq!(related.len(), 1);
    assert_eq!(related[0]["location"]["uri"], uri);
    assert_eq!(related[0]["location"]["range"]["start"]["line"], 1);
    assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["character"], 8);
}

#[test]
fn protocol_signature_mismatch_matrix_preserves_lsp_ranges_and_requirement_links() {
    let temp = TempProject::new("protocol-signature-mismatch-ranges");
    temp.write("tua.toml", "source = \"src\"\n");
    let mut lines = Vec::new();
    let mut expected_ranges = Vec::new();
    for case in PROTOCOL_SIGNATURE_MISMATCH_CASES {
        let ProtocolSignatureMismatchCase {
            protocol,
            class,
            method,
            required_params,
            required_return,
            actual_params,
            actual_return,
            detail,
        } = *case;
        lines.push(format!("protocol {protocol} {{"));
        let requirement_line = lines.len();
        lines.push(format!("  {method}({required_params}): {required_return}"));
        lines.push("}".to_owned());
        lines.push(format!("final class {class} implements {protocol} {{"));
        let implementation_line = lines.len();
        let body = if actual_return == "nil" {
            ""
        } else {
            " return 1 "
        };
        lines.push(format!(
            "  {method}({actual_params}): {actual_return} {{{body}}}"
        ));
        lines.push("}".to_owned());
        lines.push(String::new());
        expected_ranges.push((
            protocol,
            class,
            method,
            detail,
            requirement_line,
            implementation_line,
        ));
    }

    let source = lines.join("\n");
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, &source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(
        diagnostics.len(),
        expected_ranges.len(),
        "every malformed implementation should have one actionable diagnostic: {diagnostics:#?}"
    );
    for (protocol, class, method, detail, requirement_line, implementation_line) in expected_ranges
    {
        let diagnostic = diagnostics
            .iter()
            .find(|diagnostic| {
                diagnostic["message"].as_str().is_some_and(|message| {
                    message.contains(&format!("{class}.{method}"))
                        && message.contains(&format!("{protocol}.{method}"))
                })
            })
            .unwrap_or_else(|| panic!("missing {class}.{method} diagnostic: {diagnostics:#?}"));
        let message = diagnostic["message"]
            .as_str()
            .expect("protocol conformance diagnostic should have a message");
        assert_eq!(diagnostic["code"], "TL1008", "{diagnostic:#?}");
        assert!(message.contains(detail), "{message}");
        assert_eq!(diagnostic["range"]["start"]["line"], implementation_line);
        assert_eq!(diagnostic["range"]["start"]["character"], 2);
        assert_eq!(diagnostic["range"]["end"]["line"], implementation_line);
        assert_eq!(
            diagnostic["range"]["end"]["character"],
            2 + method.encode_utf16().count()
        );

        let related = diagnostic["relatedInformation"]
            .as_array()
            .expect("protocol mismatch should link to its requirement");
        assert_eq!(related.len(), 1, "{diagnostic:#?}");
        assert_eq!(related[0]["location"]["uri"], uri);
        assert_eq!(
            related[0]["location"]["range"]["start"]["line"],
            requirement_line
        );
        assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
        assert_eq!(
            related[0]["location"]["range"]["end"]["line"],
            requirement_line
        );
        assert_eq!(
            related[0]["location"]["range"]["end"]["character"],
            2 + method.encode_utf16().count()
        );
    }
}

#[test]
fn inherited_override_signature_matrix_preserves_lsp_ranges_and_requirement_links() {
    let temp = TempProject::new("inherited-override-signature-ranges");
    temp.write("tua.toml", "source = \"src\"\n");
    let mut lines = Vec::new();
    let mut expected_ranges = Vec::new();
    for case in PROTOCOL_SIGNATURE_MISMATCH_CASES {
        let ProtocolSignatureMismatchCase {
            protocol,
            class,
            method,
            required_params,
            required_return,
            actual_params,
            actual_return,
            ..
        } = *case;
        lines.push(format!("protocol {protocol} {{"));
        let requirement_line = lines.len();
        lines.push(format!("  {method}({required_params}): {required_return}"));
        lines.push("}".to_owned());
        lines.push(format!("open class {class}Base implements {protocol} {{"));
        let required_body = match required_return {
            "nil" => "",
            "(number, string)" => " return 1, \"done\" ",
            _ => " return 1 ",
        };
        lines.push(format!(
            "  {method}({required_params}): {required_return} {{{required_body}}}"
        ));
        lines.push("}".to_owned());
        lines.push(format!("final class {class} extends {class}Base {{"));
        let override_line = lines.len();
        let actual_body = if actual_return == "nil" {
            ""
        } else {
            " return 1 "
        };
        lines.push(format!(
            "  override {method}({actual_params}): {actual_return} {{{actual_body}}}"
        ));
        lines.push("}".to_owned());
        lines.push(String::new());
        expected_ranges.push((protocol, class, method, requirement_line, override_line));
    }

    let source = lines.join("\n");
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, &source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(
        diagnostics.len(),
        expected_ranges.len(),
        "each invalid inherited override should produce one linked diagnostic: {diagnostics:#?}"
    );
    for (protocol, class, method, requirement_line, override_line) in expected_ranges {
        let diagnostic = diagnostics
            .iter()
            .find(|diagnostic| {
                diagnostic["message"].as_str().is_some_and(|message| {
                    message.contains(&format!("method `{method}`"))
                        && message.contains("signature incompatible with its parent method")
                        && message.contains(&format!("`{protocol}.{method}`"))
                })
            })
            .unwrap_or_else(|| {
                panic!("missing inherited override diagnostic for {class}: {diagnostics:#?}")
            });
        assert_eq!(diagnostic["code"], "TL1008", "{diagnostic:#?}");
        assert_eq!(diagnostic["range"]["start"]["line"], override_line);
        assert_eq!(diagnostic["range"]["start"]["character"], 11);
        assert_eq!(diagnostic["range"]["end"]["line"], override_line);
        assert_eq!(
            diagnostic["range"]["end"]["character"],
            11 + method.encode_utf16().count()
        );

        let related = diagnostic["relatedInformation"]
            .as_array()
            .expect("inherited protocol override should link to its requirement");
        assert_eq!(related.len(), 1, "{diagnostic:#?}");
        assert_eq!(related[0]["location"]["uri"], uri);
        assert_eq!(
            related[0]["location"]["range"]["start"]["line"],
            requirement_line
        );
        assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
        assert_eq!(
            related[0]["location"]["range"]["end"]["line"],
            requirement_line
        );
        assert_eq!(
            related[0]["location"]["range"]["end"]["character"],
            2 + method.encode_utf16().count()
        );
    }
}

#[test]
fn inherited_override_diagnostics_link_to_imported_protocol_requirements() {
    let temp = TempProject::new("inherited-imported-protocol-override-related-info");
    temp.write("tua.toml", "source = \"src\"\n");
    let contracts = "export protocol Updatable {\n  update(dt: string): nil\n}\nexport protocol Steppable {\n  update(dt: string): nil\n}\n";
    let source = r#"import type { Updatable, Steppable } from "./contracts"
open class Parent implements Updatable, Steppable {
  update(dt: string): nil {}
}
final class Child extends Parent {
  override update(dt: number): nil {}
}
"#;
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&contracts_uri, contracts),
        did_open(&actors_uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &actors_uri);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("inherited protocol requirements `Updatable.update`")
            })
        })
        .unwrap_or_else(|| {
            panic!("an imported inherited protocol violation should be diagnosed: {diagnostics:#?}")
        });

    assert_eq!(diagnostic["range"]["start"]["line"], 5);
    assert_eq!(diagnostic["range"]["start"]["character"], 11);
    let related = diagnostic["relatedInformation"]
        .as_array()
        .expect("the override error should link to the imported requirement");
    assert_eq!(related.len(), 2);
    assert_eq!(related[0]["location"]["uri"], contracts_uri);
    assert_eq!(related[0]["location"]["range"]["start"]["line"], 1);
    assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["character"], 8);
    assert_eq!(related[1]["location"]["uri"], contracts_uri);
    assert_eq!(related[1]["location"]["range"]["start"]["line"], 4);
    assert_eq!(related[1]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[1]["location"]["range"]["end"]["character"], 8);
}

#[test]
fn inherited_override_diagnostics_link_to_requirements_in_each_imported_file() {
    let temp = TempProject::new("inherited-override-multiple-imported-requirements");
    temp.write("tua.toml", "source = \"src\"\n");
    let updatable =
        "-- 😀 first contract\nexport protocol Updatable {\n  update(dt: string): nil\n}\n";
    let steppable =
        "-- 🧪 second contract\nexport protocol Steppable {\n  update(dt: string): nil\n}\n";
    let source = r#"import type { Updatable } from "./updatable"
import type { Steppable } from "./steppable"
-- 🧙‍♂️ consumer
open class Parent implements Updatable, Steppable {
  update(dt: string): nil {}
}
final class Child extends Parent {
  override update(dt: number): nil {}
}
"#;
    let updatable_uri = temp.uri_for("src/updatable.tua");
    let steppable_uri = temp.uri_for("src/steppable.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&updatable_uri, updatable),
        did_open(&steppable_uri, steppable),
        did_open(&actors_uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &actors_uri);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("inherited protocol requirements `Updatable.update`")
                    && message.contains("`Steppable.update`")
            })
        })
        .unwrap_or_else(|| {
            panic!("the override should identify every inherited protocol: {diagnostics:#?}")
        });

    assert_eq!(diagnostic["range"]["start"]["line"], 7);
    assert_eq!(diagnostic["range"]["start"]["character"], 11);
    assert_eq!(diagnostic["range"]["end"]["line"], 7);
    assert_eq!(diagnostic["range"]["end"]["character"], 17);
    let related = diagnostic["relatedInformation"]
        .as_array()
        .expect("each imported contract should be navigable");
    assert_eq!(related.len(), 2, "{diagnostic:#?}");
    assert_eq!(related[0]["location"]["uri"], updatable_uri);
    assert_eq!(related[0]["location"]["range"]["start"]["line"], 2);
    assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["line"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["character"], 8);
    assert_eq!(related[1]["location"]["uri"], steppable_uri);
    assert_eq!(related[1]["location"]["range"]["start"]["line"], 2);
    assert_eq!(related[1]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[1]["location"]["range"]["end"]["line"], 2);
    assert_eq!(related[1]["location"]["range"]["end"]["character"], 8);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn incomplete_structural_contract_keeps_the_checked_consumer_interface() {
    let temp = structural_contract_project("incomplete-structural-contract");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    let incomplete = "export type Updatable = { update: (string) ->\n";
    server.send(did_change(&contracts_uri, incomplete, 2));
    server.send(text_document_diagnostic_request(3, &contracts_uri));
    let provider = document_diagnostic_items(server.output(), 3);
    assert!(provider
        .iter()
        .any(|diagnostic| diagnostic["code"] == "TL0001"));
    server.send(text_document_diagnostic_request(4, &consumer_uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert!(
        diagnostics.is_empty(),
        "an incomplete dependency should keep the checked interface for consumers: {diagnostics:#?}"
    );

    let mut hover = hover_request(5, &consumer_uri, UPDATE_CONTRACT_CONSUMER, "dt");
    hover["params"]["position"] = lsp_position_after(UPDATE_CONTRACT_CONSUMER, "math.sin(d");
    server.send(hover);
    assert_hover_contains(server.output(), 5, "dt: number");

    let recovered = format!("{STRING_UPDATE_CONTRACT}local pending = (\n");
    server.send(did_change(&contracts_uri, &recovered, 3));
    server.send(text_document_diagnostic_request(6, &consumer_uri));
    assert_incompatible_update_contract(
        &document_diagnostic_items(server.output(), 6),
        UPDATE_CONTRACT_CONSUMER,
    );
    server.send(text_document_diagnostic_request(7, &contracts_uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 7)),
        ["TL0001"]
    );

    server.send(did_change(&contracts_uri, incomplete, 4));
    server.send(text_document_diagnostic_request(8, &consumer_uri));
    assert_incompatible_update_contract(
        &document_diagnostic_items(server.output(), 8),
        UPDATE_CONTRACT_CONSUMER,
    );

    server.send(did_change(&contracts_uri, NUMBER_UPDATE_CONTRACT, 5));
    server.send(text_document_diagnostic_request(9, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 9).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn unsaved_consumer_contract_and_method_edits_refresh_diagnostics() {
    let temp = structural_contract_project("unsaved-consumer-contract-refresh");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let without_contract = "local particle = {}\nreturn particle\n";
    let missing_method = r#"local contracts = require("./contracts")
local particle: contracts.Updatable = {}
return particle
"#;
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change(&consumer_uri, without_contract, 2));
    let due = server
        .next_slow_diagnostics_due()
        .expect("the consumer edit should schedule project diagnostics");
    server.drain_due_diagnostics(due);
    server.send(text_document_diagnostic_request(3, &consumer_uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert!(
        diagnostics.is_empty(),
        "removing the contract should accept the empty table: {diagnostics:#?}"
    );

    server.send(did_change(&consumer_uri, missing_method, 3));
    let due = server
        .next_slow_diagnostics_due()
        .expect("the contract edit should schedule project diagnostics");
    server.drain_due_diagnostics(due);
    server.send(text_document_diagnostic_request(4, &consumer_uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert_missing_update_method(&diagnostics, missing_method);

    server.send(did_change(&consumer_uri, UPDATE_CONTRACT_CONSUMER, 4));
    let due = server
        .next_slow_diagnostics_due()
        .expect("the method edit should schedule project diagnostics");
    server.drain_due_diagnostics(due);
    server.send(text_document_diagnostic_request(5, &consumer_uri));
    let diagnostics = document_diagnostic_items(server.output(), 5);
    assert!(
        diagnostics.is_empty(),
        "restoring the method should clear the contract diagnostic: {diagnostics:#?}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn deleting_a_structural_contract_refreshes_consumer_diagnostics() {
    let temp = structural_contract_project("deleted-structural-contract");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_close(&contracts_uri));
    temp.remove("src/contracts.luau");
    server.send(watched_files_changed([(&contracts_uri, 3)]));
    server.send(text_document_diagnostic_request(3, &consumer_uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert_missing_contract(&diagnostics, UPDATE_CONTRACT_CONSUMER, "./contracts");
}

#[cfg(feature = "luau-migration-spike")]
pub(super) const NUMBER_UPDATE_CONTRACT: &str =
    "export type Updatable = { update: (number) -> () }\nreturn {}\n";
#[cfg(feature = "luau-migration-spike")]
pub(super) const STRING_UPDATE_CONTRACT: &str =
    "export type Updatable = { update: (string) -> () }\nreturn {}\n";
#[cfg(feature = "luau-migration-spike")]
pub(super) const UPDATE_CONTRACT_CONSUMER: &str = r#"local contracts = require("./contracts")
local particle: contracts.Updatable = {
  update = function(dt)
    print(math.sin(dt))
  end,
}
return particle
"#;

#[cfg(feature = "luau-migration-spike")]
fn assert_missing_update_method(diagnostics: &[Value], source: &str) {
    assert_eq!(diagnostic_codes(diagnostics), ["TL1100"]);
    assert!(
        diagnostics[0]["message"].as_str().is_some_and(|message| {
            message.contains("Updatable")
                && message.contains("update")
                && message.contains("missing")
        }),
        "{diagnostics:#?}"
    );
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "{}");
}

#[cfg(feature = "luau-migration-spike")]
pub(super) fn structural_contract_project(name: &str) -> TempProject {
    let project = TempProject::new(name);
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/particles.tua", UPDATE_CONTRACT_CONSUMER);
    project
}

#[cfg(feature = "luau-migration-spike")]
pub(super) fn assert_missing_contract(diagnostics: &[Value], source: &str, module: &str) {
    let missing = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "TL4002")
        .unwrap_or_else(|| panic!("missing require diagnostic: {diagnostics:#?}"));
    assert_eq!(
        range_text(source, &missing["range"]),
        format!("\"{module}\"")
    );
    assert!(
        diagnostics.iter().all(|diagnostic| {
            diagnostic["message"]
                .as_str()
                .is_some_and(|message| !message.contains("could not be converted"))
        }),
        "the deleted contract left a stale type mismatch: {diagnostics:#?}"
    );
}

#[cfg(feature = "luau-migration-spike")]
pub(super) fn assert_incompatible_update_contract(diagnostics: &[Value], source: &str) {
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert!(diagnostics[0]["message"].as_str().is_some_and(|message| {
        message.contains("(number) -> ()") && message.contains("(string) -> ()")
    }));
    assert_eq!(
        diagnostics[0]["range"],
        json!({
            "start": lsp_position_after(source, "update = "),
            "end": lsp_position_after(source, "\n  end"),
        })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn creating_and_editing_a_structural_contract_refreshes_consumer_diagnostics() {
    let temp = structural_contract_project("created-structural-contract");
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert_missing_contract(
        &document_diagnostic_items(server.output(), 2),
        UPDATE_CONTRACT_CONSUMER,
        "./contracts",
    );

    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    server.send(watched_files_changed([(&contracts_uri, 1)]));
    server.send(text_document_diagnostic_request(3, &consumer_uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert!(
        diagnostics.is_empty(),
        "creating a compatible contract should clear import errors: {diagnostics:#?}"
    );

    temp.write("src/contracts.luau", STRING_UPDATE_CONTRACT);
    server.send(watched_files_changed([(&contracts_uri, 2)]));
    server.send(text_document_diagnostic_request(4, &consumer_uri));
    assert_incompatible_update_contract(
        &document_diagnostic_items(server.output(), 4),
        UPDATE_CONTRACT_CONSUMER,
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn deleting_a_cyclic_type_import_discards_stale_diagnostics() {
    let project = structural_contract_project("cyclic-declaration-dependency-refresh");
    let left = r#"type B = index<typeof(require("./b")), "B">
export type A = { f: (B) -> number }

local function interface(): { A: A }
  error("analysis-only type interface")
end

return interface()
"#;
    let right = r#"type A = index<typeof(require("./a")), "A">
export type B = { g: (A) -> number }

local function interface(): { B: B }
  error("analysis-only type interface")
end

return interface()
"#;
    let shared = r#"export type A = { f: (number) -> number }

local function interface(): { A: A }
  error("analysis-only type interface")
end

return interface()
"#;
    let consumer = r#"type A = index<typeof(require("./a")), "A">
type B = index<typeof(require("./b")), "B">

local a: A = {
  f = function(value)
    return math.floor(value) + 1
  end,
}
local b: B = {
  g = function(value)
    return value.f(1)
  end,
}
local result = b.g(a)
return a, b, result
"#;
    project.write("src/a.d.luau", left);
    project.write("src/b.d.tua", right);
    project.write("src/particles.tua", consumer);
    let left_uri = project.uri_for("src/a.d.luau");
    let right_uri = project.uri_for("src/b.d.tua");
    let consumer_uri = project.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send(did_open(&left_uri, left));
    server.send(did_open(&right_uri, right));
    server.send(did_open(&consumer_uri, consumer));
    server.send(text_document_diagnostic_request(2, &left_uri));
    let cycle = document_diagnostic_items(server.output(), 2);
    assert!(
        cycle.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Cyclic module dependency"))
        }),
        "{cycle:#?}"
    );

    server.send(did_close(&left_uri));
    project.remove("src/a.d.luau");
    server.send(watched_files_changed([(&left_uri, 3)]));
    for (request, uri, source) in [(3, &right_uri, right), (4, &consumer_uri, consumer)] {
        server.send(text_document_diagnostic_request(request, uri));
        let missing = document_diagnostic_items(server.output(), request);
        assert_missing_contract(&missing, source, "./a");
        assert!(
            missing.iter().all(|diagnostic| {
                diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| !message.contains("Cyclic module dependency"))
            }),
            "{missing:#?}"
        );
    }

    project.write("src/a.d.luau", shared);
    server.send(watched_files_changed([(&left_uri, 1)]));
    for (request, uri) in [(5, &left_uri), (6, &right_uri), (7, &consumer_uri)] {
        server.send(text_document_diagnostic_request(request, uri));
        let diagnostics = document_diagnostic_items(server.output(), request);
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    }
    server.send(hover_request(8, &consumer_uri, consumer, "f(1)"));
    assert_hover_contains(server.output(), 8, "f: (number) ->");
    server.send(hover_request(9, &consumer_uri, consumer, "result\n"));
    assert_hover_contains(server.output(), 9, "result: number");
}

#[test]
fn inherited_protocol_override_related_ranges_survive_unicode_file_prefixes() {
    let temp = TempProject::new("inherited-protocol-override-utf16-ranges");
    temp.write("tua.toml", "source = \"src\"\n");
    let contracts = "-- 😀 contract\nexport protocol Updatable {\n  update(dt: string): nil\n}\n";
    let actors = r#"import type { Updatable } from "./contracts"
-- 😀 consumer
open class Parent implements Updatable {
  update(dt: string): nil {}
}
final class Child extends Parent {
  override update(dt: number): nil {}
}
"#;
    temp.write("src/contracts.tua", contracts);
    temp.write("src/actors.tua", actors);
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&contracts_uri, contracts));
    server.send(did_open(&actors_uri, actors));
    server.send(text_document_diagnostic_request(2, &actors_uri));
    let diagnostics = document_diagnostic_items(server.output(), 2);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("method `update` has a signature"))
        })
        .expect("the incompatible inherited override should be diagnosed");

    assert_eq!(diagnostic["range"]["start"]["line"], 6);
    assert_eq!(diagnostic["range"]["start"]["character"], 11);
    assert_eq!(diagnostic["range"]["end"]["line"], 6);
    assert_eq!(diagnostic["range"]["end"]["character"], 17);
    let related = diagnostic["relatedInformation"]
        .as_array()
        .expect("the related protocol declaration should be preserved");
    assert_eq!(related.len(), 1, "{diagnostic:#?}");
    assert_eq!(related[0]["location"]["uri"], contracts_uri);
    assert_eq!(related[0]["location"]["range"]["start"]["line"], 2);
    assert_eq!(related[0]["location"]["range"]["start"]["character"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["line"], 2);
    assert_eq!(related[0]["location"]["range"]["end"]["character"], 8);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn renaming_a_structural_contract_refreshes_consumer_diagnostics() {
    let temp = structural_contract_project("renamed-structural-contract");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let renamed_uri = temp.uri_for("src/renamed.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_close(&contracts_uri));
    temp.remove("src/contracts.luau");
    temp.write("src/renamed.luau", STRING_UPDATE_CONTRACT);
    server.send(watched_files_changed([
        (&contracts_uri, 3),
        (&renamed_uri, 1),
    ]));
    server.send(text_document_diagnostic_request(3, &consumer_uri));
    assert_missing_contract(
        &document_diagnostic_items(server.output(), 3),
        UPDATE_CONTRACT_CONSUMER,
        "./contracts",
    );

    let renamed_consumer = UPDATE_CONTRACT_CONSUMER.replace("./contracts", "./renamed");
    server.send(did_change(&consumer_uri, &renamed_consumer, 2));
    server.send(text_document_diagnostic_request(4, &consumer_uri));
    assert_incompatible_update_contract(
        &document_diagnostic_items(server.output(), 4),
        &renamed_consumer,
    );

    for first_id in [5, 8] {
        temp.remove("src/renamed.luau");
        server.send(watched_files_changed([(&renamed_uri, 3)]));
        server.send(text_document_diagnostic_request(first_id, &consumer_uri));
        assert_missing_contract(
            &document_diagnostic_items(server.output(), first_id),
            &renamed_consumer,
            "./renamed",
        );

        temp.write("src/renamed.luau", STRING_UPDATE_CONTRACT);
        server.send(watched_files_changed([(&renamed_uri, 1)]));
        server.send(text_document_diagnostic_request(
            first_id + 1,
            &consumer_uri,
        ));
        assert_incompatible_update_contract(
            &document_diagnostic_items(server.output(), first_id + 1),
            &renamed_consumer,
        );

        temp.write("src/renamed.luau", NUMBER_UPDATE_CONTRACT);
        server.send(watched_files_changed([(&renamed_uri, 2)]));
        server.send(text_document_diagnostic_request(
            first_id + 2,
            &consumer_uri,
        ));
        assert!(document_diagnostic_items(server.output(), first_id + 2).is_empty());
    }
}

#[cfg(feature = "luau-migration-spike")]
fn update_contract_interface(ty: &str) -> String {
    format!(
        r#"export type Updatable = {ty}

local function interface(): {{ Updatable: Updatable }}
  error("analysis-only type interface")
end

return interface()
"#
    )
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn unsaved_structural_dependency_churn_refreshes_through_declaration_reexports() {
    let temp = structural_contract_project("structural-declaration-dependency-churn");
    let contracts = update_contract_interface("{ update: (number) -> () }");
    let changed_contracts = update_contract_interface("{ update: (string) -> () }");
    let relay = update_contract_interface(r#"index<typeof(require("./contracts")), "Updatable">"#);
    let broken_relay = relay.replace("\"Updatable\"", "\"Missing\"");
    let api = update_contract_interface(r#"index<typeof(require("./relay")), "Updatable">"#);
    let consumer = UPDATE_CONTRACT_CONSUMER
        .replace(
            r#"local contracts = require("./contracts")"#,
            r#"type Updatable = index<typeof(require("./api")), "Updatable">"#,
        )
        .replace("contracts.Updatable", "Updatable");
    temp.write("src/contracts.d.luau", &contracts);
    temp.write("src/relay.d.tua", &relay);
    temp.write("src/api.d.luau", &api);
    let contracts_uri = temp.uri_for("src/contracts.d.luau");
    let relay_uri = temp.uri_for("src/relay.d.tua");
    let api_uri = temp.uri_for("src/api.d.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&contracts_uri, &contracts));
    server.send(did_open(&relay_uri, &relay));
    server.send(did_open(&api_uri, &api));
    server.send(did_open(&consumer_uri, &consumer));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change(&contracts_uri, &changed_contracts, 2));
    server.send(text_document_diagnostic_request(3, &consumer_uri));
    assert_incompatible_update_contract(&document_diagnostic_items(server.output(), 3), &consumer);

    server.send(did_change(&relay_uri, &broken_relay, 2));
    server.send(text_document_diagnostic_request(4, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 4).is_empty());
    server.send(text_document_diagnostic_request(5, &api_uri));
    assert!(document_diagnostic_items(server.output(), 5).is_empty());
    server.send(text_document_diagnostic_request(6, &relay_uri));
    let errors = document_diagnostic_items(server.output(), 6);
    assert_eq!(diagnostic_codes(&errors), ["TL1100"]);
    assert!(errors[0]["message"].as_str().is_some_and(|message| {
        message.contains(r#""Missing""#) && message.contains("does not exist")
    }));
    assert_eq!(
        range_text(&broken_relay, &errors[0]["range"]),
        r#"index<typeof(require("./contracts")), "Missing">"#,
    );

    server.send(did_change(&relay_uri, &relay, 3));
    server.send(text_document_diagnostic_request(7, &consumer_uri));
    assert_incompatible_update_contract(&document_diagnostic_items(server.output(), 7), &consumer);
    server.send(text_document_diagnostic_request(8, &relay_uri));
    assert!(document_diagnostic_items(server.output(), 8).is_empty());

    server.send(did_close(&contracts_uri));
    server.send(did_close(&relay_uri));
    server.send(did_close(&api_uri));
    for (request_id, path, uri, contents, dependent, source, specifier) in [
        (
            9,
            "src/contracts.d.luau",
            &contracts_uri,
            &contracts,
            &relay_uri,
            &relay,
            "./contracts",
        ),
        (
            12,
            "src/relay.d.tua",
            &relay_uri,
            &relay,
            &api_uri,
            &api,
            "./relay",
        ),
        (
            15,
            "src/api.d.luau",
            &api_uri,
            &api,
            &consumer_uri,
            &consumer,
            "./api",
        ),
    ] {
        temp.remove(path);
        server.send(watched_files_changed([(uri, 3)]));
        server.send(text_document_diagnostic_request(request_id, dependent));
        assert_missing_contract(
            &document_diagnostic_items(server.output(), request_id),
            source,
            specifier,
        );
        server.send(text_document_diagnostic_request(
            request_id + 1,
            &consumer_uri,
        ));
        let diagnostics = document_diagnostic_items(server.output(), request_id + 1);
        if dependent == &consumer_uri {
            assert_missing_contract(&diagnostics, &consumer, specifier);
        } else {
            assert!(diagnostics.is_empty());
        }

        temp.write(path, contents);
        server.send(watched_files_changed([(uri, 1)]));
        server.send(text_document_diagnostic_request(
            request_id + 2,
            &consumer_uri,
        ));
        assert!(document_diagnostic_items(server.output(), request_id + 2).is_empty());
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn restoring_a_structural_contract_cancels_stale_dependent_diagnostics() {
    let temp = structural_contract_project("cancel-stale-structural-diagnostics");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());

    server.send_without_drain(did_change(&contracts_uri, STRING_UPDATE_CONTRACT, 2));
    let stale_due = server
        .next_slow_diagnostics_due()
        .expect("the incompatible contract edit should schedule dependents");
    server.send_without_drain(did_change(&contracts_uri, NUMBER_UPDATE_CONTRACT, 3));
    let restored_due = server
        .next_slow_diagnostics_due()
        .expect("restoring the contract should schedule fresh dependents");
    assert!(restored_due >= stale_due);

    server.drain_due_diagnostics(restored_due);
    let publications = diagnostics_publications(server.output(), &consumer_uri);
    assert!(
        publications
            .iter()
            .all(|publication| publication["params"]["diagnostics"]
                .as_array()
                .is_some_and(Vec::is_empty)),
        "the superseded incompatible contract must never publish: {publications:#?}"
    );
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn closing_an_unsaved_structural_contract_drops_stale_consumer_diagnostics() {
    let temp = structural_contract_project("closed-structural-contract");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());

    server.send(did_change(&contracts_uri, STRING_UPDATE_CONTRACT, 2));
    assert_incompatible_update_contract(
        &last_published_diagnostics(server.output(), &consumer_uri),
        UPDATE_CONTRACT_CONSUMER,
    );
    server.send(did_close(&contracts_uri));
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());

    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    let before_close = server.output().len();
    server.send_without_drain(did_change(&contracts_uri, STRING_UPDATE_CONTRACT, 2));
    let due = server
        .next_slow_diagnostics_due()
        .expect("an unsaved contract edit should queue dependent diagnostics");
    server.send_without_drain(did_close(&contracts_uri));
    server.drain_due_diagnostics(due + Duration::from_secs(1));

    let publications = diagnostics_publications(&server.output()[before_close..], &consumer_uri);
    assert!(
        publications
            .iter()
            .all(|publication| publication["params"]["diagnostics"]
                .as_array()
                .is_some_and(Vec::is_empty)),
        "consumer diagnostics should follow the saved contract after close: {publications:#?}"
    );
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn rapid_structural_contract_edits_publish_the_latest_incompatible_signature() {
    let temp = structural_contract_project("latest-structural-contract-diagnostics");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&contracts_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&consumer_uri, UPDATE_CONTRACT_CONSUMER));
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());

    // Queue several contract generations before draining dependent diagnostics.
    server.send_without_drain(did_change(&contracts_uri, STRING_UPDATE_CONTRACT, 2));
    let first_due = server
        .next_slow_diagnostics_due()
        .expect("the incompatible signature should schedule dependent diagnostics");
    server.send_without_drain(did_change(&contracts_uri, NUMBER_UPDATE_CONTRACT, 3));
    let compatible_due = server
        .next_slow_diagnostics_due()
        .expect("restoring the compatible signature should schedule diagnostics");
    server.send_without_drain(did_change(&contracts_uri, STRING_UPDATE_CONTRACT, 4));
    let latest_due = server
        .next_slow_diagnostics_due()
        .expect("the latest incompatible signature should schedule diagnostics");
    assert!(first_due <= compatible_due);
    assert!(compatible_due <= latest_due);

    server.drain_due_diagnostics(latest_due);
    assert_incompatible_update_contract(
        &last_published_diagnostics(server.output(), &consumer_uri),
        UPDATE_CONTRACT_CONSUMER,
    );
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert_incompatible_update_contract(
        &document_diagnostic_items(server.output(), 2),
        UPDATE_CONTRACT_CONSUMER,
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_structural_contract_churn_cancels_queued_consumer_diagnostics() {
    let temp = structural_contract_project("watched-structural-contract-churn");
    temp.write("src/contracts.luau", STRING_UPDATE_CONTRACT);
    let string_consumer = UPDATE_CONTRACT_CONSUMER.replace("math.sin(dt)", "string.upper(dt)");
    let contract_uri = temp.uri_for("src/contracts.luau");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&consumer_uri, &string_consumer));
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());

    server.send_without_drain(did_change(&consumer_uri, UPDATE_CONTRACT_CONSUMER, 2));
    let queued_due = server
        .next_slow_diagnostics_due()
        .expect("the incompatible callback should queue project diagnostics");

    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    server.send_without_drain(watched_files_changed([(&contract_uri, 2)]));
    let updated_due = server
        .next_slow_diagnostics_due()
        .expect("the watched edit should queue the current diagnostics");
    assert!(queued_due <= updated_due);
    server.drain_due_diagnostics(updated_due);
    let publications = diagnostics_publications(server.output(), &consumer_uri);
    assert!(publications
        .iter()
        .all(|publication| publication["params"]["diagnostics"]
            .as_array()
            .is_some_and(Vec::is_empty)));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    temp.remove("src/contracts.luau");
    server.send(watched_files_changed([(&contract_uri, 3)]));
    assert_missing_contract(
        &last_published_diagnostics(server.output(), &consumer_uri),
        UPDATE_CONTRACT_CONSUMER,
        "./contracts",
    );

    temp.write("src/contracts.luau", STRING_UPDATE_CONTRACT);
    server.send(watched_files_changed([(&contract_uri, 1)]));
    server.drain_due_diagnostics(queued_due);
    assert_incompatible_update_contract(
        &last_published_diagnostics(server.output(), &consumer_uri),
        UPDATE_CONTRACT_CONSUMER,
    );
}

#[cfg(feature = "luau-migration-spike")]
const UPDATE_CONTRACT_REEXPORT: &str = r#"local contracts = require("./contracts")
export type Updatable = contracts.Updatable
return {}
"#;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn rapid_contract_and_reexport_edits_do_not_publish_stale_diagnostics() {
    let temp = structural_contract_project("rapid-structural-reexport-edits");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    temp.write("src/public.tua", UPDATE_CONTRACT_REEXPORT);
    let renamed_public = UPDATE_CONTRACT_REEXPORT.replace("type Updatable", "type Renamed");
    let consumer = UPDATE_CONTRACT_CONSUMER.replace("./contracts", "./public");
    temp.write("src/particles.tua", &consumer);

    let contract_uri = temp.uri_for("src/contracts.luau");
    let public_uri = temp.uri_for("src/public.tua");
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&contract_uri, NUMBER_UPDATE_CONTRACT));
    server.send(did_open(&public_uri, UPDATE_CONTRACT_REEXPORT));
    server.send(did_open(&consumer_uri, &consumer));
    assert!(last_published_diagnostics(server.output(), &consumer_uri).is_empty());

    server.send_without_drain(did_change(&contract_uri, STRING_UPDATE_CONTRACT, 2));
    let incompatible_due = server
        .next_slow_diagnostics_due()
        .expect("contract edit should schedule dependent diagnostics");
    server.send_without_drain(did_change(&public_uri, &renamed_public, 2));
    let renamed_due = server
        .next_slow_diagnostics_due()
        .expect("re-export edit should schedule dependent diagnostics");
    server.send_without_drain(did_change(&contract_uri, NUMBER_UPDATE_CONTRACT, 3));
    let restored_contract_due = server
        .next_slow_diagnostics_due()
        .expect("restored contract should schedule dependent diagnostics");
    server.send_without_drain(did_change(&public_uri, UPDATE_CONTRACT_REEXPORT, 3));
    let restored_public_due = server
        .next_slow_diagnostics_due()
        .expect("restored re-export should schedule dependent diagnostics");

    assert!(incompatible_due <= renamed_due);
    assert!(renamed_due <= restored_contract_due);
    assert!(restored_contract_due <= restored_public_due);
    server.drain_due_diagnostics(restored_public_due);

    let publications = diagnostics_publications(server.output(), &consumer_uri);
    assert!(
        publications
            .iter()
            .all(|publication| publication["params"]["diagnostics"]
                .as_array()
                .is_some_and(Vec::is_empty)),
        "superseded contract and re-export facts must never publish: {publications:#?}"
    );
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn structural_contract_diagnostics_follow_type_reexports() {
    let temp = structural_contract_project("structural-contract-type-reexport");
    temp.write("src/contracts.luau", NUMBER_UPDATE_CONTRACT);
    temp.write("src/public.luau", UPDATE_CONTRACT_REEXPORT);
    let consumer = r#"local public = require("./public")

local particle: public.Updatable = {
  update = function(dt)
    print(math.sin(dt))
  end,
}
local broken: public.Updatable = {}
return particle, broken
"#;
    let consumer_uri = temp.uri_for("src/particles.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&consumer_uri, consumer));
    server.send(text_document_diagnostic_request(2, &consumer_uri));
    assert_missing_update_method(&document_diagnostic_items(server.output(), 2), consumer);
}

#[test]
fn namespace_imported_protocol_conformance_diagnostics_resolve_from_declarations() {
    let temp = TempProject::new("namespace-imported-protocol-diagnostic");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write(
        "src/contracts.d.tua",
        "export protocol Updatable {\n  update(dt: number): nil\n}\n",
    );
    let actors = r#"import type Contracts from "./contracts"
final class Valid implements Contracts.Updatable {
  update(dt: number): nil {}
}
final class Missing implements Contracts.Updatable {}
"#;
    let actors_uri = temp.uri_for("src/actors.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&actors_uri, actors));
    server.send(text_document_diagnostic_request(2, &actors_uri));
    let diagnostics = document_diagnostic_items(server.output(), 2);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("Missing") && message.contains("missing method `update`")
            })
        }),
        "a namespace-imported declaration protocol should diagnose missing methods: {diagnostics:#?}"
    );
    assert!(
        !diagnostics.iter().any(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("Valid") && message.contains("does not satisfy protocol")
            })
        }),
        "valid namespace-imported conformance should remain accepted: {diagnostics:#?}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn prototype_method_diagnostics_point_to_the_original_error_expression() {
    let uri = "file:///tmp/prototype-method-diagnostic.luau";
    let source = r#"local Agent = {}
Agent.__index = Agent
function Agent.update(self: { hp: number }, damage: number)
  self.hp = damage .. "hit"
end
return Agent
"#;
    let mut server = TestServer::new();

    server.send(did_open(uri, source));

    let diagnostic = last_published_diagnostics(server.output(), uri)
        .into_iter()
        .find(|diagnostic| diagnostic["code"] == "TL1100")
        .expect("prototype method body mismatch should be published");

    assert_eq!(diagnostic["range"]["start"]["line"], 3);
    assert_eq!(
        range_text(source, &diagnostic["range"]),
        r#"damage .. "hit""#
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_accepts_luau_continue_in_both_adopted_suffixes() {
    let project = TempProject::new("luau-continue-syntax");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "local running = true\nwhile running do\n  running = false\n  continue\nend\nreturn running\n";
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));

    for (id, path) in [(2, "src/check.tua"), (3, "src/control.luau")] {
        let uri = project.uri_for(path);
        server.send(did_open(&uri, source));
        server.send(text_document_diagnostic_request(id, &uri));
        let diagnostics = response_with_id(server.output(), id)["result"]["items"]
            .as_array()
            .expect("the adopted source should receive diagnostics");
        assert!(
            diagnostics.iter().all(|item| item["severity"] != 1),
            "{path}: {diagnostics:#?}"
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_accepts_luau_array_annotations() {
    let uri = "file:///tmp/luau-arrays.luau";
    let mut server = TestServer::new();

    server.send(did_open(
        uri,
        "local values: {number} = { 1, 2 }\nreturn values[1]\n",
    ));

    let diagnostics = last_published_diagnostics(server.output(), uri);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_rejects_invalid_luau_array_indexed_assignments() {
    let uri = "file:///tmp/luau-array-assignment.luau";
    let source = "local actors: {number} = {}\n\nactors[1] = \"not a number\"\n";
    let mut server = TestServer::new();

    server.send(did_open(uri, source));

    let diagnostics = last_published_diagnostics(server.output(), uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL1100")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(
        range_text(source, &diagnostics[0]["range"]),
        "\"not a number\""
    );
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("number") && message.contains("string")));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_nested_type_mismatches_at_leaf_ranges() {
    let uri = "file:///tmp/nested-type-mismatch.luau";
    let source = r#"type Animation = { row: number }
type Config = { animations: { [string]: Animation } }
local function configure(_config: Config)
end

configure({
  animations = {
    green = { row = "two" },
  },
})
"#;
    let mut server = TestServer::new();

    server.send(did_open(uri, source));

    let diagnostics = last_published_diagnostics(server.output(), uri);

    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("string") && message.contains("number")));
    assert_eq!(diagnostics[0]["range"]["start"]["line"], 7);
    assert_eq!(range_text(source, &diagnostics[0]["range"]), r#""two""#);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_uninitialized_local_arity_and_compound_diagnostics() {
    let uri = "file:///tmp/uninitialized-local.luau";
    let source = r#"local first, missing = 1
print(first, missing)
local total
total += 1
print(total)

local forward
print(forward)
forward = nil

local complete
if first == 1 then
  complete = 1
else
  complete = 2
end
print(complete)

local initialized = nil
print(initialized)
"#;
    let mut server = TestServer::new();

    server.send(did_open(uri, source));

    let diagnostics = last_published_diagnostics(server.output(), uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL4045")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 3, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["range"]["start"]["line"], 1);
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "missing");
    assert_eq!(
        diagnostics[0]["message"],
        "local `missing` defined at line 1 may be read before it is initialized; initialize with `nil` to silence"
    );
    assert_eq!(diagnostics[1]["range"]["start"]["line"], 3);
    assert_eq!(range_text(source, &diagnostics[1]["range"]), "total");
    assert_eq!(
        diagnostics[1]["message"],
        "local `total` defined at line 3 may be read before it is initialized; initialize with `nil` to silence"
    );
    assert_eq!(diagnostics[2]["range"]["start"]["line"], 7);
    assert_eq!(range_text(source, &diagnostics[2]["range"]), "forward");

    let ignored = format!("--!nolint UninitializedLocal\n{source}");
    server.send(did_change(uri, &ignored, 2));
    assert!(last_published_diagnostics(server.output(), uri)
        .iter()
        .all(|diagnostic| diagnostic["code"] != "TL4045"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_checks_the_refined_type_of_a_reassigned_local() {
    let uri = "file:///tmp/reassignment.luau";
    let source = r#"local score = 10
print(math.sin(score))
score = "high"
print(math.sin(score))
"#;
    let output = run_messages(vec![did_open(uri, source)]);
    let diagnostics = last_published_diagnostics(&output, uri);

    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("string") && message.contains("number")));
    assert_eq!(diagnostics[0]["range"]["start"]["line"], 3);
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "score");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_conflicting_signal_event_schemas() {
    let project = TempProject::new("signal-schema-diagnostics");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let source = r#"local events = signal()
events:declare("player.hit", function(_player: string, _damage: number) end)
events:on("player.hit", function(_player: string, _damage: string) end)
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL5005")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 2);
    assert!(diagnostics.iter().all(|diagnostic| {
        range_text(source, &diagnostic["range"]) == r#""player.hit""#
            && diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("player.hit"))
    }));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_object_pool_unreleased_acquire_diagnostic() {
    let project = TempProject::new("object-pool-lifecycle-diagnostics");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let source = r#"local bullets = objectPool({
  create = function()
    return {}
  end,
})

local leaked = bullets:acquire()
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL5007")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 2);
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "leaked");
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("leaked")));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_keeps_ecs_handoff_pool_warning_actionable() {
    let project = TempProject::new("object-pool-ecs-handoff-diagnostics");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let source = r#"local world = ECS.world()
local Effect = ECS.component("Effect", { x = "number" })
local entity = world:create()
local effects = objectPool({
  create = function()
    return { x = 0 }
  end,
})
local transferred = effects:acquire()
world:add(entity, Effect, transferred)
local forgotten = effects:acquire()
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
    ]);
    let warnings = last_published_diagnostics(&output, &uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL5007")
        .collect::<Vec<_>>();
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
    assert!(warnings.iter().any(|warning| {
        range_text(source, &warning["range"]) == "transferred"
            && warning["message"]
                .as_str()
                .is_some_and(|message| message.contains(r#"ECS component "Effect""#))
    }));
    assert!(warnings.iter().any(|warning| {
        range_text(source, &warning["range"]) == "forgotten"
            && warning["message"].as_str().is_some_and(|message| {
                message.contains("forgotten") && !message.contains("ECS component")
            })
    }));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_love_callback_diagnostics() {
    let temp = TempProject::new("love-callback-diagnostics");
    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\ntarget = \"love11-luajit\"\n",
    );
    let uri = temp.uri_for("src/main.tua");
    let source = r#"function love.udpate(dt: number)
end

function love.draw(unexpected: string)
end
"#;
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = published_diagnostics(&output, &uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL5006")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0]["severity"], 2);
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("did you mean `love.update`")));
    assert_eq!(diagnostics[1]["severity"], 1);
    assert!(diagnostics[1]["message"]
        .as_str()
        .is_some_and(|message| message.contains("receives at most 0 parameters")));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_love_method_argument_diagnostics() {
    let temp = TempProject::new("love-method-argument-diagnostics");
    let source = r#"local player = love.graphics.newImage("assets/player.png")

player:setFilter(123, "nearest")
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    temp.write("src/assets.tua", source);
    temp.write("assets/player.png", "");

    let uri = temp.uri_for("src/assets.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "123");
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("number") && message.contains("\"nearest\"")));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_love_enum_string_argument_diagnostics() {
    let temp = TempProject::new("love-enum-argument-diagnostics");
    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\ntarget = \"love11-luajit\"\n",
    );
    let uri = temp.uri_for("src/main.luau");
    let source = r#"
function love.update(_dt)
  love.graphics.circle("fillter", 100, 100, 2)
end
"#;
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = published_diagnostics(&output, &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "\"fillter\"");
    assert!(diagnostics[0]["message"]
        .as_str()
        .expect("diagnostic message should be a string")
        .contains(r#""fill" | "line""#));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_love_conf_field_assignment_diagnostics() {
    let project = TempProject::new("love-conf-field-assignment");
    let source = r#"
function love.conf(t)
  t.window.title = "Tua LOVE minimal"
  t.window.width = 320
  t.window.msaa = "12"
end
"#;
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/conf.tua", source);
    let uri = &project.uri_for("src/conf.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        text_document_diagnostic_request(2, uri),
    ]);
    let diagnostics = document_diagnostic_items(&output, 2);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert_eq!(range_text(source, &diagnostics[0]["range"]), r#""12""#);
    assert!(diagnostics[0]["message"]
        .as_str()
        .expect("diagnostic message should be a string")
        .contains("Type 'string' could not be converted into 'number?'"));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_love_asset_path_diagnostics() {
    let temp = TempProject::new("missing-asset-diagnostics");
    let source = r#"
local player = image "assets/missing.png"
return player
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'game'\ntarget = 'love11-luajit'\n",
    );
    temp.write("src/assets.tua", source);

    let uri = temp.uri_for("src/assets.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL2004");
    assert_eq!(
        range_text(source, &diagnostics[0]["range"]),
        r#""assets/missing.png""#
    );
    assert!(diagnostics[0]["message"]
        .as_str()
        .expect("diagnostic message should be a string")
        .contains("image asset not found: assets/missing.png"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_asset_path_casing_diagnostics() {
    let temp = TempProject::new("asset-case-diagnostics");
    let source = r#"local player = image "assets/player.png"
return player
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'game'\ntarget = 'love11-luajit'\n",
    );
    temp.write("src/assets.tua", source);
    temp.write("src/assets/Player.png", "");

    let uri = temp.uri_for("src/assets.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["severity"], 2);
    assert_eq!(diagnostics[0]["code"], "TL2008");
    assert_eq!(
        range_text(source, &diagnostics[0]["range"]),
        r#""assets/player.png""#
    );
    assert!(diagnostics[0]["message"]
        .as_str()
        .expect("diagnostic message should be a string")
        .contains("assets/Player.png"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_publishes_impossible_comparison_errors() {
    let uri = "file:///tmp/comparison.luau";
    let source = r#"local function recursive(a: string)
  if a == 1 then
    return 1
  end
  return 0
end
recursive("value")
"#;
    let output = run_messages(vec![did_open(uri, source)]);
    let diagnostics = last_published_diagnostics(&output, uri);

    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(diagnostics[0]["code"], "TL1100");
    assert!(diagnostics[0]["message"]
        .as_str()
        .expect("diagnostic message should be a string")
        .contains("Cannot compare unrelated types"));
    assert_eq!(range_text(source, &diagnostics[0]["range"]), "a == 1");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_uses_project_diagnostics_config() {
    let temp = TempProject::new("diagnostics-config");

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
rules = false
duplicate_keys = true
undefined_variables = true
"#,
    );

    let source = "--!nocheck\nlocal config = { hp = 10, hp = 20 }\nmissing()\nreturn config\n";
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);

    assert_eq!(diagnostics.len(), 2);
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic["severity"] == 2
            && diagnostic["code"] == "TL4001"
            && range_text(source, &diagnostic["range"]) == "hp"
            && diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("duplicate"))
    }));
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic["severity"] == 2
            && diagnostic["code"] == "TL4004"
            && range_text(source, &diagnostic["range"]) == "missing"
            && diagnostic["message"]
                .as_str()
                .expect("diagnostic message should be a string")
                .contains("Unknown global 'missing'")
    }));
}

#[cfg(feature = "luau-migration-spike")]
const INPUT_UPDATE_SOURCE: &str = r#"local controller = input({ controls = { confirm = { "key:space" } } })

function love.update(dt)
  controller:update()
  local pressed = controller:get("confirm")
  print(pressed * dt)
end
"#;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_standard_rules_report_and_preserve_undefined_callback_variables() {
    let temp = TempProject::new("standard-rules-undefined-callback-variable");

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"
target = "love11-luajit"

[diagnostics]
rules = true
"#,
    );

    let uri = temp.uri_for("src/main.tua");
    let source = INPUT_UPDATE_SOURCE.replace("controller:get", "controls:get");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, &source),
    ]);
    let publications = diagnostics_publications(&output, &uri);
    assert!(!publications.is_empty());
    for publication in [publications[0], publications[publications.len() - 1]] {
        let diagnostics = publication["params"]["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array");

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic["severity"] == 1
                && diagnostic["code"] == "TL1100"
                && range_text(&source, &diagnostic["range"]) == "controls"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Unknown global 'controls'"))
        }));
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_standard_rules_report_and_preserve_undefined_callback_variables() {
    let temp = TempProject::new("standard-rules-edited-undefined-callback-variable");

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"
target = "love11-luajit"

[diagnostics]
rules = true
"#,
    );

    let uri = temp.uri_for("src/main.tua");
    let edited = INPUT_UPDATE_SOURCE.replace("controller:get", "controls:get");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, INPUT_UPDATE_SOURCE));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());

    server.send(did_change(&uri, &edited, 2));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
    assert_eq!(diagnostics[0]["severity"], 1);
    assert_eq!(range_text(&edited, &diagnostics[0]["range"]), "controls");
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("Unknown global 'controls'")));

    server.send(did_change(&uri, INPUT_UPDATE_SOURCE, 3));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_republishes_empty_diagnostics_for_clean_document() {
    let source = "local hp: number = \"full\"\nprint(hp)\n";
    let (project, uri) = adopted_diagnostic_project("cleared-edit-diagnostics", source);
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(did_change(&uri, "local hp: number = 10\nprint(hp)\n", 2));
    let publications = diagnostics_publications(server.output(), &uri);

    assert_eq!(publications.len(), 2);
    assert_eq!(
        publications[0]["params"]["diagnostics"][0]["code"],
        "TL1100"
    );
    assert_eq!(
        publications[1]["params"]["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array")
            .len(),
        0
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn text_document_diagnostic_returns_same_codes_as_push_diagnostics() {
    let source = "local hp: number = \"full\"\n";
    let (temp, uri) = adopted_diagnostic_project("pull-diagnostics-parity", source);
    let push_output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
    ]);
    let push = last_published_diagnostics(&push_output, &uri);
    assert_eq!(diagnostic_codes(&push), ["TL1100"]);
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));

    assert!(
        diagnostics_publications(server.output(), &uri).is_empty(),
        "pull-capable clients should not receive push diagnostics"
    );

    server.send(text_document_diagnostic_request(2, &uri));

    assert_eq!(document_diagnostic_items(server.output(), 2), push);
}
#[cfg(feature = "luau-migration-spike")]
const MISSING_EDITOR_IMAGE: &str = "local sprite = image \"missing.png\"\nreturn sprite\n";

#[cfg(feature = "luau-migration-spike")]
fn adopted_asset_diagnostic_project(name: &str, source: &str) -> (TempProject, String) {
    let project = TempProject::new(name);
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    (project, uri)
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn pull_diagnostics_check_current_source_before_the_debounced_refresh() {
    let open = "return true\n";
    let (project, uri) = adopted_asset_diagnostic_project("pull-current-edit-diagnostics", open);
    let mut server = TestServer::new();

    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, open));
    server.send_without_drain(did_change(&uri, MISSING_EDITOR_IMAGE, 2));
    assert_eq!(
        server.server.analysis.luau_session_health()["sessions"],
        json!({})
    );

    server.send_without_drain(text_document_diagnostic_request(2, &uri));
    let current = document_diagnostic_items(server.output(), 2);
    assert_eq!(diagnostic_codes(&current), ["TL2004"]);
    assert_eq!(
        range_text(MISSING_EDITOR_IMAGE, &current[0]["range"]),
        "\"missing.png\""
    );
    assert!(diagnostics_publications(server.output(), &uri).is_empty());

    let due = server
        .next_slow_diagnostics_due()
        .expect("pull diagnostics should queue an idle refresh");
    server.drain_due_diagnostics(due - Duration::from_millis(1));
    assert!(diagnostic_refresh_requests(server.output()).is_empty());

    server.drain_due_diagnostics(due);
    assert_eq!(diagnostic_refresh_requests(server.output()).len(), 1);
    server.send_without_drain(text_document_diagnostic_request(3, &uri));
    assert_eq!(document_diagnostic_items(server.output(), 3), current);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn pull_diagnostics_after_refresh_are_complete_during_input_backlog() {
    let open = "return true\n";
    let (project, uri) = adopted_asset_diagnostic_project("pull-diagnostics-backlog", open);
    let mut server = TestServer::new();

    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, open));
    server.send_without_drain(did_change(&uri, MISSING_EDITOR_IMAGE, 2));

    let due = server
        .next_slow_diagnostics_due()
        .expect("the edit should queue a project-aware refresh");
    server.drain_due_diagnostics(due);
    assert_eq!(diagnostic_refresh_requests(server.output()).len(), 1);

    server.server.input_backlog_active = true;
    server.send_without_drain(text_document_diagnostic_request(2, &uri));
    server.server.input_backlog_active = false;

    let current = document_diagnostic_items(server.output(), 2);
    assert_eq!(diagnostic_codes(&current), ["TL2004"]);
    assert_eq!(
        range_text(MISSING_EDITOR_IMAGE, &current[0]["range"]),
        "\"missing.png\""
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_applies_incremental_edits_and_republishes_diagnostics() {
    let source = "local hp: number = 10\nprint(hp)\n";
    let (project, uri) = adopted_diagnostic_project("incremental-diagnostics", source);
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "version": 2
                },
                "contentChanges": [
                    {
                        "range": {
                            "start": {
                                "line": 0,
                                "character": "local hp: number = ".len()
                            },
                            "end": {
                                "line": 0,
                                "character": "local hp: number = 10".len()
                            }
                        },
                        "rangeLength": 2,
                        "text": "\"full\""
                    }
                ]
            }
    }));
    let publications = diagnostics_publications(server.output(), &uri);
    assert_eq!(publications.len(), 2);
    let change_diagnostics = publications[1]["params"]["diagnostics"]
        .as_array()
        .expect("change diagnostics should be an array");

    assert_eq!(change_diagnostics.len(), 1);
    assert_eq!(change_diagnostics[0]["code"], "TL1100");
    let edited = source.replace("10", "\"full\"");
    assert_eq!(
        range_text(&edited, &change_diagnostics[0]["range"]),
        "\"full\""
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_replaces_syntax_diagnostics_with_checked_asset_diagnostics() {
    let incomplete = "local ready = (\n";
    let (project, uri) =
        adopted_asset_diagnostic_project("syntax-to-asset-diagnostics", incomplete);
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, incomplete));
    assert!(last_published_diagnostics(server.output(), &uri)
        .iter()
        .any(|diagnostic| diagnostic["code"] == "TL0001"));
    let before = diagnostics_publications(server.output(), &uri).len();

    server.send_without_drain(did_change(&uri, MISSING_EDITOR_IMAGE, 2));
    assert_eq!(
        diagnostics_publications(server.output(), &uri).len(),
        before
    );
    let due = server
        .next_slow_diagnostics_due()
        .expect("the edit should schedule diagnostics");
    server.drain_due_diagnostics(due);
    assert_eq!(
        diagnostics_publications(server.output(), &uri).len(),
        before + 1
    );
    let current = last_published_diagnostics(server.output(), &uri);
    assert_eq!(diagnostic_codes(&current), ["TL2004"]);
    assert_eq!(
        range_text(MISSING_EDITOR_IMAGE, &current[0]["range"]),
        "\"missing.png\""
    );
}

#[test]
fn sequential_project_opens_do_not_flash_source_only_type_mismatches() {
    let temp = TempProject::new("sequential-project-open-diagnostics");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/types.tua", "export type Player = { hp: number }\n");

    let main_uri = temp.uri_for("src/main.tua");
    let types_uri = temp.uri_for("src/types.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(
            &main_uri,
            "import type { Player } from \"./types\"\nlocal player: Player = { hp = \"high\" }\nreturn player\n",
        ),
        did_open(&types_uri, "export type Player = { hp: string }\n"),
    ]);

    for publication in diagnostics_publications(&output, &main_uri) {
        let diagnostics = publication["params"]["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array");
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| diagnostic["code"] != "TL1003"),
            "source-only project facts must not flash a mismatch: {publication:#?}"
        );
    }
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_coalesces_diagnostics_until_the_latest_idle_window() {
    let open = "return true\n";
    let (project, uri) = adopted_asset_diagnostic_project("coalesced-native-diagnostics", open);
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, open));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());

    server.send_without_drain(did_change(&uri, MISSING_EDITOR_IMAGE, 2));
    let original_due = server
        .next_slow_diagnostics_due()
        .expect("first change queued work");
    let latest = MISSING_EDITOR_IMAGE.replace("missing.png", "latest.png");
    server.send_without_drain(did_change(&uri, &latest, 3));
    let latest_due = server
        .next_slow_diagnostics_due()
        .expect("latest change queued work");
    assert!(original_due <= latest_due);
    server.drain_due_diagnostics(latest_due - Duration::from_millis(1));
    assert_eq!(diagnostics_publications(server.output(), &uri).len(), 1);

    server.drain_due_diagnostics(latest_due);
    assert_eq!(diagnostics_publications(server.output(), &uri).len(), 2);
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL2004"]);
    assert_eq!(
        range_text(&latest, &diagnostics[0]["range"]),
        "\"latest.png\""
    );
    assert!(diagnostics[0]["message"]
        .as_str()
        .unwrap()
        .contains("latest.png"));
}

#[test]
fn did_change_cancels_stale_slow_diagnostics_for_newer_versions() {
    let temp = TempProject::new("cancel-stale-slow-diagnostics");

    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "local ready = true\nprint(ready)\n");

    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, "local ready = true\nprint(ready)\n"),
        did_change(
            &uri,
            "local sprite = image \"missing.png\"\nreturn sprite\n",
            2,
        ),
        did_change(&uri, "local ready = true\nprint(ready)\n", 3),
    ]);
    let publications = diagnostics_publications(&output, &uri);
    let published_codes = publications
        .iter()
        .flat_map(|publication| {
            publication["params"]["diagnostics"]
                .as_array()
                .into_iter()
                .flat_map(|diagnostics| diagnostics.iter())
        })
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .collect::<Vec<_>>();

    assert_eq!(publications.len(), 3);
    assert!(
        !published_codes.contains(&"TL2004"),
        "stale missing-asset diagnostic should not publish: {published_codes:?}"
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_save_accepts_text_and_republishes_diagnostics() {
    let source = "local hp: number = 10\nprint(hp)\n";
    let edited = "local hp: number = \"full\"\nprint(hp)\n";
    let (project, uri) = adopted_diagnostic_project("save-diagnostics", source);
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {
                "textDocument": {
                    "uri": uri
                },
                "text": edited
            }
    }));
    let publications = diagnostics_publications(server.output(), &uri);
    assert_eq!(publications.len(), 2);
    let save_diagnostics = publications[1]["params"]["diagnostics"]
        .as_array()
        .expect("save diagnostics should be an array");

    assert_eq!(save_diagnostics.len(), 1);
    assert_eq!(save_diagnostics[0]["code"], "TL1100");
    assert_eq!(
        range_text(edited, &save_diagnostics[0]["range"]),
        "\"full\""
    );
}
#[test]
fn did_close_removes_document_and_clears_diagnostics() {
    let uri = "file:///tmp/close.tua";
    let output = run_messages(vec![
        did_open(uri, "local hp: number = \"full\"\n"),
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": {
                "textDocument": {
                    "uri": uri
                }
            }
        }),
        hover_request(2, uri, "local hp: number = \"full\"\n", "hp"),
    ]);
    let publications = diagnostics_publications(&output, uri);

    assert_eq!(publications.len(), 2);
    assert_eq!(
        publications[1]["params"]["diagnostics"]
            .as_array()
            .expect("close diagnostics should be an array")
            .len(),
        0
    );
    assert!(response_with_id(&output, 2)["result"].is_null());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn reserved_function_names_publish_specific_keyword_diagnostics() {
    let uri = "file:///tmp/reserved-function-name.luau";
    let mut server = TestServer::new();
    let source = "local function end()\n  return 1\nend\n";
    server.send(did_open(uri, source));
    let diagnostics = last_published_diagnostics(server.output(), uri);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic["code"], "TL0001");
    assert_eq!(diagnostic["severity"], 1);
    assert!(diagnostic["message"].as_str().is_some_and(|message| message
        .contains("Expected identifier")
        && message.contains("'end'")));
    assert_eq!(
        diagnostic["range"]["start"],
        json!({ "line": 0, "character": 15 })
    );
    assert_eq!(
        diagnostic["range"]["end"],
        json!({ "line": 0, "character": 18 })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn multi_return_assignment_errors_keep_distinct_destination_ranges() {
    let uri = "file:///tmp/return-slots.luau";
    let source = r#"local function values(): (number, string, nil)
  return 1, "bad", nil
end

local a: number, b: number, c: number = 0, 0, 0
a, b, c = values()
print(a, b, c)
"#;
    let output = run_messages(vec![did_open(uri, source)]);
    let diagnostics = last_published_diagnostics(&output, uri);
    let errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "TL1100")
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 2, "{diagnostics:#?}");
    for (error, name, found, column) in [(errors[0], "b", "string", 3), (errors[1], "c", "nil", 6)]
    {
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains(found) && message.contains("number"),
            "{error}"
        );
        assert_eq!(range_text(source, &error["range"]), name);
        assert_eq!(
            error["range"],
            json!({"start": {"line": 5, "character": column}, "end": {"line": 5, "character": column + 1}})
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn function_contract_diagnostics_publish_context_and_actionable_ranges() {
    let uri = "file:///tmp/contracts.luau";
    let source = r#"local function dimensions(): (number, number)
  return 12, "tall"
end
local function move(speed: number?)
  local defaultSpeed: number = "fast"
  return speed or defaultSpeed
end
local function draw(_width: number, _height: number)
end
draw(12)
print(move(), dimensions())
"#;
    let output = run_messages(vec![did_open(uri, source)]);
    let diagnostics = last_published_diagnostics(&output, uri);
    assert_eq!(diagnostics.len(), 3, "{diagnostics:#?}");
    for (fragment, line, text) in [
        (
            "'string' could not be converted into 'number'",
            1,
            r#""tall""#,
        ),
        (
            "'string' could not be converted into 'number'",
            4,
            r#""fast""#,
        ),
        ("Function expects 2 arguments", 9, "draw"),
    ] {
        let error = diagnostics
            .iter()
            .find(|diagnostic| {
                diagnostic["code"] == "TL1100"
                    && diagnostic["range"]["start"]["line"] == line
                    && diagnostic["message"]
                        .as_str()
                        .is_some_and(|message| message.contains(fragment))
            })
            .unwrap_or_else(|| panic!("missing {fragment} on line {line}: {diagnostics:#?}"));
        assert_eq!(range_text(source, &error["range"]), text);
    }
}
