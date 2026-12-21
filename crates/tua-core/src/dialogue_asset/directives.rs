//! Source-owned directive completion and documentation for the dialogue dialect.
use super::{parser_before_line, seconds, span, Parser};
use crate::{Completion, CompletionKind, Hover, SourcePosition, SourceSpan};
use std::path::Path;

struct Directive {
    name: &'static str,
    example: &'static str,
    description: &'static str,
}

const DIRECTIVES: &[Directive] = &[
    Directive {
        name: "@dialogue",
        example: "@dialogue 1",
        description: "Declares version one of the dialogue format. Place this before any other directive or section.",
    },
    Directive {
        name: "@text",
        example: "@text rich",
        description: "Enables rich text in utterances, choices and disabled reasons. Place it immediately after the version header.",
    },
    Directive {
        name: "@document",
        example: "@document harbor.scene",
        description: "Declares a stable document identity for events, actions, checkpoints and localization.",
    },
    Directive {
        name: "@entry",
        example: "@entry victory",
        description: "Declares a section that the host may start directly. The first section remains the default entry.",
    },
    Directive {
        name: "@character",
        example: "@character Guide \"Harbor guide\"",
        description: "Declares a local speaker and display name before the first section.",
    },
    Directive {
        name: "@characters",
        example: "@characters Cast \"characters\"",
        description: "Imports a typed shared character module under a script-local alias.",
    },
    Directive {
        name: "@context",
        example: "@context \"story.context\"",
        description: "Imports the typed facts and conversation locals used by bindings and conditions.",
    },
    Directive {
        name: "@bind",
        example: "@bind name context.player.name",
        description: "Binds a named text placeholder to a scalar context or local field. An optional field needs a compatible default.",
    },
    Directive {
        name: "@events",
        example: "@events \"story.events\"",
        description: "Imports the typed registry used by emitted notifications.",
    },
    Directive {
        name: "@actions",
        example: "@actions \"story.actions\"",
        description: "Imports the typed registry used by host actions.",
    },
    Directive {
        name: "@wait",
        example: "@wait 0.5 [target:next]",
        description: "Waits for the given duration and then visits the target. Use it in an otherwise empty section.",
    },
    Directive {
        name: "@branch",
        example: "@branch context.ready [target:yes] [else:no]",
        description: "Selects one of two targets from a typed condition. Use it in an otherwise empty section.",
    },
    Directive {
        name: "@action",
        example: "@action purchase [id:shop.purchase] [success:done] [failure:declined] {\"item\":\"shell\"}",
        description: "Requests a declared host action with a stable identity and typed JSON payload. The host reports success or failure.",
    },
    Directive {
        name: "@visible",
        example: "@visible context.unlocked",
        description: "Omits the preceding choice when the condition is false.",
    },
    Directive {
        name: "@enabled",
        example: "@enabled context.coins >= 20",
        description: "Keeps the preceding choice visible but unavailable when the condition is false.",
    },
    Directive {
        name: "@reason",
        example: "// @id shop.reason\n@reason Requires 20 coins.",
        description: "Adds localizable prose explaining why the preceding choice is disabled. Requires its own text ID.",
    },
    Directive {
        name: "@fallback",
        example: "@fallback closed",
        description: "Visits a section when the preceding conditional choice group has no available choices.",
    },
    Directive {
        name: "@expression",
        example: "@expression worried",
        description: "Selects an expression declared by the imported speaker of the preceding utterance.",
    },
    Directive {
        name: "@timing",
        example: "@timing hold 3 fade 0.35",
        description: "Adds hold and fade hints in seconds to the preceding utterance. The host chooses how to present them.",
    },
    Directive {
        name: "@event",
        example: "@event shown 0.2 portrait.pulse",
        description: "Schedules a named string notification on the shown or revealed clock of the preceding utterance.",
    },
    Directive {
        name: "@emit",
        example: "@emit shown 0 reward [id:harbor.reward] {\"coins\":10}",
        description: "Schedules a typed notification with a stable event ID and JSON payload.",
    },
    Directive {
        name: "@voice",
        example: "@voice {\"cue\":\"guide.hello\",\"sourceLocale\":\"en\",\"fallback\":\"silent\"}",
        description: "Declares a logical recorded voice cue and locale fallback policy for the preceding utterance.",
    },
    Directive {
        name: "@speech",
        example: "@speech character",
        description: "Selects an imported character's chatter profile, disables chatter with off, or overrides it using a bounded JSON profile.",
    },
    Directive {
        name: "@id",
        example: "// @id harbor.hello",
        description: "Assigns a stable project-unique text identity to the following utterance, choice or disabled reason.",
    },
];

