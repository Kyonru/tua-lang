-- Analysis contract for tuapriorityqueue.lua.
export type PriorityQueue<T> = {
  push: (self: PriorityQueue<T>, item: T, priority: number) -> (),
  pop: (self: PriorityQueue<T>) -> (T?, number?),
  peek: (self: PriorityQueue<T>) -> (T?, number?),
  count: (self: PriorityQueue<T>) -> number,
  clear: (self: PriorityQueue<T>) -> (),
}

declare PriorityQueue: {
  new: () -> PriorityQueue<any>,
}
