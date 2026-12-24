-- Analysis contract for tualayout.lua.
export type LayoutAnchor = "topLeft" | "top" | "topRight" | "left" | "center" | "right" | "bottomLeft" | "bottom" | "bottomRight"
export type LayoutInsets = {
  read left: number?,
  read right: number?,
  read top: number?,
  read bottom: number?,
}
export type LayoutRect = {
  read x: number,
  read y: number,
  read width: number,
  read height: number,
  unpack: (self: LayoutRect) -> (number, number, number, number),
  center: (self: LayoutRect) -> (number, number),
  scrollLimit: (self: LayoutRect, contentHeight: number) -> number,
  reveal: (self: LayoutRect, item: LayoutRect, contentHeight: number, scroll: number?) -> number,
  contains: (self: LayoutRect, x: number, y: number) -> boolean,
  inset: (self: LayoutRect, padding: number | LayoutInsets, out: LayoutRect?) -> LayoutRect,
  align: (self: LayoutRect, width: number, height: number, anchor: LayoutAnchor?, out: LayoutRect?) -> LayoutRect,
  split: (self: LayoutRect, axis: "x" | "y", amount: number, gap: number?, firstOut: LayoutRect?, restOut: LayoutRect?) -> (LayoutRect, LayoutRect),
}

export type LayoutTransform = {
  x: number?,
  y: number?,
  angle: number?,
  scaleX: number?,
  scaleY: number?,
  pivotX: number?,
  pivotY: number?,
  clip: LayoutRect?,
  parent: LayoutTransform?,
}
export type LayoutTarget = {
  read bounds: LayoutRect,
  read visible: boolean?,
  read transform: Readonly<LayoutTransform>?,
}
export type LayoutDirection = "left" | "right" | "up" | "down"
export type LayoutEligible = (index: number) -> boolean

export type LayoutWeight = { read weight: number }
export type LayoutSize = number | "fit" | LayoutWeight | ((weight: number) -> LayoutWeight)
export type LayoutFont<F> = {
  read getWrap: (self: F, text: string, limit: number) -> (number, {string}),
  read getHeight: (self: F) -> number,
  read getLineHeight: (self: F) -> number,
}
export type LayoutMeasure = (width: number?, height: number?) -> (number, number)
export type LayoutOptions = {
  read measure: LayoutMeasure?,
  read width: LayoutSize?,
  read height: LayoutSize?,
  read minWidth: number?,
  read maxWidth: number?,
  read minHeight: number?,
  read maxHeight: number?,
  read padding: (number | LayoutInsets)?,
  read anchor: LayoutAnchor?,
  read visible: boolean?,
}
export type LayoutConstraints = {
  read width: LayoutSize?,
  read height: LayoutSize?,
  read minWidth: number?,
  read maxWidth: number?,
  read minHeight: number?,
  read maxHeight: number?,
}
export type LayoutStats = {
  visited: number,
  measured: number,
  arranged: number,
}
export type LayoutNode = {
  read bounds: LayoutRect,
  read contentWidth: number,
  read contentHeight: number,
  read overflowX: number,
  read overflowY: number,
  read visible: boolean,
  arrange: (self: LayoutNode, viewport: LayoutRect, stats: LayoutStats?) -> boolean,
  setWidth: (self: LayoutNode, value: LayoutSize, minimum: number?, maximum: number?) -> (),
  setHeight: (self: LayoutNode, value: LayoutSize, minimum: number?, maximum: number?) -> (),
  setPadding: (self: LayoutNode, padding: number | LayoutInsets) -> (),
  setConstraints: (self: LayoutNode, constraints: LayoutConstraints) -> (),
  describe: (self: LayoutNode) -> LayoutEntry?,
  invalidate: (self: LayoutNode) -> (),
  setVisible: (self: LayoutNode, visible: boolean) -> (),
}
export type LayoutAxisInfo = {
  read mode: "fixed" | "fit" | "fill",
  read minimum: number,
  read maximum: number?,
  read weight: number,
  read requested: number,
  read available: number,
  read required: number,
  read assigned: number,
  read shortfall: number,
  read limit: "available" | "fixed" | "maximum" | "share" | "assigned",
}
export type LayoutEntry = {
  read node: LayoutNode,
  read parentIndex: number?,
  read kind: string,
  read bounds: LayoutRect,
  read inner: LayoutRect,
  read gap: number,
  read anchorX: number,
  read anchorY: number,
  read width: LayoutAxisInfo,
  read height: LayoutAxisInfo,
  read overflowX: number,
  read overflowY: number,
  read measured: number,
  read arranged: boolean,
}
export type LayoutInspection = {
  read fits: boolean,
  read stats: LayoutStats,
  read entries: { LayoutEntry },
}
export type LayoutBox = LayoutNode & {
  setContentSize: (self: LayoutNode, width: number, height: number) -> (),
}
export type LayoutGroup = LayoutNode & {
  setGap: (self: LayoutNode, gap: number) -> (),
  insert: (self: LayoutNode, child: LayoutNode, index: number?) -> (),
  remove: (self: LayoutNode, child: LayoutNode) -> (),
}
-- A concrete table lets Luau contextually type mixed child arrays.
export type LayoutGroupOptions = {
  read width: LayoutSize?,
  read height: LayoutSize?,
  read minWidth: number?,
  read maxWidth: number?,
  read minHeight: number?,
  read maxHeight: number?,
  read padding: (number | LayoutInsets)?,
  read anchor: LayoutAnchor?,
  read visible: boolean?,
  read children: { LayoutNode }?,
  read gap: number?,
  read align: LayoutAnchor?,
}