impl Directive {
    fn documentation(&self) -> String {
        format!("{}\n\n```text\n{}\n```", self.description, self.example)
    }
}

struct Site<'a> {
    word: &'a str,
    range: SourceSpan,
    prefix: &'a str,
    comment: bool,
}

fn site(source: &str, position: SourcePosition) -> Option<Site<'_>> {
    let raw = crate::source_text::line_at(source, position.line)?;
    let mut text = raw.trim_start_matches([' ', '\t']);
    let comment = text.starts_with("//");
    if comment {
        text = text.strip_prefix("//")?.trim_start();
    }
    let rest = text.strip_prefix('@')?;
    let name_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let word = &text[..name_len + 1];
    if !text[word.len()..].is_empty() && !text[word.len()..].starts_with(char::is_whitespace) {
        return None;
    }
    let column = raw.chars().count() - text.chars().count() + 1;
    let offset = position.column.checked_sub(column)?;
    let prefix = word.get(..offset)?;
    Some(Site {
        word,
        range: span(position.line, column, word.len()),
        prefix,
        comment,
    })
}

fn imported_speaker(parser: &Parser<'_>) -> bool {
    parser
        .document
        .sections
        .last()
        .and_then(|section| section.lines.last())
        .and_then(|line| line.speaker.as_ref())
        .is_some_and(|speaker| {
            speaker.value.split_once('.').is_some_and(|(alias, _)| {
                parser
                    .document
                    .imports
                    .iter()
                    .any(|import| import.alias.value == alias)
            }) && !parser
                .document
                .speakers
                .iter()
                .any(|local| local.id.value == speaker.value)
        })
}

fn available(parser: &Parser<'_>) -> Vec<&'static str> {
    let document = &parser.document;
    if !parser.header {
        return vec!["@dialogue"];
    }
    if document.sections.is_empty() {
        let mut names = vec!["@entry", "@character", "@characters"];
        if parser.rich_directive_allowed && parser.pending_id.is_none() {
            names.push("@text");
        }
        if document.document_id.is_none() {
            names.push("@document");
        }
        if document.context.is_none() {
            names.push("@context");
        } else {
            names.push("@bind");
        }
        if document.events.is_none() {
            names.push("@events");
        }
        if document.actions.is_none() {
            names.push("@actions");
        }
        return names;
    }
    let section = document.sections.last().expect("nonempty sections");
    if section.wait.is_some() || section.branch.is_some() || section.action.is_some() {
        return Vec::new();
    }
    let Some(line) = section.lines.last() else {
        let mut names = vec!["@wait"];
        if document.context.is_some() {
            names.push("@branch");
        }
        if document.actions.is_some() && document.document_id.is_some() {
            names.push("@action");
        }
        return names;
    };
    if let Some(choice) = line.choices.last() {
        if document.context.is_none() {
            return Vec::new();
        }
        let mut names = Vec::new();
        if choice.reason.is_none() && parser.pending_id.is_some() {
            names.push("@reason");
        }
        if parser.pending_id.is_none() {
            if choice.visible.is_none() {
                names.push("@visible");
            }
            if choice.enabled.is_none() {
                names.push("@enabled");
            }
            if line.fallback.is_none()
                && line
                    .choices
                    .iter()
                    .any(|choice| choice.enabled.is_some() || choice.visible.is_some())
            {
                names.push("@fallback");
            }
        }
        return names;
    }
    if parser.pending_id.is_some() {
        return Vec::new();
    }
    let mut names = Vec::new();
    if line.events.len() < 64 {
        names.push("@event");
        if document.events.is_some() && document.document_id.is_some() {
            names.push("@emit");
        }
    }
    if line.expression.is_none() && imported_speaker(parser) {
        names.push("@expression");
    }
    if line.timing.is_none() {
        names.push("@timing");
    }
    if line.voice.is_none() {
        names.push("@voice");
    }
    if line.speech.is_none() {
        names.push("@speech");
    }
    names
}

fn completion(label: &str, detail: &str, documentation: String) -> Completion {
    Completion {
        label: label.into(),
        kind: CompletionKind::Keyword,
        detail: Some(detail.into()),
        documentation: Some(documentation),
        deprecation: None,
        insert_text: None,
        filter_text: None,
        is_snippet: false,
        module_path: None,
        source_module: None,
        additional_text_edits: Vec::new(),
    }
}

struct ArgumentSite<'a> {
    word: &'a str,
    prefix: &'a str,
    range: SourceSpan,
    choices: &'static [(&'static str, &'static str)],
}

