-- Analysis contract for tuahex.lua.
export type HexOrientation = "pointy" | "flat"
export type HexStagger = "odd" | "even"
export type HexAxis = "q" | "r" | "s"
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
  edge: (self: HexLayout, q: number, r: number, direction: number) -> (number, number, number, number),
  offsetBounds: (self: HexLayout, x: number, y: number, width: number, height: number) -> (number, number, number, number),
}
export type HexSearchOptions = {
  read minStepCost: number?,
}
export type HexSearch = {
  range: (self: HexSearch, q: number, r: number, budget: number, cost: (q: number, r: number, fromQ: number, fromR: number, ...any) -> number?, ...any) -> number,
  find: (self: HexSearch, q: number, r: number, goalQ: number, goalR: number, budget: number, cost: (q: number, r: number, fromQ: number, fromR: number, ...any) -> number?, ...any) -> boolean,
  reached: (self: HexSearch, q: number, r: number) -> boolean,
  costTo: (self: HexSearch, q: number, r: number) -> number?,
  previous: (self: HexSearch, q: number, r: number) -> (number?, number?),
  count: (self: HexSearch) -> number,
  each: (self: HexSearch, visit: (q: number, r: number, cost: number, ...any) -> ...any, ...any) -> boolean,
  path: (self: HexSearch, q: number, r: number, visit: (q: number, r: number, ...any) -> ...any, ...any) -> boolean,
}

declare Hex: {
  key: (q: number, r: number) -> number,
  unkey: (key: number) -> (number, number),
  distance: (fromQ: number, fromR: number, toQ: number, toR: number) -> number,
  neighbor: (q: number, r: number, direction: number) -> (number, number),
  round: (q: number, r: number) -> (number, number),
  direction: (fromQ: number, fromR: number, toQ: number, toR: number) -> number?,
  rotate: (q: number, r: number, turns: number, centerQ: number?, centerR: number?) -> (number, number),
  diagonal: (q: number, r: number, index: number) -> (number, number),
  reflect: (q: number, r: number, axis: HexAxis, centerQ: number?, centerR: number?) -> (number, number),
  edgeKey: (q: number, r: number, direction: number) -> number,
  unkeyEdge: (key: number) -> (number, number, number),
  line: (fromQ: number, fromR: number, toQ: number, toR: number, visit: (q: number, r: number, ...any) -> ...any, ...any) -> boolean,
  ring: (q: number, r: number, radius: number, visit: (q: number, r: number, ...any) -> ...any, ...any) -> boolean,
  range: (q: number, r: number, radius: number, visit: (q: number, r: number, ...any) -> ...any, ...any) -> boolean,
  visible: (q: number, r: number, radius: number, blocks: (q: number, r: number, ...any) -> boolean?, visit: (q: number, r: number, ...any) -> ...any, ...any) -> boolean,
  layout: (options: HexLayoutOptions) -> HexLayout,
  search: (options: HexSearchOptions?) -> HexSearch,
}
