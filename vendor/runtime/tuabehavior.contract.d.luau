-- Trusted ordinary node/tree/runner runtime surface. The native rule
-- derives the node actor context from actual resolved callback TypeIds.
export type BehaviorStatus = "success" | "failure" | "running"
export type BehaviorNode<C = any> = {
  read kind: string,
}
export type BehaviorRunner<C = any> = {
  context: C,
  maxSteps: number,
  maxDepth: number,
  update: (self: BehaviorRunner<C>, dt: number) -> BehaviorStatus,
  reset: (self: BehaviorRunner<C>) -> (),
  cancel: (self: BehaviorRunner<C>) -> (),
}
export type BehaviorDefinition<C = any> = {
  instance: (self: BehaviorDefinition<C>, context: C) -> BehaviorRunner<C>,
  setRoot: (self: BehaviorDefinition<C>, root: BehaviorNode<C>) -> BehaviorDefinition<C>,
}
declare BehaviorTree: {
  new: (root: BehaviorNode?) -> BehaviorDefinition,
  sequence: (children: unknown) -> BehaviorNode,
  selector: (children: unknown) -> BehaviorNode,
  reactiveSequence: (children: unknown) -> BehaviorNode,
  reactiveSelector: (children: unknown) -> BehaviorNode,
  parallelAll: (children: unknown) -> BehaviorNode,
  parallelAny: (children: unknown) -> BehaviorNode,
  condition: (test: unknown) -> BehaviorNode,
  action: (tick: unknown, enter: unknown?, exit: unknown?) -> BehaviorNode,
  wait: (seconds: number) -> BehaviorNode,
  invert: (child: BehaviorNode) -> BehaviorNode,
  repeatN: (count: number, child: BehaviorNode) -> BehaviorNode,
}
