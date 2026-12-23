-- LÖVE-only ownership and contact helpers. Uses stock native bodies/fixtures.
export type PhysicsCollider<L, O> = {
  read id: number,
  read fixture: Fixture,
  read layer: L,
  read owner: O,
}
export type PhysicsContact<L, O> = {
  a: PhysicsCollider<L, O>,
  b: PhysicsCollider<L, O>,
  kind: "enter" | "exit",
  sensor: boolean,
}
export type PhysicsOptions<L, O> = {
  read layers: { L },
  read gravityX: number?,
  read gravityY: number?,
  read sleep: boolean?,
  read onContact: ((PhysicsContact<L, O>) -> ())?,
  read preSolve: ((PhysicsCollider<L, O>, PhysicsCollider<L, O>, Contact) -> ())?,
}
export type PhysicsSpec<L, O> = {
  read layer: L,
  read owner: O,
  read collidesWith: { L }?,
  read sensor: boolean?,
}
export type PhysicsStats = {
  read fixtures: number,
  read bodies: number,
  read joints: number,
}
export type PhysicsWorld<L, O> = {
  read native: World,
  register: (self: PhysicsWorld<L, O>, fixture: Fixture, spec: PhysicsSpec<L, O>) -> PhysicsCollider<L, O>,
  contains: (self: PhysicsWorld<L, O>, collider: PhysicsCollider<L, O>) -> boolean,
  remove: (self: PhysicsWorld<L, O>, collider: PhysicsCollider<L, O>) -> boolean,
  destroyBody: (self: PhysicsWorld<L, O>, body: Body) -> boolean,
  step: (self: PhysicsWorld<L, O>, dt: number, out: { PhysicsContact<L, O> }?) -> { PhysicsContact<L, O> },
  defer: (self: PhysicsWorld<L, O>, callback: () -> ()) -> (),
  inspect: (self: PhysicsWorld<L, O>) -> PhysicsStats,
  drawDebug: (self: PhysicsWorld<L, O>) -> (),
  close: (self: PhysicsWorld<L, O>) -> (),
}
declare Physics: {
  new: <L, O>(options: PhysicsOptions<L, O>) -> PhysicsWorld<L, O>,
}
