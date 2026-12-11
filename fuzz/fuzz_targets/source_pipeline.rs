#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::Once;
#[cfg(not(feature = "luau-migration-spike"))]
use tua_core::{
    check_tua_source, emit_tua_source, format_tua_source, normalize_tua_source,
    parse_raw_lua_source, parse_raw_tua_source, FormatOptions,
};

#[cfg(feature = "luau-migration-spike")]
use tua_core::{
    emit::luau::{apply_luau_plan, extract_luau_operation_plan, LuauPlanStatus},
    formatter::format_luau_source,
    parse_raw_lua_source, FormatOptions,
};

static INSTALL_RECOVERY_HOOK: Once = Once::new();

fuzz_target!(|data: &[u8]| {
    // full_moon can panic internally for malformed syntax. Tua deliberately
    // catches that unwind and returns a diagnostic, but libFuzzer installs an
    // aborting hook that fires before the recovery boundary. An uncaught panic
    // still aborts when it reaches the C fuzz entry point, so it remains a
    // crash while recoverable parser panics can complete normally.
    INSTALL_RECOVERY_HOOK.call_once(|| {
        let log = std::env::var_os("TUA_FUZZ_LOG_PANICS").is_some();
        std::panic::set_hook(Box::new(move |info| {
            if log {
                eprintln!("{info}");
            }
        }));
    });

    let source = String::from_utf8_lossy(data).into_owned();
    #[cfg(feature = "luau-migration-spike")]
    verify_native(&source);
    #[cfg(not(feature = "luau-migration-spike"))]
    verify_legacy(source);
});

#[cfg(not(feature = "luau-migration-spike"))]
fn verify_legacy(source: String) {
    let normalized = normalize_tua_source(source.clone());
    let parsed = parse_raw_tua_source("fuzz/input.tua", source.clone());
    let _ = parse_raw_lua_source("fuzz/input.lua", source);

    if parsed.is_ok() {
        let _ = check_tua_source("fuzz/input.tua", normalized.original.clone());
        if let Ok(formatted) = format_tua_source(
            "fuzz/input.tua",
            normalized.original.clone(),
            &FormatOptions::default(),
        ) {
            assert!(parse_raw_tua_source("fuzz/formatted.tua", formatted.clone()).is_ok());
            assert_eq!(
                format_tua_source("fuzz/formatted.tua", &formatted, &FormatOptions::default())
                    .unwrap(),
                formatted
            );
        }
        if let Ok(emitted) = emit_tua_source("fuzz/input.tua", &normalized.original) {
            assert!(parse_raw_lua_source("fuzz/emitted.lua", emitted).is_ok());
        }
    }
}

#[cfg(feature = "luau-migration-spike")]
fn verify_native(source: &str) {
    let _ = parse_raw_lua_source("fuzz/input.lua", source);
    // The formatter is independently syntax-validated by the native parser.
    if let Ok(formatted) = format_luau_source("fuzz/input.luau", source, &FormatOptions::default())
    {
        assert_eq!(
            format_luau_source("fuzz/input.tua", &formatted, &FormatOptions::default()).unwrap(),
            formatted
        );
    }
    // No guessed semantic qualification: only recipes requiring no runtime
    // bindings are rendered. Neither authored nor emitted code is executed.
    if let Ok(plan) = extract_luau_operation_plan(source) {
        if plan.status == LuauPlanStatus::Checked && plan.requirements.is_empty() {
            let emitted = apply_luau_plan(source, &plan, &[]).unwrap();
            // A syntax-only recipe is not the complete target qualification.
            // The production gate either admits Lua 5.1 or rejects the
            // proposed output with diagnostics; it never writes rejected Lua.
            if let Err(diagnostics) = tua_core::emit::adopted::validate_emitted_lua51(
                std::path::Path::new("fuzz/emitted.lua"),
                &emitted.lua.code,
            ) {
                assert!(!diagnostics.is_empty());
            }
        }
    }
}
