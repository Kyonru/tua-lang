#[cfg(test)]
use std::ops::Range;

#[cfg(test)]
use full_moon::ast::{self, LuaVersion};
#[cfg(test)]
use full_moon::node::Node;
#[cfg(test)]
use full_moon::tokenizer::{Lexer, Position, Token, TokenKind, TokenReference};

use crate::classes;
use crate::parser::ParserLineProvenance;
#[cfg(test)]
use crate::ParsedSource;
use crate::{SourcePosition, SourceSpan};

mod operation;

pub(crate) use operation::{LoweringOperation, LoweringOperationError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoweringKind {
    Source,
    DefaultParameter,
    BuiltinCall,
    Import,
    RuntimeTypeCheck,
    Class,
    ClassCall,
    CompoundAssignment,
    Sprite,
    Annotation,
    Dialogue,
    TypeErasure,
    TypeCast,
    IfExpression,
    Continue,
    ContinueLocal,
    ContinueHoist,
    Interpolation,
    NumberLiteral,
    StringEscape,
    FloorDivision,
    RuntimePrelude,
    VectorFusion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LuaLineProvenance {
    pub generated_line: usize,
    pub source_span: SourceSpan,
    pub lowering: LoweringKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaEmission {
    pub code: String,
    pub provenance: Vec<LuaLineProvenance>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct LoweredLine {
    text: String,
    parser_start_column: usize,
    source_fragment: Option<crate::parser::ParserSourceFragment>,
    source_span: SourceSpan,
    lowering: LoweringKind,
}

#[derive(Clone, Debug)]
pub(crate) struct LoweringDocument {
    lines: Vec<LoweredLine>,
    #[cfg(test)]
    fallback_span: SourceSpan,
}

impl LoweringDocument {
    fn from_source(source: &str) -> Self {
        #[cfg(test)]
        let fallback_span = line_span(source, 1);
        let lines = split_lines(source)
            .into_iter()
            .enumerate()
            .map(|(index, text)| LoweredLine {
                text: text.to_owned(),
                parser_start_column: 1,
                source_fragment: None,
                source_span: text_line_span(text, index + 1),
                lowering: LoweringKind::Source,
            })
            .collect();

        Self {
            lines,
            #[cfg(test)]
            fallback_span,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_erased_ast(ast: &ast::Ast, parsed: &ParsedSource) -> Self {
        let fallback_span = parsed.span.unwrap_or_else(|| line_span(&parsed.source, 1));
        let output = ast.to_string();
        let mut syntax = surviving_syntax_tokens(ast, parsed).into_iter().peekable();
        let mut document = Self {
            lines: Vec::new(),
            fallback_span,
        };

        let lua_version = match parsed.raw.language {
            crate::ParsedLanguage::Lua => LuaVersion::lua51(),
            crate::ParsedLanguage::Tua => LuaVersion::luau(),
        };
        let output_tokens = Lexer::new(&output, lua_version).collect().unwrap();

        for token in output_tokens {
            let text = token.to_string();
            if text.is_empty() {
                continue;
            }

            let matched_origin = syntax.peek().and_then(|candidate| {
                (candidate.kind == token.token_kind() && candidate.text == text)
                    .then_some((candidate.source_span, candidate.lowering))
            });
            if matched_origin.is_some() {
                syntax.next();
            }
            let origin = (token.token_kind() != TokenKind::Whitespace)
                .then_some(matched_origin)
                .flatten();
            document.push_syntax_text(&text, origin);
        }

        debug_assert_eq!(document.code(), output);
        document
    }

    #[cfg(test)]
    pub(crate) fn from_erased_lua(lua: String, parsed: &ParsedSource) -> Self {
        let fallback_span = parsed.span.unwrap_or_else(|| line_span(&parsed.source, 1));
        let lines = split_lines(&lua)
            .into_iter()
            .enumerate()
            .map(|(index, text)| LoweredLine {
                text: text.to_owned(),
                parser_start_column: 1,
                source_fragment: None,
                source_span: line_span(&parsed.source, index + 1),
                lowering: LoweringKind::Source,
            })
            .collect();

        Self {
            lines,
            fallback_span,
        }
    }

    pub(crate) fn code(&self) -> String {
        self.lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[cfg(test)]
    pub(crate) fn operation(
        &self,
        lowering: LoweringKind,
        range: Range<usize>,
        replacement: impl Into<String>,
    ) -> LoweringOperation {
        let source_span = self.source_span_at(range.start);
        LoweringOperation::replace(range, replacement, source_span, lowering)
    }

    #[cfg(test)]
    pub(crate) fn source_span_at(&self, offset: usize) -> SourceSpan {
        line_at_offset(&self.lines, offset)
            .map(|line| line.source_span)
            .unwrap_or(self.fallback_span)
    }

    pub(crate) fn apply_operations(
        &mut self,
        operations: Vec<LoweringOperation>,
    ) -> Result<(), LoweringOperationError> {
        if operations.is_empty() {
            return Ok(());
        }

        let code = self.code();
        self.lines = operation::apply_operations(&self.lines, &code, operations)?;
        Ok(())
    }

    #[cfg(test)]
    fn push_syntax_text(&mut self, text: &str, origin: Option<(SourceSpan, LoweringKind)>) {
        let inherited = self
            .lines
            .last()
            .map(|line| (line.source_span, line.lowering))
            .unwrap_or((self.fallback_span, LoweringKind::Source));
        let (source_span, lowering) = origin.unwrap_or(inherited);

        for piece in split_lines(text) {
            if let Some(line) = self
                .lines
                .last_mut()
                .filter(|line| !line.text.ends_with('\n'))
            {
                line.text.push_str(piece);
                if origin.is_some() {
                    line.source_span = source_span;
                    line.lowering = lowering;
                }
            } else {
                self.lines.push(LoweredLine {
                    text: piece.to_owned(),
                    parser_start_column: 1,
                    source_fragment: None,
                    source_span,
                    lowering,
                });
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn finish(self) -> LuaEmission {
        let raw = self.code();
        let trimmed = raw.trim_matches(char::is_whitespace);
        if trimmed.is_empty() {
            return LuaEmission {
                code: String::new(),
                provenance: Vec::new(),
            };
        }

        let leading = raw.len() - raw.trim_start_matches(char::is_whitespace).len();
        let code = format!("{trimmed}\n");
        let mut provenance = Vec::new();
        let mut raw_offset = leading;

        for (index, line) in split_lines(&code).into_iter().enumerate() {
            let lowered = line_at_offset(&self.lines, raw_offset).unwrap_or_else(|| {
                self.lines
                    .last()
                    .expect("non-empty lowering output should retain one provenance line")
            });

            provenance.push(LuaLineProvenance {
                generated_line: index + 1,
                source_span: lowered.source_span,
                lowering: lowered.lowering,
            });
            raw_offset += line.len();
        }

        LuaEmission { code, provenance }
    }

    fn parser_provenance(&self) -> Vec<ParserLineProvenance> {
        self.lines
            .iter()
            .map(|line| ParserLineProvenance {
                source_span: line.source_span,
                parser_start_column: line.parser_start_column,
                source_fragment: line.source_fragment,
                class_generated: line.lowering == LoweringKind::Class,
            })
            .collect()
    }
}

pub(crate) fn lower_classes_for_parser(source: &str) -> (String, Vec<ParserLineProvenance>) {
    let mut document = LoweringDocument::from_source(source);
    let operations = classes::class_lowering_edits(source)
        .into_iter()
        .map(|edit| {
            LoweringOperation::replace_with_parser_provenance(
                edit.range,
                edit.replacement,
                edit.source_span,
                LoweringKind::Class,
                edit.parser_provenance,
            )
        })
        .collect();

    document
        .apply_operations(operations)
        .expect("class parser lowering edits should be valid and non-overlapping");

    let provenance = document.parser_provenance();
    (document.code(), provenance)
}

#[derive(Clone, Debug)]
#[cfg(test)]
struct SyntaxTokenOrigin {
    start: usize,
    end: usize,
    text: String,
    kind: TokenKind,
    source_span: SourceSpan,
    lowering: LoweringKind,
}

#[cfg(test)]
fn surviving_syntax_tokens(ast: &ast::Ast, parsed: &ParsedSource) -> Vec<SyntaxTokenOrigin> {
    let mut tokens = Vec::new();

    for reference in ast.tokens().chain(std::iter::once(ast.eof())) {
        collect_reference_origins(reference, parsed, &mut tokens);
    }

    tokens.sort_by_key(|token| (token.start, token.end));
    tokens.dedup_by(|left, right| {
        left.start == right.start
            && left.end == right.end
            && left.kind == right.kind
            && left.text == right.text
    });
    tokens
}

#[cfg(test)]
fn collect_reference_origins(
    reference: &TokenReference,
    parsed: &ParsedSource,
    output: &mut Vec<SyntaxTokenOrigin>,
) {
    for token in reference
        .leading_trivia()
        .chain(std::iter::once(reference.token()))
        .chain(reference.trailing_trivia())
    {
        let Some((source_span, lowering)) = positioned_token_origin(token, parsed) else {
            continue;
        };
        let text = token.to_string();
        if text.is_empty() {
            continue;
        }

        output.push(SyntaxTokenOrigin {
            start: token.start_position().bytes(),
            end: token.end_position().bytes(),
            text,
            kind: token.token_kind(),
            source_span,
            lowering,
        });
    }
}

#[cfg(test)]
fn positioned_token_origin(
    token: &Token,
    parsed: &ParsedSource,
) -> Option<(SourceSpan, LoweringKind)> {
    let start = token.start_position();
    let end = token.end_position();
    let text = token.to_string();
    let positioned_text = parsed.raw.parser_source.get(start.bytes()..end.bytes())?;

    if positioned_text != text {
        return None;
    }

    parser_range_origin(parsed, start, end)
}

#[cfg(test)]
fn parser_range_origin(
    parsed: &ParsedSource,
    start: Position,
    end: Position,
) -> Option<(SourceSpan, LoweringKind)> {
    let start_index = start.line().max(1) - 1;
    let end_index = end.line().max(1) - 1;
    let start_line = parsed.raw.parser_provenance.get(start_index)?;
    let end_line = parsed
        .raw
        .parser_provenance
        .get(end_index)
        .unwrap_or(start_line);
    let class_generated = start_line.class_generated || end_line.class_generated;

    if class_generated {
        return Some((start_line.source_span, LoweringKind::Class));
    }

    let source_span = SourceSpan {
        start: start_line.source_span.start,
        end: end_line.source_span.end,
    };

    Some((source_span, LoweringKind::Source))
}

#[cfg(test)]
fn line_at_offset(lines: &[LoweredLine], offset: usize) -> Option<&LoweredLine> {
    let mut cursor = 0usize;

    for line in lines {
        let end = cursor + line.text.len();
        if offset < end || (line.text.is_empty() && offset == cursor) {
            return Some(line);
        }
        cursor = end;
    }

    lines.last()
}

fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.split_inclusive('\n').collect()
    }
}

#[cfg(test)]
fn line_span(source: &str, line: usize) -> SourceSpan {
    text_line_span(
        source.lines().nth(line.saturating_sub(1)).unwrap_or(""),
        line,
    )
}

fn text_line_span(text: &str, line: usize) -> SourceSpan {
    // Work from the current line instead of rescanning the source prefix for
    // every line. `lines` preserves the existing LF/CRLF and scalar-column rules.
    let text = text.lines().next().unwrap_or("");
    SourceSpan {
        start: SourcePosition { line, column: 1 },
        end: SourcePosition {
            line,
            column: text.chars().count() + 1,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_tua_source;

    #[test]
    fn source_line_provenance_preserves_unicode_and_line_endings() {
        for source in [
            "",
            "\n",
            "\r\n",
            "🐸 café\r\n\nlast\r",
            "first\nlast",
            "first\nlast\n",
        ] {
            let document = LoweringDocument::from_source(source);
            assert_eq!(document.code(), source);
            for (index, line) in document.lines.iter().enumerate() {
                let expected_text = source.lines().nth(index).unwrap_or("");
                assert_eq!(
                    line.source_span,
                    SourceSpan {
                        start: SourcePosition {
                            line: index + 1,
                            column: 1
                        },
                        end: SourcePosition {
                            line: index + 1,
                            column: expected_text.chars().count() + 1
                        },
                    }
                );
            }
        }
    }

    #[test]
    fn operation_preserves_unchanged_lines_and_marks_generated_lines() {
        let parsed = parse_tua_source(
            "src/main.tua",
            "local value: number = 1\nvalue += 2\nprint(value)\n",
        )
        .expect("fixture should parse");
        let mut document = LoweringDocument::from_erased_lua(
            "local value = 1\nvalue += 2\nprint(value)\n".to_owned(),
            &parsed,
        );

        let code = document.code();
        let start = code.find("value += 2").expect("assignment should exist");
        let operation = document.operation(
            LoweringKind::CompoundAssignment,
            start..start + "value += 2".len(),
            "value = value + 2",
        );
        document
            .apply_operations(vec![operation])
            .expect("operation should apply");
        let emission = document.finish();

        assert_eq!(emission.provenance[0].lowering, LoweringKind::Source);
        assert_eq!(
            emission.provenance[1].lowering,
            LoweringKind::CompoundAssignment
        );
        assert_eq!(emission.provenance[1].source_span.start.line, 2);
        assert_eq!(emission.provenance[2].lowering, LoweringKind::Source);
    }

    #[test]
    fn operation_maps_inserted_lines_to_explicit_source_span() {
        let parsed = parse_tua_source(
            "src/main.tua",
            "local function greet(name: string = \"Ada\")\n  return name\nend\n",
        )
        .expect("fixture should parse");
        let mut document = LoweringDocument::from_erased_lua(
            "local function greet(name)\n  return name\nend\n".to_owned(),
            &parsed,
        );

        let insert_at = document
            .code()
            .find('\n')
            .map(|offset| offset + 1)
            .expect("function header should end with a newline");
        let source_span = parsed.function_annotations[0].default_parameters[0]
            .span
            .expect("default should have a source span");
        document
            .apply_operations(vec![LoweringOperation::insert(
                insert_at,
                "  if name == nil then\n    name = \"Ada\"\n  end\n",
                source_span,
                LoweringKind::DefaultParameter,
            )])
            .expect("operation should apply");
        let emission = document.finish();

        assert!(emission.provenance[1..4]
            .iter()
            .all(|line| line.lowering == LoweringKind::DefaultParameter));
        assert!(emission.provenance[1..4]
            .iter()
            .all(|line| line.source_span.start.line == 1));
    }

    #[test]
    fn operation_preserves_following_source_after_large_expansion() {
        let source = "local before = 1\nlocal after = 2\n";
        let parsed = parse_tua_source("src/main.tua", source).expect("fixture should parse");
        let mut document = LoweringDocument::from_erased_lua(source.to_owned(), &parsed);
        let mut expanded = String::new();

        for index in 0..80 {
            expanded.push_str(&format!("-- generated {index}\n"));
        }

        let insert_at = "local before = 1\n".len();
        let source_span = document.source_span_at(insert_at);
        document
            .apply_operations(vec![LoweringOperation::insert(
                insert_at,
                expanded,
                source_span,
                LoweringKind::Annotation,
            )])
            .expect("large insertion should apply");
        let emission = document.finish();

        assert_eq!(emission.provenance.len(), 82);
        assert!(emission.provenance[1..81]
            .iter()
            .all(|line| line.lowering == LoweringKind::Annotation));
        assert_eq!(emission.provenance[81].lowering, LoweringKind::Source);
        assert_eq!(emission.provenance[81].source_span.start.line, 2);
    }

    #[test]
    fn operations_preserve_multiline_and_non_ascii_provenance() {
        let source = "local text = \"Olá\"\nvalue += 1\n";
        let parsed = parse_tua_source("src/main.tua", source).expect("fixture should parse");
        let mut document = LoweringDocument::from_erased_lua(source.to_owned(), &parsed);
        let start = source.find("value += 1").expect("assignment should exist");
        let operation = document.operation(
            LoweringKind::CompoundAssignment,
            start..start + "value += 1".len(),
            "value = value + 1\nprint(\"✓\")",
        );

        document
            .apply_operations(vec![operation])
            .expect("multiline operation should apply");
        let emission = document.finish();

        assert_eq!(
            emission.code,
            "local text = \"Olá\"\nvalue = value + 1\nprint(\"✓\")\n"
        );
        assert_eq!(emission.provenance[0].lowering, LoweringKind::Source);
        assert!(emission.provenance[1..]
            .iter()
            .all(|line| line.lowering == LoweringKind::CompoundAssignment));
        assert!(emission.provenance[1..]
            .iter()
            .all(|line| line.source_span.start.line == 2));
    }

    #[test]
    fn operations_reject_overlaps_and_utf8_splits() {
        let source = "local text = \"Olá\"\n";
        let parsed = parse_tua_source("src/main.tua", source).expect("fixture should parse");
        let mut document = LoweringDocument::from_erased_lua(source.to_owned(), &parsed);
        let source_span = document.source_span_at(0);
        let overlap = document
            .apply_operations(vec![
                LoweringOperation::replace(6..12, "first", source_span, LoweringKind::BuiltinCall),
                LoweringOperation::replace(10..15, "second", source_span, LoweringKind::Import),
            ])
            .expect_err("overlapping operations should fail");
        assert!(matches!(overlap, LoweringOperationError::Overlap { .. }));

        let non_ascii = source
            .find('á')
            .expect("fixture should contain non-ASCII text");
        let utf8_split = document
            .apply_operations(vec![LoweringOperation::insert(
                non_ascii + 1,
                "invalid",
                source_span,
                LoweringKind::Annotation,
            )])
            .expect_err("UTF-8 split should fail");
        assert_eq!(
            utf8_split,
            LoweringOperationError::InvalidUtf8Boundary {
                offset: non_ascii + 1
            }
        );
    }

    // M1 Luau migration experiment: demonstrate that source-backed operations,
    // rather than a second type solver or approximate generated-text mapping,
    // can lower this particular new grammar form. Not production support.
    #[test]
    fn luau_migration_spike_if_expression_source_provenance() {
        use full_moon::ast::luau::IfExpression;
        use full_moon::visitors::Visitor;

        #[derive(Default)]
        struct IfExpressionOperations {
            operations: Vec<LoweringOperation>,
        }

        impl IfExpressionOperations {
            fn replace_keyword(&mut self, keyword: &TokenReference, replacement: &str) {
                let start = keyword.token().start_position();
                let end = keyword.token().end_position();
                self.operations.push(LoweringOperation::replace(
                    start.bytes()..end.bytes(),
                    replacement,
                    SourceSpan::from_range(start, end),
                    // No production lowering kind is introduced by this spike.
                    LoweringKind::Source,
                ));
            }
        }

        impl Visitor for IfExpressionOperations {
            fn visit_if_expression(&mut self, expression: &IfExpression) {
                assert!(expression.binding().is_none());
                self.replace_keyword(expression.if_token(), "((");
                self.replace_keyword(expression.then_token(), ") and { (");
                let mut branches = 1;
                for branch in expression.else_if_expressions().into_iter().flatten() {
                    assert!(branch.binding().is_none());
                    self.replace_keyword(branch.else_if_token(), ") } or ((");
                    self.replace_keyword(branch.then_token(), ") and { (");
                    branches += 1;
                }
                self.replace_keyword(expression.else_token(), ") } or { (");
                let (start, end) = expression.else_expression().range().unwrap();
                self.operations.push(LoweringOperation::insert(
                    end.bytes(),
                    format!(") }}{}[1]", ")".repeat(branches)),
                    SourceSpan::from_range(start, end),
                    LoweringKind::Source,
                ));
            }
        }

        let source =
            include_str!("../../../../scripts/luau-migration/lowering/fixtures/provenance.luau");
        let expected = include_str!(
            "../../../../scripts/luau-migration/lowering/fixtures/provenance.expected.lua"
        );
        let ast = full_moon::parse_fallible(source, LuaVersion::luau())
            .into_result()
            .expect("the upstream structural parser supports this Luau form");
        let mut visitor = IfExpressionOperations::default();
        visitor.visit_ast(&ast);

        let mut document = LoweringDocument::from_source(source);
        document.apply_operations(visitor.operations).unwrap();
        let emission = document.finish();
        assert_eq!(emission.code, expected);
        full_moon::parse_fallible(&emission.code, LuaVersion::lua51())
            .into_result()
            .expect("the lowered fixture parses as Lua 5.1");

        // Line-level provenance retains authored locations after the
        // transformation. Generated spans on branch lines describe original
        // syntax tokens rather than an inferred offset in generated text.
        assert_eq!(emission.provenance.len(), source.lines().count());
        for (index, line) in emission.provenance.iter().enumerate() {
            assert_eq!(line.generated_line, index + 1);
            assert_eq!(line.source_span.start.line, index + 1);
        }
        let second_then = source.lines().nth(8).unwrap().find("then").unwrap() + 1;
        assert_eq!(
            emission.provenance[8].source_span,
            SourceSpan {
                start: SourcePosition {
                    line: 9,
                    column: second_then,
                },
                end: SourcePosition {
                    line: 9,
                    column: second_then + 4,
                },
            }
        );
    }

    #[test]
    fn same_offset_insertions_keep_declared_order() {
        let source = "local first = 1\nlocal second = 2\n";
        let parsed = parse_tua_source("src/main.tua", source).expect("fixture should parse");
        let mut document = LoweringDocument::from_erased_lua(source.to_owned(), &parsed);
        let first_span = document.source_span_at(0);
        let second_span = document.source_span_at("local first = 1\n".len());

        document
            .apply_operations(vec![
                LoweringOperation::insert(0, "-- first\n", first_span, LoweringKind::BuiltinCall),
                LoweringOperation::insert(0, "-- second\n", second_span, LoweringKind::Import),
            ])
            .expect("insertions should apply");
        let emission = document.finish();

        assert!(emission.code.starts_with("-- first\n-- second\n"));
        assert_eq!(emission.provenance[0].source_span.start.line, 1);
        assert_eq!(emission.provenance[1].source_span.start.line, 2);
    }
}
