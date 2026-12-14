use super::*;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_adds_exact_code_suppressions() {
    let uri = "file:///tmp/code-action-suppress-diagnostic.luau";
    let source = "local value = flag and false or true\n";
    let mut server = TestServer::new();

    server.send(did_open(uri, source));
    let diagnostic = last_published_diagnostics(server.output(), uri)
        .into_iter()
        .find(|diagnostic| diagnostic["code"] == "TL4048")
        .expect("misleading and-or diagnostic should be published");

    server.send(code_action_request(
        2,
        uri,
        0,
        0,
        0,
        source.trim_end().len(),
        vec![diagnostic],
    ));

    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");
    let line = actions
        .iter()
        .find(|action| action["title"] == "Suppress TL4048 for this line")
        .expect("line suppression should be present");
    let file = actions
        .iter()
        .find(|action| action["title"] == "Suppress TL4048 for this file")
        .expect("file suppression should be present");

    assert_eq!(line["kind"], "quickfix");
    assert_eq!(
        line["edit"]["changes"][uri][0]["newText"],
        " -- tua-ignore-line TL4048"
    );
    assert_eq!(file["kind"], "quickfix");
    assert_eq!(
        file["edit"]["changes"][uri][0]["newText"],
        "-- tua-ignore-file TL4048\n"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_does_not_offer_suppressions_when_inline_ignores_are_disabled() {
    let temp = TempProject::new("code-action-suppression-disabled");
    let source = "local value = flag and false or true\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
inline_ignores = false
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostic = last_published_diagnostics(server.output(), &uri)
        .into_iter()
        .find(|diagnostic| diagnostic["code"] == "TL4048")
        .expect("misleading and-or diagnostic should be published");

    server.send(code_action_request(
        2,
        &uri,
        0,
        0,
        0,
        source.trim_end().len(),
        vec![diagnostic],
    ));

    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");

    assert!(actions.iter().all(|action| action["title"]
        .as_str()
        .is_none_or(|title| !title.starts_with("Suppress TL"))));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_suppression_preserves_a_multiline_literal() {
    let uri = "file:///tmp/code-action-suppress-multiline.luau";
    let source = "local value = flag and false or [=[\n  -- text to keep\n]=]\n";
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    let diagnostic = last_published_diagnostics(server.output(), uri)
        .into_iter()
        .find(|diagnostic| diagnostic["code"] == "TL4048")
        .expect("misleading and-or diagnostic should be published");
    server.send(code_action_request(2, uri, 0, 0, 2, 3, vec![diagnostic]));
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");
    let edit = &actions
        .iter()
        .find(|action| action["title"] == "Suppress TL4048 for this line")
        .expect("line suppression should be present")["edit"]["changes"][uri][0];
    assert_eq!(
        edit["range"],
        json!({"start":{"line":0,"character":0},"end":{"line":0,"character":0}})
    );
    let directive = edit["newText"].as_str().unwrap();
    assert_eq!(directive, "-- tua-ignore-next-line TL4048\n");
    server.send(did_change(uri, &format!("{directive}{source}"), 2));
    let current = last_published_diagnostics(server.output(), uri);
    assert!(current
        .iter()
        .all(|diagnostic| diagnostic["code"] != "TL4048"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_creates_missing_require_target() {
    let temp = TempProject::new("code-action-missing-require");
    let source = "local player = require(\"player\")\nreturn player\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
missing_requires = true
"#,
    );

    let uri = temp.uri_for("src/main.tua");
    let player_uri = temp.uri_for("src/player.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    server.send(code_action_request(2, &uri, 0, 22, 0, 30, diagnostics));

    let action = code_action_result(server.output(), 2, 0);

    assert_eq!(action["title"], "Create module `player`");
    assert_eq!(action["kind"], "quickfix");
    assert_eq!(action["edit"]["documentChanges"][0]["kind"], "create");
    assert_eq!(action["edit"]["documentChanges"][0]["uri"], player_uri);
    assert_eq!(
        action["edit"]["documentChanges"][0]["options"]["ignoreIfExists"],
        false
    );
    assert!(action["edit"].get("changes").is_none());
    assert_eq!(
        action["edit"]["documentChanges"][1]["edits"][0]["newText"],
        "return {}\n"
    );
    server.send(did_open(&player_uri, "return {}\n"));
    server.send(code_action_request(3, &uri, 0, 22, 0, 30, vec![]));
    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_creates_relative_module_without_shadowing_existing_identity() {
    let temp = TempProject::new("code-action-relative-module");
    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\n\n[diagnostics]\nmissing_requires = true\n",
    );
    let source = "return require(\"../player.luau\")\n";
    temp.write("src/chapter/main.luau", source);
    let uri = temp.uri_for("src/chapter/main.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(code_action_request(2, &uri, 0, 15, 0, 31, vec![]));

    let action = code_action_result(server.output(), 2, 0);
    assert_eq!(action["title"], "Create module `../player.luau`");
    assert_eq!(
        action["edit"]["documentChanges"][0]["uri"],
        temp.uri_for("src/player.luau")
    );

    let competing_uri = temp.uri_for("src/player.tua");
    server.send(did_open(&competing_uri, "return { hp = 7 }\n"));
    server.send(code_action_request(3, &uri, 0, 15, 0, 31, vec![]));
    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));

    let escaping = "return require(\"../../outside\")\n";
    server.send(did_change(&uri, escaping, 2));
    server.send(code_action_request(4, &uri, 0, 15, 0, 30, vec![]));
    assert_eq!(response_with_id(server.output(), 4)["result"], json!([]));
}

#[test]
#[cfg(all(feature = "luau-migration-spike", unix))]
fn code_action_does_not_create_a_module_through_a_directory_outside_the_workspace() {
    let temp = TempProject::new("code-action-symlinked-module");
    let external = TempProject::new("code-action-external-directory");
    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\n\n[diagnostics]\nmissing_requires = true\n",
    );
    let source = "return require(\"./linked/player\")\n";
    temp.write("src/main.tua", source);
    std::os::unix::fs::symlink(&external.path, temp.path.join("src/linked"))
        .expect("fixture symlink");
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["message"]
            .as_str()
            .is_some_and(|message| message.contains("./linked/player"))),
        "{diagnostics:?}"
    );
    server.send(code_action_request(
        2,
        &uri,
        0,
        0,
        0,
        source.trim_end().len(),
        diagnostics,
    ));
    assert_eq!(response_with_id(server.output(), 2)["result"], json!([]));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_imports_unknown_exported_type() {
    let temp = TempProject::new("code-action-import-type");
    let source = "local player: Player = { name = \"Ada\" }\nreturn player\n";

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/main.tua", source);
    temp.write(
        "src/types.d.tua",
        r#"export type Player = { name: string }
local function interface(): { Player: Player }
  error("analysis-only")
end
return interface()
"#,
    );

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostic = last_published_diagnostics(server.output(), &uri)
        .into_iter()
        .find(|diagnostic| {
            diagnostic["code"] == "TL1100" && range_text(source, &diagnostic["range"]) == "Player"
        })
        .expect("unknown type diagnostic should be published");

    server.send(code_action_request(
        2,
        &uri,
        0,
        0,
        0,
        source.lines().next().unwrap().len(),
        vec![diagnostic],
    ));

    let action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array")
        .iter()
        .find(|action| action["title"] == "Import type 'Player' from ./types")
        .expect("type import quick fix should be present");
    assert_eq!(action["kind"], "quickfix");
    assert_eq!(
        action["edit"]["changes"][&uri][0]["newText"],
        "type Player = index<typeof(require(\"./types\")), \"Player\">\n"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_reuses_existing_type_namespace() {
    let temp = TempProject::new("code-action-type-namespace");
    let source = r#"local Shared = require("./types")
local player: Player = { name = "Ada" }
return Shared.version, player
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write(
        "src/types.luau",
        "export type Player = { name: string }\nreturn { version = 1 }\n",
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostic = last_published_diagnostics(server.output(), &uri)
        .into_iter()
        .find(|diagnostic| {
            diagnostic["code"] == "TL1100" && range_text(source, &diagnostic["range"]) == "Player"
        })
        .expect("unknown type diagnostic should be published");

    server.send(code_action_request(
        2,
        &uri,
        0,
        0,
        1,
        source.lines().nth(1).unwrap().len(),
        vec![diagnostic],
    ));

    let action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array")
        .iter()
        .find(|action| action["title"] == "Use type 'Shared.Player'")
        .expect("namespace reuse quick fix should be present");
    let edits = action["edit"]["changes"][&uri]
        .as_array()
        .expect("quick fix should edit the current document");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["newText"], "Shared.Player");
    assert_eq!(range_text(source, &edits[0]["range"]), "Player");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_adds_missing_local_annotation() {
    let temp = TempProject::new("code-action-annotation");
    let source = "local hp, name = 10, \"Ada\"\nreturn hp, name\n";
    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    let uri = temp.uri_for("src/main.tua");
    let lua_uri = temp.uri_for("src/stock.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(code_action_request(2, &uri, 0, 6, 0, 8, Vec::new()));
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("checked local annotation actions");
    assert_eq!(actions.len(), 1);
    let action = &actions[0];

    assert_eq!(action["title"], "Add type annotation `: number`");
    assert_eq!(action["kind"], "quickfix");
    let edit = &action["edit"]["changes"][&uri][0];
    assert_eq!(edit["newText"], ": number");
    assert_eq!(
        edit["range"],
        json!({"start":{"line":0,"character":8},"end":{"line":0,"character":8}})
    );
    server.send(did_change(&uri, "local hp: number = 10\nreturn hp\n", 2));
    server.send(code_action_request(3, &uri, 0, 6, 0, 8, Vec::new()));
    server.send(did_open(&lua_uri, source));
    server.send(code_action_request(4, &lua_uri, 0, 6, 0, 8, Vec::new()));
    for id in [3, 4] {
        assert_eq!(response_with_id(server.output(), id)["result"], json!([]));
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_uses_imported_local_annotation_type() {
    let temp = TempProject::new("code-action-imported-annotation");
    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write(
        "src/world.luau",
        r#"export type Actor = { hp: number }

local function make(): Actor
    return { hp = 7 }
end

return { make = make }
"#,
    );
    let source =
        "local world = require(\"./world\")\nlocal actor = world.make()\nreturn actor.hp\n";
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(code_action_request(2, &uri, 0, 0, 2, 15, Vec::new()));

    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("checked imported annotation actions");
    assert_eq!(actions.len(), 1);
    let edit = &actions[0]["edit"]["changes"][&uri][0];
    assert_eq!(edit["newText"], ": world.Actor");
    assert_eq!(
        edit["range"],
        json!({"start":{"line":1,"character":11},"end":{"line":1,"character":11}})
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_generates_type_from_table_literal() {
    let uri = "file:///tmp/code-action-table-type.luau";
    let source = r#"local player = {
  name = "Ada",
  hp = 100,
  alive = true,
  position = { x = 0, y = 0 },
}
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        code_action_request(
            2,
            uri,
            0,
            0,
            0,
            source.lines().next().unwrap().len(),
            Vec::new(),
        ),
    ]);
    let action = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("code actions should be an array")
        .iter()
        .find(|action| action["title"] == "Generate type `Player` from table literal")
        .expect("table type action should be present");
    let edits = action["edit"]["changes"][uri]
        .as_array()
        .expect("table type action should contain text edits");

    assert_eq!(action["kind"], "quickfix");
    assert_eq!(edits.len(), 2);
    assert_eq!(
        edits[0]["newText"],
        r#"type Player = {
  name: string,
  hp: number,
  alive: boolean,
  position: {
    x: number,
    y: number,
  },
}

"#
    );
    assert_eq!(edits[1]["newText"], ": Player");
    assert_eq!(range_text(source, &edits[1]["range"]), "");

    let collision = format!("export type Player = string\n\n{source}");
    let with_dynamic = format!("{collision}\nlocal dynamic = {{ [tostring(1)] = 7 }}\n");
    let dynamic_line = with_dynamic
        .lines()
        .position(|line| line.starts_with("local dynamic"))
        .unwrap();
    let output = run_messages(vec![
        did_open(uri, &with_dynamic),
        code_action_request(
            3,
            uri,
            2,
            0,
            2,
            source.lines().next().unwrap().len(),
            Vec::new(),
        ),
        code_action_request(
            4,
            uri,
            dynamic_line,
            0,
            dynamic_line,
            "local dynamic".len(),
            Vec::new(),
        ),
    ]);
    let title = |id| {
        response_with_id(&output, id)["result"]
            .as_array()
            .expect("code actions should be an array")
            .iter()
            .find_map(|action| {
                action["title"]
                    .as_str()
                    .filter(|title| title.starts_with("Generate type"))
            })
    };
    assert_eq!(title(3), Some("Generate type `Player2` from table literal"));
    assert_eq!(title(4), None);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_extracts_selected_expression() {
    let uri = "file:///tmp/code-action-extract-expression.luau";
    let source = "local score = 10\nlocal bonus = 2\nlocal total = score + bonus\n";
    let output = run_messages(vec![
        did_open(uri, source),
        code_action_request(2, uri, 2, 14, 2, 27, Vec::new()),
    ]);
    let actions = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("code actions should be an array");
    let local = actions
        .iter()
        .find(|action| action["title"] == "Extract local `extracted`")
        .expect("extract local action should be present");
    let function = actions
        .iter()
        .find(|action| action["title"] == "Extract function `extractedFunction`")
        .expect("extract function action should be present");
    let local_edits = local["edit"]["changes"][uri]
        .as_array()
        .expect("extract local should contain edits");
    let function_edits = function["edit"]["changes"][uri]
        .as_array()
        .expect("extract function should contain edits");

    assert_eq!(local["kind"], "quickfix");
    assert_eq!(
        local_edits[0]["newText"],
        "local extracted = score + bonus\n"
    );
    assert_eq!(local_edits[1]["newText"], "extracted");
    assert_eq!(
        range_text(source, &local_edits[1]["range"]),
        "score + bonus"
    );

    assert_eq!(function["kind"], "quickfix");
    assert_eq!(
        function_edits[0]["newText"],
        "local function extractedFunction(score, bonus)\n  return score + bonus\nend\n\n"
    );
    assert_eq!(
        function_edits[1]["newText"],
        "extractedFunction(score, bonus)"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_inlines_simple_local() {
    let uri = "file:///tmp/code-action-inline-local.luau";
    let source = "local score = 10\nlocal bonus = 2\nlocal total = score + bonus\nprint(total)\nprint(total)\n";
    let changed = source.replace(
        "print(total)\nprint(total)",
        "score += 3\nprint(total)\nprint(total)",
    );
    let output = run_messages(vec![
        did_open(uri, source),
        code_action_request(2, uri, 2, 6, 2, 11, Vec::new()),
    ]);
    let action = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("code actions should be an array")
        .iter()
        .find(|action| action["title"] == "Inline local `total`")
        .expect("inline local action should be present");
    let edits = action["edit"]["changes"][uri]
        .as_array()
        .expect("inline local should contain edits");

    assert_eq!(action["kind"], "quickfix");
    assert_eq!(edits.len(), 3);
    assert_eq!(edits[0]["newText"], "");
    assert_eq!(edits[0]["range"]["start"]["line"], 2);
    assert_eq!(edits[0]["range"]["start"]["character"], 0);
    assert_eq!(edits[0]["range"]["end"]["line"], 3);
    assert_eq!(edits[0]["range"]["end"]["character"], 0);
    assert_eq!(edits[1]["newText"], "(score + bonus)");
    assert_eq!(range_text(source, &edits[1]["range"]), "total");
    assert_eq!(edits[2]["newText"], "(score + bonus)");
    assert_eq!(range_text(source, &edits[2]["range"]), "total");

    let output = run_messages(vec![
        did_open(uri, &changed),
        code_action_request(3, uri, 2, 6, 2, 11, Vec::new()),
    ]);
    let actions = response_with_id(&output, 3)["result"].as_array().unwrap();
    assert!(actions
        .iter()
        .all(|action| action["title"] != "Inline local `total`"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_rewrites_love_dot_call_and_constructor_helpers() {
    let project = TempProject::new("code-action-love-devex");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/assets/player.png", "");
    project.write("src/assets/jump.wav", "");
    project.write("src/assets/theme.ogg", "");
    let source = r#"local player = image "assets/player.png"
player.setFilter("nearest")
local raw = love.graphics.newImage("assets/player.png")
local hit = love.audio.newSource("assets/jump.wav", "static")
local theme = love.audio.newSource("assets/theme.ogg", "stream")
local annotated = love.graphics.newImage(-- preserve this comment
  "assets/player.png"
)
return { raw, hit, theme, annotated }
"#;
    project.write("src/main.tua", source);
    let uri = &project.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(uri, source));

    let diagnostics = last_published_diagnostics(server.output(), uri);

    let dot_call_len = source.lines().nth(1).unwrap().len();
    server.send(code_action_request(
        2,
        uri,
        1,
        0,
        1,
        dot_call_len,
        diagnostics,
    ));

    let colon_action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array")
        .iter()
        .find(|action| action["title"] == "Use colon method call")
        .expect("colon-call action should be present");

    assert_eq!(colon_action["title"], "Use colon method call");
    assert_eq!(colon_action["edit"]["changes"][uri][0]["newText"], ":");
    assert_eq!(
        range_text(source, &colon_action["edit"]["changes"][uri][0]["range"]),
        "."
    );

    for (line, helper, original, replacement) in [
        (
            2,
            "image",
            r#"love.graphics.newImage("assets/player.png")"#,
            r#"image "assets/player.png""#,
        ),
        (
            3,
            "sound",
            r#"love.audio.newSource("assets/jump.wav", "static")"#,
            r#"sound "assets/jump.wav""#,
        ),
        (
            4,
            "music",
            r#"love.audio.newSource("assets/theme.ogg", "stream")"#,
            r#"music "assets/theme.ogg""#,
        ),
    ] {
        let id = line as u64 + 2;
        let column = source.lines().nth(line).unwrap().find(original).unwrap();
        server.send(code_action_request(
            id,
            uri,
            line,
            column,
            line,
            column + original.len(),
            Vec::new(),
        ));
        let response = response_with_id(server.output(), id);
        let action = response["result"]
            .as_array()
            .unwrap_or_else(|| panic!("{response}"))
            .iter()
            .find(|action| action["title"] == format!("Rewrite as `{helper}` helper"))
            .unwrap_or_else(|| panic!("missing {helper}: {response}"));
        let edit = &action["edit"]["changes"][uri][0];
        assert_eq!(edit["newText"], replacement);
        assert_eq!(range_text(source, &edit["range"]), original);
    }

    server.send(code_action_request(7, uri, 5, 0, 7, 1, Vec::new()));
    let annotated = response_with_id(server.output(), 7);
    assert!(!annotated["result"]
        .as_array()
        .unwrap()
        .iter()
        .any(|action| { action["title"] == "Rewrite as `image` helper" }));

    let shadowed = format!("local image = function(path)\n  return path\nend\n{source}");
    let shadowed_call_len = shadowed.lines().nth(5).unwrap().len();
    server.send(did_change(uri, &shadowed, 2));
    server.send(code_action_request(
        8,
        uri,
        5,
        0,
        5,
        shadowed_call_len,
        Vec::new(),
    ));
    let shadow = response_with_id(server.output(), 8);
    assert!(!shadow["result"]
        .as_array()
        .unwrap()
        .iter()
        .any(|action| { action["title"] == "Rewrite as `image` helper" }));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_removes_unused_local() {
    let temp = TempProject::new("code-action-unused-local");
    let source = "local unused = 1\nlocal used = 2\nprint(used)\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
unused_locals = true
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));

    let diagnostics = last_published_diagnostics(server.output(), &uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL4005")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 1);
    server.send(code_action_request(2, &uri, 0, 0, 1, 0, diagnostics));
    let action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["title"] == "Remove unused local 'unused'")
        .expect("expected qualified unused local removal");
    assert_eq!(action["edit"]["changes"][&uri][0]["newText"], "");
    assert_eq!(
        range_text(source, &action["edit"]["changes"][&uri][0]["range"]),
        "local unused = 1"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_removes_unused_function() {
    let temp = TempProject::new("code-action-unused-function");
    let source = "local function unused()\nend\nlocal function used()\nend\nused()\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
rules = false
unused_locals = true
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));

    let diagnostics = last_published_diagnostics(server.output(), &uri)
        .into_iter()
        .filter(|diagnostic| diagnostic["code"] == "TL4055")
        .collect::<Vec<_>>();

    assert_eq!(diagnostics.len(), 1);
    server.send(code_action_request(2, &uri, 0, 0, 1, 3, diagnostics));

    let action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["title"] == "Remove unused function 'unused'")
        .expect("expected qualified unused function removal");
    assert_eq!(action["edit"]["changes"][&uri][0]["newText"], "");
    assert_eq!(
        action["edit"]["changes"][&uri][0]["range"],
        json!({
            "start": { "line": 0, "character": 0 },
            "end": { "line": 1, "character": 3 }
        })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_renames_duplicate_table_key() {
    let temp = TempProject::new("code-action-duplicate-key");
    let source = r#"local config = {
    hp = 10,
    hp = 20,
    hp2 = 30,
}
return config
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
duplicate_keys = true
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    server.send(code_action_request(2, &uri, 2, 0, 3, 0, diagnostics));

    let action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["title"] == "Rename duplicate key to `hp3`")
        .expect("expected qualified duplicate record key rename");
    assert_eq!(action["edit"]["changes"][&uri][0]["newText"], "hp3");
    assert_eq!(
        action["edit"]["changes"][&uri][0]["range"]["start"]["line"],
        2
    );
    assert_eq!(
        range_text(source, &action["edit"]["changes"][&uri][0]["range"]),
        "hp"
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_removes_self_assignment() {
    let temp = TempProject::new("code-action-self-assignment");
    let source = "local hp = 10\r\nhp = hp\r\nreturn hp\r\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
self_assignments = true
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    server.send(code_action_request(2, &uri, 1, 0, 2, 0, diagnostics));

    let action = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["title"] == "Remove self-assignment")
        .expect("expected qualified self-assignment removal");
    assert_eq!(action["edit"]["changes"][&uri][0]["newText"], "");
    assert_eq!(
        action["edit"]["changes"][&uri][0]["range"],
        json!({
            "start": { "line": 1, "character": 0 },
            "end": { "line": 2, "character": 0 }
        })
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_rejects_unsafe_removal_or_rename() {
    let temp = TempProject::new("code-action-unsafe");
    let source = r#"local unused, other = 1, 2
local config = { ["hp"] = 10, ["hp"] = 20 }
print(config)
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
unused_locals = true
duplicate_keys = true
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    server.send(code_action_request(2, &uri, 0, 0, 2, 0, diagnostics));

    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");

    assert!(actions.iter().any(|action| action["title"]
        .as_str()
        .is_some_and(|title| title.starts_with("Suppress TL4001"))));
    assert!(actions.iter().all(|action| action["title"]
        .as_str()
        .is_none_or(|title| !title.starts_with("Rename duplicate key")
            && !title.starts_with("Remove unused local"))));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_source_actions_sort_remove_and_organize_imports() {
    let project = TempProject::new("code-action-source-imports");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/a.luau", "return { value = 10 }\n");
    project.write("src/z.tua", "return { value = 20 }\n");
    project.write("src/unused.lua", "print('init')\nreturn {}\n");
    let source = r#"local Z = require("z") -- keep with Z
local A = require("a")
local Unused = require("unused")
print(A.value, Z.value)
"#;
    project.write("src/main.tua", source);
    let uri = &project.uri_for("src/main.tua");
    let block_comment = source.replace("-- keep with Z", "--[=[attached\ncomment]=]");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(uri, source));
    server.send(code_action_request_with_only(
        2,
        uri,
        &["source.sortImports"],
        Vec::new(),
    ));
    server.send(code_action_request_with_only(
        3,
        uri,
        &["source.removeUnusedImports"],
        Vec::new(),
    ));
    server.send(code_action_request_with_only(
        4,
        uri,
        &["source.organizeImports"],
        Vec::new(),
    ));
    let sort = code_action_result(server.output(), 2, 0);
    let remove = code_action_result(server.output(), 3, 0);
    let organize = code_action_result(server.output(), 4, 0);

    assert_eq!(sort["kind"], "source.sortImports");
    assert_eq!(sort["title"], "Sort imports");
    let sort_edit = &sort["edit"]["changes"][uri][0];
    assert_eq!(
        sort_edit["range"],
        json!({
            "start": { "line": 0, "character": 0 },
            "end": { "line": 2, "character": "local Unused = require(\"unused\")".len() }
        })
    );
    assert_eq!(
        sort_edit["newText"],
        r#"local A = require("a")
local Unused = require("unused")
local Z = require("z") -- keep with Z"#
    );

    assert_eq!(remove["kind"], "source.removeUnusedImports");
    let remove_edit = &remove["edit"]["changes"][uri][0];
    assert_eq!(range_text(source, &remove_edit["range"]), "local Unused = ");
    assert_eq!(remove_edit["newText"], "");

    assert_eq!(organize["kind"], "source.organizeImports");
    assert_eq!(organize["title"], "Organize imports");
    let edits = organize["edit"]["changes"][uri].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[1], *remove_edit);
    assert_eq!(
        edits[0]["newText"],
        r#"local A = require("a")
local Z = require("z") -- keep with Z"#
    );
    server.send(did_change(uri, &block_comment, 2));
    server.send(code_action_request_with_only(
        5,
        uri,
        &["source.sortImports"],
        Vec::new(),
    ));
    assert_eq!(response_with_id(server.output(), 5)["result"], json!([]));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn import_source_actions_preserve_shadowed_require_calls() {
    let project = TempProject::new("code-action-shadowed-require");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/a.luau", "return {}\n");
    project.write("src/z.luau", "return {}\n");
    project.write("src/unused.luau", "print('init')\nreturn {}\n");
    let source = r#"local Unused = require("unused")

local function require(name)
  return { name = name }
end

local Z = require("z")
local A = require("a")
print(Z.name, A.name)
"#;
    project.write("src/main.luau", source);
    let uri = &project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(uri, source),
        code_action_request_with_only(2, uri, &["source.removeUnusedImports"], Vec::new()),
        code_action_request_with_only(3, uri, &["source.organizeImports"], Vec::new()),
        code_action_request_with_only(4, uri, &["source.sortImports"], Vec::new()),
    ]);
    let remove = code_action_result(&output, 2, 0);
    let organize = code_action_result(&output, 3, 0);
    let edits = remove["edit"]["changes"][uri].as_array().unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(range_text(source, &edits[0]["range"]), "local Unused = ");
    assert_eq!(edits[0]["newText"], "");
    assert_eq!(organize["edit"], remove["edit"]);
    assert_eq!(response_with_id(&output, 4)["result"], json!([]));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_renames_misspelled_love_callback() {
    let project = TempProject::new("code-action-love-callback-typo");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let uri = project.uri_for("src/main.luau");
    let source = "function love.udpate(dt: number)\nend\n";
    project.write("src/main.luau", source);
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(code_action_request(2, &uri, 0, 14, 0, 20, Vec::new()));

    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap();
    let action = actions
        .iter()
        .find(|action| action["title"] == "Rename to `love.update`")
        .unwrap();
    assert_eq!(action["kind"], "quickfix");
    assert_eq!(action["edit"]["changes"][&uri][0]["newText"], "update");
    assert_eq!(
        range_text(source, &action["edit"]["changes"][&uri][0]["range"]),
        "udpate"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_creates_missing_love_callbacks() {
    let project = TempProject::new("code-action-love-callbacks");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let source = "--- Advances the game.\nfunction love.update(dt)\nend\n";
    let uri = project.uri_for("src/main.tua");
    project.write("src/main.tua", source);
    let request = |id| {
        code_action_request_with_only(
            id,
            &uri,
            &["source.tua.createMissingLoveCallbacks"],
            Vec::new(),
        )
    };
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(request(2));
    let action = code_action_result(server.output(), 2, 0);

    assert_eq!(action["title"], "Create missing LOVE callbacks");
    assert_eq!(action["kind"], "source.tua.createMissingLoveCallbacks");
    let locations = action["edit"]["changes"][&uri].as_array().unwrap();
    assert_eq!(locations.len(), 2);
    let load = locations[0]["newText"].as_str().unwrap();
    let draw = locations[1]["newText"].as_str().unwrap();
    assert_eq!(load, "function love.load(arg, unfilteredArg)\nend\n\n");
    assert_eq!(draw, "\nfunction love.draw()\nend\n");
    assert_eq!(
        locations[0]["range"]["start"],
        lsp_position_of(source, "---")
    );
    assert_eq!(
        locations[1]["range"]["start"],
        lsp_position_after(source, source)
    );
    let complete = format!("{load}{source}{draw}");
    server.send(did_change(&uri, &complete, 2));
    server.send(request(3));
    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));

    let bracket = "love['draw'] = function()\nend\n";
    server.send(did_change(&uri, bracket, 3));
    server.send(request(4));
    let action = code_action_result(server.output(), 4, 0);
    assert_eq!(
        action["edit"]["changes"][&uri][0]["newText"],
        "function love.load(arg, unfilteredArg)\nend\n\nfunction love.update(dt)\nend\n\n"
    );

    for (version, unsupported) in [
        "local love = {}\nfunction love.update(dt)\nend\n",
        "local key = ...\nlove[key] = function()\nend\n",
        "function love.update(dt)\nend\nreturn true\n",
    ]
    .into_iter()
    .enumerate()
    {
        let id = version as u64 + 5;
        server.send(did_change(&uri, unsupported, version as u64 + 4));
        server.send(request(id));
        assert_eq!(response_with_id(server.output(), id)["result"], json!([]));
    }
}

#[test]
fn code_action_implements_missing_imported_protocol_methods_for_inheriting_class() {
    let temp = TempProject::new("code-action-protocol-stubs");
    let source = r#"import type { Updatable } from "./contracts"
open class Base {
  update(dt: number): nil {}
}
final class Actor extends Base implements Updatable {
}
"#;
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write(
        "src/contracts.d.tua",
        "export protocol Updatable {\n  update(dt: number): nil\n  --- draws the actor to the screen\n  draw(): nil\n}\n",
    );

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    let actor_diagnostic = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["message"].as_str().is_some_and(|message| {
                message.contains("class `Actor`") && message.contains("missing method `draw`")
            })
        })
        .cloned()
        .unwrap_or_else(|| panic!("the inheriting class should receive its unimplemented protocol requirement: {diagnostics:#?}"));

    server.send(code_action_request_with_only(
        2,
        &uri,
        &["quickfix"],
        vec![actor_diagnostic],
    ));
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");
    let action = actions
        .iter()
        .find(|action| action["title"] == "Implement missing protocol methods")
        .expect("the protocol stub quick fix should be available");

    assert_eq!(action["kind"], "quickfix");
    let edit = &action["edit"]["changes"][&uri][0];
    assert_eq!(range_text(source, &edit["range"]), "");
    assert_eq!(
        edit["newText"],
        "  --- draws the actor to the screen\n  draw(): nil {\n    error(\"TODO: implement Actor.draw\")\n  }\n"
    );

    let mut implemented_source = source.to_owned();
    implemented_source.insert_str(
        implemented_source
            .rfind('}')
            .expect("class closing brace exists"),
        edit["newText"].as_str().expect("stub edit is text"),
    );
    server.send(did_change(&uri, &implemented_source, 2));
    assert!(
        last_published_diagnostics(server.output(), &uri)
            .iter()
            .all(|diagnostic| diagnostic["code"] != "TL1008"),
        "the TODO-throwing stub should satisfy the imported protocol signature"
    );
}

#[test]
fn protocol_stub_action_generates_multiple_methods_but_skips_conflicting_obligations() {
    let uri = "file:///tmp/code-action-protocol-conflict.tua";
    let source = r#"protocol TextActions {
  act(value: string): nil
  ready(): nil
}
protocol NumberActions {
  act(value: number): nil
  done(): nil
}
final class Actor implements TextActions, NumberActions {
}
"#;
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    let diagnostics = last_published_diagnostics(server.output(), uri);
    assert!(
        diagnostics.len() >= 4,
        "each protocol requirement should produce an actionable missing-method diagnostic: {diagnostics:#?}"
    );
    server.send(code_action_request_with_only(
        2,
        uri,
        &["quickfix"],
        diagnostics,
    ));
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");
    let action = actions
        .iter()
        .find(|action| action["title"] == "Implement missing protocol methods")
        .expect("unambiguous protocol requirements should still be generated");
    let new_text = action["edit"]["changes"][uri][0]["newText"]
        .as_str()
        .expect("protocol stubs should be inserted as source text");

    assert!(
        new_text.contains("ready(): nil"),
        "generated source: {new_text:?}"
    );
    assert!(
        new_text.contains("done(): nil"),
        "generated source: {new_text:?}"
    );
    assert!(
        !new_text.contains("act("),
        "conflicting signatures must not be guessed"
    );

    let mut partially_implemented = source.to_owned();
    partially_implemented.insert_str(
        partially_implemented
            .rfind('}')
            .expect("class closing brace exists"),
        new_text,
    );
    server.send(did_change(uri, &partially_implemented, 2));
    let remaining = last_published_diagnostics(server.output(), uri);
    assert_eq!(
        remaining.len(),
        2,
        "both conflicting `act` requirements should remain visible: {remaining:#?}"
    );
    assert!(
        remaining
            .iter()
            .filter_map(|diagnostic| diagnostic["message"].as_str())
            .all(|message| message.contains("missing method `act`")),
        "only the genuinely ambiguous requirement should remain: {remaining:#?}"
    );
}

#[test]
fn protocol_stub_action_preserves_crlf_line_endings() {
    let uri = "file:///tmp/code-action-protocol-crlf.tua";
    let source = "protocol Renderable {\r\n  render(): nil\r\n}\r\nfinal class Panel implements Renderable {\r\n}\r\n";
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    let diagnostics = last_published_diagnostics(server.output(), uri);
    server.send(code_action_request_with_only(
        2,
        uri,
        &["quickfix"],
        diagnostics,
    ));
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .expect("code actions should be an array");
    let action = actions
        .iter()
        .find(|action| action["title"] == "Implement missing protocol methods")
        .expect("the protocol stub quick fix should be available");
    let new_text = action["edit"]["changes"][uri][0]["newText"]
        .as_str()
        .expect("protocol stubs should be inserted as source text");

    assert!(new_text.contains("\r\n"), "generated text: {new_text:?}");
    assert!(
        !new_text.replace("\r\n", "").contains('\n'),
        "generated text must not mix LF into a CRLF document: {new_text:?}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_creates_object_pool_for_repeated_constructor_call() {
    let project = TempProject::new("code-action-object-pool");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = r#"local Bullet = {}

function Bullet.new()
  return { hp = 100 }
end

local first = Bullet.new()
local second = Bullet.new()
return { first, second }
"#;
    project.write("src/main.tua", source);
    let uri = &project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(uri, source),
        code_action_request(2, uri, 6, 14, 6, 26, Vec::new()),
    ]);
    let action = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("code actions should be an array")
        .iter()
        .find(|action| {
            action["title"]
                .as_str()
                .is_some_and(|title| title.contains("objectPool"))
        })
        .expect("objectPool constructor action should be present");
    let edits = action["edit"]["changes"][uri]
        .as_array()
        .expect("objectPool action should contain text edits");

    assert_eq!(action["kind"], "quickfix");
    assert_eq!(edits.len(), 2);
    assert!(edits[0]["newText"]
        .as_str()
        .is_some_and(|text| text.contains("local bulletPool = objectPool({")));
    assert_eq!(edits[1]["newText"], "bulletPool:acquire()");
    assert_eq!(range_text(source, &edits[1]["range"]), "Bullet.new()");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_action_source_fix_all_uses_current_safe_diagnostics() {
    let temp = TempProject::new("code-action-fix-all");
    let source = "local unused = 1\nlocal hp = 2\nhp = hp\nprint(hp)\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
unused_locals = true
self_assignments = true
"#,
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(code_action_request_with_only(
        2,
        &uri,
        &["source.fixAll"],
        Vec::new(),
    ));

    let action = code_action_result(server.output(), 2, 0);
    let edits = action["edit"]["changes"][&uri]
        .as_array()
        .expect("fix-all should return edits");

    assert_eq!(action["kind"], "source.fixAll");
    assert_eq!(action["title"], "Fix all safe diagnostics");
    assert_eq!(edits.len(), 2);
    let removal = edits
        .iter()
        .find(|edit| edit["newText"] == "")
        .expect("expected a self-assignment deletion");
    assert_eq!(
        removal["range"],
        json!({
            "start": { "line": 2, "character": 0 },
            "end": { "line": 3, "character": 0 }
        })
    );
    assert!(edits.iter().any(|edit| edit["newText"] == "_"));

    let missing = TempProject::new("code-action-fix-all-unsafe");
    let missing_source = "local Player = require(\"player\")\nreturn Player\n";

    missing.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
missing_requires = true
"#,
    );
    missing.write("src/main.tua", missing_source);

    let missing_uri = missing.uri_for("src/main.tua");
    let mut unsafe_server = TestServer::new();

    unsafe_server.send(initialize_with_root(1, missing.uri()));
    unsafe_server.send(did_open(&missing_uri, missing_source));
    assert!(
        last_published_diagnostics(unsafe_server.output(), &missing_uri)
            .iter()
            .any(|diagnostic| diagnostic["code"] == "TL4002")
    );
    unsafe_server.send(code_action_request_with_only(
        2,
        &missing_uri,
        &["source.fixAll"],
        Vec::new(),
    ));

    assert_eq!(
        response_with_id(unsafe_server.output(), 2)["result"],
        json!([])
    );
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn class_instance_export_action_feeds_type_auto_import_completion() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
source = "src"
-- file: src/dialogue.tua
final class Dialogue {
  text: string = "Hi"
}
return { Dialogue = Dialogue }
-- file: src/main.tua
local dialogue: Dialog = nil
"#,
    );
    let temp = fixture.write_to_temp("class-instance-export").unwrap();
    let provider = fixture.source("src/dialogue.tua");
    let provider_uri = path_uri(&temp.join("src/dialogue.tua"));
    let main = fixture.source("src/main.tua");
    let uri = path_uri(&temp.join("src/main.tua"));
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, path_uri(temp.path())));
    server.send(did_open(&provider_uri, provider));
    server.send(code_action_request(
        2,
        &provider_uri,
        0,
        15,
        0,
        15,
        Vec::new(),
    ));
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap();
    let action = actions
        .iter()
        .find(|item| item["title"] == "Export instance type `DialogueInstance`")
        .unwrap();
    let edit = &action["edit"]["changes"][&provider_uri][0];
    assert_eq!(edit["range"]["start"], json!({"line": 2, "character": 1}));
    let text = edit["newText"].as_str().unwrap();
    let edited = provider.replacen("}\nreturn", &format!("}}{text}\nreturn"), 1);
    server.send(did_change(&provider_uri, &edited, 2));
    server.send(did_open(&uri, main));
    server.send(completion_request(3, &uri, main, "dialogue: Dialog"));
    assert_completion_labels(server.output(), 3, ["DialogueInstance"]);
    let completions = response_with_id(server.output(), 3)["result"]
        .as_array()
        .unwrap();
    let completion = completions
        .iter()
        .find(|item| item["label"] == "DialogueInstance")
        .unwrap();
    let completion = completion.clone();
    server.send(completion_resolve_request(4, completion));
    let resolved = &response_with_id(server.output(), 4)["result"];
    assert_eq!(
        resolved["additionalTextEdits"][0]["newText"],
        "import type { DialogueInstance } from \"./dialogue\"\n"
    );
}

#[test]
fn dialogue_formatting_actions_use_utf16_ranges_and_kind_filtering() {
    let uri = "file:///tmp/format-text.tdialogue";
    let source = "@dialogue 1\r\n@text rich\r\n[start]\r\n: 🐸 café (end)\r\n";
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    let mut request = code_action_request(2, uri, 3, 5, 3, 9, vec![]);
    request["params"]["context"]["only"] = json!(["refactor.rewrite.dialogueText"]);
    server.send(request.clone());
    let actions = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap();
    assert_eq!(actions.len(), 6);
    let action = actions
        .iter()
        .find(|action| action["title"] == "Emphasis")
        .unwrap();
    assert_eq!(action["kind"], "refactor.rewrite.dialogueText");
    let edit = &action["edit"]["changes"][uri][0];
    assert_eq!(edit["newText"], "[em]café[/em]");
    assert_eq!(
        edit["range"],
        json!({"start": {"line": 3, "character": 5}, "end": {"line": 3, "character": 9}})
    );
    request["id"] = json!(3);
    request["params"]["context"]["only"] = json!(["source.fixAll"]);
    server.send(request);
    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));
}
