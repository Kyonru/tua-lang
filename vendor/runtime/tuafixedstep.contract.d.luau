-- Analysis contract for tuafixedstep.lua.
export type FixedStepOptions = {
  read maxFrameDt: number?,
  read maxTicksPerUpdate: number?,
  read timeScale: number?,
}
export type FixedSimulation = {
  update: <Args...>(self: FixedSimulation, dt: number, tick: (dt: number, tick: number, Args...) -> ...any, Args...) -> number,
  tickRate: (self: FixedSimulation) -> number,
  stepSeconds: (self: FixedSimulation) -> number,
  tickCount: (self: FixedSimulation) -> number,
  simulatedTime: (self: FixedSimulation) -> number,
  alpha: (self: FixedSimulation) -> number,
  skippedTime: (self: FixedSimulation) -> number,
  lastSkippedTime: (self: FixedSimulation) -> number,
  timeScale: (self: FixedSimulation) -> number,
  setTimeScale: (self: FixedSimulation, scale: number) -> (),
  pause: (self: FixedSimulation) -> (),
  resume: (self: FixedSimulation) -> (),
  isPaused: (self: FixedSimulation) -> boolean,
  reset: (self: FixedSimulation) -> (),
  queuePress: (self: FixedSimulation, name: string) -> (),
  queueRelease: (self: FixedSimulation, name: string) -> (),
  pressed: (self: FixedSimulation, name: string) -> boolean,
  released: (self: FixedSimulation, name: string) -> boolean,
}

declare FixedStep: {
  new: (rate: number, options: FixedStepOptions?) -> FixedSimulation,
}
