fn main() {
    println!("cargo:rerun-if-env-changed=TUA_LUAU_SPIKE_NATIVE");
    if std::env::var_os("CARGO_FEATURE_LUAU_MIGRATION_SPIKE").is_none() {
        return;
    }
    // Deliberately no source download or compilation during a normal build.
    // This optional research build consumes explicitly prepared pinned libs.
    let directory = std::env::var("TUA_LUAU_SPIKE_NATIVE")
        .expect("prepare the pinned M1 libraries and set TUA_LUAU_SPIKE_NATIVE");
    println!("cargo:rustc-link-search=native={directory}");
    println!("cargo:rustc-link-lib=static=tua_luau_spike");
    for library in ["Analysis", "Ast", "Config", "Compiler", "VM", "Common"] {
        println!("cargo:rustc-link-lib=static=Luau.{library}");
    }
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => println!("cargo:rustc-link-lib=dylib=c++"),
        Ok("linux") => println!("cargo:rustc-link-lib=dylib=stdc++"),
        _ => panic!("M1 spike native linker not yet qualified on this host"),
    }
    for file in [
        "libtua_luau_spike.a",
        "libLuau.Analysis.a",
        "libLuau.Ast.a",
        "libLuau.Config.a",
        "libLuau.Compiler.a",
        "libLuau.VM.a",
        "libLuau.Common.a",
    ] {
        println!("cargo:rerun-if-changed={directory}/{file}");
    }
}
