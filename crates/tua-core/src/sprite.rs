pub(crate) mod luau;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::asset::{self, AssetIndex, AssetLoaderKind, AssetMetadata, AssetValidationStatus};
use crate::inspector::{
    InspectorItem, SpriteAnimationInspection, SpriteAssetInspection, SpriteChildInspection,
    SpriteFrameInspection, SpriteFrameMetadataInspection, SpriteFrameRangeInspection,
    SpriteMarkerInspection, SpriteOriginInspection, SpriteSheetInspection,
};
use crate::types::{FunctionType, TableField, Type};
use crate::{Diagnostic, DiagnosticCode, DiagnosticSeverity, SourcePosition, SourceSpan};

pub(crate) const HELPER_NAME: &str = "spriteSheet";
pub(crate) const TYPE_NAME: &str = "SpriteSheet";
pub(crate) const CONFIG_TYPE_NAME: &str = "SpriteSheetConfig";
pub(crate) const FRAME_CONFIG_TYPE_NAME: &str = "SpriteFrameConfig";
pub(crate) const ANIMATION_CONFIG_TYPE_NAME: &str = "SpriteAnimationConfig";
pub(crate) const ANIMATION_TYPE_NAME: &str = "SpriteAnimation";
pub(crate) const PLAYER_TYPE_NAME: &str = "SpritePlayer";
pub(crate) const ORIGIN_CONFIG_TYPE_NAME: &str = "SpriteOriginConfig";
pub(crate) const RANGE_CONFIG_TYPE_NAME: &str = "SpriteFrameRangeConfig";
pub(crate) const MARKER_CONFIG_TYPE_NAME: &str = "SpriteMarkerConfig";
pub(crate) const FRAME_METADATA_CONFIG_TYPE_NAME: &str = "SpriteFrameMetadataConfig";
pub(crate) const CHILD_CONFIG_TYPE_NAME: &str = "SpriteChildConfig";

