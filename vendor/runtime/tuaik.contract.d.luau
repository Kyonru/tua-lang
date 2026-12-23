export type TwoBoneOptions = {
  read upper: number,
  read lower: number,
  read bend: number?,
  read minAngle: number?,
  read maxAngle: number?,
}
export type TwoBoneIK = {
  solve: (self: TwoBoneIK, x: number, y: number, targetX: number, targetY: number) -> number,
  joint: (self: TwoBoneIK) -> (number, number),
  tip: (self: TwoBoneIK) -> (number, number),
}
export type IKChainOptions = {
  read lengths: { number },
  read iterations: number?,
  read tolerance: number?,
}
export type IKChain = {
  solve: (self: IKChain, x: number, y: number, targetX: number, targetY: number) -> number,
  joint: (self: IKChain, index: number) -> (number, number),
  tip: (self: IKChain) -> (number, number),
}
declare IK: {
  twoBone: (options: TwoBoneOptions) -> TwoBoneIK,
  chain: (options: IKChainOptions) -> IKChain,
}
