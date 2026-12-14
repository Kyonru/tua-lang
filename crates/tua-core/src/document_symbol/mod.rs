use crate::hir::{lower_parsed_source, HirExportValue, HirModule, HirSymbolId, HirSymbolKind};
use crate::{ParsedSource, SourcePosition, SourceSpan};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: DocumentSymbolKind,
    pub detail: Option<String>,
    pub range: SourceSpan,
    pub selection_range: SourceSpan,
    pub children: Vec<DocumentSymbol>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentSymbolKind {
    Class,
    Constructor,
    Method,
    TypeAlias,
    Function,
    Local,
    Parameter,
    Field,
    ModuleExports,
}

pub fn document_symbols_parsed_source(parsed: &ParsedSource) -> Vec<DocumentSymbol> {
    let hir = lower_parsed_source(parsed);

    document_symbols_with_hir(&hir)
}

fn document_symbols_with_hir(hir: &HirModule) -> Vec<DocumentSymbol> {
    let mut symbols = hir
        .symbols()
        .iter()
        .filter(|symbol| symbol.kind == HirSymbolKind::Function)
        .map(|symbol| {
            document_symbol(DocumentSymbol {
                name: symbol.name.clone(),
                kind: DocumentSymbolKind::Function,
                detail: None,
                range: symbol.origin_span,
                selection_range: symbol.name_span,
                children: parameter_symbols(hir, symbol.id),
            })
        })
        .collect::<Vec<_>>();
    if let Some(exports) = module_exports_symbol(hir) {
        symbols.push(exports);
    }
    symbols.sort_by_key(|symbol| position_key(symbol.range.start));
    symbols
}

fn parameter_symbols(hir: &HirModule, parent: HirSymbolId) -> Vec<DocumentSymbol> {
    hir.symbols()
        .iter()
        .filter(|symbol| symbol.kind == HirSymbolKind::Parameter && symbol.parent == Some(parent))
        .map(|symbol| {
            document_symbol(DocumentSymbol {
                name: symbol.name.clone(),
                kind: DocumentSymbolKind::Parameter,
                detail: None,
                range: symbol.origin_span,
                selection_range: symbol.name_span,
                children: Vec::new(),
            })
        })
        .collect()
}

fn module_exports_symbol(hir: &HirModule) -> Option<DocumentSymbol> {
    let children = hir
        .exports
        .iter()
        .filter(|export| matches!(export.value, HirExportValue::Symbol(_)))
        .map(|export| {
            document_symbol(DocumentSymbol {
                name: export.name.clone(),
                kind: DocumentSymbolKind::Field,
                detail: Some("export".to_owned()),
                range: export.origin_span,
                selection_range: export.name_span,
                children: Vec::new(),
            })
        })
        .collect::<Vec<_>>();
    let range = children
        .iter()
        .map(|child| child.range)
        .reduce(enclosing_span)?;

    (!children.is_empty()).then(|| {
        document_symbol(DocumentSymbol {
            name: "exports".to_owned(),
            kind: DocumentSymbolKind::ModuleExports,
            detail: Some("module exports".to_owned()),
            range,
            selection_range: range,
            children,
        })
    })
}

fn document_symbol(mut symbol: DocumentSymbol) -> DocumentSymbol {
    symbol.range = enclosing_span(symbol.range, symbol.selection_range);
    symbol
}

fn enclosing_span(range: SourceSpan, selection_range: SourceSpan) -> SourceSpan {
    SourceSpan {
        start: min_position(range.start, selection_range.start),
        end: max_position(range.end, selection_range.end),
    }
}

fn min_position(left: SourcePosition, right: SourcePosition) -> SourcePosition {
    if position_key(left) <= position_key(right) {
        left
    } else {
        right
    }
}

fn max_position(left: SourcePosition, right: SourcePosition) -> SourcePosition {
    if position_key(left) >= position_key(right) {
        left
    } else {
        right
    }
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

#[cfg(test)]
mod tests;
