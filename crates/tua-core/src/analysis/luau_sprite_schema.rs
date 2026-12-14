//! Locations in the packaged Sprite schema document.
use std::collections::BTreeMap;
use std::sync::OnceLock;

use full_moon::ast::luau::{TypeFieldKey, TypeInfo};
use full_moon::ast::{LuaVersion, Stmt};

use super::luau_definitions::SPRITE_DEFINITION;
use crate::ast_utils::token_text;
use crate::SourceSpan;

fn schemas() -> &'static BTreeMap<String, BTreeMap<String, SourceSpan>> {
    static SCHEMAS: OnceLock<BTreeMap<String, BTreeMap<String, SourceSpan>>> = OnceLock::new();
    SCHEMAS.get_or_init(|| {
        let definitions = SPRITE_DEFINITION
            .split_once("\ndeclare function spriteSheet(")
            .expect("bundled Sprite constructor declaration")
            .0;
        let ast = full_moon::parse_fallible(definitions, LuaVersion::luau())
            .into_result()
            .expect("bundled Sprite schema definitions");
        ast.nodes()
            .stmts()
            .filter_map(|statement| {
                let Stmt::ExportedTypeDeclaration(declaration) = statement else {
                    return None;
                };
                let declaration = declaration.type_declaration();
                let name = token_text(declaration.type_name());
                let TypeInfo::Table { fields, .. } = declaration.type_definition() else {
                    return None;
                };
                if !name.ends_with("Config") {
                    return None;
                }
                let fields = fields
                    .iter()
                    .filter_map(|field| {
                        let TypeFieldKey::Name(key) = field.key() else {
                            return None;
                        };
                        let token = key.token();
                        Some((
                            token_text(key),
                            SourceSpan::from_range(token.start_position(), token.end_position()),
                        ))
                    })
                    .collect();
                Some((name, fields))
            })
            .collect()
    })
}

pub(crate) fn field_document(owner: &str, name: &str) -> Option<(&'static str, SourceSpan)> {
    if !owner.starts_with("Sprite") {
        return None;
    }
    let span = *schemas().get(owner)?.get(name)?;
    Some((SPRITE_DEFINITION, span))
}
