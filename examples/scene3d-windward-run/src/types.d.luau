export type FlightStats = {
  speed: number,
  gravity: number,
  fuelSeconds: number,
  airJumps: number,
  jumpSpeed: number,
  rechargeSeconds: number,
  boostDelay: number,
  boostThrust: number,
  edgeGrace: number,
  jumpBuffer: number,
  fallSpeed: number,
  restCharge: boolean,
  landingRefund: number,
  skill: "none" | "dash" | "brake" | "dive",
}

export type UpgradeCard = {
  kind: string,
  title: string,
  benefit: string,
  cost: string,
  stats: FlightStats,
}

export type RunState = {
  seconds: number,
  retries: number,
  checkpoint: boolean,
  platform: number,
  revealed: number,
  revealedAt: number,
  layoutVersion: number,
  retireAt: number,
  progress: number,
  finished: boolean,
  grounded: boolean,
  groundLayer: string,
  heading: number,
  moving: boolean,
  rising: boolean,
  fuel: number,
  airJumps: number,
  skillReady: boolean,
  boosting: boolean,
  liftProgress: { [string]: number },
}
export type Deck = {
  center: ScenePoint,
  size: ScenePoint,
  layer: string,
  sequence: number,
  travel: ScenePoint,
  travelSeconds: number,
  airJump: boolean,
  dockTime: number,
  transfer: "jump" | "boost" | "drop",
}
export type CourseLayout = {
  decks: { Deck },
  start: ScenePoint,
  checkpoint: ScenePoint,
  checkpointIndex: number,
  finish: ScenePoint,
  fallY: number,
}

type TypeExports = {
  FlightStats: FlightStats,
  UpgradeCard: UpgradeCard,
  RunState: RunState,
  Deck: Deck,
  CourseLayout: CourseLayout,
}
local function exports(): TypeExports
  error("analysis-only declarations")
end
return exports()
