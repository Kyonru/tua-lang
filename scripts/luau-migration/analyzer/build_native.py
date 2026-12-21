#!/usr/bin/env python3
"""Build the pinned Luau frontend from verified offline archives."""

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
from prepare_union_result_cache import prepare_union_result_cache  # noqa: E402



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
    parser.add_argument("--native-out", type=Path, required=True, help="Build static archives in this directory")
    parser.add_argument("--native-work", type=Path, help="Separate native CMake build directory")
    parser.add_argument("--with-probes", action="store_true",
                        help="Also build the shared adapter and worker for qualification")
    args = parser.parse_args()
    deps = args.deps.resolve()
    if platform.system() not in {"Darwin", "Linux", "Windows"}:
        raise SystemExit("Unsupported native host")
    luau = source(deps, PINS["luau"], "luau")
    lsp = source(deps, PINS["luau_lsp"], "luau-lsp")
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
    prepare_union_result_cache(readonly, context)
    options = [
        "-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_POLICY_VERSION_MINIMUM=3.10",
        f"-DTUA_PINNED_LUAU={luau}", f"-DTUA_CONTEXT_DIR={context}", f"-DTUA_READONLY_DIR={readonly}",
        f"-DTUA_JSON_INCLUDE={lsp / 'extern/json/include'}", f"-DTUA_OUTPUT_DIR={output}",
    ]
    if platform.system() == "Darwin":
        options.append(f"-DCMAKE_OSX_ARCHITECTURES={platform.machine()}")
    run("cmake", "-S", str(HERE / "native"), "-B", str(work), "-G", "Ninja", *options)
    targets = ["tua_luau_spike"]
    if args.with_probes:
        targets.extend(("tua_luau_shared", "tua-luau-worker"))
    run("cmake", "--build", str(work), "--target", *targets, "-j", str(args.jobs))
    print(f"Native static library directory (TUA_LUAU_NATIVE_DIR): {output / 'static'}")
    if args.with_probes:
        print(f"Native shared adapter/worker directory: {output}")
    for path in sorted(output.rglob("*")):
        probe_output = args.with_probes and (
            path.suffix in {".dylib", ".so", ".dll", ".exe"} or path.name == "tua-luau-worker"
        )
        if path.is_file() and (path.parent == output / "static" or probe_output):
            print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}")


if __name__ == "__main__":
    main()
