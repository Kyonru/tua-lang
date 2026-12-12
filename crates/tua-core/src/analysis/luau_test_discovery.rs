//! Authored test registration facts from the pinned upstream AST.
//! Static listing never runs a spec or resolves a dynamic name.
use serde::Deserialize;
use std::ffi::{c_char, CStr};
use std::path::Path;
use std::ptr::NonNull;

use super::luau_spike::LuauBytePosition;
use crate::testing::{TestCase, TestDiscovery, TestSuite};
use crate::{Diagnostic, DiagnosticCode};

unsafe extern "C" {
    fn tua_luau_test_discovery(input: *const c_char, length: usize) -> *mut c_char;
    fn tua_luau_spike_free(result: *mut c_char);
}

struct Owned(NonNull<c_char>);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { tua_luau_spike_free(self.0.as_ptr()) }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireCase {
    name: String,
    full_name: String,
    position: LuauBytePosition,
    pending: bool,
    suite: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireSuite {
    name: String,
    full_name: String,
    position: LuauBytePosition,
    parent: Option<String>,
}

#[derive(Deserialize)]
struct WireDiagnostic {
    message: String,
    position: LuauBytePosition,
}

#[derive(Deserialize)]
struct WireDiscovery {
    version: u32,
    cases: Vec<WireCase>,
    suites: Vec<WireSuite>,
    diagnostics: Vec<WireDiagnostic>,
}

pub fn discover_luau_tests(path: &Path, source: &str) -> Result<TestDiscovery, Vec<Diagnostic>> {
    let fail = |error: String| {
        vec![Diagnostic::error(path, 1, 1, error).with_code(DiagnosticCode::SYNTAX_PARSE)]
    };
    if source.len() > 1024 * 1024 {
        return Err(fail("Luau test discovery source exceeds 1 MiB".into()));
    }
    let response = Owned(
        NonNull::new(unsafe { tua_luau_test_discovery(source.as_ptr().cast(), source.len()) })
            .ok_or_else(|| fail("Luau test discovery failed".into()))?,
    );
    let bytes = unsafe { CStr::from_ptr(response.0.as_ptr()) }.to_bytes();
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(fail("Luau test discovery result exceeds the bound".into()));
    }
    let wire: WireDiscovery =
        serde_json::from_slice(bytes).map_err(|error| fail(error.to_string()))?;
    if wire.version != 1 {
        return Err(fail("Luau test discovery ABI version mismatch".into()));
    }
    let position = |raw: LuauBytePosition| {
        raw.to_source_position(source)
            .ok_or_else(|| fail("Invalid native test registration source position".into()))
    };
    if !wire.diagnostics.is_empty() {
        let mut diagnostics = Vec::new();
        for error in wire.diagnostics {
            let position = position(error.position)?;
            diagnostics.push(
                Diagnostic::error(path, position.line, position.column, error.message)
                    .with_code(DiagnosticCode::SYNTAX_PARSE),
            );
        }
        return Err(diagnostics);
    }
    let mut discovery = TestDiscovery::default();
    for case in wire.cases {
        let pos = position(case.position)?;
        discovery.cases.push(TestCase {
            name: case.name,
            full_name: case.full_name,
            line: pos.line,
            column: pos.column,
            pending: case.pending,
            suite: case.suite,
        });
    }
    for suite in wire.suites {
        let pos = position(suite.position)?;
        discovery.suites.push(TestSuite {
            name: suite.name,
            full_name: suite.full_name,
            parent: suite.parent,
            line: pos.line,
            column: pos.column,
        });
    }
    Ok(discovery)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adopted_busted_discovery_uses_pinned_lexical_names_and_decodes_literals() {
        let source = "describe(\"suite\", function()\n  local x: number = 1\n  it(\"case\\nname\", function() end)\n  pending(\"later\")\n  local it = function(...) end\n  it(\"shadowed\", function() end)\nend)\ndescribe(dynamic, function() it(\"unknown parent\", function() end) end)\n";
        let found = discover_luau_tests(Path::new("spec/test_spec.luau"), source).unwrap();
        assert_eq!(found.suites.len(), 1);
        assert_eq!(found.cases.len(), 2);
        assert_eq!(found.cases[0].full_name, "suite case\nname");
        assert_eq!((found.cases[0].line, found.cases[0].column), (3, 3));
        assert!(found.cases[1].pending);
    }
}
