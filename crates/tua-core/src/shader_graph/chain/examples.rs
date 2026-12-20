//! Offline teaching examples use the same typed defaults and helper calls as
//! a real wire. This catalog is independent of the open document and drafts.
use super::{plan, Chain, Draft, Endpoint, Operation};
use crate::shader_graph::{operations, shader_graph, templates, ShaderGraph};
use serde::Serialize;
use std::{collections::BTreeMap, sync::LazyLock};

const STAGES: &str = "extern number time;
extern vec2 passDirection;
extern Image noiseTexture;
extern Image normalTexture;
extern Image distortTexture;
extern Image paletteTexture;
vec4 effect(vec4 tint, Image image, vec2 uv, vec2 screen) { return tint; }
vec4 position(mat4 transformProjection, vec4 vertex) { return transformProjection * vertex; }";

#[derive(Serialize)]
pub struct Example {
    expression: String,
    units: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<&'static str>,
}

pub fn operation_examples() -> &'static BTreeMap<&'static str, Example> {
    static EXAMPLES: LazyLock<BTreeMap<&'static str, Example>> = LazyLock::new(|| {
        let Ok(graph) = shader_graph(STAGES, None) else {
            return BTreeMap::new();
        };
        operations()
            .iter()
            .chain(templates().iter().map(|t| &t.op))
            .filter_map(|op| example(&graph, op).ok().map(|item| (op.id, item)))
            .collect()
    });
    &EXAMPLES
}

fn example(graph: &ShaderGraph, op: &Operation) -> Result<Example, &'static str> {
    let mut item = Example {
        expression: String::new(),
        units: units(op),
        result: None,
    };
    let Some(output) = op.outputs.first() else {
        item.expression = match op.id {
            "fragmentOutput" => "return Texel(image, uv) * tint;",
            "vertexOutput" => "return transformProjection * vertex;",
            _ => return Err("Unknown stage boundary"),
        }
        .into();
        return Ok(item);
    };
    let mut values = BTreeMap::new();
    item.result = match op.id {
        "sin" | "tan" | "abs" | "floor" | "ceil" | "fract" | "sqrt" => Some("0.0"),
        "cos" | "exp" | "oneMinus" => Some("1.0"),
        "mix" => {
            values.insert("b".into(), "1.0".into());
            values.insert("t".into(), "0.25".into());
            Some("0.25")
        }
        _ => None,
    };
    let chain = Chain {
        root: Endpoint {
            from: "draft-example".into(),
            output: output.id.clone(),
        },
        nodes: vec![Draft {
            id: "draft-example".into(),
            operation: op.id.into(),
            result_name: None,
            links: BTreeMap::new(),
            values,
        }],
        bridge: None,
        insert: false,
        track_origins: false,
    };
    let (planner, ty, value) = plan(STAGES, graph, None, &chain)?;
    if ty != output.ty {
        return Err("Example output type changed");
    }
    // Include local bindings for multi-output calls, without copying entire
    // helper libraries into every card's short example.
    let mut lines: Vec<_> = planner.statements.into_values().flatten().collect();
    lines.push(value);
    item.expression = lines.join("\n");
    Ok(item)
}

