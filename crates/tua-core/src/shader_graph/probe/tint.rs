//! A pixel shader that draws the sprite but never reads its color input, so
//! love.graphics.setColor does nothing. A full-screen effect often means it.
use super::pitfalls::{children, every, field, line, words};
use serde::Serialize;
use std::ops::Range;
use tree_sitter::Node;

/// `effect()` ignores the color that LÖVE draws with.
#[derive(Debug, PartialEq, Serialize)]
pub struct Tint {
    /// Line of `effect()`, from 1.
    pub line: usize,
    /// The color input, or nothing when the author left it unnamed.
    pub name: Option<String>,
    /// Insertions that multiply every result by the color.
    #[serde(skip)]
    pub inserts: Vec<(usize, String)>,
}

/// The type and name of a parameter such as `vec4 color` or `vec4`.
fn parameter<'a>(source: &'a str, node: Node<'_>) -> (Option<&'a str>, Option<&'a str>) {
    let text = |name| field(node, name).map(|n| &source[n.byte_range()]);
    (text("type"), text("name"))
}

/// Whether the effect samples this image or hands it to a helper.
fn draws(source: &str, body: Node<'_>, image: &str) -> bool {
    let mut found = false;
    every(body, &mut |node| {
        found |= node.kind() == "argument_list"
            && children(node)
                .iter()
                .any(|n| n.kind() == "identifier" && &source[n.byte_range()] == image);
    });
    found
}

pub(super) fn mentions(source: &str, node: Node<'_>, name: &str) -> bool {
    let mut found = false;
    every(node, &mut |n| {
        // A leaf, or text the parser does not look into, such as a macro body.
        found |= n.named_child_count() == 0 && words(&source[n.byte_range()]).any(|w| w == name);
    });
    found
}

/// Only certain cases are reported: one `effect()` that returns its color, and
/// no other way to read the tint.
pub(in crate::shader_graph) fn find(source: &str) -> Option<Tint> {
    let tree = super::super::parse(source).ok()?;
    let root = tree.root_node();
    if root.has_error()
        || mentions(source, root, "VaryingColor")
        || mentions(source, root, "VertexColor")
    {
        return None;
    }
    let mut effects = Vec::new();
    every(root, &mut |node| {
        let name = field(node, "name").map(|n| &source[n.byte_range()]);
        if node.kind() == "function_declarator" && name == Some("effect") {
            effects.push(node);
        }
    });
    let [effect] = effects[..] else { return None };
    let result = field(effect, "return_type").map(|n| source[n.byte_range()].trim());
    let body = effect.next_named_sibling()?;
    let parameters = children(field(effect, "parameters")?);
    let [color, image, _, _] = parameters[..] else {
        return None;
    };
    let ((Some("vec4"), name), (Some("Image"), Some(image))) =
        (parameter(source, color), parameter(source, image))
    else {
        return None;
    };
    if result != Some("vec4") || !draws(source, body, image) {
        return None;
    }
    let mut macros = Vec::new();
    every(root, &mut |node| {
        if matches!(node.kind(), "preproc_def" | "preproc_function_def") {
            macros.push(node);
        }
    });
    if let Some(name) = name {
        if mentions(source, body, name) || macros.iter().any(|&m| mentions(source, m, name)) {
            return None;
        }
    }
    let mut inserts = Vec::new();
    let factor = match name {
        Some(name) => name,
        None => {
            let fresh = ["tint", "drawColor"]
                .into_iter()
                .find(|fresh| !words(source).any(|w| w == *fresh))?;
            inserts.push((color.end_byte(), format!(" {fresh}")));
            fresh
        }
    };
    every(body, &mut |node| {
        if node.kind() != "return_statement" {
            return;
        }
        let Some(value) = children(node).into_iter().next() else {
            return;
        };
        let Range { start, end } = value.byte_range();
        let product = value.kind() == "binary_expression"
            && field(value, "operator")
                .is_some_and(|n| matches!(&source[n.byte_range()], "*" | "/"));
        let whole = matches!(
            value.kind(),
            "function_call" | "identifier" | "parenthesized_expression"
        );
        if product || whole {
            inserts.push((end, format!(" * {factor}")));
        } else {
            inserts.push((start, "(".into()));
            inserts.push((end, format!(") * {factor}")));
        }
    });
    inserts.sort();
    (inserts.len() > usize::from(name.is_none())).then(|| Tint {
        line: line(effect),
        name: name.map(str::to_owned),
        inserts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(source: &str) -> Option<String> {
        find(source)?;
        let patch = super::super::super::tint_edit(source).unwrap();
        let mut after = source.to_owned();
        after.replace_range(patch.bytes, &patch.new_text);
        assert_eq!(find(&after), None, "the fix settles it: {after}");
        Some(after)
    }

    fn effect(body: &str) -> String {
        format!("vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{{\n{body}\n}}\n")
    }

    #[test]
    fn a_fix_multiplies_every_result_by_the_color() {
        for (before, after) in [
            ("return Texel(tex, uv);", "return Texel(tex, uv) * color;"),
            (
                "vec4 c = Texel(tex, uv); // color\nif (c.a < 0.5) return c;\nreturn vec4(1.0) - c;",
                "vec4 c = Texel(tex, uv); // color\nif (c.a < 0.5) return c * color;\nreturn (vec4(1.0) - c) * color;",
            ),
            (
                "return Texel(tex, uv) / 2.0;",
                "return Texel(tex, uv) / 2.0 * color;",
            ),
            (
                "return uv.x > 0.5 ? Texel(tex, uv) : vec4(1.0);",
                "return (uv.x > 0.5 ? Texel(tex, uv) : vec4(1.0)) * color;",
            ),
        ] {
            assert_eq!(fixed(&effect(before)), Some(effect(after)));
        }
        let unnamed = effect("return Texel(tex, uv);").replace("vec4 color", "vec4");
        assert_eq!(
            fixed(&unnamed),
            Some(effect("return Texel(tex, uv) * tint;").replace("vec4 color", "vec4 tint"))
        );
        let windows = effect("return Texel(tex, uv);").replace('\n', "\r\n");
        assert_eq!(
            fixed(&windows),
            Some(windows.replace("uv);", "uv) * color;"))
        );
    }

    #[test]
    fn only_a_drawn_sprite_without_its_color_is_reported() {
        for source in [
            effect("return Texel(tex, uv) * color;"),
            effect("return vec4(uv, 0.0, 1.0);"),
            effect("return Texel(tex, uv) * VaryingColor;"),
            effect("return Texel(tex, uv) * vec4(1.0, 1.0, 1.0, color.a);"),
            format!(
                "#define SHADE(c) (c * color)\n{}",
                effect("return SHADE(Texel(tex, uv));")
            ),
            format!(
                "#ifdef A\n{0}#else\n{0}#endif\n",
                effect("return Texel(tex, uv);")
            ),
            effect("return Texel(tex, uv"),
            "void effect()\n{\n    love_PixelColor = Texel(MainTex, VaryingTexCoord.xy);\n}\n"
                .into(),
        ] {
            assert_eq!(find(&source), None, "{source}");
        }
    }
}
