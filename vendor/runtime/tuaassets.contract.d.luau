-- Analysis contract for the LÖVE resource manager.
export type AssetValue = Image | Font | Source | Shader | Video
export type AssetProcessors = {
  read image: ((Image, string) -> ...any)?,
  read font: ((Font, string) -> ...any)?,
  read sound: ((Source, string) -> ...any)?,
  read shader: ((Shader, string) -> ...any)?,
  read video: ((Video, string) -> ...any)?,
}
export type AssetOptions = { read processors: AssetProcessors? }
export type AssetPreloadItem = string | { read path: string, read size: number? }
export type AssetLoadError = { read path: string, read message: string }
export type AssetPreloadJob = {
  read name: string,
  read total: number,
  read completed: number,
  read failed: number,
  read progress: number,
  read done: boolean,
  read cancelled: boolean,
  read currentPath: string?,
  read slowestPath: string?,
  read slowestSeconds: number,
  read errors: { AssetLoadError },
  update: (self: AssetPreloadJob, budgetSeconds: number?, maxItems: number?) -> (),
  cancel: (self: AssetPreloadJob) -> (),
  retry: (self: AssetPreloadJob) -> (),
}
export type AssetResourceInfo = {
  read id: number,
  read path: string,
  read kind: string,
  read owners: number,
  read ownerNames: { string },
  read parameters: { string },
  read shared: boolean,
}
export type AssetView<Tree = {}> = Tree & {
  scope: (self: AssetView<Tree>, owner: Scope, label: string?) -> AssetView<Tree>,
  close: (self: AssetView<Tree>) -> (),
  isClosed: (self: AssetView<Tree>) -> boolean,
  get: (self: AssetView<Tree>, path: string, size: number?) -> AssetValue,
  load: <T, Args...>(self: AssetView<Tree>, path: string, loader: (string, Args...) -> T, Args...) -> T,
  preload: (self: AssetView<Tree>, name: string, items: { AssetPreloadItem }) -> AssetPreloadJob,
  reload: (self: AssetView<Tree>, path: string) -> (boolean, string?),
  inspect: (self: AssetView<Tree>, limit: number?) -> { AssetResourceInfo },
  revision: (self: AssetView<Tree>) -> number,
}
