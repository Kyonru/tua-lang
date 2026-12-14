//! Read-only module creation previews from the retained require resolver.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::code_action::{create_module_stub, module_relative_path};
use crate::module_path_index::{relative_luau_module_base, unqualified_luau_module_key};
use crate::{
    AssistRange, CodeAction, Diagnostic, DiagnosticCode, ProjectSourceKind, ProjectWorkspace,
    SourceSpan, VfsSnapshot,
};

use super::{LuauProjectAnalysis, LuauStatus};

pub(super) fn creation_path(
    workspace: &ProjectWorkspace,
    importer: &Path,
    literal: &str,
) -> Option<(PathBuf, String)> {
    let stock = workspace.source_classification(importer) == ProjectSourceKind::Lua;
    let extension = if stock {
        "lua"
    } else {
        &workspace.config().extension
    };
    if literal.starts_with('@') {
        return None;
    }
    let base = if literal.starts_with('.') {
        if stock {
            return None;
        }
        let (base, root) =
            relative_luau_module_base(importer, literal, workspace.require_roots()).ok()?;
        if base == *root {
            return None;
        }
        match workspace.source_classification(&base) {
            ProjectSourceKind::Typed | ProjectSourceKind::Lua => Some(base),
            ProjectSourceKind::Other => {
                let mut name = base.into_os_string();
                name.push(".");
                name.push(extension);
                Some(name.into())
            }
            _ => None,
        }?
    } else {
        workspace
            .primary_source_root()
            .join(module_relative_path(literal)?)
            .with_extension(extension)
    };
    if !matches!(
        workspace.source_classification(&base),
        ProjectSourceKind::Typed | ProjectSourceKind::Lua
    ) {
        return None;
    }
    let key = workspace.module_name_for_path(&base)?;
    if !literal.starts_with('.')
        && unqualified_luau_module_key(literal, workspace.require_path_separator()).ok()? != key
    {
        return None;
    }
    Some((base, key))
}

fn can_create(target: &Path, workspace: &ProjectWorkspace, snapshot: &VfsSnapshot) -> bool {
    if !target.starts_with(workspace.root())
        || workspace.is_ignored(target)
        || workspace
            .type_libraries()
            .iter()
            .any(|library| target.starts_with(library.root()))
        || snapshot.source(target).is_some()
        || !std::fs::symlink_metadata(target)
            .is_err_and(|error| error.kind() == ErrorKind::NotFound)
    {
        return false;
    }
    let Ok(root) = workspace.root().canonicalize() else {
        return false;
    };
    for ancestor in target.ancestors().skip(1) {
        match std::fs::symlink_metadata(ancestor) {
            Ok(_) => {
                return ancestor
                    .canonicalize()
                    .is_ok_and(|path| path.starts_with(&root) && path.is_dir());
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => return false,
        }
    }
    false
}

impl LuauProjectAnalysis {
    pub(in crate::analysis) fn missing_require_actions(
        &self,
        workspace: &ProjectWorkspace,
        snapshot: &VfsSnapshot,
        selection: SourceSpan,
        diagnostics: &[Diagnostic],
    ) -> Vec<CodeAction> {
        let entry = &self.analysis.entry;
        if self.analysis.status != LuauStatus::Checked
            || !matches!(
                workspace.source_classification(entry),
                ProjectSourceKind::Typed | ProjectSourceKind::Lua
            )
        {
            return Vec::new();
        }
        let Some(source) = snapshot.source(entry) else {
            return Vec::new();
        };
        let selection = AssistRange {
            start: selection.start,
            end: selection.end,
        };
        let mut targets = BTreeSet::new();
        self.analysis
            .unresolved_requires
            .iter()
            .filter(|issue| &issue.importer == entry)
            .filter_map(|issue| {
                let target = issue.creation_target.as_ref()?;
                let span = issue.span.to_source_span(source)?;
                let site = AssistRange {
                    start: span.start,
                    end: span.end,
                };
                if !(selection.contains(span.start) || site.contains(selection.start))
                    || !diagnostics.iter().any(|diagnostic| {
                        diagnostic.code == Some(DiagnosticCode::LINT_MISSING_REQUIRE)
                            && &diagnostic.file == entry
                            && (diagnostic.line, diagnostic.column)
                                == (span.start.line, span.start.column)
                            && (diagnostic.end_line, diagnostic.end_column)
                                == (span.end.line, span.end.column)
                    })
                {
                    return None;
                }
                if !targets.insert(target) || !can_create(target, workspace, snapshot) {
                    return None;
                }
                Some(create_module_stub(target.clone(), &issue.literal, false))
            })
            .collect()
    }
}
