-- Analysis contract for tuagrid.lua.
export type GridSearchOptions = {
  read diagonals: boolean?,
  read diagonalCost: number?,
  read cutCorners: boolean?,
  read minStepCost: number?,
}
export type GridSearch = {
  range: (self: GridSearch, x: number, y: number, budget: number, cost: (x: number, y: number, fromX: number, fromY: number, ...any) -> number?, ...any) -> number,
  find: (self: GridSearch, x: number, y: number, goalX: number, goalY: number, budget: number, cost: (x: number, y: number, fromX: number, fromY: number, ...any) -> number?, ...any) -> boolean,
  reached: (self: GridSearch, x: number, y: number) -> boolean,
  costTo: (self: GridSearch, x: number, y: number) -> number?,
  previous: (self: GridSearch, x: number, y: number) -> (number?, number?),
  count: (self: GridSearch) -> number,
  each: (self: GridSearch, visit: (x: number, y: number, cost: number, ...any) -> ...any, ...any) -> boolean,
  path: (self: GridSearch, x: number, y: number, visit: (x: number, y: number, ...any) -> ...any, ...any) -> boolean,
}

declare Grid: {
  key: (x: number, y: number) -> number,
  unkey: (key: number) -> (number, number),
  distance: (fromX: number, fromY: number, toX: number, toY: number, diagonals: boolean?) -> number,
  neighbor: (x: number, y: number, direction: number) -> (number, number),
  direction: (fromX: number, fromY: number, toX: number, toY: number) -> number?,
  edgeKey: (x: number, y: number, direction: number) -> number,
  unkeyEdge: (key: number) -> (number, number, number),
  search: (options: GridSearchOptions?) -> GridSearch,
}
