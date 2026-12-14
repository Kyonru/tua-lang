-- Trusted ordinary stateMachine contracts. Static source config extends the
-- resolved constructor result and callback types using actual Luau TypeIds.
export type StateMachineEvent = {
  read name: string,
  read from: string | { string },
  read to: string,
}
export type StateMachineOptions = {
  read initial: string?,
  read events: { StateMachineEvent },
  read callbacks: unknown?,
}
export type StateMachine = {
  current: string,
  currentTransitioningEvent: string?,
  asyncState: string,
  events: { [string]: { map: { [string]: string? } }? },
  options: StateMachineOptions,
  NONE: "none",
  ASYNC: "async",
  is: (self: StateMachine, state: string) -> boolean,
  can: (self: StateMachine, event: string) -> (boolean, string?),
  cannot: (self: StateMachine, event: string) -> boolean,
  todot: (self: StateMachine, filename: string) -> (),
  transition: (self: StateMachine, event: string) -> boolean?,
  cancelTransition: (self: StateMachine, event: string) -> (),
  onstatechange: StateMachineCallback?,
}
export type StateMachineCallback = (self: StateMachine, event: string, from: string, to: string, ...any) -> (...(boolean | "async" | nil))
-- The read-only event array relation is validated against StateMachineEvent
-- by the trusted native rule; a mutable Luau indexer would reject valid
-- computed records whose fields are narrower than the declared union.
export type StateMachineInput = {
  read initial: string?,
  read events: unknown,
  read callbacks: unknown?,
}
declare function stateMachine(options: StateMachineInput): StateMachine
export type StateMachineRuntime = {
  create: typeof(stateMachine),
  NONE: "none",
  ASYNC: "async",
  is: (self: unknown, state: string) -> boolean,
  can: (self: unknown, event: string) -> (boolean, string?),
  cannot: (self: unknown, event: string) -> boolean,
  todot: (self: unknown, filename: string) -> (),
  transition: (self: unknown, event: string) -> boolean?,
  cancelTransition: (self: unknown, event: string) -> (),
}
