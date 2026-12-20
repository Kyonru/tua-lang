-- Trusted Dialogue runtime contract; source SHA-256: d8c16c7607ab703f84f529ce2e7f60a5509c01a4b870cd26d29753ad8d98de58
export type DialogueRichRun = {
  firstCluster: number,
  lastCluster: number,
  emphasis: boolean,
  font: string?,
  startByte: number?,
  endByte: number?,
  styles: { string },
  rate: number?,
  pronunciation: string?,
}
export type DialogueRichOrigin = {
  startByte: number,
  endByte: number,
  templateStartByte: number,
  templateEndByte: number,
  argument: string?,
}
export type DialogueRichPresentation = {
  text: string,
  runs: { DialogueRichRun },
  pauses: { { afterCluster: number, seconds: number } },
  origins: { DialogueRichOrigin },
  resolvedLocale: string?,
  variant: string?,
}
-- Compiler-visible declaration; runtime implementation lives in tuadialogue.lua.
export type DialogueInstruction = {
  op: "value"
    | "nil"
    | "path"
    | "not"
    | "and"
    | "or"
    | "=="
    | "!="
    | "~="
    | "<"
    | "<="
    | ">"
    | ">=",
  value: (string | number | boolean)?,
  path: string?,
}
export type DialogueCondition = { DialogueInstruction }
export type DialogueOption = {
  font: string?,
  richText: string?,
  richReason: string?,
  id: string,
  text: string,
  target: string,
  visible: DialogueCondition?,
  enabled: DialogueCondition?,
  reason: string?,
  reasonId: string?,
}
export type DialogueChoiceView = {
  font: string?,
  presentation: DialogueRichPresentation?,
  reasonPresentation: DialogueRichPresentation?,
  id: string,
  text: string,
  target: string,
  enabled: boolean?,
  reason: string?,
  reasonId: string?,
}
export type DialogueEventSource = { line: number, column: number }
export type DialogueEvent = {
  kind: nil,
  id: string?,
  source: DialogueEventSource?,
  anchor: "shown" | "revealed",
  delay: number,
  name: string,
  payload: string,
}
export type DialogueFiredEvent = {
  kind: nil,
  eventId: string?,
  documentId: string?,
  source: DialogueEventSource?,
  name: string,
  payload: string,
  generation: number,
  visit: number,
  nodeId: string,
}
export type DialogueActionEffect = "presentation" | "consequential"
export type DialogueActionHandleStatus = "pending" | "resolved" | "rejected" | "cancelled"
export type DialogueActionHandle = {
  resolve: (self: DialogueActionHandle, result: boolean) -> boolean,
  reject: (self: DialogueActionHandle, message: string) -> boolean,
  cancel: (self: DialogueActionHandle) -> boolean,
  snapshot: (
    self: DialogueActionHandle
  ) -> { status: DialogueActionHandleStatus, cancellationError: string? },
}
export type DialogueActionHandleOptions = Readonly<{ cancel: (() -> ())? }>
export type DialogueActionRequest = {
  status: "ready" | DialogueActionHandleStatus,
  actionId: string,
  name: string,
  effect: DialogueActionEffect,
  documentId: string,
  nodeId: string,
  generation: number,
  visit: number,
  source: DialogueEventSource?,
}
export type DialogueActionNode =
  Readonly<{ kind: "action", name: string, id: string, payload: { [string]: unknown }, success: string, failure: string, source: DialogueEventSource? }>
export type DialogueSpeechProfile = {
  sampleSet: string,
  pitchMin: number,
  pitchMax: number,
  variation: number,
  gain: number,
  minCueInterval: number,
  cadence: "character" | "word",
}
export type DialogueVoice = {
  cue: string,
  sourceLocale: string,
  fallback: "silent" | "source",
  mixSpeech: boolean?,
}
export type DialogueVoiceView = {
  cue: string,
  sourceLocale: string,
  locale: string,
  fallback: "silent" | "source",
  mixSpeech: boolean,
}
export type DialogueExpression = { read portrait: string, read animation: string? }
export type DialogueNode = Readonly<
  {
    font: string?,
    speech: (DialogueSpeechProfile | "off")?,
    voice: DialogueVoice?,
    richText: string?,
    kind: "line",
    text: string,
    textId: string?,
    speakerKey: string?,
    speaker: string?,
    portrait: string?,
    expression: string?,
    expressions: Readonly<{ [string]: DialogueExpression }>?,
    next: string,
    hold: number?,
    fade: number?,
    events: { DialogueDocumentEvent }?,
  }
  | { kind: "choice", font: string?, options: { DialogueOption }, fallback: string? }
  | { kind: "branch", condition: DialogueCondition, yes: string, no: string }
  | { kind: "end" }
  | { kind: "wait", duration: number, next: string, source: DialogueEventSource? }
  | DialogueActionNode
