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
export type ConstraintOptions = {
  read gravityX: number?,
  read gravityY: number?,
  read drag: number?,
  read iterations: number?,
}
export type MotionConstraints = {
  add: (self: MotionConstraints, x: number, y: number, pinned: boolean?) -> number,
  link: (self: MotionConstraints, first: number, second: number, length: number?) -> (),
  position: (self: MotionConstraints, id: number) -> (number, number),
  pin: (self: MotionConstraints, id: number, x: number, y: number) -> (),
  release: (self: MotionConstraints, id: number) -> (),
  step: (self: MotionConstraints, dt: number) -> (),
}

export type StrandOptions = ConstraintOptions & {
  read length: number?,
  read segments: number?,
  read gravity: number?,
  read stiffness: number?,
}
export type ClothOptions = ConstraintOptions & {
  read x: number?,
  read y: number?,
  read width: number?,
  read height: number?,
  read columns: number?,
  read rows: number?,
  read gravity: number?,
}
export type MotionStrand = {
  read segments: number,
  pin: (self: MotionStrand, x: number, y: number) -> (),
  reset: (self: MotionStrand, x: number, y: number) -> (),
  release: (self: MotionStrand) -> (),
  position: (self: MotionStrand, index: number) -> (number, number),
  tip: (self: MotionStrand) -> (number, number),
  update: (self: MotionStrand, dt: number) -> (),
  pause: (self: MotionStrand) -> (),
  resume: (self: MotionStrand) -> (),
}
export type MotionCloth = {
  read columns: number,
  read rows: number,
  pin: (self: MotionCloth, column: number, row: number, x: number, y: number) -> (),
  release: (self: MotionCloth, column: number, row: number) -> (),
  position: (self: MotionCloth, column: number, row: number) -> (number, number),
  update: (self: MotionCloth, dt: number) -> (),
  pause: (self: MotionCloth) -> (),
  resume: (self: MotionCloth) -> (),
}
export type MotionGroup = {
  update: (self: MotionGroup, dt: number) -> (),
  pause: (self: MotionGroup) -> (),
  resume: (self: MotionGroup) -> (),
  clear: (self: MotionGroup) -> (),
}
export type WaveOptions<Group = nil> = {
  read amplitude: number?,
  read frequency: number?,
  read phase: number?,
  read group: Group,
}
export type ImpactOptions<Group = nil> = {
  read strength: number?,
  read duration: number?,
  read group: Group,
}
export type ShakeOptions<Group = nil> = {
  read strength: number?,
  read duration: number?,
  read group: Group,
  read frequency: number?,
}
export type ManagedMotionEffect = {
  read value: number,
  pause: (self: ManagedMotionEffect) -> (),
  resume: (self: ManagedMotionEffect) -> (),
  reset: (self: ManagedMotionEffect) -> (),
  stop: (self: ManagedMotionEffect) -> (),
  isFinished: (self: ManagedMotionEffect) -> boolean,
}
export type ManagedMotionEffect2 = {
  read x: number,
  read y: number,
  pause: (self: ManagedMotionEffect2) -> (),
  resume: (self: ManagedMotionEffect2) -> (),
  reset: (self: ManagedMotionEffect2) -> (),
  stop: (self: ManagedMotionEffect2) -> (),
  isFinished: (self: ManagedMotionEffect2) -> boolean,
}
export type MotionEffect = ManagedMotionEffect & {
  update: (self: MotionEffect, dt: number) -> number,
}
export type MotionEffect2 = ManagedMotionEffect2 & {
  update: (self: MotionEffect2, dt: number) -> (number, number),
}

export type MotionPreset<Target, Absent, Options, Standalone, Managed> =
  ((target: Target, options: Options?) -> Managed)
  & ((options: (Options & Absent & { read group: nil })?) -> Standalone)
  & ((options: Options & Absent & { read group: MotionGroup }) -> Managed)

export type DampedMotion = MotionEffect & { target: number }
declare Motion: {
  spring: (position: number, options: SpringOptions?) -> ScalarSpring,
  spring2: (x: number, y: number, options: SpringOptions?) -> VectorSpring2,
  spring3: (x: number, y: number, z: number, options: SpringOptions?) -> VectorSpring3,
  constraints: (options: ConstraintOptions?) -> MotionConstraints,
  rope: (options: StrandOptions?) -> MotionStrand,
  tail: (options: StrandOptions?) -> MotionStrand,
  hair: (options: StrandOptions?) -> MotionStrand,
  cloth: (options: ClothOptions?) -> MotionCloth,
  group: () -> MotionGroup,
  update: (dt: number) -> (),
  clear: () -> (),
  damp: (initial: number, rate: number?) -> DampedMotion,
  decay: (velocity: number, rate: number?) -> MotionEffect,
  oscillate: MotionPreset<{ value: number }, { read value: nil }, WaveOptions<MotionGroup?>, MotionEffect, ManagedMotionEffect>,
  bob: MotionPreset<{ y: number }, { read y: nil }, WaveOptions<MotionGroup?>, MotionEffect, ManagedMotionEffect>,
  sway: MotionPreset<{ rotation: number }, { read rotation: nil }, WaveOptions<MotionGroup?>, MotionEffect, ManagedMotionEffect>,
  orbit: MotionPreset<{ x: number, y: number }, { read x: nil, read y: nil }, WaveOptions<MotionGroup?>, MotionEffect2, ManagedMotionEffect2>,
  bounce: MotionPreset<{ y: number }, { read y: nil }, WaveOptions<MotionGroup?>, MotionEffect, ManagedMotionEffect>,
  shake: MotionPreset<{ x: number, y: number }, { read x: nil, read y: nil }, ShakeOptions<MotionGroup?>, MotionEffect2, ManagedMotionEffect2>,
  punch: MotionPreset<{ scale: number }, { read scale: nil }, ImpactOptions<MotionGroup?>, MotionEffect, ManagedMotionEffect>,
  recoil: MotionPreset<{ x: number }, { read x: nil }, ImpactOptions<MotionGroup?>, MotionEffect, ManagedMotionEffect>,
  squash: MotionPreset<{ scaleX: number, scaleY: number }, { read scaleX: nil, read scaleY: nil }, ImpactOptions<MotionGroup?>, MotionEffect2, ManagedMotionEffect2>,
}
