export type SpringOptions = {
  read frequency: number?,
  read damping: number?,
  read threshold: number?,
}
export type SpringAxis = {
  read position: number,
  read velocity: number,
  target: number,
}
export type ScalarSpring = SpringAxis & {
  update: (self: ScalarSpring, dt: number) -> number,
  impulse: (self: ScalarSpring, speed: number) -> (),
  reset: (self: ScalarSpring, value: number) -> (),
  isSleeping: (self: ScalarSpring) -> boolean,
}
export type VectorSpring2 = {
  read x: SpringAxis,
  read y: SpringAxis,
  setTarget: (self: VectorSpring2, x: number, y: number) -> (),
  impulse: (self: VectorSpring2, x: number, y: number) -> (),
  reset: (self: VectorSpring2, x: number, y: number) -> (),
  update: (self: VectorSpring2, dt: number) -> (number, number),
  isSleeping: (self: VectorSpring2) -> boolean,
}
export type VectorSpring3 = {
  read x: SpringAxis,
  read y: SpringAxis,
  read z: SpringAxis,
  setTarget: (self: VectorSpring3, x: number, y: number, z: number) -> (),
  impulse: (self: VectorSpring3, x: number, y: number, z: number) -> (),
  reset: (self: VectorSpring3, x: number, y: number, z: number) -> (),
  update: (self: VectorSpring3, dt: number) -> (number, number, number),
  isSleeping: (self: VectorSpring3) -> boolean,
}
declare Spring: {
  new: (position: number, options: SpringOptions?) -> ScalarSpring,
  vec2: (x: number, y: number, options: SpringOptions?) -> VectorSpring2,
  vec3: (x: number, y: number, z: number, options: SpringOptions?) -> VectorSpring3,
}
