-- Domain projection for exactly two known source identities. These are
-- staged declarations used only in analysis; runtime functions are unchanged.
type Player = { hp: number, name: string }
type DamageHandler = (Player, number) -> ()
type ChangedHandler = (boolean, number) -> ()
type MenuHandler = (string) -> ()
type GameBus = {
  declare: (self: GameBus, name: "player.hit", schema: DamageHandler) -> DamageHandler,
  on: ((self: GameBus, name: "player.hit", handler: DamageHandler) -> DamageHandler)
     & ((self: GameBus, name: "changed", handler: ChangedHandler) -> ChangedHandler),
  emit: ((self: GameBus, name: "player.hit", Player, number) -> ())
      & ((self: GameBus, name: "changed", boolean, number) -> ()),
  off: (self: GameBus, name: "player.hit", handler: DamageHandler) -> (),
}
type MenuBus = {
  once: (self: MenuBus, name: "changed", handler: MenuHandler) -> MenuHandler,
  on: (self: MenuBus, name: "changed", handler: MenuHandler) -> MenuHandler,
  emit: (self: MenuBus, name: "changed", string) -> (),
}
declare function __tua_m1_game_bus(): GameBus
declare function __tua_m1_menu_bus(): MenuBus

-- A resolved literal event call-site can select one exact signature. The
-- analysis-only selector is never a runtime method or an authored global.
declare function __tua_m1_game_on_hit(self: GameBus, name: "player.hit", handler: DamageHandler): DamageHandler
declare function __tua_m1_game_on_changed(self: GameBus, name: "changed", handler: ChangedHandler): ChangedHandler
