//! Runtime availability is measured against the stock target, not inferred
//! from the (different) Luau standard environment.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::{LuaVersion, ProjectTarget};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LuauRuntimeCapabilities {
    pub version: String,
    pub jit: Option<String>,
    pub love: Option<String>,
    pub globals: BTreeMap<String, String>,
    pub members: BTreeMap<String, BTreeMap<String, String>>,
    pub require_modules: BTreeMap<String, String>,
    pub require_members: BTreeMap<String, BTreeMap<String, String>>,
    pub unavailable_require_modules: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema_version: u32,
    probe_sha256: String,
    targets: BTreeMap<String, LuauRuntimeCapabilities>,
}

fn manifest() -> &'static Manifest {
    static MANIFEST: OnceLock<Manifest> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let manifest: Manifest = serde_json::from_str(include_str!(
            "../../../../config/luau-target-capabilities.json"
        ))
        .expect("generated Lua target capability manifest must be valid");
        assert_eq!(manifest.schema_version, 1);
        assert_eq!(manifest.probe_sha256.len(), 64);
        manifest
    })
}

impl ProjectTarget {
    /// The three actual local stock runtime capability profiles.
    /// Additional supported development host qualification is tracked
    /// separately; this is not an ambient module or OS permission probe.
    pub fn luau_runtime_capabilities(&self) -> Option<&'static LuauRuntimeCapabilities> {
        let key = if let Some(love) = self.love_version {
            if love.major != 11 || love.minor.is_some_and(|minor| minor != 5) {
                return None;
            }
            "love11-luajit"
        } else {
            match self.lua_version {
                LuaVersion::Lua51 => "lua51",
                LuaVersion::LuaJit => "luajit",
            }
        };
        manifest().targets.get(key)
    }
}

impl LuauRuntimeCapabilities {
    pub fn has_global(&self, name: &str) -> bool {
        self.globals.contains_key(name)
    }

    pub fn has_member(&self, library: &str, member: &str) -> bool {
        self.members
            .get(library)
            .is_some_and(|members| members.contains_key(member))
    }

    /// Some LuaJIT compatibility modules are available only by require, and
    /// some LÖVE modules are unavailable in plain LuaJIT. Unknown external
    /// modules are not advertised as stock builtins.
    pub fn known_require_module(&self, module: &str) -> Option<bool> {
        if self.require_modules.contains_key(module) {
            Some(true)
        } else if self
            .unavailable_require_modules
            .iter()
            .any(|entry| entry == module)
        {
            Some(false)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luau_target_runtime_capabilities_distinguish_globals_and_native_modules() {
        let lua = ProjectTarget::parse("lua51")
            .luau_runtime_capabilities()
            .unwrap();
        let jit = ProjectTarget::parse("luajit")
            .luau_runtime_capabilities()
            .unwrap();
        let love = ProjectTarget::parse("love11-luajit")
            .luau_runtime_capabilities()
            .unwrap();
        assert!(!lua.has_member("table", "move"));
        assert!(jit.has_member("table", "move"));
        assert!(love.has_member("table", "move"));
        assert!(!jit.has_global("utf8"));
        assert!(!love.has_global("utf8"));
        assert_eq!(jit.known_require_module("utf8"), Some(false));
        assert_eq!(love.known_require_module("utf8"), Some(true));
        assert!(!jit.has_member("table", "clear"));
        assert_eq!(jit.known_require_module("table.clear"), Some(true));
        assert_eq!(lua.known_require_module("ffi"), Some(false));
        assert_eq!(jit.known_require_module("ffi"), Some(true));
        assert_eq!(love.known_require_module("project.game"), None);
        assert!(ProjectTarget::parse("love12-luajit")
            .luau_runtime_capabilities()
            .is_none());
    }
}
