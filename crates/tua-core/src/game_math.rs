use crate::lua::{LuaItem, LuaItemKind};
#[cfg(test)]
use crate::scope::{scope_map_parsed_source, ScopeGlobalKind, ScopeResolution};
#[cfg(test)]
use crate::{ParsedSource, SourceSpan};
#[cfg(test)]
use full_moon::ast::{self, Expression, Index, Prefix, Suffix};
#[cfg(test)]
use full_moon::visitors::Visitor;
#[cfg(test)]
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum MathNamespace {
    Math,
    LoveMath,
}

impl MathNamespace {
    fn target(self) -> &'static str {
        match self {
            Self::Math => "math",
            Self::LoveMath => "love.math",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg(test)]
pub(crate) struct UsedGameMathHelper {
    pub(crate) namespace: MathNamespace,
    pub(crate) helper: GameMathHelper,
    pub(crate) source_span: SourceSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameMathHelper {
    pub(crate) label: &'static str,
    kind: LuaItemKind,
    math_detail: &'static str,
    love_detail: &'static str,
    documentation: &'static str,
    initializer: &'static str,
}

impl GameMathHelper {
    fn item(self, namespace: MathNamespace) -> LuaItem {
        LuaItem {
            label: self.label,
            kind: self.kind,
            detail: match namespace {
                MathNamespace::Math => self.math_detail,
                MathNamespace::LoveMath => self.love_detail,
            },
            documentation: self.documentation,
        }
    }

    pub(crate) fn definition(self, namespace: MathNamespace) -> String {
        let target = namespace.target();
        format!(
            "{target}.{} = {target}.{} or {}\n",
            self.label, self.label, self.initializer
        )
    }
}

pub(crate) fn items(namespace: MathNamespace, prefix: &str) -> impl Iterator<Item = LuaItem> + '_ {
    HELPERS
        .iter()
        .copied()
        .filter(move |helper| helper.label.starts_with(prefix))
        .map(move |helper| helper.item(namespace))
}

pub(crate) fn item(namespace: MathNamespace, label: &str) -> Option<LuaItem> {
    HELPERS
        .iter()
        .copied()
        .find(|helper| helper.label == label)
        .map(|helper| helper.item(namespace))
}

pub(crate) fn all_items() -> impl Iterator<Item = LuaItem> {
    [MathNamespace::Math, MathNamespace::LoveMath]
        .into_iter()
        .flat_map(|namespace| items(namespace, ""))
}

#[cfg(feature = "luau-migration-spike")]
pub(crate) fn qualified_helper(label: &str) -> Option<GameMathHelper> {
    HELPERS.iter().copied().find(|helper| helper.label == label)
}

#[cfg(feature = "luau-migration-spike")]
pub(crate) fn qualified_helper_names() -> impl Iterator<Item = &'static str> {
    HELPERS.iter().map(|helper| helper.label)
}

pub(crate) fn native_definition() -> Result<String, String> {
    use std::fmt::Write;
    let mut source = String::from("export type __TuaGameMath = {\n");
    for helper in HELPERS {
        let ty = if helper.kind == LuaItemKind::Value {
            helper.math_detail.to_owned()
        } else {
            let prefix = format!("function math.{}(", helper.label);
            let (parameters, returns) = helper
                .math_detail
                .strip_prefix(&prefix)
                .and_then(|signature| signature.split_once("): "))
                .ok_or_else(|| format!("Unexpected game math signature: {}", helper.math_detail))?;
            let parameters = parameters
                .split(", ")
                .map(|parameter| {
                    let (name, ty) = parameter
                        .split_once(": ")
                        .ok_or_else(|| format!("Unexpected game math parameter: {parameter}"))?;
                    Ok(if let Some(name) = name.strip_suffix('?') {
                        format!("{name}: {ty}?")
                    } else {
                        parameter.to_owned()
                    })
                })
                .collect::<Result<Vec<_>, String>>()?
                .join(", ");
            let returns = match returns {
                "table" if matches!(helper.label, "rgb" | "rgba") => "{ number }",
                "number" => returns,
                _ => return Err(format!("Unexpected game math return: {returns}")),
            };
            format!("({parameters}) -> {returns}")
        };
        writeln!(source, "  {}: {ty},", helper.label).unwrap();
    }
    source.push_str("}\n");
    Ok(source)
}

