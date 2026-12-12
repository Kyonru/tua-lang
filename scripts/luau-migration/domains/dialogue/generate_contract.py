#!/usr/bin/env python3
"""Render the trusted legacy runtime declaration using the pinned offline converter.

The input is the bundled immutable compiler contract, never game source. This
script is a build-time drift tool, not part of the adopted analyzer.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LEGACY = ROOT / "vendor/runtime/tuadialogue/contract.tua"
OUTPUT = ROOT / "vendor/runtime/tuadialogue.contract.d.luau"


def generate(converter):
    result = subprocess.run([str(converter.resolve())], input=str(LEGACY) + "\n",
                            capture_output=True, text=True, check=True)
    converted = json.loads(result.stdout)
    assert not converted["diagnostics"]
    assert {item["name"] for item in converted["manual"]} == {"reveal", "new"}
    source = converted["candidate"]
    aliases = set(re.findall(r"^type ([A-Za-z]+) = ", source, re.M))
    # Remove stand-alone declaration bodies and convert their contracts below.
    source = re.sub(r"^local function (?:actionHandle|speechProfile|reveal|start|new)\b.*?^end\n",
                    "", source, flags=re.M | re.S)
    assert "local function" not in source
    source = source.replace("return { new = new }\n", "")
    source = source.replace("type ActionHandleOptions = { cancel?: () -> nil }",
                            "type ActionHandleOptions = { cancel: (() -> ())? }")
    source = source.replace("self: any", "self: ActionHandle")
    source = source.replace("{ [string]: any }", "{ [string]: unknown }")
    source = source.replace("kind: (nil)?", "kind: nil")
    # A player reads selected expression metadata and captures a copy.
    # Optional missing animations must not make an inferred named record
    # invariant with the renderer input type.
    source = source.replace("type Expression = { portrait: string, animation: (string)? }",
                            "type Expression = { read portrait: string, read animation: (string)? }")
    source = source.replace("events: ({ Event })?", "events: ({ DocumentEvent })?", 1)
    # A named imported expression map remains an exact finite value. The
    # native readonly indexer relation borrows it covariantly; the checked
    # document validator still proves selected expression membership.
    source = source.replace("expressions: ({ [string]: Expression })?",
                            "expressions: (Readonly<{ [string]: Expression }>)?")
    # Base legacy snapshots retain string events. The native registry
    # specializes both returned notifications and presentation records.
    source = source.replace("actions: ({ kind: \"actions\" })?",
                            "actions: ({ read kind: \"actions\" })?")
    source = source.replace("events: ({ kind: \"events\" })?",
                            "events: ({ read kind: \"events\" })?")
    source = source.replace("context: ({ kind: \"context\" })?",
                            "context: ({ read kind: \"context\" })?")
    # Document/player construction only reads the input; actual projected
    # registry TypeIds and nonoptional fields remain assignable.
    source = re.sub(r"^type Document = \{ (.*) \}$",
        lambda match: "type Document = { " + re.sub(r"(^|, )([a-zA-Z]+):", r"\1read \2:", match[1]) + " }",
        source, flags=re.M)

    # Runtime copies these borrowed inputs; they are not mutable aliases to
    # caller-owned records. Deep readonly views preserve optional members,
    # source-specific map values, and contextual callback signatures.
    for alias in ("Node", "ActionNode", "Document", "Options", "HistoryOptions", "TemplateResult",
                  "RevealNode", "RevealInput", "RevealOptions", "ActionHandleOptions"):
        source, count = re.subn(
            rf"^type {alias} = (.*?)(?=\n(?:type |-- |$))",
            lambda match: f"type {alias} = Readonly<{match[1]}>",
            source, count=1, flags=re.M | re.S)
        assert count == 1, alias

    aliases.update({"AnyEvent", "TypedEvent", "DocumentEvent", "Player", "Reveal", "Runtime", "ContextDefinition",
                    "EventsDefinition", "ActionsDefinition"})
    # Prefix type names outside string singleton literals to avoid any
    # collision with other generated host contracts (Event, Node, Options).
    pattern = re.compile(r'"(?:\\.|[^"\\])*"|\b[A-Za-z][A-Za-z0-9]*\b')
    source = pattern.sub(lambda match: "Dialogue" + match[0] if match[0] in aliases else match[0], source)
    source = re.sub(r"^type ", "export type ", source, flags=re.M)
    source += '''
-- Authored registry event contracts are specialized by the native hook.
-- Their generated documents still share the ordinary runtime data shape.
export type DialogueTypedEvent = {
  kind: string,
  id: string,
  source: DialogueEventSource?,
  anchor: "shown" | "revealed",
  delay: number,
  name: string,
  payload: { [string]: unknown },
}
export type DialogueAnyEvent = DialogueEvent | DialogueTypedEvent
-- The ordinary document input does not choose between two nested record
-- alternatives before its authored literal fields are checked. The native
-- registry validator proves the exact kind/name and payload relationship.
export type DialogueDocumentEvent = {
  read kind: string?,
  read id: string?,
  read source: DialogueEventSource?,
  read anchor: "shown" | "revealed",
  read delay: number,
  read name: string,
  read payload: string | Readonly<{ [string]: unknown }>,
}
export type DialogueReveal = {
  present: (self: DialogueReveal, snapshot: DialogueRevealInput) -> boolean,
  update: (self: DialogueReveal, dt: number) -> DialogueRevealView,
  finish: (self: DialogueReveal) -> DialogueRevealView,
  clear: (self: DialogueReveal) -> (),
  snapshot: (self: DialogueReveal) -> DialogueRevealView,
  clusters: (self: DialogueReveal) -> { DialogueGrapheme },
}
export type DialoguePlayer = {
  start: (self: DialoguePlayer, entry: string?) -> (),
  history: (self: DialoguePlayer) -> DialogueHistory,
  clearHistory: (self: DialoguePlayer) -> (),
  redactHistory: (self: DialoguePlayer, id: number) -> boolean,
  checkpoint: (self: DialoguePlayer) -> DialogueCheckpoint,
  restore: (self: DialoguePlayer, checkpoint: DialogueCheckpoint) -> (),
  suspend: (self: DialoguePlayer) -> boolean,
  resume: (self: DialoguePlayer) -> boolean,
  runAction: (self: DialoguePlayer) -> boolean,
  setLocale: (self: DialoguePlayer, locale: string) -> boolean,
  update: (self: DialoguePlayer, dt: number, revealed: boolean) -> { DialogueFiredEvent },
  advance: (self: DialoguePlayer) -> boolean,
  choose: (self: DialoguePlayer, id: string) -> boolean,
  cancel: (self: DialoguePlayer) -> boolean,
  snapshot: (self: DialoguePlayer) -> DialogueSnapshot,
  dispose: (self: DialoguePlayer) -> (),
}
-- These relational factory slots are validated from actual checked Save
-- schema and registry TypeIds by the native domain. No any fallback.
export type DialogueContextDefinition = {
  read kind: "context",
  read facts: unknown,
  read locals: unknown,
  new: (source: DialogueDocument, facts: unknown, options: DialogueOptions?) -> DialoguePlayer,
}
export type DialogueEventsDefinition = {
  read kind: "events",
  read payloads: unknown,
  read read: unknown,
  new: (source: DialogueDocument, options: DialogueOptions?) -> DialoguePlayer,
}
export type DialogueActionsDefinition = {
  read kind: "actions",
  read payloads: unknown,
  read effects: unknown,
  new: (source: DialogueDocument, options: DialogueOptions?) -> DialoguePlayer,
}
export type DialogueRuntime = {
  new: (source: DialogueDocument, options: DialogueOptions?) -> DialoguePlayer,
  reveal: (options: DialogueRevealOptions?) -> DialogueReveal,
  speechProfile: (profile: Readonly<DialogueSpeechProfile>) -> DialogueSpeechProfile,
  actionHandle: (options: DialogueActionHandleOptions?) -> DialogueActionHandle,
  context: (schemas: unknown) -> DialogueContextDefinition,
  events: (shapes: unknown) -> DialogueEventsDefinition,
  actions: (specs: unknown) -> DialogueActionsDefinition,
  schemaVersion: number,
}
declare Dialogue: DialogueRuntime
'''
    # The public field name 'read' is a contextual keyword in Luau's
    # declaration grammar; bracket literal syntax is unambiguous.
    source = source.replace("read read: unknown", '["read"]: unknown')
    header = "-- Trusted Dialogue runtime contract; source SHA-256: " + hashlib.sha256(LEGACY.read_bytes()).hexdigest() + "\n"
    return header + source


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--converter", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    source = generate(args.converter)
    if args.check:
        assert OUTPUT.read_text() == source, "trusted Dialogue contract drift"
    else:
        OUTPUT.write_text(source)


if __name__ == "__main__":
    main()
