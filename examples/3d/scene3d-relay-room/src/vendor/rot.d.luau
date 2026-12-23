-- Analysis-only facade for the vendored rotLove path and visibility entry point.
type Topology = { topology: number? }
type Path = {
  compute: (Path, number, number, (number, number) -> ()) -> (),
}
type AStar = {
  new: (AStar, number, number, (number, number) -> boolean, Topology?) -> Path,
}
type Visibility = {
  compute: (Visibility, number, number, number, (number, number, number, number) -> ()) -> (),
}
type Precise = {
  new: (Precise, (Visibility, number, number) -> boolean, Topology?) -> Visibility,
}
local function interface(): { Path: { AStar: AStar }, FOV: { Precise: Precise } }
  error("analysis-only rotLove contract")
end
return interface()