export type LayoutGridOptions = LayoutGroupOptions & {
  read cellWidth: number,
  read cellHeight: number,
  read count: number?,
}
export type LayoutGrid = LayoutGroup & {
  neighbor: (self: LayoutGrid, index: number, direction: LayoutDirection, eligible: LayoutEligible?, override: (number | false)?) -> number?,
  read viewport: LayoutRect,
  read count: number,
  read columns: number,
  read rows: number,
  read cellWidth: number,
  read cellHeight: number,
  setCount: (self: LayoutGrid, count: number) -> (),
  cell: (self: LayoutGrid, index: number, scroll: number?, out: LayoutRect?) -> LayoutRect,
  indexAt: (self: LayoutGrid, x: number, y: number, scroll: number?) -> number?,
  visibleRange: (self: LayoutGrid, scroll: number?) -> (number, number),
  scrollLimit: (self: LayoutGrid) -> number,
  reveal: (self: LayoutGrid, index: number, scroll: number?) -> number,
}

export type LayoutArcOptions = LayoutGroupOptions & {
  read count: number?,
  read itemWidth: number?,
  read itemHeight: number?,
  read radius: number?,
  read startAngle: number?,
  read sweep: number?,
}
export type LayoutFanOptions = LayoutGroupOptions & {
  read count: number?,
  read itemWidth: number,
  read itemHeight: number,
  read spacing: number?,
  read curve: number?,
  read tilt: number?,
  read spread: number?,
  read lift: number?,
}
export type LayoutArc = LayoutGroup & {
  read count: number,
  read itemWidth: number,
  read itemHeight: number,
  setCount: (self: LayoutNode, count: number) -> (),
  pose: (self: LayoutNode, index: number) -> (number, number, number, number, number),
}
export type LayoutFan = LayoutGroup & {
  read count: number,
  read itemWidth: number,
  read itemHeight: number,
  setCount: (self: LayoutNode, count: number) -> (),
  setFocus: (self: LayoutNode, item: (number | LayoutNode)?) -> (),
  pose: (self: LayoutNode, index: number, resting: boolean?) -> (number, number, number, number, number),
}

declare Layout: {
  inspect: (root: LayoutNode, viewport: LayoutRect) -> LayoutInspection,
  toLocal: (x: number, y: number, transform: Readonly<LayoutTransform>) -> (number?, number?),
  pick: (targets: Readonly<{ LayoutTarget }>, x: number, y: number, eligible: LayoutEligible?) -> number?,
  neighbor: (targets: Readonly<{ LayoutTarget }>, index: number, direction: LayoutDirection, eligible: LayoutEligible?, override: (number | false)?) -> number?,
  arc: (options: LayoutArcOptions) -> LayoutArc,
  fan: (options: LayoutFanOptions) -> LayoutFan,
  fit: "fit",
  measureText: <F>(font: F & LayoutFont<F>, text: string, width: number?, lineHeight: number?) -> (number, number),
  fill: (weight: number) -> LayoutWeight,
  box: (options: LayoutOptions?) -> LayoutBox,
  row: (options: LayoutGroupOptions?) -> LayoutGroup,
  column: (options: LayoutGroupOptions?) -> LayoutGroup,
  grid: (options: LayoutGridOptions) -> LayoutGrid,
  wrap: (options: LayoutGroupOptions?) -> LayoutGroup,
  stack: (options: LayoutGroupOptions?) -> LayoutGroup,
  rect: (x: number, y: number, width: number, height: number, out: LayoutRect?) -> LayoutRect,
}
