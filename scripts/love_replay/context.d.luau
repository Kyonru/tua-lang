-- The native runner supplies the context. Neither alias creates a game global.
export type ReplayContext<Game> = {
  read game: Game,
  read frame: number,
  read time: number,
  read dt: number,
  read seed: number,
  read key: (name: string, down: boolean) -> (),
  read pointer: (x: number, y: number, down: boolean) -> (),
}

export type ReplayScenario<Game> = {
  read setup: ((context: ReplayContext<Game>) -> ())?,
  read beforeFrame: ((context: ReplayContext<Game>) -> ())?,
  read afterFrame: ((context: ReplayContext<Game>) -> ())?,
  read verify: (context: ReplayContext<Game>) -> (),
}
