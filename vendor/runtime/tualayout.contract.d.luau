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
  contains: (self: LayoutRect, x: number, y: number) -> boolean,
  inset: (self: LayoutRect, padding: number | LayoutInsets, out: LayoutRect?) -> LayoutRect,
  align: (self: LayoutRect, width: number, height: number, anchor: LayoutAnchor?, out: LayoutRect?) -> LayoutRect,
  split: (self: LayoutRect, axis: "x" | "y", amount: number, gap: number?, firstOut: LayoutRect?, restOut: LayoutRect?) -> (LayoutRect, LayoutRect),
}

declare Layout: {
  rect: (x: number, y: number, width: number, height: number, out: LayoutRect?) -> LayoutRect,
}