#[cfg(test)]
pub(crate) fn used_helpers(parsed: &ParsedSource) -> Vec<UsedGameMathHelper> {
    let scope = scope_map_parsed_source(parsed);
    let mut chains = HelperChains::default();
    chains.visit_ast(&parsed.ast);
    let mut used = Vec::new();

    for reference in scope.references() {
        let namespace = match (&*reference.name, &reference.resolution) {
            ("math", ScopeResolution::Global(global))
                if global.kind == ScopeGlobalKind::LuaBuiltin =>
            {
                MathNamespace::Math
            }
            ("love", ScopeResolution::Global(global))
                if global.kind == ScopeGlobalKind::LoveBuiltin =>
            {
                MathNamespace::LoveMath
            }
            _ => continue,
        };
        let Some(fields) = chains
            .0
            .get(&(reference.span.start.line, reference.span.start.column))
        else {
            continue;
        };
        let label = match namespace {
            MathNamespace::Math => fields.first(),
            MathNamespace::LoveMath if fields.first().map(String::as_str) == Some("math") => {
                fields.get(1)
            }
            _ => None,
        };
        let Some(label) = label else {
            continue;
        };
        let Some(helper) = HELPERS
            .iter()
            .copied()
            .find(|helper| helper.label == label.as_str())
        else {
            continue;
        };

        let candidate = UsedGameMathHelper {
            namespace,
            helper,
            source_span: reference.span,
        };
        if !used.iter().any(|existing: &UsedGameMathHelper| {
            existing.namespace == candidate.namespace && existing.helper == candidate.helper
        }) {
            used.push(candidate);
        }
    }

    used.sort_by_key(|used| (used.namespace, used.helper.label));
    used
}

#[derive(Default)]
#[cfg(test)]
struct HelperChains(BTreeMap<(usize, usize), Vec<String>>);

#[cfg(test)]
impl HelperChains {
    fn collect<'a>(&mut self, prefix: &Prefix, suffixes: impl Iterator<Item = &'a Suffix>) {
        let Prefix::Name(root) = prefix else {
            return;
        };
        let mut fields = Vec::new();
        for suffix in suffixes {
            let field = match suffix {
                Suffix::Index(Index::Dot { name, .. }) => crate::ast_utils::token_text(name),
                Suffix::Index(Index::Brackets { expression, .. }) => {
                    let Expression::String(text) = expression.as_ref() else {
                        break;
                    };
                    let Some(bytes) = crate::ast_utils::string_literal_runtime_bytes(text) else {
                        break;
                    };
                    let Ok(name) = String::from_utf8(bytes) else {
                        break;
                    };
                    name
                }
                _ => break,
            };
            fields.push(field);
        }
        self.0.insert(
            (
                root.start_position().line(),
                root.start_position().character(),
            ),
            fields,
        );
    }
}

#[cfg(test)]
impl Visitor for HelperChains {
    fn visit_function_call(&mut self, call: &ast::FunctionCall) {
        self.collect(call.prefix(), call.suffixes());
    }
    fn visit_var_expression(&mut self, expression: &ast::VarExpression) {
        self.collect(expression.prefix(), expression.suffixes());
    }
}

