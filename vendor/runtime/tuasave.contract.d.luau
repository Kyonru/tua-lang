-- Trusted analysis-only Save API. The native rule carries schema payload
-- TypeIds and validates the relational slots marked unknown.
export type SaveIssue = {
  code: string,
  message: string,
  slot: string,
  phase: string,
  recoverable: boolean,
}
export type SaveSchema<T> = {
  read kind: string,
  read hasDefault: boolean,
  read default: T?,
}
export type SaveShape<T> = {
  defaults: T,
  copy: (value: T) -> T,
}
export type SaveBinding = {
  update: (self: SaveBinding, dt: number) -> (boolean, SaveIssue?),
  flush: (self: SaveBinding) -> (boolean, SaveIssue?),
  isDirty: (self: SaveBinding) -> boolean,
  lastIssue: (self: SaveBinding) -> SaveIssue?,
  markDirty: (self: SaveBinding) -> (),
  dispose: (self: SaveBinding) -> (),
}
export type SaveBindOptions = {
  select: unknown,
  debounce: number?,
  max_interval: number?,
}
export type SaveContract<T> = {
  defaults: (self: SaveContract<T>) -> T,
  load: (self: SaveContract<T>) -> (T?, SaveIssue?),
  save: (self: SaveContract<T>, snapshot: T) -> (boolean, SaveIssue?),
  bind: (self: SaveContract<T>, store: unknown, options: SaveBindOptions) -> SaveBinding,
  acceptRecovery: (self: SaveContract<T>) -> boolean,
  reset: (self: SaveContract<T>) -> (T?, SaveIssue?),
}
-- Runtime backend operations are borrowed and may report an optional
-- failure message as their second result. A simple in-memory backend may
-- return only the primary result.
export type SaveBackend = {
  read mkdir: ((path: string) -> boolean) | ((path: string) -> (boolean, string?)),
  read info: ((path: string) -> { read size: number }?) | ((path: string) -> ({ read size: number }?, string?)),
  read ["read"]: ((path: string) -> string?) | ((path: string) -> (string?, string?)),
  read write: ((path: string, bytes: string) -> boolean) | ((path: string, bytes: string) -> (boolean, string?)),
  read remove: ((path: string) -> boolean) | ((path: string) -> (boolean, string?)),
  read hash: (bytes: string) -> string,
}
export type SaveContractOptions = {
  slot: string,
  version: number,
  schema: SaveSchema<unknown>,
  migrations: unknown?,
  migration_schemas: unknown?,
  max_bytes: number?,
  backend: SaveBackend?,
}
declare Save: {
  number: (default: number?) -> SaveSchema<number>,
  string: (default: string?) -> SaveSchema<string>,
  boolean: (default: boolean?) -> SaveSchema<boolean>,
  optional: (child: SaveSchema<unknown>) -> SaveSchema<unknown>,
  array: (child: SaveSchema<unknown>, default: unknown?) -> SaveSchema<unknown>,
  record: (fields: { [string]: SaveSchema<unknown> }) -> SaveSchema<unknown>,
  enum: (values: { string }, default: string?) -> SaveSchema<string>,
  shape: (schema: SaveSchema<unknown>) -> SaveShape<unknown>,
  contract: (options: SaveContractOptions) -> SaveContract<unknown>,
}
