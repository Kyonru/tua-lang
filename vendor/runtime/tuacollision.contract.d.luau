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
  read rider: boolean,
  read oneWay: boolean,
  read group: string?,
}
export type CollisionSpec<L, O> = {
  read x: number,
  read y: number,
  read width: number,
  read height: number,
  read layer: L,
  read owner: O,
  read sensor: boolean?,
  read rider: boolean?,
  read oneWay: boolean?,
  read group: string?,
  read collidesWith: { L }?,
}
export type CollisionFilter<L, O> = {
  read layers: { L }?,
  read ignore: CollisionCollider<L, O>?,
  read includeSensors: boolean?,
  read excludeGroup: string?,
}
export type CollisionMoveOptions<L, O> = CollisionFilter<L, O> & {
  read dropThrough: boolean?,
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
export type CollisionPlatformCrossing<L, O> = {
  body: CollisionCollider<L, O>,
  sensor: CollisionCollider<L, O>,
  time: number,
}
export type CollisionStats = {
  read colliders: number,
  read cells: number,
  read large: number,
}
export type CollisionSpatialStats = {
  read cellEntries: number,
  read maxCellOccupancy: number,
  read busiestCellX: number?,
  read busiestCellY: number?,
  read queries: number,
  read candidates: number,
  read maxCandidates: number,
  read fallbackQueries: number,
}
export type CollisionCharacterOptions = {
  read speed: number,
  read gravity: number,
  read jumpSpeed: number,
  read maxFallSpeed: number?,
  read coyoteTime: number?,
  read jumpBuffer: number?,
}
export type CollisionCharacter<L, O> = {
  read collider: CollisionCollider<L, O>,
  read grounded: boolean,
  read ground: CollisionCollider<L, O>?,
  read velocityY: number,
  read hitCeiling: boolean,
  read wallNormalX: number,
  step: (self: CollisionCharacter<L, O>, dt: number, axisX: number, jump: boolean?, drop: boolean?) -> { CollisionHit<L, O> },
}
export type CollisionWorld<L, O> = {
  character: (self: CollisionWorld<L, O>, actor: CollisionCollider<L, O>, options: CollisionCharacterOptions) -> CollisionCharacter<L, O>,
  movePlatform: (self: CollisionWorld<L, O>, platform: CollisionCollider<L, O>, goalX: number, goalY: number, riders: { CollisionCollider<L, O> }?, crossings: { CollisionPlatformCrossing<L, O> }?) -> (number, number, number),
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
  inspectSpatial: (self: CollisionWorld<L, O>, reset: boolean?) -> CollisionSpatialStats,
  drawDebug: (self: CollisionWorld<L, O>) -> (),
  clear: (self: CollisionWorld<L, O>) -> (),
  close: (self: CollisionWorld<L, O>) -> (),
}
declare Collision: {
  new: <L, O>(options: CollisionOptions<L, O>) -> CollisionWorld<L, O>,
}