const HELPERS: &[GameMathHelper] = &[
    GameMathHelper {
        label: "tau",
        kind: LuaItemKind::Value,
        math_detail: "number",
        love_detail: "number",
        documentation: "The circle constant tau, equal to two times pi.",
        initializer: "math.pi * 2",
    },
    GameMathHelper {
        label: "clamp",
        kind: LuaItemKind::Function,
        math_detail: "function math.clamp(value: number, minimum: number, maximum: number): number",
        love_detail: "function love.math.clamp(value: number, minimum: number, maximum: number): number",
        documentation: "Clamps a number to an inclusive range.",
        initializer: "function(value, minimum, maximum) return math.max(minimum, math.min(maximum, value)) end",
    },
    GameMathHelper {
        label: "lerp",
        kind: LuaItemKind::Function,
        math_detail: "function math.lerp(from: number, to: number, amount: number): number",
        love_detail: "function love.math.lerp(from: number, to: number, amount: number): number",
        documentation: "Linearly interpolates between two numbers. Amount is not clamped.",
        initializer: "function(from, to, amount) return from + (to - from) * amount end",
    },
    GameMathHelper {
        label: "inverseLerp",
        kind: LuaItemKind::Function,
        math_detail: "function math.inverseLerp(from: number, to: number, value: number): number",
        love_detail: "function love.math.inverseLerp(from: number, to: number, value: number): number",
        documentation: "Returns the unclamped interpolation amount of a value between two endpoints.",
        initializer: "function(from, to, value) return (value - from) / (to - from) end",
    },
    GameMathHelper {
        label: "remap",
        kind: LuaItemKind::Function,
        math_detail: "function math.remap(value: number, inputMinimum: number, inputMaximum: number, outputMinimum: number, outputMaximum: number): number",
        love_detail: "function love.math.remap(value: number, inputMinimum: number, inputMaximum: number, outputMinimum: number, outputMaximum: number): number",
        documentation: "Remaps a number from one range to another without clamping.",
        initializer: "function(value, inputMinimum, inputMaximum, outputMinimum, outputMaximum) return outputMinimum + (value - inputMinimum) / (inputMaximum - inputMinimum) * (outputMaximum - outputMinimum) end",
    },
    GameMathHelper {
        label: "sign",
        kind: LuaItemKind::Function,
        math_detail: "function math.sign(value: number): number",
        love_detail: "function love.math.sign(value: number): number",
        documentation: "Returns -1 for negative numbers, 1 for positive numbers, and 0 for zero.",
        initializer: "function(value) return value < 0 and -1 or value > 0 and 1 or 0 end",
    },
    GameMathHelper {
        label: "round",
        kind: LuaItemKind::Function,
        math_detail: "function math.round(value: number, places?: number): number",
        love_detail: "function love.math.round(value: number, places?: number): number",
        documentation: "Rounds to the requested decimal places (default 0), with halves away from zero.",
        initializer: "function(value, places) local factor = 10 ^ (places or 0); local scaled = value * factor; local rounded = scaled >= 0 and math.floor(scaled + 0.5) or math.ceil(scaled - 0.5); return rounded / factor end",
    },
    GameMathHelper {
        label: "smoothstep",
        kind: LuaItemKind::Function,
        math_detail: "function math.smoothstep(edge0: number, edge1: number, value: number): number",
        love_detail: "function love.math.smoothstep(edge0: number, edge1: number, value: number): number",
        documentation: "Interpolates smoothly from 0 to 1 while clamping values outside the edge range.",
        initializer: "function(edge0, edge1, value) local amount = math.max(0, math.min(1, (value - edge0) / (edge1 - edge0))); return amount * amount * (3 - 2 * amount) end",
    },
    GameMathHelper {
        label: "rgb",
        kind: LuaItemKind::Function,
        math_detail: "function math.rgb(red: number, green: number, blue: number): table",
        love_detail: "function love.math.rgb(red: number, green: number, blue: number): table",
        documentation: "Creates an RGB color table by converting 0-255 components to LOVE's 0-1 range.",
        initializer: "function(red, green, blue) return { red / 255, green / 255, blue / 255 } end",
    },
    GameMathHelper {
        label: "rgba",
        kind: LuaItemKind::Function,
        math_detail: "function math.rgba(red: number, green: number, blue: number, alpha: number): table",
        love_detail: "function love.math.rgba(red: number, green: number, blue: number, alpha: number): table",
        documentation: "Creates an RGBA color table by converting 0-255 components to LOVE's 0-1 range.",
        initializer: "function(red, green, blue, alpha) return { red / 255, green / 255, blue / 255, alpha / 255 } end",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_tua_source;

    #[test]
    fn discovers_helpers_through_trivia_and_static_bracket_members() {
        let source = "local a = math -- comment\n .clamp(4,0,2)\nlocal b = math[\"lerp\"](0,1,.5)\nlocal c = love[\"math\"][\"rgba\"](1,2,3,4)\n";
        let parsed = parse_tua_source("src/main.tua", source).unwrap();
        let used = used_helpers(&parsed);
        assert_eq!(
            used.iter()
                .map(|used| used.helper.label)
                .collect::<Vec<_>>(),
            vec!["clamp", "lerp", "rgba"]
        );
    }

    #[test]
    fn finds_unshadowed_helpers_in_both_namespaces_once() {
        let parsed = parse_tua_source(
            "src/main.tua",
            r#"local angle = math.tau
local value = math.clamp(12, 0, 10) + math.clamp(4, 0, 10)
local color = love.math.rgba(255, 128, 0, 255)
"#,
        )
        .expect("fixture should parse");

        let used = used_helpers(&parsed);
        assert_eq!(
            used.iter()
                .map(|used| (used.namespace, used.helper.label))
                .collect::<Vec<_>>(),
            vec![
                (MathNamespace::Math, "clamp"),
                (MathNamespace::Math, "tau"),
                (MathNamespace::LoveMath, "rgba"),
            ]
        );
    }

    #[test]
    fn ignores_shadowed_math_and_love_tables() {
        let parsed = parse_tua_source(
            "src/main.tua",
            r#"local math = { clamp = function(value) return value end }
local love = { math = { rgb = function() return {} end } }
return math.clamp(1), love.math.rgb()
"#,
        )
        .expect("fixture should parse");

        assert!(used_helpers(&parsed).is_empty());
    }
}
