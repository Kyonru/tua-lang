-- Analysis contract for tuatimer.lua.
export type TimerHandle = {
  cancel: (self: TimerHandle) -> boolean,
  isActive: (self: TimerHandle) -> boolean,
}

export type TimerGroup = {
  after: (self: TimerGroup, delay: number, callback: () -> ...any) -> TimerHandle,
  every: (self: TimerGroup, interval: number, callback: (handle: TimerHandle) -> ...any, count: number?) -> TimerHandle,
  during: (self: TimerGroup, duration: number, callback: (dt: number, elapsed: number, progress: number, handle: TimerHandle) -> ...any, complete: (() -> ...any)?) -> TimerHandle,
  script: (self: TimerGroup, body: (wait: (seconds: number) -> ()) -> ...any) -> TimerHandle,
  update: (self: TimerGroup, dt: number) -> (),
  count: (self: TimerGroup) -> number,
  clear: (self: TimerGroup) -> (),
  pause: (self: TimerGroup) -> (),
  resume: (self: TimerGroup) -> (),
  isPaused: (self: TimerGroup) -> boolean,
}

declare Timer: {
  new: () -> TimerGroup,
}
