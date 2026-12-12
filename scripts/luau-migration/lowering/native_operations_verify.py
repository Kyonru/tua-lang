#!/usr/bin/env python3
"""Verify isolated M3 AST operations with exact pins and three real VMs.

Only the deliberately authored inert fixture programs run in the VMs; the
extractor compiles for legality and returns owned source operations.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "analyzer"))
from build_native import PINS, source  # noqa: E402

# Literal fixture strings preserve exact comment and byte-column controls.
POSITIVE = {
    "types": '''-- café, before a type-only declaration.
export type Value<T = number> = -- type-body note
    T | nil
type Pair<A...> = (A...) -> (A...)
local function pack<A...>(...: A...): A...
    return ...
end
local function two(): (number, number)
    return 3, 4
end
local a: number, b: number = pack(1, 2)
local c: Value<number> = (two() :: number) :: number
local only, absent = two() :: number
assert(a == 1 and b == 2 and c == 3 and only == 3 and absent == nil)
local object = {}
function object:method<T>(input: T): T
    return input
end
assert(object:method("value") == "value")
local sum: number = 0
for i: number = 1, 3 do
    sum += i
end
for _, value: number in ipairs({1, 2, 3}) do
    sum += value
end
assert(sum == 12)
print("types: 12")
''',
    "compound-order": '''local log = {}
local function mark(name, value)
    table.insert(log, name)
    return value
end
local value = 7
local proxy = setmetatable({}, {
    __index = function(_, key)
        assert(key == "value")
        return mark("read", value)
    end,
    __newindex = function(_, key, nextValue)
        assert(key == "value")
        value = mark("write", nextValue)
    end,
})
local root = setmetatable({}, {
    __index = function(_, key)
        assert(key == "proxy")
        return mark("chain", proxy)
    end,
})
local function receiver()
    return mark("receiver", root)
end
local function key()
    return mark("key", "value")
end
receiver().proxy[ -- preserve receiver/key note
    key()
] += -- preserve compound rhs note
    mark("rhs", 3)
assert(value == 10)
assert(table.concat(log, ",") == "receiver,chain,key,read,rhs,write")
receiver().proxy.value *= mark("multiply", 2)
assert(value == 20)
assert(table.concat(log, ",") == "receiver,chain,key,read,rhs,write,receiver,chain,read,multiply,write")
local x = 3
x += 2
x -= 1
x *= 2
x /= 4
x ^= 3
x %= 5
assert(x == 3)
local word = "a"
word ..= "b"
assert(word == "ab")
local function repeated()
    x += 1
    x += 1
end
repeated()
assert(x == 5)
print(table.concat(log, ","))
''',
    "branches": '''local log = {}
local function mark(name, value)
    table.insert(log, name)
    return value
end
local a = if mark("a", false) then mark("bad", 1)
    elseif mark("b", true) then -- branch note
        if mark("nested", true) then false else mark("bad", 9)
    elseif mark("bad", true) then 2
    else 3
assert(a == false)
local function values()
    return 5, 6
end
local b, absent = if mark("c", true) then values() else nil
assert(b == 5 and absent == nil)
assert((if mark("d", false) then 1 else nil) == nil)
assert(table.concat(log, ",") == "a,b,nested,c,d")
print(table.concat(log, ","))
''',
    "continue": '''local sum = 0
local i = 0
while i < 5 do
    i += 1
    if i == 2 then continue end
    if i == 4 then break end
    sum += i
end
assert(sum == 4)
for j = 1, 4 do
    for k = 1, 4 do
        if k == 1 then continue end
        if k == 3 then break end
        sum += j * k
    end
    if j == 2 then continue end
    if j == 3 then break end
    sum += j
end
assert(sum == 17)
for _, value in ipairs({1, 2, 3, 4}) do
    if value == 2 then continue end
    if value == 4 then break end
    sum += value
end
assert(sum == 21)
local function outer()
    for n = 1, 3 do
        if n < 3 then continue end
        return n
    end
    return 0
end
assert(outer() == 3)
local n = 0
repeat
    n += 1
    if n < 3 then continue end
    sum += n
until n == 3
assert(sum == 24)
print("continue: 24")
''',
    "repeat-bindings": '''local i = 0
local refs = {}
repeat
    local a: number, b = i + 1, i + 2
    local ready
    local function check(limit: number): boolean
        if limit == 0 then
            return ready and a > 4
        end
        return check(limit - 1)
    end
    i += 1
    ready = true
    refs[i] = function()
        return a, b
    end
    a += 1
    if i % 2 == 0 then
        continue
    end
    local a = 5 -- distinct shadow identity
    assert(a == 5)
until check(1) and b >= 5
assert(i == 4)
for index, f in ipairs(refs) do
    local a, b = f()
    assert(a == index + 1 and b == index + 1)
end
print("repeat captures: 4")
''',
    "interpolation": r'''local log = {}
local function mark(name, value)
    table.insert(log, name)
    return value
end
local function object(name)
    return setmetatable({}, {
        __tostring = function()
            return mark("convert-" .. name, name)
        end,
    })
end
local function tostring()
    error("lexically shadowed tostring must not run")
end
local result = `é {mark("eval-a", object("A"))} % \{ {mark("eval-b", object("B"))} }`
assert(result == "é A % { B }")
assert(table.concat(log, ",") == "eval-a,eval-b,convert-A,convert-B")
local nested = `nested {if true then `inner {false}` else "bad"} nil {nil}`
assert(nested == "nested inner false nil nil")
local escaped = "\u{00e9}\x21\z
    \065"
assert(escaped == "é!A")
local raw = `100% \{ok\}`
assert(raw == "100% {ok}")
print(table.concat(log, ","))
''',
    "numbers": '''assert(0b1010 + 1_000 == 1010)
assert(0x1f == 31)
assert(0x1_000 == 4096)
assert(0.1_5 == 0.15)
assert(-7 // 3 == -3)
assert(7 // -3 == -3)
assert(7 // 3 == 2)
print("numbers passed")
''',
    "unknown-escapes": r'''local unknown = "\q\{text\}"
local spaced = "\z\ "
local unicode = "\é"
local portable = "\\u\\q\010\t\"\'"
assert(unknown == "q{text}")
assert(#spaced == 1 and string.byte(spaced) == 32)
assert(unicode == "é")
assert(portable == string.char(92, 117, 92, 113, 10, 9, 34, 39))
print("escape boundaries passed")
''',
    "raw-line-endings": '''local lone = [=[a\rb]=]
local mixed = [=[a\n\rb]=]
local leading = [=[\ra]=]
local portable = [=[a\r\nb]=]
assert(lone == string.char(97, 13, 98))
assert(mixed == string.char(97, 10, 13, 98))
assert(leading == string.char(13, 97))
assert(portable == "a\\nb")
print("raw string line endings passed")
''',
    "crlf": '''-- café 📌
local name: string = "é"
local count = 1
count += -- retain CRLF note
    2
local output = `{name}:{count}`
assert(output == "é:3")
print(output)
'''.replace("\n", "\r\n"),
}

NEGATIVE = {
    "syntax": ("local x: = 1\n", {"syntax-rejected"}),
    "continue-outside": ("continue\n", {"syntax-rejected", "compiler-rejected"}),
    "repeat-skip-condition-local": (
        "repeat\nif true then continue end\nlocal value = true\nuntil value\n",
        {"compiler-rejected"},
    ),
    "generalized-table": ("for k, v in {1, 2} do print(k, v) end\n", {"target-rejected"}),
    "floor-dynamic": ("local function div(a, b) return a // b end\n", {"target-rejected"}),
    "floor-zero": ("return 1 // 0\n", {"target-rejected"}),
    "floor-overflow": ("return 1e308 // 1e-308\n", {"target-rejected"}),
    "floor-assignment": ("local x = 3\nx //= 2\n", {"target-rejected"}),
    "number-overflow": ("return 1e999\n", {"target-rejected"}),
    "hex-fraction-outside-pin": ("return 0x1.fp3\n", {"syntax-rejected"}),
    "type-function": ("type function test() return types.number end\n", {"target-rejected"}),
    "function-attribute": ("@native local function f() return 1 end\n", {"target-rejected"}),
}


def run(args, data=None, expected=0):
    result = subprocess.run(
        [str(arg) for arg in args], input=data, capture_output=True, timeout=90,
    )
    if expected is not None and result.returncode != expected:
        raise AssertionError(f"{args}: {result.returncode}\n{result.stderr.decode(errors='replace')}")
    return result


def digest(data):
    return hashlib.sha256(data).hexdigest()


def source_position(data, offset):
    assert 0 <= offset <= len(data)
    assert offset == len(data) or data[offset] & 0xC0 != 0x80
    return [data.count(b"\n", 0, offset), offset - (data.rfind(b"\n", 0, offset) + 1)]


def verify_span(data, span, interval):
    start, end = interval
    assert start <= end
    assert span == {"start": source_position(data, start), "end": source_position(data, end)}


def compose(data, plan):
    """Independent consumer: validate every span and retain exact map pieces."""
    output = bytearray()
    segments = []
    cursor = 0

    def add(fragment, interval, kind):
        if not fragment:
            return
        start = len(output)
        output.extend(fragment)
        segments.append({"output": [start, len(output)], "source": interval, "kind": kind})
        if kind == "copy":
            assert fragment == data[interval[0]:interval[1]]

    for operation in plan["operations"]:
        start, end = operation["range"]
        verify_span(data, operation["span"], [start, end])
        assert cursor <= start <= end
        if start == end:
            assert operation["kind"] == "runtime-prelude" and start == 0 and not segments
        add(data[cursor:start], [cursor, start], "copy")
        for piece in operation["segments"]:
            if "copy" in piece:
                a, b = piece["copy"]
                assert start <= a < b <= end
                verify_span(data, piece["span"], [a, b])
                add(data[a:b], [a, b], "copy")
            else:
                interval = piece["anchor"]
                if interval is None:
                    assert operation["kind"] == piece["kind"] == "runtime-prelude"
                    assert piece["span"] is None
                else:
                    a, b = interval
                    assert start <= a <= b <= end
                    verify_span(data, piece["span"], interval)
                add(piece["text"].encode(), interval, piece["kind"])
        cursor = end
    add(data[cursor:], [cursor, len(data)], "copy")
    previous = 0
    for segment in segments:
        start, end = segment["output"]
        assert start == previous < end
        previous = end
    assert previous == len(output)
    return bytes(output), segments


def assert_copied(data, output, segments, token):
    """Assert each distinct occurrence has an actual copied mapping."""
    cursor = 0
    while True:
        start = data.find(token, cursor)
        if start == -1:
            break
        end = start + len(token)
        matching = [
            segment for segment in segments
            if segment["kind"] == "copy" and segment["source"][0] <= start
            and end <= segment["source"][1]
        ]
        assert matching, (token, start)
        for segment in matching:
            delta = start - segment["source"][0]
            emitted = segment["output"][0] + delta
            assert output[emitted:emitted + len(token)] == token
        cursor = end
    assert cursor > 0


def verify_runtime_frames(executable, vm_paths, out):
    # Known authored line, deliberately expanded by a nested continue and
    # compound receiver recipe. A line-only VM frame cannot identify every
    # expression on its line; prove the precise copied segment containing
    # the failing expression, and retain other candidate anchors.
    data = b"""local target = { value = 1 }
