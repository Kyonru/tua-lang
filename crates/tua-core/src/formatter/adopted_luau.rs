//! Standard Luau authoring format for adopted projects. One shared pinned
//! StyLua layout backend; native Luau is authoritative for accepted syntax.
//! No Tua dialect parse, type analysis, file discovery, or project execution.

use std::path::Path;

use crate::analysis::luau_spike::{LuauDiagnosticOrigin, LuauRequireScanStatus, LuauSession};
use crate::vfs::{VfsSourceKind, VirtualFileSystem};
use crate::{Diagnostic, DiagnosticCode, SourcePosition, SourceSpan, TextEdit};

use super::{
    is_on_type_format_trigger, on_type_target_line, source_byte_offset, stylua,
    validated_local_format_edits_with, FormatOptions,
};

const SYNTAX: stylua_lib::LuaVersion = stylua_lib::LuaVersion::Luau;

/// Format a standard Luau authored source selected by the shared project
/// model (either typed suffix, or a virtual stdin identity). Plain Lua and
/// dialogue use their existing, separate format entry points.
pub fn format_luau_source(
    path: impl AsRef<Path>,
    source: impl AsRef<str>,
    options: &FormatOptions,
) -> Result<String, Vec<Diagnostic>> {
    format(path.as_ref(), source.as_ref(), options, None)
}

/// Restrict edits to the actual selection and validate the complete edited
/// document, rather than assume that an AST-valid full format is an
/// AST-valid partial edit.
pub fn format_luau_source_range(
    path: impl AsRef<Path>,
    source: impl AsRef<str>,
    options: &FormatOptions,
    range: SourceSpan,
) -> Result<Vec<TextEdit>, Vec<Diagnostic>> {
    let path = path.as_ref();
    let source = source.as_ref();
    let bom_len = source.len() - without_bom(source).len();
    let start = source_byte_offset(source, range.start).saturating_sub(bom_len);
    let end = source_byte_offset(source, range.end).saturating_sub(bom_len);
    if start >= end {
        return Ok(Vec::new());
    }
    let formatted = format(
        path,
        source,
        options,
        Some(stylua_lib::Range::from_values(Some(start), Some(end - 1))),
    )?;
    Ok(local_edits(path, source, &formatted, range, true))
}

/// Same layout/options as a full format, but never relocate another line's
/// statement while applying a single trigger line. Incomplete syntax
/// returns diagnostics and no edited output, just like full/range format.
pub fn format_luau_source_on_type(
    path: impl AsRef<Path>,
    source: impl AsRef<str>,
    options: &FormatOptions,
    position: SourcePosition,
    trigger: &str,
) -> Result<Vec<TextEdit>, Vec<Diagnostic>> {
    let path = path.as_ref();
    let source = source.as_ref();
    if !is_on_type_format_trigger(source, position, trigger) {
        return Ok(Vec::new());
    }
    let formatted = format(path, source, options, None)?;
    let line = on_type_target_line(position, trigger);
    let range = SourceSpan {
        start: SourcePosition { line, column: 1 },
        end: SourcePosition {
            line: line + 1,
            column: 1,
        },
    };
    Ok(local_edits(path, source, &formatted, range, false))
}

fn diagnostic(path: &Path, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(path, 1, 1, message).with_code(DiagnosticCode::SYNTAX_PARSE)
}

fn format(
    path: &Path,
    source: &str,
    options: &FormatOptions,
    range: Option<stylua_lib::Range>,
) -> Result<String, Vec<Diagnostic>> {
    let source = without_bom(source);
    validate_syntax(path, source)?;
    let output =
        stylua::format_layout(path, source, options, SYNTAX, range).map_err(|mut errors| {
            for error in &mut errors {
                error.message = format!(
                    "pinned Luau accepted the input but pinned StyLua cannot safely format it: {}",
                    error.message
                );
            }
            errors
        })?;
    if output == source {
        return Ok(output);
    }
    validate_syntax(path, &output).map_err(|_| {
        vec![diagnostic(
            path,
            "formatter output failed pinned Luau syntax validation; source was left unchanged",
        )]
    })?;
    if !same_payloads(source, &output) {
        return Err(vec![diagnostic(
            path,
            "formatter changed a string, interpolated chunk or comment; source was left unchanged",
        )]);
    }
    Ok(output)
}

fn same_payloads(source: &str, output: &str) -> bool {
    stylua::preserves_luau_payloads(source, output)
}

fn without_bom(source: &str) -> &str {
    source.strip_prefix('\u{feff}').unwrap_or(source)
}