fn argument_site(source: &str, position: SourcePosition) -> Option<ArgumentSite<'_>> {
    let raw = crate::source_text::line_at(source, position.line)?;
    let text = raw.trim_start_matches([' ', '\t']);
    if !text.starts_with('@') {
        return None;
    }
    let cursor = crate::source_text::byte_for_column(raw, position.column);
    let before = raw.get(..cursor)?;
    let (index, separator) = before
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_whitespace())?;
    let start = index + separator.len_utf8();
    let words: Vec<_> = before[..start].split_whitespace().collect();
    let choices: &[(&str, &str)] = match words.as_slice() {
        ["@dialogue"] => &[("1", "Dialogue format version one.")],
        ["@text"] => &[("rich", "Enable rich text explicitly.")],
        ["@event" | "@emit"] => &[
            ("shown", "Measure delay from entry into the utterance."),
            (
                "revealed",
                "Measure delay from the host's first full-reveal acknowledgement.",
            ),
        ],
        ["@speech"] => &[
            (
                "character",
                "Use the imported speaker's shared chatter profile.",
            ),
            ("off", "Disable chatter for this utterance."),
        ],
        ["@timing"] => &[("hold", "Visible duration hint in seconds.")],
        ["@timing", "hold", duration] if seconds(duration).is_some() => {
            &[("fade", "Fade duration hint in seconds.")]
        }
        ["@bind", name] if super::identifier(name) && !name.contains(['.', '-']) => &[
            (
                "context.",
                "Read a typed field from the conversation facts.",
            ),
            ("locals.", "Read a typed conversation-local field."),
        ],
        ["@bind", _, path] if path.starts_with("context.") || path.starts_with("locals.") => &[(
            "default",
            "Provide a compatible scalar fallback for an optional field.",
        )],
        ["@branch" | "@visible" | "@enabled"] | ["@branch" | "@visible" | "@enabled", "not"] => &[
            (
                "context.",
                "Read a typed field from the conversation facts.",
            ),
            ("locals.", "Read a typed conversation-local field."),
            ("true", "Boolean true."),
            ("false", "Boolean false."),
            ("nil", "An absent optional value."),
            ("not", "Negate a condition."),
        ],
        _ => return None,
    };
    let end = raw[start..]
        .find(char::is_whitespace)
        .map_or(raw.len(), |offset| start + offset);
    let word = &raw[start..end];
    if !word.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    let prefix = raw.get(start..cursor)?;
    Some(ArgumentSite {
        word,
        prefix,
        range: span(
            position.line,
            raw[..start].chars().count() + 1,
            word.chars().count(),
        ),
        choices,
    })
}

pub fn completions(path: &Path, source: &str, position: SourcePosition) -> Option<Vec<Completion>> {
    if source.len() > crate::input_limits::MAX_SOURCE_BYTES {
        return None;
    }
    if let Some(site) = site(source, position) {
        let names = if site.comment {
            vec!["@id"]
        } else {
            available(&parser_before_line(path, source, position.line))
        };
        return Some(
            DIRECTIVES
                .iter()
                .filter(|directive| {
                    names.contains(&directive.name) && directive.name.starts_with(site.prefix)
                })
                .map(|directive| {
                    completion(
                        directive.name,
                        directive.description,
                        directive.documentation(),
                    )
                })
                .collect(),
        );
    }
    let site = argument_site(source, position)?;
    let parser = parser_before_line(path, source, position.line);
    Some(
        site.choices
            .iter()
            .filter(|(name, _)| {
                name.starts_with(site.prefix) && (*name != "character" || imported_speaker(&parser))
            })
            .map(|(name, description)| completion(name, description, (*description).into()))
            .collect(),
    )
}

pub fn replacement_span(source: &str, position: SourcePosition) -> Option<SourceSpan> {
    site(source, position)
        .map(|site| site.range)
        .or_else(|| argument_site(source, position).map(|site| site.range))
}

