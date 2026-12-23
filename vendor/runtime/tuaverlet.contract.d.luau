export type VerletOptions = {
  read gravityX: number?,
  read gravityY: number?,
  read drag: number?,
  read iterations: number?,
}
export type VerletGraph = {
  add: (self: VerletGraph, x: number, y: number, pinned: boolean?) -> number,
  link: (self: VerletGraph, first: number, second: number, length: number?) -> (),
  position: (self: VerletGraph, id: number) -> (number, number),
  pin: (self: VerletGraph, id: number, x: number, y: number) -> (),
  release: (self: VerletGraph, id: number) -> (),
  step: (self: VerletGraph, dt: number) -> (),
}
declare Verlet: {
  new: (options: VerletOptions?) -> VerletGraph,
}
