#!/usr/bin/env python3
"""Build the Dialogue host definition from its standard Luau declarations."""
import argparse
import hashlib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[4]
SOURCE = ROOT / "vendor/runtime/tuadialogue/contract.tua"
OUTPUT = ROOT / "vendor/runtime/tuadialogue.contract.d.luau"

# The static runtime shape declares extension slots for the native context,
# event and action hooks. The hooks supply the source-specific type relations.
RUNTIME_DECLARATIONS = '''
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
  ["read"]: unknown,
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



def generate():
    authored = SOURCE.read_bytes()
    digest = hashlib.sha256(authored).hexdigest()
    header = f"-- Trusted Dialogue runtime contract; source SHA-256: {digest}\n"
    return header + authored.decode("utf-8") + RUNTIME_DECLARATIONS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    definition = generate().encode("utf-8")
    if args.check:
        if OUTPUT.read_bytes() != definition:
            raise SystemExit("Trusted Dialogue contract drift. Regenerate the definition.")
    else:
        OUTPUT.write_bytes(definition)


if __name__ == "__main__":
    main()
