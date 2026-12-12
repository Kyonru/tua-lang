//! Native Luau source facts projected into the existing, domain-only sprite
//! geometry model. This is not a second parser or a language type engine.
use super::*;
use crate::analysis::luau_spike::{AuthoredLines, LuauSpan};
use serde::{Deserialize, Serialize};

const MAX_FRAMES: usize = 65_536;
const MAX_DURATION_OPERATIONS: usize = MAX_FRAMES * 4;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSpritePreviewFact {
    pub call_span: LuauSpan,
    pub name_span: LuauSpan,
    pub name: String,
    pub config: LuauSpriteNode,
    pub truncated: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSpriteNode {
    pub span: LuauSpan,
    pub expression_span: LuauSpan,
    #[serde(flatten)]
    pub kind: LuauSpriteValue,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LuauSpriteValue {
    Table { items: Vec<LuauSpriteEntry> },
    Number { value: serde_json::Number },
    String { value: String },
    Boolean { value: bool },
    Nil,
    Bytes,
    NonfiniteNumber,
    Expression,
    Unqualified,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct LuauSpriteEntry {
    pub key: Option<LuauSpriteNode>,
    pub value: LuauSpriteNode,
}

impl LuauSpriteNode {
    pub fn items(&self) -> Option<&[LuauSpriteEntry]> {
        match &self.kind {
            LuauSpriteValue::Table { items } => Some(items),
            _ => None,
        }
    }

    pub fn field(&self, name: &str) -> Option<&Self> {
        self.items()?
            .iter()
            .rev()
            .find_map(|entry| (entry.key.as_ref()?.string()? == name).then_some(&entry.value))
    }

    pub fn string(&self) -> Option<&str> {
        match &self.kind {
            LuauSpriteValue::String { value } => Some(value),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match &self.kind {
            LuauSpriteValue::Number { value } => value.as_f64().filter(|number| number.is_finite()),
            _ => None,
        }
    }

    fn boolean(&self) -> Option<bool> {
        match self.kind {
            LuauSpriteValue::Boolean { value } => Some(value),
            _ => None,
        }
    }

    fn present(&self, name: &str) -> Option<&Self> {
        self.field(name)
            .filter(|node| !matches!(node.kind, LuauSpriteValue::Nil))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ProjectedSprite {
    declaration: SpriteDeclaration,
    extra_diagnostics: Vec<Diagnostic>,
    source_tables: Vec<SourceSpan>,
}

struct Projection<'a> {
    path: &'a Path,
    source: &'a str,
    lines: AuthoredLines<'a>,
    offsets: Vec<usize>,
    diagnostics: Vec<Diagnostic>,
    frame_budget: usize,
    duration_budget: usize,
}

impl<'a> Projection<'a> {
    fn new(path: &'a Path, source: &'a str) -> Self {
        let mut offsets = vec![0];
        offsets.extend(
            source
                .bytes()
                .enumerate()
                .filter_map(|(index, byte)| (byte == b'\n').then_some(index + 1)),
        );
        Self {
            path,
            source,
            lines: AuthoredLines::new(source),
            offsets,
            diagnostics: Vec::new(),
            frame_budget: MAX_FRAMES,
            duration_budget: MAX_DURATION_OPERATIONS,
        }
    }

    fn span(&self, node: &LuauSpriteNode) -> Option<SourceSpan> {
        self.lines.span(node.span)
    }

    fn text(&self, node: &LuauSpriteNode) -> Option<String> {
        let span = node.expression_span;
        let start = self
            .offsets
            .get(span.start.0 as usize)?
            .checked_add(span.start.1 as usize)?;
        let end = self
            .offsets
            .get(span.end.0 as usize)?
            .checked_add(span.end.1 as usize)?;
        Some(self.source.get(start..end)?.to_owned())
    }

    fn report(&mut self, node: &LuauSpriteNode, message: impl Into<String>) {
        if let Some(span) = self.span(node) {
            self.diagnostics
                .push(sprite_diagnostic(self.path, span, message).with_range(
                    span.start.line,
                    span.start.column,
                    span.end.line,
                    span.end.column,
                ));
        }
    }

    fn integer(&mut self, node: &LuauSpriteNode, label: &str, min: f64, max: f64) -> Option<f64> {
        let result = node
            .number()
            .filter(|number| number.fract() == 0.0 && *number >= min && *number <= max);
        if result.is_none() {
            self.report(
                node,
                format!("{label} must be a source-static integer between {min} and {max}"),
            );
        }
        result
    }

    fn unsigned(&mut self, table: &LuauSpriteNode, key: &str, default: Option<u32>) -> Option<u32> {
        match table.present(key) {
            Some(value) => self
                .integer(value, key, 0.0, f64::from(u32::MAX))
                .map(|value| value as u32),
            None => default,
        }
    }

    fn signed(&mut self, table: &LuauSpriteNode, key: &str, default: i32) -> Option<i32> {
        match table.present(key) {
            Some(value) => self
                .integer(value, key, f64::from(i32::MIN), f64::from(i32::MAX))
                .map(|value| value as i32),
            None => Some(default),
        }
    }

    fn frame(&mut self, table: &LuauSpriteNode) -> Option<SpriteFrame> {
        if table.items().is_none() {
            self.report(table, "sprite frame must have source-static geometry");
            return None;
        }
        Some(SpriteFrame {
            width: self.unsigned(table, "width", None)?,
            height: self.unsigned(table, "height", None)?,
            left: self.unsigned(table, "left", Some(0))?,
            top: self.unsigned(table, "top", Some(0))?,
            border: self.unsigned(table, "border", Some(0))?,
            span: self.span(table)?,
        })
    }

    fn origin(&mut self, table: &LuauSpriteNode) -> Option<SpriteOrigin> {
        if table.items().is_none() {
            self.report(table, "sprite origin must have source-static coordinates");
            return None;
        }
        Some(SpriteOrigin {
            x: self.signed(table, "x", 0)?,
            y: self.signed(table, "y", 0)?,
        })
    }

    fn range(&mut self, table: &LuauSpriteNode) -> Option<(SpriteFrameRange, Option<u32>)> {
        if table.items().is_none() {
            self.report(table, "sprite frame selector must be a source-static table");
            return None;
        }
        let column = table.present("column");
        let from = table.present("from");
        let to = table.present("to");
        let row = self.unsigned(table, "row", Some(0))?;
        if column.is_some() && (from.is_some() || to.is_some()) {
            self.report(
                table,
                "sprite frame selector cannot combine column with from/to",
            );
        }
        let column = match column {
            Some(value) => Some(self.integer(value, "column", 0.0, f64::from(u32::MAX))? as u32),
            None => None,
        };
        let (start_frame, end_frame) = if let Some(column) = column {
            (column, column)
        } else if from.is_some() && to.is_some() {
            (
                self.unsigned(table, "from", None)?,
                self.unsigned(table, "to", None)?,
            )
        } else {
            self.report(table, "sprite animation requires column or both from/to");
            return None;
        };
        Some((
            SpriteFrameRange {
                start_frame,
                end_frame,
                row,
            },
            column,
        ))
    }

    /// The runtime uses ipairs for these lists. Honor explicit integer keys
    /// and authored list positions rather than assuming source field order.
    fn list<'b>(&mut self, table: &'b LuauSpriteNode) -> Option<Vec<&'b LuauSpriteNode>> {
        let Some(items) = table.items() else {
            self.report(table, "sprite configuration list must be source-static");
            return None;
        };
        let mut entries = std::collections::BTreeMap::new();
        let mut sequential = 0usize;
        let mut valid = true;
        for item in items {
            let index = if let Some(key) = &item.key {
                match self.integer(key, "sprite list index", 1.0, items.len() as f64) {
                    Some(value) => value as usize,
                    None => {
                        valid = false;
                        continue;
                    }
                }
            } else {
                sequential += 1;
                sequential
            };
            // Actual Lua constructors apply the last assignment for a key.
            entries.insert(index, &item.value);
        }
        if !valid || entries.keys().copied().ne(1..=entries.len()) {
            self.report(
                table,
                "sprite configuration list must be dense from index 1",
            );
            return None;
        }
        Some(entries.into_values().collect())
    }

    fn markers(&mut self, table: &LuauSpriteNode) -> Vec<SpriteMarker> {
        self.list(table)
            .into_iter()
            .flatten()
            .filter_map(|marker| {
                let frame = self.unsigned(marker, "frame", None)?;
                let name = marker.present("name")?;
                let Some(value) = name.string() else {
                    self.report(
                        name,
                        "sprite marker name must be a source-static UTF-8 string",
                    );
                    return None;
                };
                Some(SpriteMarker {
                    frame,
                    name: value.into(),
                    span: self.span(name)?,
                })
            })
            .collect()
    }

    fn metadata(&mut self, table: &LuauSpriteNode) -> Vec<SpriteFrameMetadata> {
        self.list(table)
            .into_iter()
            .flatten()
            .filter_map(|metadata| {
                let origin = metadata
                    .present("origin")
                    .and_then(|origin| self.origin(origin));
                let trim_x = self.signed(metadata, "trimX", 0)?;
                let trim_y = self.signed(metadata, "trimY", 0)?;
                let source_width = metadata
                    .present("sourceWidth")
                    .and_then(|_| self.unsigned(metadata, "sourceWidth", None));
                let source_height = metadata
                    .present("sourceHeight")
                    .and_then(|_| self.unsigned(metadata, "sourceHeight", None));
                Some(SpriteFrameMetadata {
                    origin,
                    trim_x,
                    trim_y,
                    source_width,
                    source_height,
                })
            })
            .collect()
    }

    fn duration_values(
        &mut self,
        node: &LuauSpriteNode,
        frames: usize,
    ) -> (Vec<String>, Option<String>, bool) {
        if let Some(value) = node.number() {
            if value > 0.0 {
                return (
                    vec![value.to_string(); frames],
                    Some(value.to_string()),
                    false,
                );
            }
            return (Vec::new(), Some(value.to_string()), true);
        }
        let Some(items) = node.items() else {
            if matches!(node.kind, LuauSpriteValue::NonfiniteNumber) {
                return (Vec::new(), None, true);
            }
            // Runtime-computed durations remain ordinary numeric/table values.
            // Do not invent effective timing for statically unknown values.
            return (Vec::new(), None, false);
        };
        let mut values = vec![None; frames];
        let mut sequential = 0i64;
        let mut first = None;
        let mut invalid = false;
        let mut dynamic = false;
        let mut conflicting = false;
        for item in items {
            let Some(duration) = item.value.number() else {
                if matches!(item.value.kind, LuauSpriteValue::NonfiniteNumber) {
                    invalid = true;
                } else {
                    dynamic = true;
                }
                continue;
            };
            if duration <= 0.0 {
                invalid = true;
                continue;
            }
            if first.is_none() {
                first = Some(duration.to_string());
            }
            let range = match &item.key {
                None => {
                    sequential += 1;
                    Some((sequential, sequential))
                }
                Some(key) => key
                    .string()
                    .and_then(|text| {
                        let compact: String = text
                            .chars()
                            .filter(|character| !character.is_whitespace())
                            .collect();
                        let (start, end) = compact.split_once('-')?;
                        if start.is_empty()
                            || end.is_empty()
                            || !start.bytes().all(|byte| byte.is_ascii_digit())
                            || !end.bytes().all(|byte| byte.is_ascii_digit())
                        {
                            return None;
                        }
                        Some((start.parse().ok()?, end.parse().ok()?))
                    })
                    .or_else(|| {
                        let number = key.number()?;
                        (number.fract() == 0.0 && number >= 1.0 && number <= i64::MAX as f64)
                            .then_some((number as i64, number as i64))
                    }),
            };
            let Some((start, end)) = range else {
                if !item
                    .key
                    .as_ref()
                    .is_some_and(|key| matches!(key.kind, LuauSpriteValue::Expression))
                {
                    self.report(
                        &item.value,
                        "sprite duration keys must be positive frame indexes or ranges",
                    );
                }
                dynamic = true;
                continue;
            };
            if start < 1 || end < 1 {
                self.report(&item.value, "sprite duration frame indexes are one-based");
                continue;
            }
            // anim8 accepts ranges above the required frame count. Only
            // actual rendered frames enter the preview; avoid an unbounded
            // expansion from an otherwise valid large key.
            let low = start.min(end).min(frames as i64 + 1);
            let high = start.max(end).min(frames as i64);
            let operations = if high >= low {
                (high - low + 1) as usize
            } else {
                0
            };
            if operations > self.duration_budget {
                self.report(
                    node,
                    "sprite duration ranges exceed their bounded static qualification limit",
                );
                dynamic = true;
                break;
            }
            self.duration_budget -= operations;
            for index in low..=high {
                let slot = &mut values[(index - 1) as usize];
                if slot.is_some_and(|previous: f64| previous != duration) {
                    conflicting = true;
                }
                *slot = Some(duration);
            }
        }
        if conflicting {
            self.report(
                node,
                "overlapping sprite duration ranges have conflicting values",
            );
        }
        if !invalid && !dynamic && values.iter().any(Option::is_none) {
            self.report(node, "sprite durations must cover every animation frame");
        }
        let values = if dynamic || invalid || conflicting {
            Vec::new()
        } else {
            values
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default()
                .into_iter()
                .map(|duration| duration.to_string())
                .collect()
        };
        (
            values,
            if dynamic || invalid || conflicting {
                None
            } else {
                first
            },
            invalid,
        )
    }

    fn animation(&mut self, entry: &LuauSpriteEntry) -> Option<SpriteAnimation> {
        let key = entry.key.as_ref()?;
        let name = key.string()?.to_owned();
        let table = &entry.value;
        if table.items().is_none() {
            self.report(
                table,
                "sprite animation requires a source-static configuration table",
            );
            return None;
        }
        let explicit = table.present("frames");
        let has_top = ["column", "from", "to", "row"]
            .iter()
            .any(|key| table.present(key).is_some());
        let conflict = explicit.is_some() && has_top;
        let (ranges, column) = if let Some(list) = explicit {
            let ranges = self
                .list(list)?
                .into_iter()
                .filter_map(|range| self.range(range).map(|(range, _)| range))
                .collect::<Vec<_>>();
            if ranges.is_empty() {
                self.report(list, "sprite animation requires at least one frame range");
            }
            (ranges, None)
        } else {
            let (range, column) = self.range(table)?;
            (vec![range], column)
        };
        let first = *ranges.first()?;
        let frames = ranges.iter().try_fold(0usize, |sum, range| {
            sum.checked_add(
                usize::try_from(u64::from(range.start_frame.abs_diff(range.end_frame)) + 1).ok()?,
            )
        });
        let Some(frames) = frames.filter(|frames| *frames <= self.frame_budget) else {
            self.report(
                table,
                "sprite animation exceeds the bounded static frame qualification limit",
            );
            return None;
        };
        self.frame_budget -= frames;
        let fps_node = table.present("fps");
        let durations_node = table.present("durations");
        if fps_node.is_none() && durations_node.is_none() {
            self.report(table, "sprite animation requires fps or durations");
            return None;
        }
        let fps = fps_node.and_then(|node| {
            let value = node.number();
            if value.is_none() {
                self.report(node, "sprite fps must be a source-static finite number");
            } else if value.is_some_and(|fps| fps > 0.0 && !(1.0 / fps).is_finite()) {
                self.report(
                    node,
                    "sprite fps must yield a finite positive frame duration",
                );
            }
            value.map(|value| value.to_string())
        });
        let durations = durations_node.and_then(|node| self.text(node));
        let (duration_values, duration_preview, has_invalid_duration) =
            if let Some(node) = durations_node {
                self.duration_values(node, frames)
            } else {
                let values = fps_node
                    .and_then(LuauSpriteNode::number)
                    .filter(|value| *value > 0.0 && (1.0 / value).is_finite())
                    .map(|value| vec![(1.0 / value).to_string(); frames])
                    .unwrap_or_default();
                (values, None, false)
            };
        let on_loop = table.present("onLoop").and_then(|node| {
            // Preserve a decoded literal method name in the common model
            // instead of relying on its raw quote/escape syntax.
            node.string()
                .map(|value| format!("\"{value}\""))
                .or_else(|| self.text(node))
        });
        let looping = table
            .present("onLoop")
            .and_then(LuauSpriteNode::string)
            .map(|method| !matches!(method, "pauseAtEnd" | "pauseAtStart" | "pause"))
            .unwrap_or_else(|| {
                table
                    .present("loop")
                    .and_then(LuauSpriteNode::boolean)
                    .unwrap_or(true)
            });
        let frame = table.present("frame").and_then(|frame| self.frame(frame));
        let origin = table
            .present("origin")
            .and_then(|origin| self.origin(origin));
        let markers = table
            .present("markers")
            .map(|markers| self.markers(markers))
            .unwrap_or_default();
        let metadata = table
            .present("metadata")
            .map(|metadata| self.metadata(metadata))
            .unwrap_or_default();
        Some(SpriteAnimation {
            name,
            start_frame: first.start_frame,
            end_frame: first.end_frame,
            row: first.row,
            column,
            ranges,
            frame,
            origin,
            markers,
            metadata,
            fps,
            durations,
            duration_preview,
            duration_values,
            on_loop,
            looping,
            span: self.span(table)?,
            name_span: self.span(key)?,
            fps_span: fps_node.and_then(|node| self.span(node)),
            durations_span: durations_node.and_then(|node| self.span(node)),
            has_selector_conflict: conflict,
            has_timing_conflict: fps_node.is_some() && durations_node.is_some(),
            has_invalid_duration,
            has_loop_conflict: table.present("onLoop").is_some() && table.present("loop").is_some(),
        })
    }

    fn child(&self, entry: &LuauSpriteEntry) -> Option<SpriteChild> {
        let key = entry.key.as_ref()?;
        let name = key.string()?.to_owned();
        let table = &entry.value;
        let text = |key| table.present(key).and_then(|node| self.text(node));
        Some(SpriteChild {
            name,
            sheet: text("sheet"),
            initial: text("initial"),
            x: text("x").unwrap_or_else(|| "0".into()),
            y: text("y").unwrap_or_else(|| "0".into()),
            rotation: text("rotation").unwrap_or_else(|| "0".into()),
            scale_x: text("scaleX").unwrap_or_else(|| "1".into()),
            scale_y: text("scaleY").unwrap_or_else(|| "1".into()),
            span: self.span(table)?,
            name_span: self.span(key)?,
        })
    }
}

pub(crate) fn project(
    path: &Path,
    source: &str,
    facts: &[LuauSpritePreviewFact],
) -> Vec<ProjectedSprite> {
    let mut projection = Projection::new(path, source);
    facts
        .iter()
        .filter_map(|fact| {
            let config = &fact.config;
            let call_span = projection.lines.span(fact.call_span)?;
            let name_span = projection.lines.span(fact.name_span)?;
            let span = SourceSpan {
                start: if position_key(name_span.start) < position_key(call_span.start) {
                    name_span.start
                } else {
                    call_span.start
                },
                end: call_span.end,
            };
            if fact.truncated {
                projection.report(
                    config,
                    "sprite static configuration exceeds its capture bound",
                );
            }
            let image = config.present("image");
            let image_path = image.and_then(LuauSpriteNode::string).map(str::to_owned);
            if image_path.is_none() {
                if let Some(image) = image {
                    projection.report(
                        image,
                        "sprite image path must be a source-static UTF-8 string",
                    );
                }
            }
            let image_span = image.and_then(|node| projection.span(node));
            let frame = config
                .present("frame")
                .and_then(|node| projection.frame(node));
            let origin = config
                .present("origin")
                .and_then(|node| projection.origin(node))
                .unwrap_or_default();
            let animations = config
                .present("animations")
                .and_then(LuauSpriteNode::items)
                .into_iter()
                .flatten()
                .filter_map(|entry| projection.animation(entry))
                .collect();
            let children = config
                .present("children")
                .and_then(LuauSpriteNode::items)
                .into_iter()
                .flatten()
                .filter_map(|entry| projection.child(entry))
                .collect();
            Some(ProjectedSprite {
                declaration: SpriteDeclaration {
                    name: fact.name.clone(),
                    image_path,
                    frame,
                    origin,
                    animations,
                    children,
                    span,
                    name_span,
                    image_span,
                    config_span: projection.span(config)?,
                    frame_config_spans: Vec::new(),
                    origin_config_spans: Vec::new(),
                    range_config_spans: Vec::new(),
                    marker_config_spans: Vec::new(),
                    metadata_config_spans: Vec::new(),
                    children_span: None,
                    child_config_spans: Vec::new(),
                    animations_span: None,
                    animation_config_spans: Vec::new(),
                    statement_text: String::new(),
                    erased_statement_text: String::new(),
                },
                extra_diagnostics: std::mem::take(&mut projection.diagnostics),
                source_tables: source_table_spans(config, &projection.lines),
            })
        })
        .collect()
}

fn source_table_spans(config: &LuauSpriteNode, lines: &AuthoredLines<'_>) -> Vec<SourceSpan> {
    fn visit(node: &LuauSpriteNode, lines: &AuthoredLines<'_>, spans: &mut Vec<SourceSpan>) {
        if let Some(items) = node.items() {
            if let Some(span) = lines.span(node.span) {
                spans.push(span);
            }
            for item in items {
                visit(&item.value, lines, spans);
            }
        }
    }
    let mut spans = Vec::new();
    visit(config, lines, &mut spans);
    spans
}

impl ProjectedSprite {
    pub(crate) fn contains(&self, position: SourcePosition) -> bool {
        span_contains_position(self.declaration.span, position)
            || self
                .source_tables
                .iter()
                .any(|span| span_contains_position(*span, position))
    }

    pub(crate) fn image_metadata(
        &self,
        roots: &[PathBuf],
        index: Option<&AssetIndex>,
    ) -> Vec<AssetMetadata> {
        let (Some(path), Some(span)) = (&self.declaration.image_path, self.declaration.image_span)
        else {
            return Vec::new();
        };
        let metadata = if let Some(index) = index {
            asset::validate_asset_with_index(AssetLoaderKind::Image, path, span, roots, Some(index))
        } else {
            // No captured asset index means no request-time filesystem read.
            AssetMetadata {
                kind: AssetLoaderKind::Image,
                relative_path: path.clone(),
                canonical_path: None,
                extension: None,
                span,
                inferred_love_type: "Image",
                status: AssetValidationStatus::Unchecked,
                dimensions: None,
                duration_seconds: None,
            }
        };
        vec![metadata]
    }

    fn atlas_diagnostics(&self, path: &Path, assets: &[AssetMetadata]) -> Vec<Diagnostic> {
        let Some((width, height)) =
            asset_for_declaration(assets, &self.declaration).and_then(|asset| asset.dimensions)
        else {
            return Vec::new();
        };
        let mut diagnostics = Vec::new();
        for animation in &self.declaration.animations {
            let Some(frame) = animation.frame.or(self.declaration.frame) else {
                continue;
            };
            if frame.width == 0 || frame.height == 0 {
                continue;
            }
            for range in &animation.ranges {
                let column = u128::from(range.start_frame.max(range.end_frame));
                let row = u128::from(range.row);
                let right = u128::from(frame.left)
                    + column * (u128::from(frame.width) + u128::from(frame.border))
                    + u128::from(frame.width);
                let bottom = u128::from(frame.top)
                    + row * (u128::from(frame.height) + u128::from(frame.border))
                    + u128::from(frame.height);
                if right > u128::from(width) || bottom > u128::from(height) {
                    let span = animation.span;
                    let message = format!(
                        "sprite animation `{}` frame selection extends outside the {}x{} image atlas",
                        animation.name, width, height,
                    );
                    diagnostics.push(sprite_diagnostic(path, span, message).with_range(
                        span.start.line,
                        span.start.column,
                        span.end.line,
                        span.end.column,
                    ));
                    break;
                }
            }
        }
        diagnostics
    }

    pub(crate) fn diagnostics(&self, path: &Path, assets: &[AssetMetadata]) -> Vec<Diagnostic> {
        let mut diagnostics = sprite_declaration_diagnostics(path, assets, &self.declaration);
        diagnostics.extend(self.extra_diagnostics.iter().cloned());
        diagnostics.extend(self.atlas_diagnostics(path, assets));
        diagnostics
    }

    pub(crate) fn inspection(
        &self,
        path: &Path,
        roots: &[PathBuf],
        index: Option<&AssetIndex>,
    ) -> Option<InspectorItem> {
        let assets = self.image_metadata(roots, index);
        let mut items = inspections(
            path,
            std::slice::from_ref(&self.declaration),
            &assets,
            roots,
            index,
        );
        let InspectorItem::SpriteSheet(mut sprite) = items.pop()? else {
            return None;
        };
        sprite
            .diagnostics
            .extend(self.extra_diagnostics.iter().cloned());
        sprite
            .diagnostics
            .extend(self.atlas_diagnostics(path, &assets));
        Some(InspectorItem::SpriteSheet(sprite))
    }
}