fn local_edits(
    path: &Path,
    source: &str,
    formatted: &str,
    range: SourceSpan,
    allow_line_count_change: bool,
) -> Vec<TextEdit> {
    // Local formatting preserves the document prefix and edits only the
    // selected body. The formatter and syntax verifier read it without a BOM.
    let with_bom;
    let formatted = if source.starts_with('\u{feff}') {
        with_bom = format!("\u{feff}{formatted}");
        &with_bom
    } else {
        formatted
    };
    validated_local_format_edits_with(
        path.to_owned(),
        source,
        formatted,
        range,
        allow_line_count_change,
        |edited| {
            // Recheck the actual partial result. Do not reconstruct a type
            // engine, and do not require a valid type check to format code.
            let source = without_bom(source);
            let edited = without_bom(edited);
            validate_syntax(path, edited).is_ok()
                && same_payloads(source, edited)
                && stylua_lib::verify_code(source, edited, SYNTAX).is_ok()
        },
    )
}

fn validate_syntax(path: &Path, source: &str) -> Result<(), Vec<Diagnostic>> {
    // The shared syntax-only scanner consumes immutable in-memory source
    // versions. A formatting request supplies exactly one document (also
    // allowing a virtual stdin filename), so no Frontend/type arena is
    // initialized and no dependency resolver or project filesystem is used.
    let identity = Path::new("__tua_format_input.luau");
    let mut vfs = VirtualFileSystem::new();
    vfs.open_file(identity, source, VfsSourceKind::Tua);
    let mut session = LuauSession::new();
    let mut scans = session
        .require_sites(&vfs.snapshot(), &[identity.to_owned()], None)
        .map_err(|error| vec![diagnostic(path, error.to_string())])?;
    let scan = scans.remove(identity).ok_or_else(|| {
        vec![diagnostic(
            path,
            "pinned Luau syntax scanner did not return the document",
        )]
    })?;
    if scan.status == LuauRequireScanStatus::Checked {
        // Runtime target diagnostics from literal require extraction are
        // not syntax errors. They belong to check/build, not formatting.
        return Ok(());
    }
    let mut errors = scan
        .diagnostics
        .into_iter()
        .filter(|error| error.origin == LuauDiagnosticOrigin::Syntax)
        .map(|error| {
            let span = error.span.to_source_span(source);
            let mut item = diagnostic(path, error.message);
            if let Some(span) = span {
                item = item.with_range(
                    span.start.line,
                    span.start.column,
                    span.end.line,
                    span.end.column,
                );
            }
            item
        })
        .collect::<Vec<_>>();
    if errors.is_empty() {
        errors.push(diagnostic(path, "pinned Luau rejected the input syntax"));
    }
    Err(errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatter::{format_source, IndentStyle, LineEnding, QuoteStyle};
    use crate::ParsedLanguage;

    fn formatted(source: &str, options: &FormatOptions) -> String {
        let output = format_luau_source("main.tua", source, options).unwrap();
        assert_eq!(
            format_luau_source("main.luau", source, options).unwrap(),
            output,
            "extension cannot change the grammar or layout"
        );
        assert_eq!(
            format_luau_source("<stdin>", &output, options).unwrap(),
            output,
            "virtual input and a second formatting pass must agree"
        );
        output
    }

    #[test]
    fn adopted_formatter_standard_luau_uses_shared_defaults() {
        let source = "--!strict\nexport type Record<T> ={values:{T},name:string}\nlocal function pack<A...>(...: A...):A... return ... end\nlocal first:number, second:string=pack(1,'two')\nif first>0 then first+=1; print(second) end\n";
        let output = formatted(source, &FormatOptions::default());
        assert_eq!(
            output,
            "--!strict\nexport type Record<T> = { values: { T }, name: string }\nlocal function pack<A...>(...: A...): A...\n  return ...\nend\nlocal first: number, second: string = pack(1, \"two\")\nif first > 0 then\n  first += 1\n  print(second)\nend\n"
        );
        assert!(format_luau_source(
            "main.tua",
            "class Actor { value: number }",
            &FormatOptions::default()
        )
        .is_err());
        // Formatting is syntax-only: unresolved names and runtime target
        // errors remain check/build diagnostics, not formatter failures.
        assert!(format_luau_source(
            "main.luau",
            "local x:number = missing()\nlocal y=require(\"\")\n",
            &FormatOptions::default()
        )
        .is_ok());
    }

    #[test]
    fn adopted_formatter_nested_single_call_hugs_actual_multiline_table() {
        let source = r#"local context = Dialogue.context({
  facts = Save.shape(Save.record({ nickname = Save.optional(Save.string()), player = Save.record({ coins = Save.number(0) })})),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
"#;
        let options = FormatOptions::default();
        let output = formatted(source, &options);
        assert!(
            output.contains("facts = Save.shape(Save.record({\n"),
            "{output}"
        );
        assert!(output.contains("nickname = Save.optional(Save.string()),"));
        let commented = source.replace("nickname =", "-- authored field\n nickname =");
        let output = formatted(&commented, &options);
        assert_eq!(output.matches("-- authored field").count(), 1, "{output}");
    }

    #[test]
    fn adopted_formatter_named_and_indexed_key_comments_survive() {
        let options = FormatOptions::default();
        for key in ["key", "[\"key\"]", "[lookup(\"key\")]"] {
            for comment in ["-- key note\n", "--[[ key note ]] ", "---@type string\n"] {
                for field in [
                    format!("{key} {comment}= \"value\""),
                    format!("{key} = {comment}\"value\""),
                ] {
                    let source = format!("local t={{ {field} }}\n");
                    let output = formatted(&source, &options);
                    let authored_comment = comment.trim();
                    assert_eq!(output.matches(authored_comment).count(), 1, "{output}");
                    assert!(output.find(key).unwrap() < output.find(authored_comment).unwrap());
                    assert!(
                        output.find(authored_comment).unwrap() < output.find("\"value\"").unwrap()
                    );
                }
            }
        }
    }

    #[test]
    fn adopted_formatter_compound_comment_boundaries_preserve_operands() {
        let source = "local a=0\na += -- after op\n 1\na -- before op\n+= 2\na +=\n-- leading rhs\n3\na += --[[ block ]] 4\nprint(a)\n";
        let output = formatted(source, &FormatOptions::default());
        for comment in [
            "-- after op",
            "-- before op",
            "-- leading rhs",
            "--[[ block ]]",
        ] {
            assert_eq!(output.matches(comment).count(), 1, "{output}");
        }
        assert!(output.contains("-- after op\n  1"), "{output}");
        assert!(output.contains("-- before op\n  += 2"), "{output}");
        assert!(output.contains("-- leading rhs\n  3"), "{output}");
    }

    #[test]
    fn adopted_formatter_unary_comment_boundaries_preserve_operand() {
        let source = "local v = vec2(1, 2)\nlocal a = # -- length note\n v\nlocal b = - -- minus note\n -a\nlocal c = not\n -- boolean note\n false\nlocal d = # --[[ block note ]] v\nreturn a, b, c, d\n";
        let output = formatted(source, &FormatOptions::default());
        for comment in [
            "-- length note",
            "-- minus note",
            "-- boolean note",
            "--[[ block note ]]",
        ] {
            assert_eq!(output.matches(comment).count(), 1, "{output}");
        }
        assert!(output.contains("-- length note\n"), "{output}");
        assert!(output.contains("-- minus note\n"), "{output}");
    }

    #[test]
    fn adopted_formatter_config_and_payloads() {
        let source = r#"--!strict

local function render(x : number)
local note = 'caf\u{e9}" hi'
local label = `é {x+1} \{literal\}`
local raw = [=[first

third]=]
return note,label,raw
end
"#
        .replace('\n', "\r\n");
        let options = FormatOptions {
            indent_style: IndentStyle::Tabs,
            indent_width: 4,
            quote_style: QuoteStyle::Double,
            line_ending: LineEnding::Preserve,
            final_newline: false,
            ..FormatOptions::default()
        };
        let output = formatted(&source, &options);
        assert!(output.starts_with("--!strict\r\n"));
        assert!(
            output.contains("\r\n\tlocal note = \"caf\\u{e9}\\\" hi\""),
            "{output}"
        );
        assert!(output.contains("`é {x + 1} \\{literal\\}`"), "{output}");
        assert!(output.contains("[=[first\r\n\r\nthird]=]"), "{output}");
        assert!(!output.ends_with('\n'));
        assert!(!output.replace("\r\n", "").contains('\n'));

        for (style, quote) in [
            (QuoteStyle::Preserve, "'café'"),
            (QuoteStyle::AutoDouble, "\"café\""),
            (QuoteStyle::Double, "\"café\""),
            (QuoteStyle::Single, "'café'"),
        ] {
            let style_output = formatted(
                "local s='café'\n",
                &FormatOptions {
                    quote_style: style,
                    ..FormatOptions::default()
                },
            );
            assert!(style_output.contains(quote));
        }
    }

    #[test]
    fn adopted_formatter_preserves_valid_unknown_escape_boundaries() {
        // Luau accepts \q and escaped braces; more importantly, \z must
        // not absorb the separately escaped space. StyLua's ordinary
        // unnecessary-escape simplification changes that runtime value.
        let source = r#"local a="\q"
local b="\z\ "
local c="\{text\}"
"#;
        let output = formatted(
            source,
            &FormatOptions {
                quote_style: QuoteStyle::Single,
                ..FormatOptions::default()
            },
        );
        assert_eq!(
            output,
            "local a = '\\q'\nlocal b = '\\z\\ '\nlocal c = '\\{text\\}'\n"
        );
    }

    #[test]
    fn adopted_formatter_raw_string_lone_cr_is_literal_data() {
        let source = "local lone=[=[a\rb]=]\nlocal mixed=[=[a\n\rb]=]\nlocal crlf=[=[a\r\nb]=]\n";
        assert!(!same_payloads("local s=[=[a\rb]=]", "local s=[=[a\nb]=]"));
        assert!(!same_payloads("local s=[=[\ra]=]", "local s=[=[\na]=]"));
        assert!(same_payloads("local s=[=[a\r\nb]=]", "local s=[=[a\nb]=]"));
        let output = formatted(source, &FormatOptions::default());
        assert!(output.contains("[=[a\rb]=]"), "{output:?}");
        assert!(output.contains("[=[a\n\rb]=]"), "{output:?}");
        assert!(output.contains("[=[a\nb]=]"), "{output:?}");
    }

    fn apply(source: &str, edits: &[TextEdit]) -> String {
        let mut output = source.to_owned();
        for edit in edits.iter().rev() {
            let start = source_byte_offset(source, edit.span.start);
            let end = source_byte_offset(source, edit.span.end);
            output.replace_range(start..end, &edit.new_text);
        }
        output
    }

    #[test]
    fn local_luau_edits_preserve_the_byte_order_mark() {
        let source = "\u{feff}local before=1\nlocal after=2\n";
        let range = SourceSpan {
            start: SourcePosition { line: 2, column: 1 },
            end: SourcePosition { line: 3, column: 1 },
        };
        let options = FormatOptions::default();
        let expected = "\u{feff}local before=1\nlocal after = 2\n";
        for edits in [
            format_luau_source_range("main.tua", source, &options, range).unwrap(),
            format_luau_source_on_type("main.luau", source, &options, range.end, "\n").unwrap(),
        ] {
            assert_eq!(apply(source, &edits), expected);
        }
    }

    #[test]
    fn adopted_formatter_range_and_on_type_preserve_other_lines() {
        let source = "-- café 🦆\r\nlocal before=1\r\nfunction draw()\r\nlocal name:string='é'\r\nlocal after=3\r\nend\r\n";
        let expected = "-- café 🦆\r\nlocal before=1\r\nfunction draw()\r\n  local name: string = \"é\"\r\nlocal after=3\r\nend\r\n";
        let options = FormatOptions {
            line_ending: LineEnding::Preserve,
            ..FormatOptions::default()
        };
        let range = SourceSpan {
            start: SourcePosition { line: 4, column: 1 },
            end: SourcePosition { line: 5, column: 1 },
        };
        for edits in [
            format_luau_source_range("main.tua", source, &options, range).unwrap(),
            format_luau_source_on_type("main.luau", source, &options, range.end, "\n").unwrap(),
        ] {
            assert!(!edits.is_empty());
            assert!(edits
                .iter()
                .all(|edit| edit.span.start.line == 4 && edit.span.end.line == 4));
            assert_eq!(apply(source, &edits), expected);
        }
        let wrap =
            "local values = { alpha = 1, beta = 2, gamma = 3, delta = 4, epsilon = 5, zeta = 6 }\n";
        let options = FormatOptions {
            line_width: 60,
            ..FormatOptions::default()
        };
        let edits = format_luau_source_range(
            "input.luau",
            wrap,
            &options,
            SourceSpan {
                start: SourcePosition { line: 1, column: 1 },
                end: SourcePosition { line: 2, column: 1 },
            },
        )
        .unwrap();
        assert_eq!(
            apply(wrap, &edits),
            format_luau_source("input.luau", wrap, &options).unwrap()
        );
        let crowded = "local first=1; local second=2\n\n";
        let edits = format_luau_source_on_type(
            "input.tua",
            crowded,
            &options,
            SourcePosition { line: 2, column: 1 },
            "\n",
        )
        .unwrap();
        assert!(edits.is_empty(), "cannot drop/relocate another statement");
    }

    #[test]
    fn adopted_formatter_incomplete_source_is_not_edited() {
        let incomplete = "local value: {number} = {\n";
        let options = FormatOptions::default();
        let range = SourceSpan {
            start: SourcePosition { line: 1, column: 1 },
            end: SourcePosition { line: 2, column: 1 },
        };
        let errors = format_luau_source("virtual.tua", incomplete, &options).unwrap_err();
        assert!(!errors.is_empty());
        assert!(errors
            .iter()
            .all(|error| error.file == Path::new("virtual.tua")));
        assert!(format_luau_source_range("virtual.tua", incomplete, &options, range).is_err());
        assert!(
            format_luau_source_on_type("virtual.tua", incomplete, &options, range.end, "\n")
                .is_err()
        );
        assert!(
            format_luau_source_on_type("virtual.tua", incomplete, &options, range.end, "x")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn adopted_formatter_plain_lua_and_dialogue_remain_separate() {
        let options = FormatOptions::default();
        let lua = "local value=0x1.fp3\nprint(value)\n";
        let output = format_source("input.lua", lua, &options, ParsedLanguage::Lua).unwrap();
        assert_eq!(output, "local value = 0x1.fp3\nprint(value)\n");
        assert_eq!(
            format_source("input.lua", &output, &options, ParsedLanguage::Lua).unwrap(),
            output
        );
        assert!(format_luau_source("input.tua", lua, &options).is_err());
        let typed = "local values: { number } = {}\n";
        assert!(format_source("input.lua", typed, &options, ParsedLanguage::Lua).is_err());
        assert!(format_luau_source("input.luau", typed, &options).is_ok());
        let dialogue = "  @dialogue 1\n  [start]\n  // @id intro\n  : Keep  this prose  (end)\n";
        assert_eq!(
            format_source("scene.tdialogue", dialogue, &options, ParsedLanguage::Tua).unwrap(),
            "@dialogue 1\n[start]\n// @id intro\n: Keep  this prose  (end)\n"
        );
    }

    #[test]
    fn adopted_formatter_m1_standard_corpus_is_idempotent() {
        let fixtures = [
            include_str!("../../../../scripts/luau-migration/lowering/fixtures/compound.tua"),
            include_str!("../../../../scripts/luau-migration/lowering/fixtures/conformance.luau"),
            include_str!("../../../../scripts/luau-migration/lowering/fixtures/comments.luau"),
            include_str!(
                "../../../../scripts/luau-migration/lowering/fixtures/multiple_branches.luau"
            ),
            include_str!("../../../../scripts/luau-migration/lowering/fixtures/provenance.luau"),
            include_str!("../../../../scripts/luau-migration/lowering/fixtures/love_main.luau"),
            include_str!(
                "../../../../scripts/luau-migration/lowering/fixtures/windward_flight.tua"
            ),
            include_str!(
                "../../../../scripts/luau-migration/lowering/fixtures/windward_upgrades.luau"
            ),
        ];
        for source in fixtures {
            formatted(source, &FormatOptions::default());
        }
    }

    #[test]
    fn adopted_formatter_runtime_fixture() {
        let source = r#"--!strict
type Values = {number}
local values:Values={1,2,3}
local function packed<A...>(...:A...):A... return ... end
local left,right=packed(values[1],values[2])
local only,absent=packed(3,4)::number
local visits=0
local data={{ key -- key note
= function()
visits+= -- callback rhs note
1
return left+right
end }}
local label=`café {data[1].key()} \{literal\}`
local selected=if false then 0 elseif true then left else right
local raw='\u{e9}"'
local unknown="\q"
local spaced="\z\ "
assert(visits==1 and selected==1 and raw=='é"' and only==3 and absent==nil)
assert(unknown=="q" and #spaced==1 and string.byte(spaced)==32)
print(label)
"#;
        let source =
            format!("{source}local rawCr=[=[a\rb]=]\nassert(rawCr==string.char(97,13,98))\n");
        let options = FormatOptions::default();
        let output = formatted(&source, &options);
        assert_eq!(output.matches("-- key note").count(), 1);
        // The separate runtime harness consumes precisely these in-memory
        // results. Ordinary unit tests need no installed VM or disk writes.
        if let Ok(dir) = std::env::var("TUA_LUAU_FORMATTER_EVIDENCE") {
            let dir = Path::new(&dir);
            std::fs::write(dir.join("typed.original.luau"), source).unwrap();
            std::fs::write(dir.join("typed.formatted.luau"), output).unwrap();
            let lua = "local value=0x1.fp3\nprint(value)\n";
            let formatted = format_source("input.lua", lua, &options, ParsedLanguage::Lua).unwrap();
            std::fs::write(dir.join("plain.original.lua"), lua).unwrap();
            std::fs::write(dir.join("plain.formatted.lua"), formatted).unwrap();
        }
    }
}
