-- Research fixture only. See README for catalog source and limitations.
declare class Vec2
  x: number
  y: number
  length: number
  function __add(self, other: Vec2): Vec2
  function __mul(self, other: number | Vec2): Vec2
  function dot(self, other: Vec2): number
  function split(self): (number, number)
end
declare function vec2(x: number, y: number): Vec2

export type ScenePoint = { x: number, y: number, z: number }
export type Store<T> = {
  get: (self: Store<T>) -> T,
  update: (self: Store<T>, mutator: (T) -> ()) -> T,
}
declare function store<T>(initial: T): Store<T>

declare love: {
  graphics: {
    getDimensions: () -> (number, number),
  },
  timer: {
    getTime: () -> number,
  },
  load: (() -> ())?,
  update: ((dt: number) -> ())?,
  draw: (() -> ())?,
}

-- A declaration-only shared type moved out of a side-effecting module.
export type SharedScore = { value: number }
