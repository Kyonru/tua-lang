export type PositionPayload = { x: number, y: number }
export type VelocityPayload = { dx: number, dy: number, label: string }
type Payloads = { Position: PositionPayload, Velocity: VelocityPayload }

-- Actual immutable handle fields only. N is a nominal key encoded as the
-- existing name field; the analyzer's built-in index operation maps it to T.
export type Component<N> = {
  read name: N,
  read schema: { [string]: string },
  read __tuaEcsComponent: number,
}

type QueryPV = {
  each: (self: QueryPV, visit: (number, PositionPayload, VelocityPayload) -> ()) -> (),
  count: (self: QueryPV) -> number,
}
type SystemPV = {
  enabled: boolean,
  query: QueryPV,
  update: (self: SystemPV, number) -> (),
}

export type World = {
  create: (self: World) -> number,
  add: ((self: World, entity: number, component: Component<"Position">, value: PositionPayload) -> PositionPayload)
     & ((self: World, entity: number, component: Component<"Velocity">, value: VelocityPayload) -> VelocityPayload),
  get: <N>(self: World, entity: number, component: Component<N>) -> index<Payloads, N>?,
  remove: <N>(self: World, entity: number, component: Component<N>) -> index<Payloads, N>?,
  reader: <N>(self: World, component: Component<N>) -> (number) -> index<Payloads, N>?,
  query: (self: World, components: { Component<"Position"> | Component<"Velocity"> }) -> QueryPV,
}

declare ECS: {
  component: (
    (name: "Position", schema: { read x: "number", read y: "number" }) -> Component<"Position">
  ) & (
    (name: "Velocity", schema: { read dx: "number", read dy: "number", read label: "string" }) -> Component<"Velocity">
  ),
  world: () -> World,
  system: (world: World, components: { Component<"Position"> | Component<"Velocity"> }, update: (number, PositionPayload, VelocityPayload, number) -> ()) -> SystemPV,
}

-- This reverse-order signature represents a single proven literal list at
-- a source site. These generated declarations are analysis-only and never
-- visible to normal authored code or emitted into a runtime.
type QueryVP = {
  each: (self: QueryVP, visit: (number, VelocityPayload, PositionPayload) -> ()) -> (),
  count: (self: QueryVP) -> number,
}
type SystemVP = {
  enabled: boolean,
  query: QueryVP,
  update: (self: SystemVP, number) -> (),
}
declare function __tua_m1_system_vp(world: World, components: { Component<"Velocity"> | Component<"Position"> }, update: (number, VelocityPayload, PositionPayload, number) -> ()): SystemVP
declare function __tua_m1_query_vp(world: World, components: { Component<"Velocity"> | Component<"Position"> }): QueryVP