const BUILTIN_TYPE_NAMES: &[&str] = &[
    TYPE_NAME,
    CONFIG_TYPE_NAME,
    FRAME_CONFIG_TYPE_NAME,
    ANIMATION_CONFIG_TYPE_NAME,
    ANIMATION_TYPE_NAME,
    PLAYER_TYPE_NAME,
    ORIGIN_CONFIG_TYPE_NAME,
    RANGE_CONFIG_TYPE_NAME,
    MARKER_CONFIG_TYPE_NAME,
    FRAME_METADATA_CONFIG_TYPE_NAME,
    CHILD_CONFIG_TYPE_NAME,
];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct SpriteSpec {
    animations: Vec<String>,
    markers: Vec<String>,
    children: Vec<String>,
    exact: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SpriteDeclaration {
    pub(crate) name: String,
    pub(crate) image_path: Option<String>,
    pub(crate) frame: Option<SpriteFrame>,
    pub(crate) origin: SpriteOrigin,
    pub(crate) animations: Vec<SpriteAnimation>,
    pub(crate) children: Vec<SpriteChild>,
    pub(crate) span: SourceSpan,
    pub(crate) name_span: SourceSpan,
    pub(crate) image_span: Option<SourceSpan>,
    config_span: SourceSpan,
    frame_config_spans: Vec<SourceSpan>,
    origin_config_spans: Vec<SourceSpan>,
    range_config_spans: Vec<SourceSpan>,
    marker_config_spans: Vec<SourceSpan>,
    metadata_config_spans: Vec<SourceSpan>,
    children_span: Option<SourceSpan>,
    child_config_spans: Vec<SourceSpan>,
    animations_span: Option<SourceSpan>,
    animation_config_spans: Vec<SourceSpan>,
    statement_text: String,
    erased_statement_text: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SpriteFrame {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) left: u32,
    pub(crate) top: u32,
    pub(crate) border: u32,
    pub(crate) span: SourceSpan,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SpriteOrigin {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SpriteFrameRange {
    pub(crate) start_frame: u32,
    pub(crate) end_frame: u32,
    pub(crate) row: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SpriteMarker {
    pub(crate) frame: u32,
    pub(crate) name: String,
    pub(crate) span: SourceSpan,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SpriteFrameMetadata {
    pub(crate) origin: Option<SpriteOrigin>,
    pub(crate) trim_x: i32,
    pub(crate) trim_y: i32,
    pub(crate) source_width: Option<u32>,
    pub(crate) source_height: Option<u32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SpriteChild {
    pub(crate) name: String,
    pub(crate) sheet: Option<String>,
    pub(crate) initial: Option<String>,
    pub(crate) x: String,
    pub(crate) y: String,
    pub(crate) rotation: String,
    pub(crate) scale_x: String,
    pub(crate) scale_y: String,
    pub(crate) span: SourceSpan,
    pub(crate) name_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SpriteAnimation {
    pub(crate) name: String,
    pub(crate) start_frame: u32,
    pub(crate) end_frame: u32,
    pub(crate) row: u32,
    pub(crate) column: Option<u32>,
    pub(crate) ranges: Vec<SpriteFrameRange>,
    pub(crate) frame: Option<SpriteFrame>,
    pub(crate) origin: Option<SpriteOrigin>,
    pub(crate) markers: Vec<SpriteMarker>,
    pub(crate) metadata: Vec<SpriteFrameMetadata>,
    pub(crate) fps: Option<String>,
    pub(crate) durations: Option<String>,
    duration_preview: Option<String>,
    duration_values: Vec<String>,
    pub(crate) on_loop: Option<String>,
    pub(crate) looping: bool,
    pub(crate) span: SourceSpan,
    pub(crate) name_span: SourceSpan,
    pub(crate) fps_span: Option<SourceSpan>,
    pub(crate) durations_span: Option<SourceSpan>,
    has_selector_conflict: bool,
    has_timing_conflict: bool,
    has_invalid_duration: bool,
    has_loop_conflict: bool,
}

pub(crate) fn inspections(
    path: &Path,
    declarations: &[SpriteDeclaration],
    assets: &[AssetMetadata],
    asset_roots: &[PathBuf],
    asset_index: Option<&AssetIndex>,
) -> Vec<InspectorItem> {
    declarations
        .iter()
        .map(|declaration| {
            let image =
                asset_for_declaration(assets, declaration).map(|asset| SpriteAssetInspection {
                    path: asset.relative_path.clone(),
                    resolved_path: if let Some(index) = asset_index {
                        index.resolved_indexed_path(asset)
                    } else {
                        asset::resolved_asset_path(asset, asset_roots, None)
                    },
                    status: asset.status,
                    dimensions: asset.dimensions,
                    span: asset.span,
                });
            let frame = declaration.frame.map(sprite_frame_inspection);
            let animations = declaration
                .animations
                .iter()
                .map(|animation| SpriteAnimationInspection {
                    name: animation.name.clone(),
                    from: animation.start_frame,
                    to: animation.end_frame,
                    row: animation.row,
                    column: animation.column,
                    ranges: animation
                        .ranges
                        .iter()
                        .map(|range| SpriteFrameRangeInspection {
                            from: range.start_frame,
                            to: range.end_frame,
                            row: range.row,
                        })
                        .collect(),
                    frame: animation.frame.map(sprite_frame_inspection),
                    origin: sprite_origin_inspection(
                        animation.origin.unwrap_or(declaration.origin),
                    ),
                    fps: animation
                        .fps
                        .as_deref()
                        .and_then(|fps| fps.parse().ok())
                        .or_else(|| uniform_duration_fps(animation.duration_preview.as_deref()))
                        .unwrap_or(0.0),
                    durations: animation.durations.clone(),
                    duration_values: animation
                        .duration_values
                        .iter()
                        .filter_map(|duration| duration.parse().ok())
                        .collect(),
                    markers: animation
                        .markers
                        .iter()
                        .map(|marker| SpriteMarkerInspection {
                            frame: marker.frame,
                            name: marker.name.clone(),
                        })
                        .collect(),
                    metadata: animation
                        .metadata
                        .iter()
                        .map(|metadata| {
                            let frame =
                                animation
                                    .frame
                                    .or(declaration.frame)
                                    .unwrap_or(SpriteFrame {
                                        width: 0,
                                        height: 0,
                                        left: 0,
                                        top: 0,
                                        border: 0,
                                        span: animation.span,
                                    });
                            SpriteFrameMetadataInspection {
                                origin: sprite_origin_inspection(
                                    metadata
                                        .origin
                                        .or(animation.origin)
                                        .unwrap_or(declaration.origin),
                                ),
                                trim_x: metadata.trim_x,
                                trim_y: metadata.trim_y,
                                source_width: metadata.source_width.unwrap_or(frame.width),
                                source_height: metadata.source_height.unwrap_or(frame.height),
                            }
                        })
                        .collect(),
                    on_loop: animation.on_loop.as_ref().map(|on_loop| {
                        quoted_expression_value(on_loop)
                            .unwrap_or(on_loop)
                            .to_owned()
                    }),
                    looping: animation.looping,
                    span: animation.span,
                    name_span: animation.name_span,
                })
                .collect();
            let children = declaration
                .children
                .iter()
                .map(|child| SpriteChildInspection {
                    name: child.name.clone(),
                    sheet: child.sheet.clone(),
                    initial: child.initial.clone(),
                    x: child.x.clone(),
                    y: child.y.clone(),
                    rotation: child.rotation.clone(),
                    scale_x: child.scale_x.clone(),
                    scale_y: child.scale_y.clone(),
                    span: child.span,
                    name_span: child.name_span,
                })
                .collect();

            InspectorItem::SpriteSheet(SpriteSheetInspection {
                name: declaration.name.clone(),
                span: declaration.span,
                name_span: declaration.name_span,
                image,
                frame,
                origin: sprite_origin_inspection(declaration.origin),
                animations,
                children,
                diagnostics: sprite_declaration_diagnostics(path, assets, declaration),
            })
        })
        .collect()
}

fn sprite_origin_inspection(origin: SpriteOrigin) -> SpriteOriginInspection {
    SpriteOriginInspection {
        x: origin.x,
        y: origin.y,
    }
}

fn sprite_frame_inspection(frame: SpriteFrame) -> SpriteFrameInspection {
    SpriteFrameInspection {
        width: frame.width,
        height: frame.height,
        left: frame.left,
        top: frame.top,
        border: frame.border,
        span: frame.span,
    }
}

fn uniform_duration_fps(durations: Option<&str>) -> Option<f64> {
    let duration = durations?.parse::<f64>().ok()?;

    (duration > 0.0).then_some(1.0 / duration)
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/anim8.lua")
}

pub(crate) fn player_runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuasprite.lua")
}

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn sprite_sheet_type() -> Type {
    sprite_sheet_type_for_spec(&SpriteSpec::default())
}

fn sprite_sheet_type_for_spec(spec: &SpriteSpec) -> Type {
    let animation_names = spec_name_type(spec, &spec.animations);
    let child_names = spec_name_type(spec, &spec.children);
    let animations = if spec.exact {
        Type::table(spec.animations.iter().map(|name| {
            (
                name.clone(),
                TableField::required(Type::alias(ANIMATION_TYPE_NAME)),
            )
        }))
    } else {
        Type::dictionary(Type::string(), Type::alias(ANIMATION_TYPE_NAME))
    };
    let player = sprite_player_type(spec);

    Type::table([
        ("image", TableField::required(Type::alias("Image"))),
        ("grid", TableField::required(Type::Any)),
        (
            "frame",
            TableField::required(Type::alias(FRAME_CONFIG_TYPE_NAME)),
        ),
        (
            "origin",
            TableField::required(Type::alias(ORIGIN_CONFIG_TYPE_NAME)),
        ),
        ("animations", TableField::required(animations)),
        (
            "animationOrder",
            TableField::required(Type::array(animation_names.clone())),
        ),
        ("markers", TableField::required(Type::Any)),
        ("frameMetadata", TableField::required(Type::Any)),
        ("children", TableField::required(Type::Any)),
        (
            "childOrder",
            TableField::required(Type::array(child_names.clone())),
        ),
        ("origins", TableField::required(Type::Any)),
        ("looping", TableField::required(Type::Any)),
        (
            "player",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("initial", animation_names),
                ],
                1,
                [player],
            ),
        ),
    ])
}

fn sprite_animation_type() -> Type {
    Type::table([
        ("frames", TableField::required(Type::array(Type::Any))),
        (
            "durations",
            TableField::required(Type::array(Type::number())),
        ),
        (
            "intervals",
            TableField::required(Type::array(Type::number())),
        ),
        ("totalDuration", TableField::required(Type::number())),
        ("timer", TableField::required(Type::number())),
        ("position", TableField::required(Type::number())),
        ("status", TableField::required(Type::string())),
        ("flippedH", TableField::required(Type::boolean())),
        ("flippedV", TableField::required(Type::boolean())),
        (
            "update",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("dt", Type::number()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "pause",
            method_field(
                [crate::FunctionParameter::named("self", Type::Any)],
                1,
                [Type::nil()],
            ),
        ),
        (
            "resume",
            method_field(
                [crate::FunctionParameter::named("self", Type::Any)],
                1,
                [Type::nil()],
            ),
        ),
        (
            "gotoFrame",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("frame", Type::number()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "getDimensions",
            method_field(
                [crate::FunctionParameter::named("self", Type::Any)],
                1,
                [Type::number(), Type::number()],
            ),
        ),
    ])
}

fn sprite_player_type(spec: &SpriteSpec) -> Type {
    let animation_name = spec_name_type(spec, &spec.animations);
    let marker_name = spec_name_type(spec, &spec.markers);
    let child_name = spec_name_type(spec, &spec.children);
    let optional_animation_name = Type::union([animation_name.clone(), Type::nil()]);
    let marker_callback = Type::Function(FunctionType::new_signature(
        [
            crate::FunctionParameter::named("player", Type::Any),
            crate::FunctionParameter::named("marker", marker_name.clone()),
            crate::FunctionParameter::named("animation", animation_name.clone()),
            crate::FunctionParameter::named("frame", Type::number()),
        ],
        4,
        None,
        [Type::nil()],
    ));

    Type::table([
        ("name", TableField::required(optional_animation_name)),
        ("playing", TableField::required(Type::boolean())),
        ("speed", TableField::required(Type::number())),
        ("children", TableField::required(Type::Any)),
        (
            "play",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("name", animation_name.clone()),
                    crate::FunctionParameter::named("restart", Type::boolean()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "stop",
            method_field(
                [crate::FunctionParameter::named("self", Type::Any)],
                1,
                [Type::nil()],
            ),
        ),
        (
            "resume",
            method_field(
                [crate::FunctionParameter::named("self", Type::Any)],
                1,
                [Type::nil()],
            ),
        ),
        (
            "gotoAndPlay",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("name", animation_name.clone()),
                    crate::FunctionParameter::named("frame", Type::number()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "gotoAndStop",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("name", animation_name),
                    crate::FunctionParameter::named("frame", Type::number()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "seekFrame",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("frame", Type::number()),
                    crate::FunctionParameter::named("emitMarkers", Type::boolean()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "seek",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("progress", Type::number()),
                    crate::FunctionParameter::named("emitMarkers", Type::boolean()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "update",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("dt", Type::number()),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "draw",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("x", Type::number()),
                    crate::FunctionParameter::named("y", Type::number()),
                    crate::FunctionParameter::named("rotation", Type::number()),
                    crate::FunctionParameter::named("scaleX", Type::number()),
                    crate::FunctionParameter::named("scaleY", Type::number()),
                    crate::FunctionParameter::named("originX", Type::number()),
                    crate::FunctionParameter::named("originY", Type::number()),
                    crate::FunctionParameter::named("shearX", Type::number()),
                    crate::FunctionParameter::named("shearY", Type::number()),
                ],
                3,
                [Type::nil()],
            ),
        ),
        (
            "addToBatch",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("batch", Type::alias("SpriteBatch")),
                    crate::FunctionParameter::named("x", Type::number()),
                    crate::FunctionParameter::named("y", Type::number()),
                    crate::FunctionParameter::named("rotation", Type::number()),
                    crate::FunctionParameter::named("scaleX", Type::number()),
                    crate::FunctionParameter::named("scaleY", Type::number()),
                    crate::FunctionParameter::named("originX", Type::number()),
                    crate::FunctionParameter::named("originY", Type::number()),
                    crate::FunctionParameter::named("shearX", Type::number()),
                    crate::FunctionParameter::named("shearY", Type::number()),
                ],
                4,
                [Type::union([Type::number(), Type::nil()])],
            ),
        ),
        (
            "on",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("marker", marker_name.clone()),
                    crate::FunctionParameter::named("callback", marker_callback),
                ],
                3,
                [Type::nil()],
            ),
        ),
        (
            "off",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("marker", marker_name),
                ],
                2,
                [Type::nil()],
            ),
        ),
        (
            "child",
            method_field(
                [
                    crate::FunctionParameter::named("self", Type::Any),
                    crate::FunctionParameter::named("name", child_name),
                ],
                2,
                [Type::alias(PLAYER_TYPE_NAME)],
            ),
        ),
    ])
}

fn method_field(
    parameters: impl IntoIterator<Item = crate::FunctionParameter>,
    required_parameter_count: usize,
    returns: impl IntoIterator<Item = Type>,
) -> TableField {
    TableField::required(Type::Function(FunctionType::new_signature(
        parameters,
        required_parameter_count,
        None,
        returns,
    )))
}

/// Name parameters for one declared sheet are its exact names. The built-in
/// `SpriteSheet` and `SpritePlayer` aliases have no exact spec: they are the
/// types every declared sheet and player must be assignable to, as with a
/// nested clip's `sheet` or a `SpritePlayer` parameter. Function parameters are
/// contravariant, so `play(name: string)` would reject a player whose `play`
/// accepts only `"idle"`; those aliases accept any name instead.
fn spec_name_type(spec: &SpriteSpec, values: &[String]) -> Type {
    if spec.exact {
        literal_union_or_string(values)
    } else {
        Type::Any
    }
}

fn literal_union_or_string(values: &[String]) -> Type {
    match values {
        [] => Type::string(),
        [value] => Type::string_literal(value),
        _ => Type::union(values.iter().map(Type::string_literal)),
    }
}

pub(crate) fn builtin_aliases() -> Vec<(String, Type)> {
    vec![
        (TYPE_NAME.to_owned(), sprite_sheet_type()),
        (ANIMATION_TYPE_NAME.to_owned(), sprite_animation_type()),
        (
            PLAYER_TYPE_NAME.to_owned(),
            sprite_player_type(&SpriteSpec::default()),
        ),
        (CONFIG_TYPE_NAME.to_owned(), sprite_sheet_config_type()),
        (
            FRAME_CONFIG_TYPE_NAME.to_owned(),
            sprite_frame_config_type(),
        ),
        (
            ANIMATION_CONFIG_TYPE_NAME.to_owned(),
            sprite_animation_config_type(),
        ),
        (
            ORIGIN_CONFIG_TYPE_NAME.to_owned(),
            sprite_origin_config_type(),
        ),
        (
            RANGE_CONFIG_TYPE_NAME.to_owned(),
            sprite_frame_range_config_type(),
        ),
        (
            MARKER_CONFIG_TYPE_NAME.to_owned(),
            sprite_marker_config_type(),
        ),
        (
            FRAME_METADATA_CONFIG_TYPE_NAME.to_owned(),
            sprite_frame_metadata_config_type(),
        ),
        (
            CHILD_CONFIG_TYPE_NAME.to_owned(),
            sprite_child_config_type(),
        ),
    ]
}

fn sprite_sheet_config_type() -> Type {
    Type::table([
        ("image", TableField::required(Type::string())),
        (
            "frame",
            TableField::required(Type::alias(FRAME_CONFIG_TYPE_NAME)),
        ),
        (
            "origin",
            TableField::optional(Type::alias(ORIGIN_CONFIG_TYPE_NAME)),
        ),
        (
            "animations",
            TableField::required(Type::dictionary(
                Type::string(),
                Type::alias(ANIMATION_CONFIG_TYPE_NAME),
            )),
        ),
        (
            "children",
            TableField::optional(Type::dictionary(
                Type::string(),
                Type::alias(CHILD_CONFIG_TYPE_NAME),
            )),
        ),
    ])
}

fn sprite_frame_config_type() -> Type {
    Type::table([
        ("width", TableField::required(Type::number())),
        ("height", TableField::required(Type::number())),
        ("left", TableField::optional(Type::number())),
        ("top", TableField::optional(Type::number())),
        ("border", TableField::optional(Type::number())),
    ])
}

fn sprite_origin_config_type() -> Type {
    Type::table([
        ("x", TableField::optional(Type::number())),
        ("y", TableField::optional(Type::number())),
    ])
}

fn sprite_frame_range_config_type() -> Type {
    Type::table([
        ("from", TableField::optional(Type::number())),
        ("to", TableField::optional(Type::number())),
        ("column", TableField::optional(Type::number())),
        ("row", TableField::optional(Type::number())),
    ])
}

fn sprite_marker_config_type() -> Type {
    Type::table([
        ("frame", TableField::required(Type::number())),
        ("name", TableField::required(Type::string())),
    ])
}

fn sprite_frame_metadata_config_type() -> Type {
    Type::table([
        (
            "origin",
            TableField::optional(Type::alias(ORIGIN_CONFIG_TYPE_NAME)),
        ),
        ("trimX", TableField::optional(Type::number())),
        ("trimY", TableField::optional(Type::number())),
        ("sourceWidth", TableField::optional(Type::number())),
        ("sourceHeight", TableField::optional(Type::number())),
    ])
}

fn sprite_child_config_type() -> Type {
    Type::table([
        ("sheet", TableField::required(Type::alias(TYPE_NAME))),
        ("initial", TableField::optional(Type::string())),
        ("x", TableField::optional(Type::number())),
        ("y", TableField::optional(Type::number())),
        ("rotation", TableField::optional(Type::number())),
        ("scaleX", TableField::optional(Type::number())),
        ("scaleY", TableField::optional(Type::number())),
    ])
}

fn sprite_animation_config_type() -> Type {
    Type::table([
        ("from", TableField::optional(Type::number())),
        ("to", TableField::optional(Type::number())),
        ("column", TableField::optional(Type::number())),
        ("row", TableField::optional(Type::number())),
        (
            "frames",
            TableField::optional(Type::array(Type::alias(RANGE_CONFIG_TYPE_NAME))),
        ),
        (
            "frame",
            TableField::optional(Type::alias(FRAME_CONFIG_TYPE_NAME)),
        ),
        (
            "origin",
            TableField::optional(Type::alias(ORIGIN_CONFIG_TYPE_NAME)),
        ),
        (
            "markers",
            TableField::optional(Type::array(Type::alias(MARKER_CONFIG_TYPE_NAME))),
        ),
        (
            "metadata",
            TableField::optional(Type::array(Type::alias(FRAME_METADATA_CONFIG_TYPE_NAME))),
        ),
        ("fps", TableField::optional(Type::number())),
        ("durations", TableField::optional(Type::Any)),
        (
            "onLoop",
            TableField::optional(Type::union([
                Type::string(),
                Type::Function(FunctionType::new_signature(
                    [
                        crate::FunctionParameter::named("animation", Type::Any),
                        crate::FunctionParameter::named("loops", Type::number()),
                    ],
                    2,
                    None,
                    [Type::Any],
                )),
            ])),
        ),
        ("loop", TableField::optional(Type::boolean())),
    ])
}

pub(crate) const fn detail() -> &'static str {
    "function spriteSheet(config: SpriteSheetConfig): SpriteSheet"
}

pub(crate) const fn documentation() -> &'static str {
    "Creates a LOVE sprite sheet structure from a typed table literal and lowers to bundled anim8-backed Lua."
}

pub(crate) const fn sprite_sheet_snippet() -> &'static str {
    "local ${1:Player} = spriteSheet({\n  image = \"${2:assets/player.png}\",\n  frame = { width = ${3:16}, height = ${4:16}, left = ${5:0}, top = ${6:0}, border = ${7:0} },\n  animations = {\n    ${8:idle} = { from = ${9:0}, to = ${10:3}, row = ${11:0}, fps = ${12:8} },\n  },\n})"
}

