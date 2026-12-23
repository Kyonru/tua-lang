-- Analysis contract for tuascreens.lua.
-- A visit owns a Scope that its stack closes, so it has no close method.
export type ScreenVisit = {
  defer: (self: ScreenVisit, cleanup: () -> ...any) -> (),
  child: (self: ScreenVisit) -> Scope,
  isClosed: (self: ScreenVisit) -> boolean,
}

-- A lifecycle view accepts players with different exact action names.
-- Keep reading actions through the original, precisely typed player.
export type ScreenInput = {
  read attach: (self: never) -> (),
  read detach: (self: never) -> (),
  read update: (self: never) -> (),
}

export type Screen<Args...> = {
  read controls: (ScreenInput | { ScreenInput })?,
  read enter: ((ScreenVisit, Args...) -> ())?,
  read init: (() -> ())?,
  read leave: ((ScreenVisit) -> ())?,
  read pause: ((ScreenVisit) -> ())?,
  read resume: ((ScreenVisit) -> ())?,
  read destroy: (() -> ())?,
  read update: ((number) -> ())?,
  read draw: (() -> ())?,
  read updateBelow: boolean?,
  read drawBelow: boolean?,
  read inputBelow: boolean?,
  read leaveFirst: boolean?,
  read keypressed: ((string, string, boolean) -> ())?,
  read keyreleased: ((string, string) -> ())?,
  read mousepressed: ((number, number, number, boolean, number) -> ())?,
  read mousereleased: ((number, number, number, boolean, number) -> ())?,
  read mousemoved: ((number, number, number, number, boolean) -> ())?,
  read wheelmoved: ((number, number) -> ())?,
  read textinput: ((string) -> ())?,
  read focus: ((boolean) -> ())?,
  read resize: ((number, number) -> ())?,
}

export type ScreenStack = {
  switch: <Args...>(self: ScreenStack, screen: Screen<Args...>, Args...) -> (),
  reset: <Args...>(self: ScreenStack, screen: Screen<Args...>, Args...) -> (),
  push: <Args...>(self: ScreenStack, screen: Screen<Args...>, Args...) -> (),
  pop: (self: ScreenStack) -> (),
  destroy: <Args...>(self: ScreenStack, screen: Screen<Args...>) -> (),
  close: (self: ScreenStack) -> (),
  current: (self: ScreenStack) -> Screen<...any>?,
  depth: (self: ScreenStack) -> number,
  update: (self: ScreenStack, dt: number) -> (),
  draw: (self: ScreenStack) -> (),
  keypressed: (self: ScreenStack, key: string, scancode: string, isrepeat: boolean) -> (),
  keyreleased: (self: ScreenStack, key: string, scancode: string) -> (),
  mousepressed: (self: ScreenStack, x: number, y: number, button: number, istouch: boolean, presses: number) -> (),
  mousereleased: (self: ScreenStack, x: number, y: number, button: number, istouch: boolean, presses: number) -> (),
  mousemoved: (self: ScreenStack, x: number, y: number, dx: number, dy: number, istouch: boolean) -> (),
  wheelmoved: (self: ScreenStack, x: number, y: number) -> (),
  textinput: (self: ScreenStack, text: string) -> (),
  focus: (self: ScreenStack, focused: boolean) -> (),
  resize: (self: ScreenStack, width: number, height: number) -> (),
}

declare Screens: {
  new: () -> ScreenStack,
}
