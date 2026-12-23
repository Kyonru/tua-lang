export type Position = {
  x: number,
  y: number,
}

export type Velocity = {
  x: number,
  y: number,
}

export type Rotation = {
  r: number,
}

export type Bullet = {
  x: number,
  y: number,
  dx: number,
  dy: number,
  active: boolean,
}

-- A declaration-only record of types provides erased standard Luau imports.
type TypeExports = {
  Position: Position,
  Velocity: Velocity,
  Rotation: Rotation,
  Bullet: Bullet,
}

local function declaration(): TypeExports
  error("analysis-only declaration")
end

return declaration()
