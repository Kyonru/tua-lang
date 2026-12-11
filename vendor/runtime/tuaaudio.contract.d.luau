-- Public runtime contract from docs/audio.md and the bundled tuaaudio.lua.
-- Configured names and event-dependent callback context are attached by
-- the trusted native audio extension to the actual resolved constructor.
export type AudioFade = number | { read duration: number, read curve: ("linear" | "smoothstep" | "exponential")? }
export type AudioOverflow = "steal" | "reject"
export type AudioPlayStatus = "started" | "stolen" | "rejected"
export type AudioTransitionStatus = "started" | "scheduled" | "analysis-pending" | "unknown-state"
export type AudioVoiceStatus = "playing" | "paused" | "stopping" | "ended" | "released"
export type AudioVector = { number } | { read x: number?, read y: number?, read z: number? }
export type AudioQuantize = "immediate" | "beat" | "bar"
export type AudioAnalysisStatus = "pending" | "ready" | "failed" | "cancelled" | "unsupported"
export type AudioEvent = "voiceStarted" | "voiceEnded" | "voiceStolen" | "voiceRejected" | "fadeComplete" | "busChanged" | "musicTransitionScheduled" | "musicTransitionStarted" | "musicTransitionCompleted" | "beat" | "bar" | "analysisReady" | "analysisFailed" | "effectUnsupported"
export type AudioUnsubscribe = () -> ()

export type AudioBusOptions = {
  read parent: string?,
  read volume: number?,
  read muted: boolean?,
  read maxVoices: number?,
  read overflow: AudioOverflow?,
  read effect: string?,
}
export type AudioCueOptions = {
  read source: Source,
  read bus: string?,
  read priority: number?,
  read maxVoices: number?,
  read overflow: AudioOverflow?,
  read fadeIn: AudioFade?,
  read volume: number?,
  read pitch: number?,
  read looping: boolean?,
  read effect: string?,
}
export type AudioPlayOptions = {
  read volume: number?,
  read pitch: number?,
  read priority: number?,
  read looping: boolean?,
  read fadeIn: AudioFade?,
  read effect: string?,
  read position: AudioVector?,
  read velocity: AudioVector?,
  read direction: AudioVector?,
  read relative: boolean?,
  read attenuation: { number }?,
  read cone: { number }?,
}
export type AudioEffectOptions = {
  read type: EffectType,
  read settings: { [string]: number | boolean | string }?,
  [string]: unknown,
}
export type AudioMusicLayerOptions = {
  read source: Source,
  read bus: string?,
  read volume: number?,
  read looping: boolean?,
  read priority: number?,
}
export type AudioMusicOptions = {
  read bus: string?,
  read analysis: string?,
  read bpm: number?,
  read offset: number?,
  read signature: { number }?,
  read loopRegion: { read start: number, read finish: number }?,
  read layers: { [string]: AudioMusicLayerOptions }?,
}
export type AudioTransition = { read quantize: AudioQuantize?, read fade: AudioFade? }
export type AudioTimingAnalysis = {
  read bpm: number?,
  read confidence: number,
  read beatOffset: number,
  read beatGrid: { number }?,
  read energy: { number }?,
}
export type AudioAnalysisResult = {
  path: string,
  duration: number,
  channels: number,
  sampleRate: number,
  envelopeHz: number,
  rms: number,
  peak: number,
  bpm: number?,
  confidence: number,
  beatOffset: number,
  beatGrid: { number },
  energy: { number },
  low: { number },
  mid: { number },
  high: { number },
  onset: { number },
}
export type AudioAnalysisOptions = {
  read envelopeHz: number?,
  read tempoMin: number?,
  read tempoMax: number?,
}
export type AudioSystemOptions = {
  read maxVoices: number?,
  read overflow: AudioOverflow?,
  read buses: { [string]: AudioBusOptions }?,
  read cues: { [string]: AudioCueOptions }?,
  read effects: { [string]: AudioEffectOptions }?,
  read music: { [string]: AudioMusicOptions }?,
  read analysis: { [string]: AudioTimingAnalysis? }?,
  read driftTolerance: number?,
  read analysisConfidence: number?,
}
-- The checked native constructor validates actual resolved record fields
-- and relationships, without replacing the source configuration type.
export type AudioSystemInput = unknown
export type AudioVoice = {
  pause: (self: AudioVoice, fade: AudioFade?) -> boolean,
  resume: (self: AudioVoice, fade: AudioFade?) -> boolean,
  stop: (self: AudioVoice, fade: AudioFade?) -> boolean,
  fadeTo: (self: AudioVoice, volume: number, fade: AudioFade?) -> boolean,
  setVolume: (self: AudioVoice, volume: number) -> boolean,
  setPitch: (self: AudioVoice, pitch: number) -> boolean,
  setPosition: (self: AudioVoice, x: number, y: number, z: number) -> boolean,
  isPlaying: (self: AudioVoice) -> boolean,
  status: (self: AudioVoice) -> AudioVoiceStatus,
}
export type AudioSnapshotBus = {
  gain: number,
  volume: number,
  muted: boolean,
  activeVoices: number,
  fading: boolean,
}
export type AudioSnapshotMusic = {
  state: string?,
  pending: string?,
  position: number?,
  layerDrift: number,
  energy: number,
}
export type AudioSnapshot = {
  activeVoices: number,
  pooledVoices: number,
  started: number,
  stolen: number,
  rejected: number,
  buses: { [string]: AudioSnapshotBus? },
  music: AudioSnapshotMusic,
  analysis: { [string]: AudioAnalysisStatus? },
}
export type AudioControlState = { activeVoices: number, musicState: string? }
export type AudioAnalysisListener = (result: AudioAnalysisResult?, message: string?) -> ()
export type AudioAnalysisJob = {
  path: string,
  result: AudioAnalysisResult?,
  error: string?,
  status: (self: AudioAnalysisJob) -> AudioAnalysisStatus,
  cancel: (self: AudioAnalysisJob) -> boolean,
  onComplete: (self: AudioAnalysisJob, listener: AudioAnalysisListener) -> AudioAnalysisListener,
}

