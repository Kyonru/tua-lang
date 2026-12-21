//! A `vec2` the game sends that only repeats the screen size. LÖVE already
//! has it as `love_ScreenSize.xy`, and that also follows a Canvas.
use super::pitfalls::{children, every, field, line, words};
use super::tint::mentions;
use serde::Serialize;
use tree_sitter::Node;

/// An input that holds the size of the screen or Canvas.
#[derive(Debug, PartialEq, Serialize)]
pub struct ScreenSize {
    /// Line of the declaration, from 1.
    pub line: usize,
    pub name: String,
}

/// Names that say "screen size". A plain `size` could be an image's.
fn screen_name(name: &str) -> bool {
    let plain = name.trim_start_matches('_');
    let plain = plain
        .strip_prefix("u_")
        .unwrap_or(plain)
        .replace('_', "")
        .to_ascii_lowercase();
    matches!(
        plain.as_str(),
        "resolution"
            | "screensize"
            | "screenresolution"
            | "screendimensions"
            | "windowsize"
            | "windowresolution"
            | "windowdimensions"
    )
}

/// The names that hold screen coordinates: the fourth `effect()` parameter,
/// `love_PixelCoord` and `gl_FragCoord`.
fn screen_coordinates(source: &str, root: Node<'_>) -> Vec<String> {
    let mut names = vec!["love_PixelCoord".to_owned(), "gl_FragCoord".to_owned()];
    every(root, &mut |node| {
        if node.kind() != "function_declarator"
            || field(node, "name").map(|n| &source[n.byte_range()]) != Some("effect")
        {
            return;
        }
        let parameters = field(node, "parameters").map(children).unwrap_or_default();
        if let [_, _, _, screen] = parameters[..] {
            if let Some(name) = field(screen, "declarator").or_else(|| field(screen, "name")) {
                names.push(source[name.byte_range()].to_owned());
            }
        }
    });
    names
}

/// `size`, or one part of it such as `size.y`.
fn is_size(source: &str, node: Node<'_>, name: &str) -> bool {
    match node.kind() {
        "identifier" => &source[node.byte_range()] == name,
        "field_expression" => field(node, "argument").is_some_and(|n| is_size(source, n, name)),
        _ => false,
    }
}

/// Only certain cases are reported: a `vec2` extern with a screen-size name,
/// which the shader divides screen coordinates by.
pub(in crate::shader_graph) fn find(source: &str) -> Vec<ScreenSize> {
    let Ok(tree) = super::super::parse(source) else {
        return Vec::new();
    };
    let root = tree.root_node();
    if root.has_error() || mentions(source, root, "love_ScreenSize") {
        return Vec::new();
    }
    let screens = screen_coordinates(source, root);
    let mut found = Vec::new();
    every(root, &mut |node| {
        if node.kind() != "declaration" {
            return;
        }
        let text = &source[node.byte_range()];
        let mut tokens = words(text).filter(|w| !w.is_empty());
        if !matches!(tokens.next(), Some("extern" | "uniform")) || text.contains(['[', '=']) {
            return;
        }
        let tokens = tokens
            .skip_while(|w| matches!(*w, "highp" | "mediump" | "lowp"))
            .collect::<Vec<_>>();
        let ["vec2", names @ ..] = &tokens[..] else {
            return;
        };
        for &name in names {
            if !screen_name(name) {
                continue;
            }
            let mut divides = false;
            every(root, &mut |n| {
                divides |= n.kind() == "binary_expression"
                    && field(n, "operator").is_some_and(|o| &source[o.byte_range()] == "/")
                    && field(n, "right").is_some_and(|r| is_size(source, r, name))
                    && field(n, "left")
                        .is_some_and(|l| screens.iter().any(|s| mentions(source, l, s)));
            });
            if divides {
                found.push(ScreenSize {
                    line: line(node),
                    name: name.to_owned(),
                });
            }
        }
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(source: &str) -> Vec<String> {
        find(source).into_iter().map(|s| s.name).collect()
    }

    const EFFECT: &str = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 pixel) { return BODY; }";

    fn shader(declaration: &str, body: &str) -> String {
        format!("{declaration}\n{}", EFFECT.replace("BODY", body))
    }

    #[test]
    fn screen_coordinates_over_a_screen_size_name() {
        let found = find(&shader(
            "extern vec2 resolution;",
            "vec4(pixel / resolution, 0.0, 1.0)",
        ));
        assert_eq!(
            found,
            [ScreenSize {
                line: 1,
                name: "resolution".into()
            }]
        );
        for (declaration, left) in [
            ("uniform vec2 screenSize;", "gl_FragCoord.xy"),
            ("extern highp vec2 u_resolution;", "love_PixelCoord"),
            ("extern vec2 window_size;", "(pixel - 4.0)"),
            ("extern vec2 _ScreenSize;", "(pixel * 2.0 - _ScreenSize)"),
        ] {
            let name = declaration
                .trim_end_matches(';')
                .rsplit(' ')
                .next()
                .unwrap();
            let body = format!("vec4({left} / {name}.y, 0.0, 1.0)");
            assert_eq!(names(&shader(declaration, &body)), [name], "{declaration}");
        }
    }

    #[test]
    fn other_sizes_and_uses_are_left_alone() {
        for (declaration, body) in [
            // An image size, even with a screen name, scales texture coordinates.
            (
                "extern vec2 resolution;",
                "Texel(t, floor(uv * resolution) / resolution)",
            ),
            // A plain size could be anything.
            ("extern vec2 size;", "vec4(pixel / size, 0.0, 1.0)"),
            // A texel size could be an image's.
            ("extern vec2 resolution;", "Texel(t, uv + 1.0 / resolution)"),
            (
                "extern vec3 resolution;",
                "vec4(pixel / resolution.xy, 0.0, 1.0)",
            ),
            (
                "extern vec2 resolution[2];",
                "vec4(pixel / resolution[0], 0.0, 1.0)",
            ),
            // Already uses what LÖVE provides.
            (
                "extern vec2 resolution;",
                "vec4(pixel / resolution + love_ScreenSize.xy, 0.0, 1.0)",
            ),
        ] {
            assert!(
                names(&shader(declaration, body)).is_empty(),
                "{declaration} {body}"
            );
        }
    }
}
