-- Generated from tuaboundedqueue.contract.tua; analysis only.
declare BoundedQueue: {
  new: <T>(capacity: number, initial: { T }) -> { push: (T) -> boolean, pop: () -> (T | nil), count: () -> number, capacity: () -> number, rejected: () -> number, clear: () -> (), drain: (number, (T) -> ()) -> number },
}
