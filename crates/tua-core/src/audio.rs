use crate::types::{FunctionParameter, FunctionType, TableField, Type};
use crate::SourceSpan;
use std::collections::BTreeMap;

pub(crate) const TYPE_NAME: &str = "AudioSystem";

pub(crate) const OPTIONS_TYPE: &str = "AudioSystemOptions";

pub(crate) const VOICE_TYPE: &str = "AudioVoice";

pub(crate) const SNAPSHOT_TYPE: &str = "AudioSnapshot";

pub(crate) const ANALYSIS_JOB_TYPE: &str = "AudioAnalysisJob";

pub(crate) const EVENT_PAYLOAD_TYPE: &str = "AudioEventPayload";

pub(crate) const CONTROL_STATE_TYPE: &str = "AudioControlState";

pub(crate) const CONSTRUCTOR_NAME: &str = "audioSystem";

pub(crate) const RUNTIME_MODULE: &str = "tuaaudio";

const BUILTIN_TYPE_NAMES: &[&str] = &[
    TYPE_NAME,
    OPTIONS_TYPE,
    VOICE_TYPE,
    SNAPSHOT_TYPE,
    ANALYSIS_JOB_TYPE,
    EVENT_PAYLOAD_TYPE,
    CONTROL_STATE_TYPE,
];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct AudioSpec {
    pub(crate) buses: Vec<String>,
    pub(crate) cues: Vec<String>,
    pub(crate) effects: Vec<String>,
    pub(crate) music_states: Vec<String>,
    pub(crate) layers: Vec<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AudioGraph {
    pub systems: Vec<AudioGraphSystem>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioGraphSystem {
    pub id: String,
    pub path: std::path::PathBuf,
    pub span: SourceSpan,
    pub buses: Vec<String>,
    pub cues: Vec<String>,
    pub effects: Vec<String>,
    pub music_states: Vec<String>,
    pub layers: Vec<String>,
    pub bus_items: Vec<AudioGraphItem>,
    pub cue_items: Vec<AudioGraphItem>,
    pub effect_items: Vec<AudioGraphItem>,
    pub scene_items: Vec<AudioGraphItem>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioGraphItem {
    pub id: String,
    pub name: String,
    pub span: SourceSpan,
    pub properties: BTreeMap<String, AudioGraphProperty>,
    pub source: Option<AudioGraphSource>,
    pub layers: Vec<AudioGraphItem>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioGraphProperty {
    /// `string`, `number`, `boolean`, `authoredExpression`, or `dynamic`.
    /// Dynamic expressions are never evaluated.
    pub kind: &'static str,
    pub value: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioGraphSource {
    /// `asset`, `computed`, or `unknown`.
    pub kind: &'static str,
    pub asset_path: Option<String>,
    pub loader: Option<String>,
    pub span: SourceSpan,
}

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![
        (
            TYPE_NAME.to_owned(),
            system_type(&AudioSpec::default(), false),
        ),
        (OPTIONS_TYPE.to_owned(), options_type()),
        (VOICE_TYPE.to_owned(), voice_type()),
        (SNAPSHOT_TYPE.to_owned(), snapshot_type()),
        (ANALYSIS_JOB_TYPE.to_owned(), analysis_job_type()),
        (EVENT_PAYLOAD_TYPE.to_owned(), event_payload_type()),
        (CONTROL_STATE_TYPE.to_owned(), control_state_type()),
    ]
}

pub(crate) const fn detail() -> &'static str {
    "function audioSystem(options: AudioSystemOptions): AudioSystem"
}

pub(crate) const fn documentation() -> &'static str {
    "Create a typed LÖVE audio system with buses, pooled voices, priorities, fades, music scenes, analysis, effects, and runtime insight snapshots."
}

pub(crate) const fn workflow_snippet() -> &'static str {
    "local ${1:audio} = audioSystem({\n  buses = {\n    master = { volume = 1 },\n    music = { parent = \"master\" },\n    sfx = { parent = \"master\" },\n  },\n  cues = {\n    ${2:jump} = { source = sound(\"${3:assets/audio/jump.ogg}\"), bus = \"sfx\" },\n  },\n  music = {},\n})\n\nfunction love.update(dt: number)\n  ${1:audio}:update(dt)\nend\n${0}"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuaaudio.lua")
}

fn options_type() -> Type {
    Type::table([
        ("maxVoices", TableField::optional(Type::number())),
        ("overflow", TableField::optional(overflow_type())),
        (
            "buses",
            TableField::optional(Type::dictionary(Type::string(), Type::Any)),
        ),
        (
            "cues",
            TableField::optional(Type::dictionary(Type::string(), Type::Any)),
        ),
        (
            "effects",
            TableField::optional(Type::dictionary(Type::string(), Type::Any)),
        ),
        (
            "music",
            TableField::optional(Type::dictionary(Type::string(), Type::Any)),
        ),
        ("analysis", TableField::optional(Type::Any)),
        ("driftTolerance", TableField::optional(Type::number())),
        ("analysisConfidence", TableField::optional(Type::number())),
    ])
}

fn system_type(spec: &AudioSpec, exact: bool) -> Type {
    let bus = names_type(&spec.buses, exact);
    let cue = names_type(&spec.cues, exact);
    let state = names_type(&spec.music_states, exact);
    let layer = names_type(&spec.layers, exact);
    let event = Type::union(
        [
            "voiceStarted",
            "voiceEnded",
            "voiceStolen",
            "voiceRejected",
            "fadeComplete",
            "busChanged",
            "musicTransitionScheduled",
            "musicTransitionStarted",
            "musicTransitionCompleted",
            "beat",
            "bar",
            "analysisReady",
            "analysisFailed",
            "effectUnsupported",
        ]
        .into_iter()
        .map(Type::string_literal),
    );
    let unsubscribe = Type::Function(FunctionType::new([], Type::nil()));
    let event_listener = Type::Function(FunctionType::new(
        [Type::alias(EVENT_PAYLOAD_TYPE)],
        Type::nil(),
    ));
    // The control store passes the current and previous control state.
    let control_listener = Type::Function(FunctionType::new(
        [
            Type::alias(CONTROL_STATE_TYPE),
            Type::alias(CONTROL_STATE_TYPE),
        ],
        Type::nil(),
    ));
    let transition_status = if exact {
        Type::union(
            ["started", "scheduled", "analysis-pending", "unknown-state"]
                .into_iter()
                .map(Type::string_literal),
        )
    } else {
        Type::Any
    };
    let play_status = if exact {
        Type::union(
            ["started", "stolen", "rejected"]
                .into_iter()
                .map(Type::string_literal),
        )
    } else {
        Type::Any
    };
    let play_returns = [
        Type::union([Type::alias(VOICE_TYPE), Type::nil()]),
        play_status,
    ];

    let mut system = Type::table([
        ("update", method([Type::number()], [Type::nil()])),
        ("play", method_optional([cue, Type::Any], 1, play_returns)),
        (
            "setBusVolume",
            method_optional(
                [bus.clone(), Type::number(), fade_type()],
                2,
                [Type::boolean()],
            ),
        ),
        (
            "setBusMuted",
            method([bus.clone(), Type::boolean()], [Type::boolean()]),
        ),
        (
            "pauseBus",
            method_optional([bus.clone(), fade_type()], 1, [Type::boolean()]),
        ),
        (
            "resumeBus",
            method_optional([bus.clone(), fade_type()], 1, [Type::boolean()]),
        ),
        (
            "stopBus",
            method_optional([bus, fade_type()], 1, [Type::number()]),
        ),
        (
            "setMusicState",
            method_optional([state, Type::Any], 1, [transition_status]),
        ),
        (
            "setMusicLayer",
            method_optional([layer, Type::number(), fade_type()], 2, [Type::boolean()]),
        ),
        (
            "setListenerPosition",
            method(
                [Type::number(), Type::number(), Type::number()],
                [Type::nil()],
            ),
        ),
        (
            "setListenerVelocity",
            method(
                [Type::number(), Type::number(), Type::number()],
                [Type::nil()],
            ),
        ),
        (
            "setListenerOrientation",
            method(
                [
                    Type::number(),
                    Type::number(),
                    Type::number(),
                    Type::number(),
                    Type::number(),
                    Type::number(),
                ],
                [Type::nil()],
            ),
        ),
        (
            "on",
            method(
                [event.clone(), event_listener.clone()],
                [unsubscribe.clone()],
            ),
        ),
        (
            "once",
            method([event, event_listener], [unsubscribe.clone()]),
        ),
        ("off", method([Type::Any], [Type::boolean()])),
        ("subscribe", method([control_listener], [unsubscribe])),
        ("snapshot", method([], [Type::alias(SNAPSHOT_TYPE)])),
        (
            "requestAnalysis",
            method_optional(
                [Type::string(), Type::Any],
                1,
                [Type::alias(ANALYSIS_JOB_TYPE)],
            ),
        ),
    ]);
    if let Type::Table(table) = &mut system {
        table.insert(
            "__tuaAudioBus",
            TableField::optional(names_type(&spec.buses, exact)),
        );
        table.insert(
            "__tuaAudioCue",
            TableField::optional(names_type(&spec.cues, exact)),
        );
        table.insert(
            "__tuaAudioState",
            TableField::optional(names_type(&spec.music_states, exact)),
        );
        table.insert(
            "__tuaAudioLayer",
            TableField::optional(names_type(&spec.layers, exact)),
        );
    }
    system
}

fn voice_type() -> Type {
    Type::table([
        (
            "pause",
            method_optional_on(VOICE_TYPE, [fade_type()], 0, [Type::boolean()]),
        ),
        (
            "resume",
            method_optional_on(VOICE_TYPE, [fade_type()], 0, [Type::boolean()]),
        ),
        (
            "stop",
            method_optional_on(VOICE_TYPE, [fade_type()], 0, [Type::boolean()]),
        ),
        (
            "fadeTo",
            method_on(VOICE_TYPE, [Type::number(), fade_type()], [Type::boolean()]),
        ),
        (
            "setVolume",
            method_on(VOICE_TYPE, [Type::number()], [Type::boolean()]),
        ),
        (
            "setPitch",
            method_on(VOICE_TYPE, [Type::number()], [Type::boolean()]),
        ),
        (
            "setPosition",
            method_on(
                VOICE_TYPE,
                [Type::number(), Type::number(), Type::number()],
                [Type::boolean()],
            ),
        ),
        ("isPlaying", method_on(VOICE_TYPE, [], [Type::boolean()])),
        ("status", method_on(VOICE_TYPE, [], [Type::string()])),
    ])
}

fn snapshot_type() -> Type {
    let bus = Type::table([
        ("gain", TableField::required(Type::number())),
        ("volume", TableField::required(Type::number())),
        ("muted", TableField::required(Type::boolean())),
        ("activeVoices", TableField::required(Type::number())),
        ("fading", TableField::required(Type::boolean())),
    ]);
    let music = Type::table([
        (
            "state",
            TableField::required(Type::union([Type::string(), Type::nil()])),
        ),
        (
            "pending",
            TableField::required(Type::union([Type::string(), Type::nil()])),
        ),
        (
            "position",
            TableField::required(Type::union([Type::number(), Type::nil()])),
        ),
        ("layerDrift", TableField::required(Type::number())),
        ("energy", TableField::required(Type::number())),
    ]);
    Type::table([
        ("activeVoices", TableField::required(Type::number())),
        ("pooledVoices", TableField::required(Type::number())),
        ("started", TableField::required(Type::number())),
        ("stolen", TableField::required(Type::number())),
        ("rejected", TableField::required(Type::number())),
        (
            "buses",
            TableField::required(Type::dictionary(Type::string(), bus)),
        ),
        ("music", TableField::required(music)),
        (
            "analysis",
            TableField::required(Type::dictionary(Type::string(), Type::string())),
        ),
    ])
}

fn analysis_job_type() -> Type {
    Type::table([
        ("status", method_on(ANALYSIS_JOB_TYPE, [], [Type::string()])),
        (
            "cancel",
            method_on(ANALYSIS_JOB_TYPE, [], [Type::boolean()]),
        ),
        (
            "onComplete",
            method_on(ANALYSIS_JOB_TYPE, [Type::Any], [Type::Any]),
        ),
    ])
}

fn event_payload_type() -> Type {
    Type::table([
        ("cue", TableField::optional(Type::string())),
        ("stolenCue", TableField::optional(Type::string())),
        ("bus", TableField::optional(Type::string())),
        ("state", TableField::optional(Type::string())),
        ("effect", TableField::optional(Type::string())),
        ("path", TableField::optional(Type::string())),
        ("reason", TableField::optional(Type::string())),
        ("result", TableField::optional(Type::string())),
        ("quantize", TableField::optional(Type::string())),
        ("priority", TableField::optional(Type::number())),
        ("stolenPriority", TableField::optional(Type::number())),
        ("volume", TableField::optional(Type::number())),
        ("beat", TableField::optional(Type::number())),
        ("bar", TableField::optional(Type::number())),
        ("position", TableField::optional(Type::number())),
        ("muted", TableField::optional(Type::boolean())),
        ("cached", TableField::optional(Type::boolean())),
        ("voice", TableField::optional(Type::alias(VOICE_TYPE))),
        ("analysis", TableField::optional(Type::Any)),
    ])
}

fn control_state_type() -> Type {
    Type::table([
        ("activeVoices", TableField::required(Type::number())),
        (
            "musicState",
            TableField::required(Type::union([Type::string(), Type::nil()])),
        ),
    ])
}

fn fade_type() -> Type {
    Type::union([
        Type::number(),
        Type::table([
            ("duration", TableField::required(Type::number())),
            (
                "curve",
                TableField::optional(Type::union(
                    ["linear", "smoothstep", "exponential"]
                        .into_iter()
                        .map(Type::string_literal),
                )),
            ),
        ]),
    ])
}

fn overflow_type() -> Type {
    Type::union(["steal", "reject"].into_iter().map(Type::string_literal))
}

fn names_type(names: &[String], exact: bool) -> Type {
    if !exact {
        Type::Any
    } else if names.is_empty() {
        Type::string()
    } else {
        Type::union(names.iter().cloned().map(Type::string_literal))
    }
}

fn method(
    arguments: impl IntoIterator<Item = Type>,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    method_on(TYPE_NAME, arguments, returns)
}

fn method_optional(
    arguments: impl IntoIterator<Item = Type>,
    required: usize,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    method_optional_on(TYPE_NAME, arguments, required, returns)
}

/// A method whose `self` is `owner`, such as a voice handle's methods, which
/// are called on the `AudioVoice` returned by `play`, not on the system.
fn method_on(
    owner: &str,
    arguments: impl IntoIterator<Item = Type>,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    let arguments = arguments.into_iter().collect::<Vec<_>>();
    method_optional_on(owner, arguments.clone(), arguments.len(), returns)
}

fn method_optional_on(
    owner: &str,
    arguments: impl IntoIterator<Item = Type>,
    required: usize,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    let mut parameters = vec![FunctionParameter::named("self", Type::alias(owner))];
    parameters.extend(
        arguments
            .into_iter()
            .enumerate()
            .map(|(index, ty)| FunctionParameter::named(format!("arg{}", index + 1), ty)),
    );
    TableField::required(Type::Function(FunctionType::new_signature(
        parameters,
        required + 1,
        None,
        returns,
    )))
}
