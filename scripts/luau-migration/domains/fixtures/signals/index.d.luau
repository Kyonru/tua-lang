-- Domain projection for exactly two known source identities. These are
-- staged declarations used only in analysis; runtime functions are unchanged.
type Player = { hp: number, name: string }
type DamageHandler = (Player, number) -> ()
type ChangedHandler = (boolean, number) -> ()
type MenuHandler = (string) -> ()
type GameHandlers = { ["player.hit"]: DamageHandler, changed: ChangedHandler }
type GameBus = {
  declare: (self: GameBus, name: "player.hit", schema: DamageHandler) -> DamageHandler,
  on: <K>(self: GameBus, name: K & keyof<GameHandlers>, handler: index<GameHandlers, K>) -> index<GameHandlers, K>,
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