>
export type DialogueBinding = { name: string, path: string, fallback: (string | number | boolean)? }
export type DialogueDocument =
  Readonly<{ read actions: { read kind: "actions" }?, read events: { read kind: "events" }?, read context: { read kind: "context" }?, read bindings: { DialogueBinding }?, read schemaVersion: number?, read font: string?, read styleFonts: { [string]: string }?, read documentId: string?, read links: { [string]: string }?, read entry: string, read nodes: { [string]: DialogueNode } }>
export type DialogueArguments = { [string]: string | number | boolean }
export type DialogueResolver = (
  key: string,
  source: string,
  args: DialogueArguments,
  locale: string
) -> string
export type DialogueTemplateResult =
  Readonly<{ template: string, locale: string?, variant: string? }>
export type DialogueTemplateResolver = (
  key: string,
  source: string,
  args: DialogueArguments,
  locale: string
) -> DialogueTemplateResult
export type DialogueCheckpoint = {
  version: number,
  documentId: string,
  contentVersion: string,
  graph: string,
  nodeId: string,
  state: "awaiting_advance" | "awaiting_choice" | "waiting",
  elapsed: number,
  revealedElapsed: number?,
  actionState: "settled"?,
  revealedAt: number?,
  suspended: boolean,
  locale: string?,
  fired: { number },
}
export type DialogueHistoryEntry = {
  font: string?,
  id: number,
  kind: "line" | "choice",
  documentId: string?,
  nodeId: string,
  textId: string?,
  choiceId: string?,
  text: string,
  speaker: string?,
  speakerKey: string?,
  locale: string?,
}
export type DialogueHistory = {
  entries: { DialogueHistoryEntry },
  capacity: number,
  maxBytes: number,
  bytes: number,
  dropped: number,
}
export type DialogueHistoryOptions = Readonly<{ capacity: number, maxBytes: number? }>
export type DialogueOptions =
  Readonly<{ font: string?, styleFonts: { [string]: string }?, history: DialogueHistoryOptions?, checkpointVersion: string?, checkpointEffects: ("reject" | "settled")?, transitionBudget: number?, locale: string?, args: DialogueArguments?, resolve: DialogueResolver?, resolveTemplate: DialogueTemplateResolver? }>
export type DialoguePresentationNode = {
  font: string?,
  speech: (DialogueSpeechProfile | "off")?,
  voice: DialogueVoiceView?,
  presentation: DialogueRichPresentation?,
  kind: "line" | "choice" | "end",
  text: string,
  textId: string?,
  speakerKey: string?,
  speaker: string?,
  portrait: string?,
  expression: string?,
  portraitAnimation: string?,
  hold: number?,
  fade: number?,
  events: { DialogueEvent }?,
  next: string?,
  options: { DialogueChoiceView },
}
export type DialogueActionIssue = {
  code: "transition_budget_exceeded"
    | "action_handler_missing"
    | "action_handler_error"
    | "action_result_invalid"
    | "action_transition_error"
    | "action_rejected"
    | "action_cancelled"
    | "wait_transition_error",
  message: string,
  nodeId: string,
  actionId: string?,
  name: string?,
  effect: DialogueActionEffect?,
  documentId: string?,
  source: DialogueEventSource?,
  generation: number?,
  visit: number?,
}
export type DialogueWaitView = {
  duration: number,
  elapsed: number,
  remaining: number,
  source: DialogueEventSource?,
}
export type DialogueSnapshot = {
  restored: boolean,
  suspended: boolean,
  wait: DialogueWaitView?,
  action: DialogueActionRequest?,
  issue: DialogueActionIssue?,
  locale: string?,
  documentId: string?,
  presentationRevision: number,
  revealComplete: boolean,
  state: "idle"
    | "awaiting_advance"
    | "awaiting_choice"
    | "completed"
    | "cancelled"
    | "disposed"
    | "faulted"
    | "awaiting_action"
    | "waiting",
  generation: number,
  visit: number,
  nodeId: string?,
  node: DialoguePresentationNode?,
}
-- The adapter consumes presentation fields only; event payloads stay generic.
export type DialogueRevealNode =
  Readonly<{ kind: string, text: string, presentation: DialogueRichPresentation? }>
export type DialogueRevealInput =
  Readonly<{ suspended: boolean?, generation: number, visit: number, presentationRevision: number, revealComplete: boolean, state: "idle" | "awaiting_advance" | "awaiting_choice" | "completed" | "cancelled" | "disposed" | "faulted" | "awaiting_action" | "waiting", node: DialogueRevealNode? }>
export type DialogueRevealOptions =
  Readonly<{ rate: number?, speech: boolean?, minCueInterval: number?, reducedMotion: boolean? }>
export type DialogueGrapheme = {
  index: number,
  text: string,
  startByte: number,
  endByte: number,
  speakable: boolean,
}
export type DialogueSpeechCue = {
  instance: number,
  sequence: number,
  generation: number,
  visit: number,
  presentationRevision: number,
  index: number,
  text: string,
  startByte: number,
  endByte: number,
}
export type DialogueRevealView = {
  text: string,
  visible: number,
  total: number,
  complete: boolean,
  instance: number,
  sequence: number,
  generation: number?,
  visit: number?,
  presentationRevision: number?,
  cues: { DialogueSpeechCue },
}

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
