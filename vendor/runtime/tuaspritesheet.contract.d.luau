-- The runtime config is source-ordered; trusted native constructor inference
-- specializes the returned records, names and contextual marker callbacks.
export type SpriteFrameConfig = {
  read width: number,
  read height: number,
  read left: number?,
  read top: number?,
  read border: number?,
}
export type SpriteOriginConfig = { read x: number?, read y: number? }
export type SpriteFrameRangeConfig = {
  read from: number?,
  read to: number?,
  read column: number?,
  read row: number?,
}
export type SpriteMarkerConfig = { read frame: number, read name: string }
export type SpriteFrameMetadataConfig = {
  read origin: SpriteOriginConfig?,
  read trimX: number?,
  read trimY: number?,
  read sourceWidth: number?,
  read sourceHeight: number?,
}
export type SpriteAnimation = {
  read frames: { Quad },
  read durations: { number },
  read intervals: { number },
  read totalDuration: number,
  timer: number,
  position: number,
  status: "playing" | "paused",
  flippedH: boolean,
  flippedV: boolean,
  read update: (self: SpriteAnimation, dt: number) -> (),
  read pause: (self: SpriteAnimation) -> (),
  read resume: (self: SpriteAnimation) -> (),
  read pauseAtStart: (self: SpriteAnimation) -> (),
  read pauseAtEnd: (self: SpriteAnimation) -> (),
  read gotoFrame: (self: SpriteAnimation, frame: number) -> (),
  read getDimensions: (self: SpriteAnimation) -> (number, number),
  read clone: (self: SpriteAnimation) -> SpriteAnimation,
  read flipH: (self: SpriteAnimation) -> SpriteAnimation,
  read flipV: (self: SpriteAnimation) -> SpriteAnimation,
}
export type SpriteAnimationConfig = {
  read from: number?,
  read to: number?,
  read column: number?,
  read row: number?,
  read frames: { SpriteFrameRangeConfig }?,
  read frame: SpriteFrameConfig?,
  read origin: SpriteOriginConfig?,
  read fps: number?,
  read durations: (number | { [number | string]: number })?,
  read markers: { SpriteMarkerConfig }?,
  read metadata: { SpriteFrameMetadataConfig }?,
  read onLoop: ("pauseAtEnd" | "pauseAtStart" | "pause" | "resume" | ((animation: SpriteAnimation, loops: number) -> ()))?,
  read loop: boolean?,
}
export type SpriteChildInstance = {
  read player: SpritePlayer,
  x: number,
  y: number,
  rotation: number,
  scaleX: number,
  scaleY: number,
}
-- The unspecialized public aliases are safe existential views. Operations
-- that need a concrete configured key have no arbitrary string input.
export type SpritePlayer = {
  read name: string?,
  playing: boolean,
  speed: number,
  read animation: SpriteAnimation?,
  read animations: {},
  read children: {},
  read play: (self: unknown, name: never, restart: boolean?) -> (),
  read stop: (self: unknown) -> (),
  read resume: (self: unknown) -> (),
  read gotoAndPlay: (self: unknown, name: never, frame: number?) -> (),
  read gotoAndStop: (self: unknown, name: never, frame: number?) -> (),
  read seekFrame: (self: unknown, frame: number, emitMarkers: boolean?) -> (),
  read seek: (self: unknown, progress: number, emitMarkers: boolean?) -> (),
  read update: (self: unknown, dt: number) -> (),
  read draw: (self: unknown, x: number, y: number, rotation: number?, scaleX: number?, scaleY: number?, originX: number?, originY: number?, shearX: number?, shearY: number?) -> (),
  read addToBatch: (self: unknown, batch: SpriteBatch, x: number, y: number, rotation: number?, scaleX: number?, scaleY: number?, originX: number?, originY: number?, shearX: number?, shearY: number?) -> number?,
  read on: (self: unknown, marker: never, callback: (player: SpritePlayer, marker: string, animation: string, frame: number) -> ()) -> (),
  read off: (self: unknown, marker: never) -> (),
  read child: (self: unknown, name: never) -> SpritePlayer,
}
export type SpriteFrame = { width: number, height: number, left: number, top: number, border: number }
export type SpriteOrigin = { x: number, y: number }
export type SpriteGrid = {
  read frameWidth: number, read frameHeight: number,
  read imageWidth: number, read imageHeight: number,
  read width: number, read height: number,
  read left: number, read top: number, read border: number,
  read getFrames: (self: SpriteGrid, ...(number | string)) -> { Quad },
}
export type SpriteFrameMetadata = {
  originX: number, originY: number, trimX: number, trimY: number,
  sourceWidth: number, sourceHeight: number,
}
export type SpriteChild = {
  read sheet: SpriteSheet,
  read initial: string?,
  read x: number, read y: number, read rotation: number,
  read scaleX: number, read scaleY: number,
}
export type SpriteSheet = {
  read image: Image,
  read grid: SpriteGrid,
  read frame: SpriteFrame,
  read origin: SpriteOrigin,
  read animations: {},
  read animationOrder: { string },
  read markers: {},
  read frameMetadata: {},
  read children: {},
  read childOrder: { string },
  read origins: {},
  read looping: {},
  read player: (self: unknown, initial: never?) -> SpritePlayer,
}
export type SpriteChildConfig = {
  read sheet: SpriteSheet,
  read initial: string?,
  read x: number?,
  read y: number?,
  read rotation: number?,
  read scaleX: number?,
  read scaleY: number?,
}
export type SpriteSheetConfig = {
  read image: string,
  read frame: SpriteFrameConfig,
  read origin: SpriteOriginConfig?,
  read animations: { [string]: SpriteAnimationConfig },
  read children: { [string]: SpriteChildConfig }?,
}
-- The trusted native constructor checks every actual configuration field
-- against SpriteSheetConfig, including finite dictionaries and source order.
-- An ordinary indexer cannot represent the owned finite records.
declare function spriteSheet(config: unknown): SpriteSheet
