#!/usr/bin/env python3
"""Build the pinned M1 controls or M2 native adapter from verified offline archives."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import sys
import subprocess
import tarfile


HERE = Path(__file__).resolve().parent
PINS = json.loads((HERE / "pins.json").read_text())
sys.path.insert(0, str(HERE / "native"))
from prepare_context import prepare  # noqa: E402
from prepare_assignment_packs import prepare_assignment_packs  # noqa: E402
from prepare_checked_import_interface import prepare_checked_import_interface  # noqa: E402
from prepare_dataflow_observer import prepare_dataflow_observer  # noqa: E402
from prepare_ordered import prepare_ordered  # noqa: E402
from prepare_required_operands import prepare_required_operands  # noqa: E402
from prepare_retained_context import prepare_retained_context  # noqa: E402
from prepare_contextual_assignment import prepare_contextual_assignment  # noqa: E402
from prepare_contextual_declaration import prepare_contextual_declaration  # noqa: E402
from prepare_contextual_record_callbacks import prepare_contextual_record_callbacks  # noqa: E402
from prepare_late_generic_bounds import prepare_late_generic_bounds  # noqa: E402
from prepare_literal_index_recovery import prepare_literal_index_recovery  # noqa: E402
from prepare_readonly import prepare_readonly  # noqa: E402
from prepare_sequence_literal_context import prepare_sequence_literal_context  # noqa: E402
from prepare_single_binding_iteration import prepare_single_binding_iteration  # noqa: E402
from prepare_structural_diagnostic_fields import prepare_structural_diagnostic_fields  # noqa: E402
from prepare_table_type_recovery import prepare_table_type_recovery  # noqa: E402



def prepare_native_context(luau, work, *, preserve_alias_origins=False):
    # Retain the independently qualified M1 contextual source as an input.
    # Separate final materialization is stable across repeated invocations.
    base = prepare(luau, work / "context-base")
    ordered = prepare_ordered(base, work / "context-ordered")
    required = prepare_required_operands(ordered, work / "context-required")
    retained = prepare_retained_context(required, work / "context-retained")
    assignment = prepare_contextual_assignment(retained, work / "context-assignment")
    context = prepare_contextual_declaration(
        assignment, work / "context", preserve_alias_origins=preserve_alias_origins,
    )
    return prepare_late_generic_bounds(luau, context)


def run(*args):
    subprocess.run(args, check=True)


def source(root, pin, name):
    archive = root / pin["archive"]
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if digest != pin["sha256"]:
        raise ValueError(f"Unexpected archive digest for {archive}: {digest}")
    extracted = root / f"{name}-{pin['revision']}"
    if not extracted.exists():
        with tarfile.open(archive) as tar:
            tar.extractall(root, filter="data")
    # Existing extractions may be reused, but not silently patched. The
    # archive itself is the authority for every regular source file.
    with tarfile.open(archive) as tar:
        for member in tar:
            if member.isfile():
                path = root / member.name
                with tar.extractfile(member) as expected:
                    if not path.is_file() or path.read_bytes() != expected.read():
                        raise ValueError(f"Pinned source differs from archive: {path}")
    if not (extracted / "CMakeLists.txt").is_file():
        raise ValueError(f"Missing pinned source: {extracted}")
    return extracted


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path, help="Directory with the pinned archives")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--adapter-out", type=Path, help="Separate output directory for an M1 adapter comparison")
    parser.add_argument("--native-out", type=Path,
                        help="Build M2 native CMake archives/shared adapter/worker in this separate directory")
    parser.add_argument("--native-work", type=Path, help="Separate M2 CMake build directory")
    args = parser.parse_args()
    deps = args.deps.resolve()
    if platform.system() not in {"Darwin", "Linux", "Windows"}:
        raise SystemExit("Unsupported native host")
    luau = source(deps, PINS["luau"], "luau")
    lsp = source(deps, PINS["luau_lsp"], "luau-lsp")
    if args.native_out:
        output = args.native_out.resolve()
        work = args.native_work.resolve() if args.native_work else deps / "native-build"
        output.mkdir(parents=True, exist_ok=True)
        context = prepare_native_context(luau, work, preserve_alias_origins=True)
        prepare_sequence_literal_context(luau, context)
        iteration = work / "checker-iteration"
        prepare_single_binding_iteration(luau, iteration)
        assignments = work / "checker-assignment-packs"
        prepare_assignment_packs(iteration, assignments)
        index_recovery = work / "checker-literal-index-recovery"
        prepare_literal_index_recovery(luau, assignments, index_recovery)
        prepare_structural_diagnostic_fields(luau, index_recovery, context)
        observed = work / "dataflow-observer"
        prepare_dataflow_observer(luau, observed)
        prepare_checked_import_interface(luau, observed, context)
        prepare_table_type_recovery(luau, context)
        readonly = prepare_readonly(luau, context, work / "context-readonly")
        prepare_contextual_record_callbacks(readonly, context)
        options = [
            "-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_POLICY_VERSION_MINIMUM=3.10",
            f"-DTUA_PINNED_LUAU={luau}", f"-DTUA_CONTEXT_DIR={context}", f"-DTUA_READONLY_DIR={readonly}",
            f"-DTUA_JSON_INCLUDE={lsp / 'extern/json/include'}", f"-DTUA_OUTPUT_DIR={output}",
        ]
        if platform.system() == "Darwin":
            options.append(f"-DCMAKE_OSX_ARCHITECTURES={platform.machine()}")
        run("cmake", "-S", str(HERE / "native"), "-B", str(work), "-G", "Ninja", *options)
        run("cmake", "--build", str(work), "--target", "tua_luau_spike",
            "tua_luau_shared", "tua-luau-worker", "-j", str(args.jobs))
        print(f"Native static library directory (TUA_LUAU_SPIKE_NATIVE): {output / 'static'}")
        print(f"Native shared adapter/worker directory: {output}")
        for path in sorted(output.rglob("*")):
            if path.is_file() and (path.parent == output / "static" or path.suffix in {".dylib", ".so", ".dll", ".exe"} or path.name == "tua-luau-worker"):
                print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}")
        return

    if platform.system() == "Windows":
        raise SystemExit("Use --native-out for the Windows CMake toolchain; M1 controls were macOS/Linux only")
    link = lsp / "luau"
    if link.is_dir() and not link.is_symlink():
        # GitHub's tar archive contains an empty gitlink directory.
        link.rmdir()
    if not link.is_symlink():
        link.symlink_to(luau, target_is_directory=True)
    if link.resolve() != luau:
        raise ValueError("Pinned luau-lsp submodule link points to a different revision")

    build = deps / "build"
    options = [
        "-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_POLICY_VERSION_MINIMUM=3.10",
        "-DCMAKE_POSITION_INDEPENDENT_CODE=ON",
        "-DLUAU_BUILD_TESTS=OFF", "-DLUAU_BUILD_CLI=ON",
        "-DLSP_WERROR=OFF", "-DLSP_BUILD_WITH_SENTRY=OFF",
    ]
    if platform.system() == "Darwin":
        options.append(f"-DCMAKE_OSX_ARCHITECTURES={platform.machine()}")
    run("cmake", "-S", str(lsp), "-B", str(build), "-G", "Ninja", *options)
    run("cmake", "--build", str(build), "--target", "Luau.LanguageServer.CLI",
        "Luau.Analyze.CLI", "Luau.Repl.CLI", "Luau.Compile.CLI", "-j", str(args.jobs))

    adapter = args.adapter_out.resolve() if args.adapter_out else deps / "adapter-build"
    adapter.mkdir(parents=True, exist_ok=True)
    includes = [f"-I{luau / name / 'include'}" for name in ("Ast", "Common", "Analysis", "Compiler", "Config", "VM")]
    libraries = [str(build / "luau" / f"libLuau.{name}.a")
                 for name in ("Analysis", "Ast", "Config", "Compiler", "VM", "Common")]
    context = prepare_native_context(luau, adapter)
    flags = ["c++", "-std=c++17", "-O2", "-fPIC", "-frtti",
             f"-I{context / 'Analysis/include'}", *includes,
             "-isystem", str(lsp / "extern/json/include")]
    obj = adapter / "adapter.o"
    solver = adapter / "ConstraintSolver.o"
    operations = adapter / "native_operations.o"
    run(*flags, "-O3", "-DNDEBUG", "-c", str(context / "Analysis/src/ConstraintSolver.cpp"), "-o", str(solver))
    run(*flags, "-c", str(HERE / "adapter.cpp"), "-o", str(obj))
    run(*flags, "-DTUA_LUAU_OPERATIONS_LIBRARY", "-c",
        str(HERE.parent / "lowering/native_operations.cpp"), "-o", str(operations))
    # Keep the unmodified original upstream Analysis archive as M1's
    # regression control; the isolated adapter replacement is linked first.
    archive = adapter / "libtua_luau_spike.a"
    archive.unlink(missing_ok=True)
    run("ar", "rcs", str(archive), str(obj), str(solver), str(operations))
    from shutil import copyfile
    copyfile(archive, build / "luau/libtua_luau_spike.a")
    if platform.system() == "Darwin":
        shared_flag, shared_name = "-dynamiclib", "libtua_luau_spike.dylib"
    else:
        shared_flag, shared_name = "-shared", "libtua_luau_spike.so"
    run("c++", shared_flag, str(obj), str(solver), str(operations), *libraries, "-o", str(adapter / shared_name))
    run(*flags, "-DTUA_LUAU_SPIKE_WORKER", str(HERE / "adapter.cpp"), str(solver), str(operations), *libraries,
        "-o", str(adapter / "tua-luau-worker"))
    print(f"Native library directory for the optional core feature: {build / 'luau'}")
    for path in (build / "luau-lsp", build / "luau/luau-analyze", build / "luau/luau", adapter / shared_name, adapter / "tua-luau-worker"):
        print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}")


if __name__ == "__main__":
    main()
