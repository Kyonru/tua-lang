//! Legacy adapter for the shared source-owned rich dialogue editor grammar.
use super::*;

impl AnalysisSnapshot {
    pub(super) fn dialogue_rich_completion(
        &self,
        path: &Path,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        crate::dialogue_asset::editor::rich_completion(&self.file(path)?.source, position)
    }
    pub(super) fn dialogue_rich_hover(
        &self,
        path: &Path,
        position: SourcePosition,
    ) -> Option<Hover> {
        crate::dialogue_asset::editor::rich_hover(&self.file(path)?.source, position)
    }
    pub(super) fn dialogue_text_actions(
        &self,
        path: &Path,
        range: AssistRange,
        kinds: &[AssistKind],
    ) -> Vec<Assist> {
        if !kinds.is_empty() && !kinds.contains(&AssistKind::RefactorDialogueText) {
            return Vec::new();
        }
        self.file(path)
            .and_then(|file| {
                crate::dialogue_asset::editor::selection_actions(path, &file.source, range)
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod formatting_tests {
    use super::*;

    fn actions(source: &str, selected: &str) -> Vec<Assist> {
        let start = source.find(selected).unwrap();
        let prefix = &source[..start];
        let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
        let mut host = AnalysisHost::new();
        host.set_file("scene.tdialogue", source);
        host.snapshot().code_actions(
            "scene.tdialogue",
            AssistRange {
                start: SourcePosition { line, column },
                end: SourcePosition {
                    line,
                    column: column + selected.chars().count(),
                },
            },
            &[],
            &[AssistKind::RefactorDialogueText],
        )
    }

    #[test]
    fn dialogue_formatting_preserves_unicode_crlf_and_balanced_marks() {
        let source =
            "@dialogue 1\r\n@text rich\r\n[start]\r\n: 🐸 café %{name} [em]hello[/em] (end)\r\n";
        for selected in ["café", "%{name}"] {
            let edits = actions(source, selected);
            assert!(!edits.is_empty(), "{selected}");
            let edit = &edits[0].edit.changes[Path::new("scene.tdialogue")][0];
            assert_eq!(edit.new_text, format!("[em]{selected}[/em]"));
        }
    }

    #[test]
    fn dialogue_formatting_rejects_syntax_partial_tokens_and_plain_scripts() {
        let source = "@dialogue 1\n@text rich\n[start]\n: Hello %{name} \\[ [em]world[/em] (end)\n-> Choose [target:done]\n@reason Unavailable\n";
        for selected in [
            "name",
            "[em]world",
            "em",
            "(end)",
            "target",
            "start",
            "[",
            "\\",
        ] {
            assert!(actions(source, selected).is_empty(), "{selected}");
        }
        assert_eq!(actions(source, "Choose").len(), 6);
        assert_eq!(actions(source, "Unavailable").len(), 6);
        assert!(actions(&source.replace("@text rich\n", ""), "Hello").is_empty());
    }
    #[test]
    fn dialogue_formatting_toggles_nested_styles_independently() {
        let source =
            "@dialogue 1\n@text rich\n[start]\n: [em][style=thought]café[/style][/em] (end)\n";
        for selected in [
            "café",
            "[em][style=thought]café[/style][/em]",
            "[style=thought]café[/style]",
        ] {
            let actions = actions(source, selected);
            let emphasis = actions
                .iter()
                .find(|action| action.title == "Remove Emphasis")
                .unwrap();
            let edit = &emphasis.edit.changes[Path::new("scene.tdialogue")][0];
            assert_eq!(edit.new_text, "[style=thought]café[/style]");
            assert!(actions
                .iter()
                .any(|action| action.title == "Remove Thought / italic"));
            assert!(actions.iter().any(|action| action.title == "Underline"));
        }
        assert!(actions(source, "caf")
            .iter()
            .all(|action| !action.title.starts_with("Remove")));
    }
}