while true do
    if false then continue end
    target.value +=
        error("mapped runtime frame")
    break
end
"""
    authored_line = 4  # Zero-based.
    plan = json.loads(run([executable], data).stdout)
    assert plan["status"] == "checked"
    emitted, mapping = compose(data, plan)
    original = out / "runtime-frame.luau"
    lowered = out / "runtime-frame.lua"
    original.write_bytes(data)
    lowered.write_bytes(emitted)
    evidence = {}
    for name, vm in vm_paths.items():
        path = original if name == "luau" else lowered
        result = run([vm, path], expected=None)
        assert result.returncode != 0
        trace = result.stderr + result.stdout
        (out / f"runtime-frame.{name}.trace").write_bytes(trace)
        match = re.search(rb":(\d+):[^\n]*mapped runtime frame", trace)
        assert match, (name, trace)
        line = int(match.group(1)) - 1
        if name == "luau":
            assert line == authored_line
            evidence[name] = {"runtimeLine": line}
            continue
        start = sum(len(value) for value in emitted.splitlines(keepends=True)[:line])
        end = emitted.find(b"\n", start)
        if end == -1:
            end = len(emitted)
        candidates = []
        for segment in mapping:
            a, b = segment["output"]
            if a >= end or b <= start or segment["source"] is None:
                continue
            original_a, original_b = segment["source"]
            if segment["kind"] == "copy":
                original_a += max(a, start) - a
                original_b = segment["source"][0] + min(b, end) - a
            candidates.append({"kind": segment["kind"], "source": [original_a, original_b]})
        assert any(
            candidate["kind"] == "copy"
            and source_position(data, candidate["source"][0])[0] == authored_line
            and b'error("mapped runtime frame")' in data[slice(*candidate["source"])]
            for candidate in candidates
        ), (name, candidates)
        assert line != authored_line  # This is not accidental line retention.
        evidence[name] = {"runtimeLine": line, "authoredLine": authored_line, "candidates": candidates}
    (out / "runtime-frame.map.json").write_text(json.dumps(mapping, indent=2) + "\n")
    print("PASS runtime frame: expanded Lua line maps to known authored copied interval", flush=True)
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--lua51", required=True, type=Path)
    parser.add_argument("--luac51", required=True, type=Path)
    parser.add_argument("--luajit", required=True, type=Path)
    args = parser.parse_args()
    deps = args.deps.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    luau = source(deps, PINS["luau"], "luau")
    lsp = source(deps, PINS["luau_lsp"], "luau-lsp")
    library = deps / "build/luau"
    executable = out / "native-operations"
    compile_flags = [
        "c++", "-std=c++17", "-O2", "-Wall", "-Wextra", "-Werror",
        "-Wno-unused-parameter", *[
            flag for component in ("Ast", "Common", "Compiler")
            for flag in ("-isystem", luau / component / "include")
        ], "-isystem", lsp / "extern/json/include",
    ]
    run([
        *compile_flags, HERE / "native_operations.cpp",
        *[library / f"libLuau.{component}.a" for component in ("Compiler", "Ast", "Common")],
        "-o", executable,
    ])
    # The production translation unit has no main and exports the same
    # owned-string function in the native library/worker CMake targets.
    operation_object = out / "native_operations.o"
    run([
        *compile_flags, "-fPIC", "-DTUA_LUAU_OPERATIONS_LIBRARY", "-c",
        HERE / "native_operations.cpp", "-o", operation_object,
    ])
    vm_paths = {"luau": library / "luau", "lua51": args.lua51.resolve(), "luajit": args.luajit.resolve()}
    report = {
        "pins": PINS,
        "extractorSourceSha256": digest((HERE / "native_operations.cpp").read_bytes()),
        "harnessSourceSha256": digest(Path(__file__).read_bytes()),
        "extractorSha256": digest(executable.read_bytes()),
        "libraryObjectSha256": digest(operation_object.read_bytes()),
        "vmArtifacts": {name: digest(path.read_bytes()) for name, path in vm_paths.items()},
        "libraryArtifacts": {
            name: digest((library / f"libLuau.{name}.a").read_bytes())
            for name in ("Compiler", "Ast", "Common")
        },
        "positive": {},
        "negative": {},
    }
    positives = {
        **{name: (HERE / "fixtures" / f"{name}.luau").read_bytes()
           for name in ("conformance", "multiple_branches", "provenance", "comments")},
        **{name: text.encode() for name, text in POSITIVE.items()},
    }
    for name, data in positives.items():
        native = run([executable], data).stdout
        assert run([executable], data).stdout == native
        plan = json.loads(native)
        assert plan["version"] == 1 and plan["status"] == "checked", (name, plan)
        assert not plan["diagnostics"]
        for req in plan["requirements"]:
            verify_span(data, req["span"], req["range"])
            assert req["kind"] in {"generic-for-iterator", "standard-runtime-helper"}
            if req["kind"] == "standard-runtime-helper":
                assert req["helper"] in {"tostring", "math.floor"}
            else:
                assert "helper" not in req
        emitted, mapping = compose(data, plan)
        original = out / f"{name}.luau"
        lowered = out / f"{name}.lua"
        original.write_bytes(data)
        lowered.write_bytes(emitted)
        (out / f"{name}.plan.json").write_bytes(native)
        (out / f"{name}.map.json").write_text(json.dumps(mapping, indent=2) + "\n")
        run([args.luac51.resolve(), "-p", lowered])
        traces = {}
        for vm_name, vm in vm_paths.items():
            result = run([vm, original if vm_name == "luau" else lowered])
            traces[vm_name] = result.stdout
            assert not result.stderr
            (out / f"{name}.{vm_name}.trace").write_bytes(result.stdout)
        assert len(set(traces.values())) == 1, (name, traces)
        report["positive"][name] = {
            "sourceSha256": digest(data), "outputSha256": digest(emitted),
            "planSha256": digest(native), "traceSha256": digest(traces["luau"]),
            "operations": len(plan["operations"]), "mapSegments": len(mapping),
            "requirements": [req["kind"] for req in plan["requirements"]],
            "trace": traces["luau"].decode(),
        }
        if name == "compound-order":
            for token in (b"key()", b'mark("rhs", 3)',
                          b"-- preserve receiver/key note", b"-- preserve compound rhs note"):
                assert_copied(data, emitted, mapping, token)
            starts = [segment["source"][0] for segment in mapping
                      if segment["kind"] == "copy" and data[slice(*segment["source"])] == b"x"]
            repeated = [data.index(b"x += 1"), data.rindex(b"x += 1")]
            assert all(starts.count(start) == 2 for start in repeated)
        if name == "branches":
            assert_copied(data, emitted, mapping, b"-- branch note")
        if name == "types":
            assert_copied(data, emitted, mapping, b"-- type-body note")
        if name == "crlf":
            assert_copied(data, emitted, mapping, b"-- caf\xc3\xa9")
            assert_copied(data, emitted, mapping, b"-- retain CRLF note")
        if name == "comments":
            assert_copied(data, emitted, mapping, b"-- Comment on erased syntax.")
            assert_copied(data, emitted, mapping, b"-- Comment in retained compound assignment.")
        if name == "unknown-escapes":
            assert_copied(data, emitted, mapping, rb'"\\u\\q\010\t\"\'"')
            assert sum(op["kind"] == "string-escape" for op in plan["operations"]) == 3
        if name == "raw-line-endings":
            assert_copied(data, emitted, mapping, b"[=[a\r\nb]=]")
            assert sum(op["kind"] == "string-escape" for op in plan["operations"]) == 3
        print(f"PASS {name}: {len(plan['operations'])} source operations, all three VMs", flush=True)

    for name, (text, expected) in NEGATIVE.items():
        data = text.encode()
        native = run([executable], data).stdout
        plan = json.loads(native)
        assert plan["status"] in expected, (name, plan)
        assert not plan["operations"] and not plan["requirements"] and plan["diagnostics"]
        (out / f"{name}.rejected.json").write_bytes(native)
        report["negative"][name] = {
            "status": plan["status"], "diagnostics": plan["diagnostics"],
            "planSha256": digest(native),
        }
        print(f"PASS {name}: {plan['status']}", flush=True)

    report["runtimeFrames"] = verify_runtime_frames(executable, vm_paths, out)
    (out / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(f"Report SHA-256: {digest((out / 'report.json').read_bytes())}")


if __name__ == "__main__":
    main()