fn frame_range_len(range: &SpriteFrameRange) -> usize {
    range.start_frame.abs_diff(range.end_frame) as usize + 1
}

fn quoted_expression_value(expression: &str) -> Option<&str> {
    let expression = expression.trim();
    let quote = expression.chars().next()?;

    matches!(quote, '\'' | '"')
        .then(|| expression.strip_prefix(quote)?.strip_suffix(quote))
        .flatten()
}

fn sprite_declaration_diagnostics(
    path: &Path,
    assets: &[AssetMetadata],
    declaration: &SpriteDeclaration,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    if declaration.image_path.is_none() {
        diagnostics.push(sprite_diagnostic(
            path,
            declaration.span,
            "sprite sheet requires an image string path",
        ));
    } else if let Some(image_span) = declaration.image_span {
        if let Some(asset) = asset_for_declaration(assets, declaration) {
            match asset.status {
                AssetValidationStatus::Missing => diagnostics.push(sprite_diagnostic(
                    path,
                    image_span,
                    format!("missing sprite image asset `{}`", asset.relative_path),
                )),
                AssetValidationStatus::UnsupportedExtension => diagnostics.push(sprite_diagnostic(
                    path,
                    image_span,
                    format!(
                        "unsupported sprite image extension for `{}`",
                        asset.relative_path
                    ),
                )),
                AssetValidationStatus::WrongKind => diagnostics.push(sprite_diagnostic(
                    path,
                    image_span,
                    format!(
                        "sprite image `{}` is not an image asset",
                        asset.relative_path
                    ),
                )),
                AssetValidationStatus::PathCaseMismatch => diagnostics.push(
                    Diagnostic::new(
                        path,
                        image_span.start.line,
                        image_span.start.column,
                        DiagnosticSeverity::Warning,
                        format!(
                            "asset path casing `{}` does not match the filesystem path `{}`",
                            asset.relative_path,
                            asset
                                .canonical_path
                                .as_deref()
                                .unwrap_or(&asset.relative_path)
                        ),
                    )
                    .with_code(DiagnosticCode::ASSET_PATH_CASE),
                ),
                AssetValidationStatus::Valid | AssetValidationStatus::Unchecked => {}
            }
        }
    }

    if let Some(frame) = declaration.frame {
        validate_frame(path, frame, "sprite frame", &mut diagnostics);
    } else {
        diagnostics.push(sprite_diagnostic(
            path,
            declaration.span,
            "sprite sheet requires frame width and height",
        ));
    }

    if declaration.animations.is_empty() {
        diagnostics.push(sprite_diagnostic(
            path,
            declaration.span,
            "sprite sheet requires at least one animation",
        ));
    }

    let mut animation_names = BTreeSet::new();

    for animation in &declaration.animations {
        if !animation_names.insert(animation.name.as_str()) {
            diagnostics.push(sprite_diagnostic(
                path,
                animation.name_span,
                format!(
                    "sprite animation `{}` is defined more than once",
                    animation.name
                ),
            ));
        }

        for range in &animation.ranges {
            if range.end_frame < range.start_frame {
                diagnostics.push(sprite_diagnostic(
                    path,
                    animation.span,
                    format!(
                        "sprite animation `{}` has invalid frame range {}..{}",
                        animation.name, range.start_frame, range.end_frame
                    ),
                ));
            }
        }

        if animation.has_selector_conflict {
            diagnostics.push(sprite_diagnostic(
                path,
                animation.span,
                format!(
                    "sprite animation `{}` cannot combine `column` with `from`/`to`, or `frames` with top-level selectors",
                    animation.name
                ),
            ));
        }

        if animation.has_timing_conflict {
            diagnostics.push(sprite_diagnostic(
                path,
                animation.span,
                format!(
                    "sprite animation `{}` cannot combine `fps` with `durations`",
                    animation.name
                ),
            ));
        }

        if animation.has_loop_conflict {
            diagnostics.push(sprite_diagnostic(
                path,
                animation.span,
                format!(
                    "sprite animation `{}` cannot combine `loop` with `onLoop`",
                    animation.name
                ),
            ));
        }

        if let (Some(fps), Some(fps_span)) = (&animation.fps, animation.fps_span) {
            if fps.parse::<f64>().ok().is_none_or(|fps| fps <= 0.0) {
                diagnostics.push(sprite_diagnostic(
                    path,
                    fps_span,
                    format!(
                        "sprite animation `{}` fps must be greater than zero",
                        animation.name
                    ),
                ));
            }
        }

        if let (Some(durations), Some(durations_span)) =
            (&animation.durations, animation.durations_span)
        {
            if animation.has_invalid_duration
                || durations
                    .parse::<f64>()
                    .ok()
                    .is_some_and(|duration| duration <= 0.0)
            {
                diagnostics.push(sprite_diagnostic(
                    path,
                    durations_span,
                    format!(
                        "sprite animation `{}` durations must be greater than zero",
                        animation.name
                    ),
                ));
            }
        }

        if let Some(frame) = animation.frame {
            validate_frame(
                path,
                frame,
                &format!("sprite animation `{}` frame", animation.name),
                &mut diagnostics,
            );
        }

        let frame_count = animation.ranges.iter().map(frame_range_len).sum::<usize>();
        if !animation.metadata.is_empty() && animation.metadata.len() != frame_count {
            diagnostics.push(sprite_diagnostic(
                path,
                animation.span,
                format!(
                    "sprite animation `{}` has {} metadata entries, but the animation has {} frame(s)",
                    animation.name,
                    animation.metadata.len(),
                    frame_count
                ),
            ));
        }
        if animation
            .metadata
            .iter()
            .any(|metadata| metadata.source_width == Some(0) || metadata.source_height == Some(0))
        {
            diagnostics.push(sprite_diagnostic(
                path,
                animation.span,
                format!(
                    "sprite animation `{}` metadata source size must be greater than zero",
                    animation.name
                ),
            ));
        }
        for marker in &animation.markers {
            if marker.frame as usize >= frame_count {
                diagnostics.push(sprite_diagnostic(
                    path,
                    marker.span,
                    format!(
                        "sprite animation `{}` marker `{}` targets frame {}, but the animation has {} frame(s)",
                        animation.name, marker.name, marker.frame, frame_count
                    ),
                ));
            }
        }
    }

    let mut child_names = BTreeSet::new();
    for child in &declaration.children {
        if !child_names.insert(child.name.as_str()) {
            diagnostics.push(sprite_diagnostic(
                path,
                child.name_span,
                format!("sprite child `{}` is defined more than once", child.name),
            ));
        }
        if child.sheet.is_none() {
            diagnostics.push(sprite_diagnostic(
                path,
                child.span,
                format!("sprite child `{}` requires a `sheet`", child.name),
            ));
        }
    }

    diagnostics
}

fn validate_frame(path: &Path, frame: SpriteFrame, label: &str, diagnostics: &mut Vec<Diagnostic>) {
    if frame.width == 0 || frame.height == 0 {
        diagnostics.push(sprite_diagnostic(
            path,
            frame.span,
            format!("{label} size must be greater than zero"),
        ));
    }
}

fn asset_for_declaration<'a>(
    assets: &'a [AssetMetadata],
    declaration: &SpriteDeclaration,
) -> Option<&'a AssetMetadata> {
    let image_span = declaration.image_span?;

    assets.iter().find(|asset| {
        asset.kind == AssetLoaderKind::Image
            && asset.span == image_span
            && Some(asset.relative_path.as_str()) == declaration.image_path.as_deref()
    })
}

fn sprite_diagnostic(path: &Path, span: SourceSpan, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(
        path,
        span.start.line,
        span.start.column,
        DiagnosticSeverity::Error,
        message,
    )
    .with_code(DiagnosticCode::DOMAIN_SPRITE)
}

fn span_contains_position(span: SourceSpan, position: SourcePosition) -> bool {
    position_key(span.start) <= position_key(position)
        && position_key(position) <= position_key(span.end)
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}
