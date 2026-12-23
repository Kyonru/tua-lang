export type InputSource = string
export type InputConfig = {
  read controls: { [string]: { InputSource } },
  read pairs: { [string]: { string } }?,
  read joystick: TuaInputJoystick?,
  read deadzone: number?,
  read squareDeadzone: boolean?,
  read pointer: boolean?,
}
-- Native reads and validates the actual relational maps and optional
-- scalar fields. Missing optional fields in a computed record are valid.
export type InputConfigInput = {
  read controls: unknown,
}
export type InputRuntimeConfig = {
  controls: { [string]: { InputSource } },
  pairs: { [string]: { string } },
  joystick: TuaInputJoystick?,
  deadzone: number,
  squareDeadzone: boolean,
  pointer: boolean,
}
export type InputDevice = "kbm" | "joy" | "none"
export type Input = {
  config: InputRuntimeConfig,
  update: (self: Input) -> (),
  keypressed: (self: Input, key: string, scancode: string?, repeated: boolean?) -> (),
  keyreleased: (self: Input, key: string, scancode: string?) -> (),
  mousepressed: (self: Input, button: number) -> (),
  mousereleased: (self: Input, button: number) -> (),
  gamepadpressed: (self: Input, joystick: TuaInputJoystick, button: string) -> (),
  gamepadreleased: (self: Input, joystick: TuaInputJoystick, button: string) -> (),
  joystickpressed: (self: Input, joystick: TuaInputJoystick, button: number) -> (),
  joystickreleased: (self: Input, joystick: TuaInputJoystick, button: number) -> (),
  wheelmoved: (self: Input, x: number, y: number) -> (),
  wheelDelta: (self: Input) -> (number, number),
  attach: (self: Input) -> (),
  detach: (self: Input) -> (),
  get: (self: Input, name: string) -> (number, number?),
  getRaw: (self: Input, name: string) -> (number, number?),
  down: (self: Input, name: string) -> boolean,
  pressed: (self: Input, name: string) -> boolean,
  released: (self: Input, name: string) -> boolean,
  getActiveDevice: (self: Input) -> InputDevice,
  pointer: (self: Input) -> (number, number),
  pointerDelta: (self: Input) -> (number, number),
}
export type TuaInputConstructorSignature = (config: InputConfig) -> Input
declare function input(config: InputConfigInput): Input
export type BatonRuntime = {
  new: typeof(input),
  _VERSION: string,
  _DESCRIPTION: string,
  _URL: string,
  _LICENSE: string,
}
