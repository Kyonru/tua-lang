fn main() {
    println!("cargo:rerun-if-env-changed=TUA_LUAU_NATIVE_DIR");
    println!("cargo:rerun-if-env-changed=TUA_LUAU_SPIKE_NATIVE");
    // Link the explicitly prepared pinned frontend. Cargo does not download
    // or compile Luau.
    let directory = std::env::var_os("TUA_LUAU_NATIVE_DIR")
        .filter(|path| !path.is_empty())
        .or_else(|| std::env::var_os("TUA_LUAU_SPIKE_NATIVE").filter(|path| !path.is_empty()))
        .map(std::path::PathBuf::from)
        .expect(
            "prepare the pinned Luau libraries with make luau-native and set TUA_LUAU_NATIVE_DIR",
        );
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS");
    let archive_names = [
        "tua_luau_spike",
        "Luau.Analysis",
        "Luau.Ast",
        "Luau.Config",
        "Luau.Compiler",
        "Luau.VM",
        "Luau.Common",
    ];
    // Apple linkers may choose a colocated dylib even when Rust requests a
    // static library. The development tool must not gain an undeclared
    // adapter runtime dependency. The qualified builder supplies a separate
    // static-only directory.
    for name in archive_names {
        let file = if target_os == "windows" {
            format!("{name}.lib")
        } else {
            format!("lib{name}.a")
        };
        let path = directory.join(file);
        assert!(
            path.is_file(),
            "missing pinned native archive: {}",
            path.display()
        );
        println!("cargo:rerun-if-changed={}", path.display());
        for suffix in ["dylib", "so", "dll"] {
            for basename in [format!("lib{name}.{suffix}"), format!("{name}.{suffix}")] {
                assert!(
                    !directory.join(&basename).exists(),
                    "native archive directory must contain static libraries only; found {basename}",
                );
            }
        }
    }
    println!("cargo:rustc-link-search=native={}", directory.display());
    println!("cargo:rustc-link-lib=static=tua_luau_spike");
    for library in ["Analysis", "Ast", "Config", "Compiler", "VM", "Common"] {
        println!("cargo:rustc-link-lib=static=Luau.{library}");
    }
    match target_os.as_str() {
        "macos" => println!("cargo:rustc-link-lib=dylib=c++"),
        "linux" => println!("cargo:rustc-link-lib=dylib=stdc++"),
        // MSVC archives carry the C++/CRT default-library directives from
        // the same CMake toolchain.
        "windows" => {}
        _ => panic!("Luau native linker not qualified on this host"),
    }
}