export type AudioEventPayload = {
  cue: string?,
  stolenCue: string?,
  bus: string?,
  state: string?,
  effect: string?,
  path: string?,
  reason: string?,
  result: string?,
  quantize: string?,
  priority: number?,
  stolenPriority: number?,
  volume: number?,
  beat: number?,
  bar: number?,
  position: number?,
  muted: boolean?,
  cached: boolean?,
  voice: AudioVoice?,
  analysis: AudioAnalysisResult?,
}
export type AudioVoiceStartedEvent = { cue: string, voice: AudioVoice, result: "started" | "stolen", priority: number }
export type AudioVoiceStolenEvent = { cue: string, stolenCue: string, priority: number, stolenPriority: number }
export type AudioVoiceRejectedEvent = { cue: string, reason: "unknown-cue" | "voice-limit", priority: number? }
export type AudioVoiceEndedEvent = { cue: string, voice: AudioVoice, reason: "ended" | "stopped" | "bus-stopped" | "stolen" }
export type AudioFadeCompleteEvent = { bus: string?, cue: string?, voice: AudioVoice? }
export type AudioBusChangedEvent = { bus: string, volume: number, muted: boolean }
export type AudioMusicScheduledEvent = { state: string, quantize: "beat" | "bar" }
export type AudioMusicTransitionEvent = { state: string }
export type AudioBeatEvent = { state: string, beat: number, position: number }
export type AudioBarEvent = { state: string, bar: number, position: number }
export type AudioEffectUnsupportedEvent = { effect: string, reason: "platform" | "rejected" }
export type AudioAnalysisReadyEvent = { path: string, analysis: AudioAnalysisResult, cached: boolean? }
export type AudioAnalysisFailedEvent = { path: string, reason: string }
export type AudioSystem = {
  update: (self: AudioSystem, dt: number) -> (),
  play: (self: AudioSystem, cue: string, options: AudioPlayOptions?) -> (AudioVoice?, AudioPlayStatus),
  setBusVolume: (self: AudioSystem, bus: string, volume: number, fade: AudioFade?) -> boolean,
  setBusMuted: (self: AudioSystem, bus: string, muted: boolean) -> boolean,
  pauseBus: (self: AudioSystem, bus: string, fade: AudioFade?) -> boolean,
  resumeBus: (self: AudioSystem, bus: string, fade: AudioFade?) -> boolean,
  stopBus: (self: AudioSystem, bus: string, fade: AudioFade?) -> number,
  setMusicState: (self: AudioSystem, state: string, transition: AudioTransition?) -> AudioTransitionStatus,
  setMusicLayer: (self: AudioSystem, layer: string, volume: number, fade: AudioFade?) -> boolean,
  setListenerPosition: (self: AudioSystem, x: number, y: number, z: number) -> (),
  setListenerVelocity: (self: AudioSystem, x: number, y: number, z: number) -> (),
  setListenerOrientation: (self: AudioSystem, fx: number, fy: number, fz: number, ux: number, uy: number, uz: number) -> (),
  on: (self: AudioSystem, event: AudioEvent, listener: unknown) -> AudioUnsubscribe,
  once: (self: AudioSystem, event: AudioEvent, listener: unknown) -> AudioUnsubscribe,
  off: (self: AudioSystem, unsubscribe: AudioUnsubscribe) -> boolean,
  subscribe: (self: AudioSystem, listener: (AudioControlState, AudioControlState) -> ()) -> AudioUnsubscribe,
  snapshot: (self: AudioSystem) -> AudioSnapshot,
  requestAnalysis: (self: AudioSystem, path: string, options: AudioAnalysisOptions?) -> AudioAnalysisJob,
}
declare function audioSystem(options: AudioSystemInput): AudioSystem
