-- Analysis-only facade for the vendored Astray entry point used by Relay Room.
type Bounds = { X: number, Y: number, Width: number, Height: number }
type Room = { getBounds: (Room) -> Bounds }
type Dungeon = { rooms: { Room } }
type RoomGenerator = {
  noOfRoomsToPlace: number,
  minRoomWidth: number,
  maxRoomWidth: number,
  minRoomHeight: number,
  maxRoomHeight: number,
}
type Symbols = {
  Wall: string,
  Empty: string,
  DoorN: string,
  DoorS: string,
  DoorE: string,
  DoorW: string,
}
type Astray = {
  Generate: (Astray) -> Dungeon,
  CellToTiles: (Astray, Dungeon, Symbols?, number?, number?) -> { { string } },
}
type RoomGeneratorClass = {
  new: (RoomGeneratorClass, number?, number?, number?, number?, number?) -> RoomGenerator,
}
type AstrayClass = {
  new: (
    AstrayClass,
    number?,
    number?,
    number?,
    number?,
    number?,
    RoomGenerator?,
    number?
  ) -> Astray,
}
local function interface(): { RoomGenerator: RoomGeneratorClass, Astray: AstrayClass }
  error("analysis-only Astray contract")
end
return interface()