pub fn hover(source: &str, position: SourcePosition) -> Option<Hover> {
    let (contents, range) = if let Some(site) = site(source, position) {
        let directive = DIRECTIVES.iter().find(|directive| {
            directive.name == site.word && (site.comment == (directive.name == "@id"))
        })?;
        (directive.documentation(), site.range)
    } else {
        let site = argument_site(source, position)?;
        let (_, description) = site.choices.iter().find(|(name, _)| *name == site.word)?;
        (format!("**{}**\n\n{}", site.word, description), site.range)
    };
    Some(Hover {
        is_markdown: true,
        contents,
        span: Some(range),
        documentation: None,
        context: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cursor(marked: &str) -> (String, SourcePosition) {
        let (before, after) = marked.split_once('|').expect("cursor marker");
        let position = SourcePosition {
            line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
            column: before.rsplit('\n').next().unwrap().chars().count() + 1,
        };
        (format!("{before}{after}"), position)
    }

    fn names(marked: &str) -> Option<Vec<String>> {
        let (source, position) = cursor(marked);
        completions(Path::new("scene.tdialogue"), &source, position)
            .map(|items| items.into_iter().map(|item| item.label).collect())
    }

    #[test]
    fn directive_names_follow_parser_placement_and_prefix() {
        assert_eq!(names("@|").unwrap(), ["@dialogue"]);
        assert_eq!(names("@dialogue 1\n@te|").unwrap(), ["@text"]);
        assert_eq!(
            names("@dialogue 1\n@context \"story\"\n@co|").unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            names("@dialogue 1\n@context \"story\"\n[start]\n@br|anch").unwrap(),
            ["@branch"]
        );
        assert_eq!(names("@dialogue 1\n[start]\n@|").unwrap(), ["@wait"]);
        assert_eq!(
            names("@dialogue 1\n[start]\n// @id hello\n: Hello (end)\n@vo|").unwrap(),
            ["@voice"]
        );
        assert_eq!(names("@dialogue 1\n[start]\n// @id hello\n: Hello (end)\n@voice {\"cue\":\"guide.hello\",\"sourceLocale\":\"en\",\"fallback\":\"silent\"}\n@vo|").unwrap(), Vec::<String>::new());
        assert_eq!(names("@dialogue 1\n@context \"story\"\n[start]\n// @id greeting\n: Hello\n// @id choice\n-> Next [target:done]\n@enabled context.ready\n// @id why\n@re|").unwrap(), ["@reason"]);
        assert_eq!(names("// @i|").unwrap(), ["@id"]);
        assert!(names(": Literal @bra|nch").is_none());
        assert!(names("// Ordinary @bra|nch").is_none());
    }

    #[test]
    fn directive_and_argument_help_share_token_ranges() {
        let (source, position) = cursor("@dialogue 1\n@context \"story\"\n[start]\n  @br|anch context.ready [target:yes] [else:no]");
        let replacement = replacement_span(&source, position).unwrap();
        assert_eq!(replacement, span(4, 3, 7));
        let help = hover(&source, position).unwrap();
        assert_eq!(help.span, Some(replacement));
        assert!(help.contents.contains("[else:no]"));
        let items = completions(Path::new("scene.tdialogue"), &source, position).unwrap();
        assert!(items[0]
            .documentation
            .as_ref()
            .unwrap()
            .contains("[else:no]"));

        let (source, position) =
            cursor("@dialogue 1\n[start]\n// @id greet\n: Hello (end)\n@event rev|ealed 0 pulse");
        assert_eq!(names("@event rev|ealed 0 pulse").unwrap(), ["revealed"]);
        assert_eq!(replacement_span(&source, position), Some(span(5, 8, 8)));
        assert!(hover(&source, position)
            .unwrap()
            .contents
            .contains("full-reveal"));
        assert_eq!(names("@timing hold 3 fa|de 0.25").unwrap(), ["fade"]);
        assert_eq!(names("@bind player co|").unwrap(), ["context."]);
        assert_eq!(
            names("@bind player context.player de|fault").unwrap(),
            ["default"]
        );
        assert_eq!(names("@visible not lo|").unwrap(), ["locals."]);
        assert_eq!(names("@speech |").unwrap(), ["off"]);
        assert_eq!(names("@dialogue 1\n@characters Cast \"characters\"\n[start]\n// @id greet\nCast.Guide: Hello (end)\n@speech |").unwrap(), ["character", "off"]);
        assert!(names("@event shown 0 pulse \"reve|aled\"").is_none());

        for directive in DIRECTIVES {
            let source = if directive.name == "@id" {
                "// @id hello".to_owned()
            } else {
                directive.name.to_owned()
            };
            let column = if directive.name == "@id" { 5 } else { 2 };
            let help = hover(&source, SourcePosition { line: 1, column }).unwrap();
            assert!(help.contents.contains(directive.example));
        }
    }
}
