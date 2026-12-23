-- Portable swept-AABB collision. Collider fields describe indexed bounds.
export type CollisionResponse = "slide" | "stop" | "cross" | "ignore"
export type CollisionOptions<L, O> = {
  read layers: { L },
  read cellSize: number?,
  read initial: { CollisionSpec<L, O> }?,
}
export type CollisionCollider<L, O> = {
  read id: number,
  read x: number,
  read y: number,
  read width: number,
  read height: number,
  read layer: L,
  read owner: O,
  read sensor: boolean,
}
export type CollisionSpec<L, O> = {
  read x: number,
  read y: number,
  read width: number,
  read height: number,
  read layer: L,
  read owner: O,
  read sensor: boolean?,
}
export type CollisionFilter<L, O> = {
  read layers: { L }?,
  read ignore: CollisionCollider<L, O>?,
  read includeSensors: boolean?,
}
export type CollisionMoveOptions<L, O> = CollisionFilter<L, O> & {
  read response: CollisionResponse?,
  read responses: { [L]: CollisionResponse }?,
}
export type CollisionHit<L, O> = {
  collider: CollisionCollider<L, O>,
  time: number,
  normalX: number,
  normalY: number,
  overlap: boolean,
  response: CollisionResponse,
}
export type CollisionRayHit<L, O> = {
  collider: CollisionCollider<L, O>,
  time: number,
  x: number,
  y: number,
  normalX: number,
  normalY: number,
}
export type CollisionSensorEvent<L, O> = {
  sensor: CollisionCollider<L, O>,
  kind: "enter" | "exit",
}
export type CollisionStats = {
  read colliders: number,
  read cells: number,
  read large: number,
}
export type CollisionWorld<L, O> = {
  add: (self: CollisionWorld<L, O>, spec: CollisionSpec<L, O>) -> CollisionCollider<L, O>,
  contains: (self: CollisionWorld<L, O>, collider: CollisionCollider<L, O>) -> boolean,
  remove: (self: CollisionWorld<L, O>, collider: CollisionCollider<L, O>) -> boolean,
  update: (self: CollisionWorld<L, O>, collider: CollisionCollider<L, O>, x: number, y: number, width: number?, height: number?) -> (),
  move: (self: CollisionWorld<L, O>, collider: CollisionCollider<L, O>, goalX: number, goalY: number, options: CollisionMoveOptions<L, O>?, out: { CollisionHit<L, O> }?) -> (number, number, { CollisionHit<L, O> }),
  queryRect: (self: CollisionWorld<L, O>, x: number, y: number, width: number, height: number, filter: CollisionFilter<L, O>?, out: { CollisionCollider<L, O> }?) -> { CollisionCollider<L, O> },
  queryPoint: (self: CollisionWorld<L, O>, x: number, y: number, filter: CollisionFilter<L, O>?, out: { CollisionCollider<L, O> }?) -> { CollisionCollider<L, O> },
  querySegment: (self: CollisionWorld<L, O>, x1: number, y1: number, x2: number, y2: number, filter: CollisionFilter<L, O>?, out: { CollisionRayHit<L, O> }?) -> { CollisionRayHit<L, O> },
  sensorEvents: (self: CollisionWorld<L, O>, collider: CollisionCollider<L, O>, filter: CollisionFilter<L, O>?, out: { CollisionSensorEvent<L, O> }?) -> { CollisionSensorEvent<L, O> },
  inspect: (self: CollisionWorld<L, O>) -> CollisionStats,
  drawDebug: (self: CollisionWorld<L, O>) -> (),
  clear: (self: CollisionWorld<L, O>) -> (),
  close: (self: CollisionWorld<L, O>) -> (),
}
declare Collision: {
  new: <L, O>(options: CollisionOptions<L, O>) -> CollisionWorld<L, O>,
}
