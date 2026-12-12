#![cfg(feature = "luau-migration-spike")]

mod support;

use std::fs;
use support::{tua, TempDir};

#[test]
fn luau_checks_authored_document_guidance_from_resolved_functions() {
    let project = TempDir::new("luau-document-guidance");
    let root = project.path();
    let config = "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"luajit\"\n";
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("tua.toml"), config).unwrap();
    let api = root.join("src/api.lua");
    let provider = r#"---@nodiscard
---@deprecated use acquireSafe

local function acquire()
  return 1
end

return { acquire = acquire }
"#;
    fs::write(&api, provider).unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"local Api = require("api")
Api.acquire()
local id = Api.acquire()

---@nodiscard
---@deprecated use localSafe
local function oldLocal()
  return 1
end

oldLocal()
do
  local oldLocal = function()
    return 2
  end
  oldLocal()
end

local fake = [[---@deprecated ignored]]
return id, fake
"#,
    )
    .unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let diagnostics = check();
    assert_eq!(
        diagnostics.matches("warning TL4056:").count(),
        3,
        "{diagnostics}"
    );
    assert_eq!(
        diagnostics.matches("warning TL4068:").count(),
        2,
        "{diagnostics}"
    );
    assert!(diagnostics.contains(
        "main.luau:2:5 warning TL4056: API `Api.acquire` is deprecated; use acquireSafe"
    ));
    assert!(
        diagnostics.contains("main.luau:2:5 warning TL4068: result of `Api.acquire` must be used")
    );
    assert!(diagnostics.contains(
        "main.luau:3:16 warning TL4056: API `Api.acquire` is deprecated; use acquireSafe"
    ));
    assert!(
        diagnostics.contains("main.luau:11:1 warning TL4068: result of `oldLocal` must be used")
    );

    fs::write(&api, format!("---@return number\n{provider}")).unwrap();
    assert_eq!(
        check(),
        diagnostics,
        "LuaCATS contract guidance must survive projection"
    );
    fs::write(&api, format!("---@type fun(): number\n{provider}")).unwrap();
    assert_eq!(
        check(),
        diagnostics,
        "an explicit LuaCATS function type keeps its guidance"
    );

    fs::write(
        root.join("tua.toml"),
        format!("{config}\n[diagnostics]\nrules = false\n"),
    )
    .unwrap();
    let disabled = check();
    assert!(
        !disabled.contains("TL4056") && !disabled.contains("TL4068"),
        "{disabled}"
    );
}
