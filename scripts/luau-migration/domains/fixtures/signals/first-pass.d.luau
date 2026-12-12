-- First pass only for the emitters module: the payload facts come from
-- upstream inference. Unknown is appropriate at this intentionally
-- unprojected boundary; no value is weakened to any.
type SignalBus = {
  emit: (self: SignalBus, name: string, ...unknown) -> (),
}
declare function signal(): SignalBus
