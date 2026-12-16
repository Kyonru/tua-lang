//! Emit one catalog operation from already checked arguments. Multiple uses
//! of a computed operand are bound once by the chain planner.
use super::catalog::Operation;

impl Operation {
    pub(super) fn expression(
        &self,
        args: &[String],
        stage: &[String],
    ) -> Result<String, &'static str> {
        let join = || args.join(", ");
        let a = || &args[0];
        let b = || &args[1];
        let result = match self.id {
            "textureCoords" => stage[2].clone(),
            "screenCoords" => stage[3].clone(),
            "vertexColor" | "transformMatrix" => stage[0].clone(),
            "sprite" | "vertexPosition" => stage[1].clone(),
            "textureColor" => format!("Texel({}, {})", stage[1], stage[2]),
            "sampleTexture" => format!("Texel({})", join()),
            "float" | "splitVec2" | "splitVec3" | "split4" | "splitRGB" | "swizzleVec2" => {
                a().clone()
            }
            "vec2Constant" | "vec3Constant" | "vec4Constant" | "combine2" | "combine3"
            | "combine4" | "combineRGB" | "rgba" => format!("{}({})", self.outputs[0].ty, join()),
            "negate" => format!("(-({}))", a()),
            "oneMinus" => format!("(1.0 - {})", a()),
            "saturate" => format!("clamp({}, 0.0, 1.0)", a()),
            "round" => format!("floor({} + 0.5)", a()),
            "log" => format!("log(max({}, 0.0001))", a()),
            "mod" => format!("mod({}, max(abs({}), 0.0001))", a(), b()),
            "atan2" => format!("atan({})", join()),
            "remap" => format!(
                "mix({3}, {4}, {2} == {1} ? 0.0 : ({0} - {1}) / ({2} - {1}))",
                a(),
                b(),
                args[2],
                args[3],
                args[4]
            ),
            "normalize" => format!("vec4(normalize({0}.rgb), {0}.a)", a()),
            "dot" => format!("dot({}.rgb, {}.rgb)", a(), b()),
            "length" => format!("length({}.rgb)", a()),
            "lerpVec3" | "lerpVec4" => format!("mix({})", join()),
            "lengthVec2" | "normalizeVec2" | "distanceVec2" | "dotVec2" | "crossVec3" => {
                format!("{}({})", self.id.split("Vec").next().unwrap(), join())
            }
            "vertexWave2D" => {
                let x = format!("sin(({}.y + {} * 60.0) * {})", a(), b(), args[3]);
                let y = format!("cos(({}.x + {} * 60.0) * {})", a(), b(), args[3]);
                format!("({} + vec4(vec2({x}, {y}) * {}, 0.0, 0.0))", a(), args[2])
            }
            "sin" | "cos" | "pow" | "clamp" | "mix" | "step" | "smoothstep" | "tan" | "abs"
            | "asin" | "acos" | "atan" | "radians" | "degrees" | "fract" | "floor" | "ceil"
            | "sign" | "min" | "max" | "sqrt" | "exp" => {
                format!("{}({})", self.id, join())
            }
            id => {
                let operator = match id.split("Vec").next().unwrap() {
                    "multiply" | "scale" | "mat" => "*",
                    "add" => "+",
                    "subtract" => "-",
                    "divide" => "/",
                    _ => return Err("Choose a value output."),
                };
                format!("({} {operator} {})", a(), b())
            }
        };
        Ok(result)
    }
}
