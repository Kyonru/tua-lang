-- Trusted ObjectPool research contract. No runtime execution.
export type ObjectPool<T> = {
  acquire: (self: ObjectPool<T>) -> T,
  release: (self: ObjectPool<T>, object: T) -> boolean,
  prewarm: (self: ObjectPool<T>, count: number) -> number,
  clear: (self: ObjectPool<T>) -> (),
  owns: (self: ObjectPool<T>, object: T) -> boolean,
  activeCount: (self: ObjectPool<T>) -> number,
  availableCount: (self: ObjectPool<T>) -> number,
  capacity: (self: ObjectPool<T>) -> number,
}
export type ObjectPoolOptions<T> = {
  read create: () -> T,
  read reset: ((T) -> ())?,
  read dispose: ((T) -> ())?,
  read initial: number?,
}
declare function objectPool<T>(options: ObjectPoolOptions<T>): ObjectPool<T>
