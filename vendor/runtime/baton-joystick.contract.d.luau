-- Plain Lua host structural joystick surface used by the bundled Baton
-- runtime. LÖVE targets use their actual generated Joystick class instead.
export type TuaInputJoystick = {
  getAxis: (self: TuaInputJoystick, axis: number) -> number,
  getGamepadAxis: (self: TuaInputJoystick, axis: TuaInputAxis) -> number,
  isDown: (self: TuaInputJoystick, button: number) -> boolean,
  isGamepadDown: (self: TuaInputJoystick, button: TuaInputButton) -> boolean,
  getHat: (self: TuaInputJoystick, hat: number) -> TuaInputHat,
}
