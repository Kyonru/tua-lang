-- Analysis contract for tuahex.lua.
export type HexOrientation = "pointy" | "flat"
export type HexStagger = "odd" | "even"
export type HexLayoutOptions = {
  read orientation: HexOrientation?,
  read size: number?,
  read width: number?,
  read height: number?,
  read originX: number?,
  read originY: number?,
  read stagger: HexStagger?,
}
export type HexLayout = {
  toPixel: (self: HexLayout, q: number, r: number) -> (number, number),
  fromPixel: (self: HexLayout, x: number, y: number) -> (number, number),
  corners: (self: HexLayout, q: number, r: number) -> (number, number, number, number, number, number, number, number, number, number, number, number),
  toOffset: (self: HexLayout, q: number, r: number) -> (number, number),
  fromOffset: (self: HexLayout, column: number, row: number) -> (number, number),
}
export type HexSearchOptions = {
  read minStepCost: number?,
}
export type HexSearch = {
  range: <Args...>(self: HexSearch, q: number, r: number, budget: number, cost: (q: number, r: number, fromQ: number, fromR: number, Args...) -> number?, Args...) -> number,
  find: <Args...>(self: HexSearch, q: number, r: number, goalQ: number, goalR: number, budget: number, cost: (q: number, r: number, fromQ: number, fromR: number, Args...) -> number?, Args...) -> boolean,
  reached: (self: HexSearch, q: number, r: number) -> boolean,
  costTo: (self: HexSearch, q: number, r: number) -> number?,
  count: (self: HexSearch) -> number,
  each: <Args...>(self: HexSearch, visit: (q: number, r: number, cost: number, Args...) -> ...any, Args...) -> boolean,
  path: <Args...>(self: HexSearch, q: number, r: number, visit: (q: number, r: number, Args...) -> ...any, Args...) -> boolean,
}

declare Hex: {
  key: (q: number, r: number) -> number,
  unkey: (key: number) -> (number, number),
  distance: (fromQ: number, fromR: number, toQ: number, toR: number) -> number,
  neighbor: (q: number, r: number, direction: number) -> (number, number),
  round: (q: number, r: number) -> (number, number),
  direction: (fromQ: number, fromR: number, toQ: number, toR: number) -> number?,
  rotate: (q: number, r: number, turns: number, centerQ: number?, centerR: number?) -> (number, number),
  line: <Args...>(fromQ: number, fromR: number, toQ: number, toR: number, visit: (q: number, r: number, Args...) -> ...any, Args...) -> boolean,
  ring: <Args...>(q: number, r: number, radius: number, visit: (q: number, r: number, Args...) -> ...any, Args...) -> boolean,
  range: <Args...>(q: number, r: number, radius: number, visit: (q: number, r: number, Args...) -> ...any, Args...) -> boolean,
  layout: (options: HexLayoutOptions) -> HexLayout,
  search: (options: HexSearchOptions?) -> HexSearch,
}