fn units(op: &Operation) -> &'static str {
    match op.id {
        "sin" | "cos" | "tan" => "Angle in radians. A full turn is 2π radians.",
        "asin" | "acos" | "atan" | "atan2" => "Unitless input. The angle result is in radians.",
        "radians" => "Degrees in, radians out.",
        "degrees" => "Radians in, degrees out.",
        "mix" | "lerpVec3" | "lerpVec4" => "T is a unitless fraction. 0 selects A and 1 selects B.",
        "screenCoords" | "screenSize" => "Screen pixels.",
        "sprite" => "Image supplied by the draw call.",
        "textureCoords" | "vertexTexCoord" => "Normalized texture coordinates, usually 0 to 1.",
        "rotateUV" | "rotationSymmetry" | "twirlUV" | "sample:twirl-portal" => {
            "Normalized UV coordinates. Angles in radians."
        }
        "pixelPolygon" | "patternWhirl" | "labSplitScheme" | "labDualScheme" => {
            "Angles in degrees."
        }
        "hueShift" => "Shift in turns. 1 is a full rotation.",
        "outline2D" | "pixelate" | "sample:outline" | "sample:pixelate" => {
            "Normalized UV coordinates. Width or block size in screen pixels."
        }
        "vertexPosition" | "vertexWave2D" | "sample:vertex-wave" => {
            "Local vertex coordinates. Time in seconds when animated."
        }
        "vertexOutput" | "matVecMul" => "Homogeneous clip coordinates after transformation.",
        "waveDistort" | "ripple" | "waterDisplace" | "maskedWaterDisplace" | "waterNoiseUV" => {
            "Normalized UV coordinates. Time in seconds."
        }
        "quaternionFromEuler" | "quaternionFromAngleAxis" | "quaternionToAngleAxis" => {
            "Angles in degrees. Axes are unit vectors."
        }
        "complexLog" | "complexExp" | "complexPower" => {
            "Real and imaginary components. Phase in radians."
        }
        "sample:quaternion-uv-rotate" => "Normalized UV coordinates. Speed in degrees per second.",
        _ if op.inputs.iter().any(|p| p.default == "time") => {
            "Time in seconds. UV coordinates are normalized."
        }
        _ if op.inputs.iter().any(|p| p.default == "uv") => {
            "Normalized UV coordinates. 1 spans the texture on each axis."
        }
        _ => match op.category {
            "SDF" => "Signed distances in the same units as the coordinates.",
            "Color" | "Composite" | "Stage outputs" => {
                "Unitless color channels and masks, typically 0 to 1."
            }
            "Complex" => "Unitless real and imaginary components.",
            "Quaternion" => "Unitless quaternion components.",
            "LÖVE Inputs" => "Supplied by LÖVE in the current draw's coordinate or color space.",
            "Random" => "Unitless seed and samples.",
            _ => "No fixed units. Use consistent units for related values.",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_and_preset_has_a_typed_offline_example() {
        let items = operation_examples();
        for op in operations().iter().chain(templates().iter().map(|t| &t.op)) {
            let item = items
                .get(op.id)
                .unwrap_or_else(|| panic!("missing example for {}", op.id));
            assert!(!item.expression.is_empty() && !item.units.is_empty());
            assert!(matches!(op.stage, "any" | "pixel" | "vertex"));
            assert!(!item.expression.contains("draft-"));
        }
        assert_eq!(items["sin"].expression, "sin(0.0)");
        assert!(items["sin"].units.contains("radians"));
        assert_eq!(
            items["sin"].result.unwrap().parse::<f32>().unwrap(),
            0.0_f32.sin()
        );
        assert_eq!(items["mix"].expression, "mix(0.0, 1.0, 0.25)");
        assert_eq!(items["screenSize"].expression, "love_ScreenSize.x");
        assert!(items["splitVec2"].expression.ends_with(".x"));
        assert!(items["sample:wave"]
            .expression
            .contains("tuaPresetWave(image, uv, time"));
    }

    #[test]
    fn inspector_matches_a_typed_call_but_leaves_a_shadowed_name_alone() {
        let source =
            "vec4 effect(vec4 tint, Image image, vec2 uv, vec2 screen) { return vec4(sin(uv.x)); }";
        let identity = |text: &str| {
            let graph = shader_graph(text, None).unwrap();
            graph
                .nodes
                .iter()
                .find(|n| n.kind == "function_call" && &text[n.bytes.clone()] == "sin(uv.x)")
                .unwrap()
                .socket
                .and_then(|socket| socket.operation)
        };
        assert_eq!(identity(source), Some("sin"));
        assert_eq!(
            identity(&format!("float sin(float x) {{ return x; }}\n{source}")),
            None
        );
    }
}
