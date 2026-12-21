//! The editor requests this static catalog once. Socket order and IDs also
//! identify inputs in proposals. Never accept an expression template from UI.
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Serialize)]
pub struct Port {
    pub id: String,
    pub label: &'static str,
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub default: &'static str,
    /// Numeric vector defaults may be edited as a tuple. Stage bindings
    /// and symbolic defaults keep their existing connection behavior.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub components: Option<usize>,
}

/// A graphics-supplied GLSL value, available without a user uniform.
#[derive(Serialize, Clone, Copy)]
pub struct LoveInput {
    pub symbol: &'static str,
    pub alias: &'static str,
    #[serde(rename = "type")]
    pub ty: &'static str,
}

impl LoveInput {
    pub fn matches(self, name: &str) -> bool {
        name == self.symbol || (!self.alias.is_empty() && name == self.alias)
    }
}

#[derive(Serialize)]
pub struct Operation {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub stage: &'static str,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    /// Primary value input for inserting this operation on an existing wire.
    #[serde(rename = "wireInput", skip_serializing_if = "Option::is_none")]
    pub wire_input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub love: Option<LoveInput>,
    pub constant: bool,
    pub pure: bool,
    /// Ordered inputs map by index. Every existing output ID remains valid.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replacements: Vec<&'static str>,
    pub swappable: bool,
}

pub fn operations() -> &'static [Operation] {
    static CATALOG: LazyLock<Vec<Operation>> = LazyLock::new(|| {
        let mut items = build();
        super::rewire::configure(&mut items);
        items
    });
    &CATALOG
}

pub(super) fn operation(
    id: &'static str,
    title: &'static str,
    category: &'static str,
    stage: &'static str,
    inputs: &'static str,
    outputs: &'static str,
) -> Operation {
    let ports = |spec: &'static str, output: bool| -> Vec<Port> {
        spec.split(',')
            .filter(|s| !s.is_empty())
            .map(|s| {
                let (label, ty) = s.split_once(':').unwrap_or((s, "float"));
                let (ty, default) = ty.split_once('=').unwrap_or((
                    ty,
                    match ty {
                        "Image" => "sprite",
                        "mat4" => "identity",
                        _ => "0.0",
                    },
                ));
                Port {
                    id: if output && !spec.contains(',') {
                        "out".into()
                    } else {
                        match label {
                            "Diff A-B" => "diff".into(),
                            "UV - .5" => "centered".into(),
                            "+Angle" => "plus".into(),
                            "-Angle" => "minus".into(),
                            "Opposite +Angle" => "oppositeplus".into(),
                            _ => label.replace(' ', "").to_ascii_lowercase(),
                        }
                    },
                    label,
                    ty,
                    default,
                    components: if !output
                        && default.split_whitespace().all(|v| v.parse::<f32>().is_ok())
                    {
                        match ty {
                            "vec2" => Some(2),
                            "vec3" => Some(3),
                            "vec4" => Some(4),
                            _ => None,
                        }
                    } else {
                        None
                    },
                }
            })
            .collect()
    };
    let inputs = ports(inputs, false);
    let outputs = ports(outputs, true);
    let constant = id == "float" || id.ends_with("Constant");
    let wire_input = match outputs.as_slice() {
        [out] if !constant => inputs
            .iter()
            .find(|p| p.ty == out.ty && (!matches!(id, "step" | "smoothstep") || p.id == "x"))
            .map(|p| p.id.clone()),
        _ => None,
    };
    Operation {
        id,
        title,
        category,
        stage,
        inputs,
        outputs,
        love: None,
        wire_input,
        constant,
        replacements: vec![],
        swappable: false,
        pure: !matches!(
            id,
            "sampleTexture"
                | "textureColor"
                | "spriteTextureSample"
                | "stackedSpriteSample"
                | "fakeDepthShade"
                | "outline2D"
                | "maskedWaterDisplace"
                | "chromaticAberration"
        ),
    }
}
#[rustfmt::skip]
fn build() -> Vec<Operation> {
    let mut items = Vec::new();
    let mut add = |id, title, category, stage, inputs, outputs| items.push(operation(id, title, category, stage, inputs, outputs));
    // Each input has a stable name, an optional type and a scalar default
    // (broadcast or space-separated lanes for vectors). Pixel and vertex inputs bind by signature.
    add("float", "Float Constant", "Inputs", "any", "Value", "Value");
    add("sin", "Sine", "Trigonometry", "any", "Angle", "Sine");
    add("cos", "Cosine", "Trigonometry", "any", "Angle", "Cos");
    add("sprite", "Sprite Image", "LÖVE Inputs", "pixel", "", "Image:Image");
    add("textureColor", "Texture Color", "LÖVE Inputs", "pixel", "", "RGBA:vec4");
    add("textureCoords", "Texture Coords", "LÖVE Inputs", "pixel", "", "UV:vec2");
    add("screenCoords", "Screen Coords", "LÖVE Inputs", "pixel", "", "XY:vec2");
    add("vertexColor", "Tinted Color", "LÖVE Inputs", "pixel", "", "RGBA:vec4");
    add("vec2Constant", "Vec2", "Inputs", "any", "X,Y", "XY:vec2");
    add("vec3Constant", "Vec3", "Inputs", "any", "X,Y,Z", "XYZ:vec3");
    add("vec4Constant", "Vec4", "Inputs", "any", "R,G,B,A:float=1.0", "RGBA:vec4");
    add("add", "Add", "Math", "any", "A,B", "Out");
    add("subtract", "Subtract", "Math", "any", "A,B", "Out");
    add("multiply", "Multiply", "Math", "any", "A,B:float=1.0", "Out");
    add("divide", "Divide", "Math", "any", "A,B:float=1.0", "Out");
    add("pow", "Power", "Math", "any", "Base,Exp:float=1.0", "Out");
    add("clamp", "Clamp", "Math", "any", "Val,Min,Max:float=1.0", "Out");
    add("mix", "Lerp", "Math", "any", "A,B,T", "Out");
    add("step", "Step", "Math", "any", "Edge,X", "Out");
    add("smoothstep", "Smoothstep", "Math", "any", "Edge0,Edge1:float=1.0,X", "Out");
    add("tan", "Tan", "Math", "any", "X", "Out");
    add("asin", "Arc sine", "Trigonometry", "any", "Value", "Angle");
    add("acos", "Arc cosine", "Trigonometry", "any", "Value:float=1.0", "Angle");
    add("atan", "Arc tangent", "Trigonometry", "any", "Value", "Angle");
    add("radians", "Radians", "Trigonometry", "any", "Degrees", "Rad");
    add("degrees", "Degrees", "Trigonometry", "any", "Radians", "Deg");
    add("abs", "Abs", "Math", "any", "X", "Out");
    add("fract", "Fract", "Math", "any", "X", "Out");
    add("floor", "Floor", "Math", "any", "X", "Out");
    add("ceil", "Ceil", "Math", "any", "X", "Out");
    add("round", "Round", "Math", "any", "X", "Out");
    add("sign", "Sign", "Math", "any", "X", "Out");
    add("min", "Min", "Math", "any", "A,B", "Out");
    add("max", "Max", "Math", "any", "A,B", "Out");
    add("mod", "Modulo", "Math", "any", "A,B:float=1.0", "Out");
    add("negate", "Negate", "Math", "any", "X", "Out");
    add("saturate", "Saturate", "Math", "any", "X", "Out");
    add("remap", "Remap", "Math", "any", "Value,In Min,In Max:float=1.0,Out Min,Out Max:float=1.0", "Out");
    add("sqrt", "Sqrt", "Math", "any", "X", "Out");
    add("log", "Log", "Math", "any", "X:float=1.0", "Out");
    add("exp", "Exp", "Math", "any", "X", "Out");
    add("atan2", "Atan2", "Math", "any", "Y,X:float=1.0", "Angle");
    add("combine2", "Combine2", "Vector", "any", "X,Y", "XY:vec2");
    add("combine3", "Combine3", "Vector", "any", "X,Y,Z", "XYZ:vec3");
    add("combine4", "Combine4", "Vector", "any", "R,G,B,A:float=1.0", "RGBA:vec4");
    add("combineRGB", "Combine RGB", "Vector", "any", "R,G,B", "RGB:vec3");
    add("split4", "Split Vec4", "Vector", "any", "RGBA:vec4", "R,G,B,A");
    add("splitRGB", "Split RGB", "Vector", "any", "RGB:vec3", "R,G,B");
    add("splitVec2", "Split Vec2", "Vector", "any", "XY:vec2", "X,Y");
    add("splitVec3", "Split Vec3", "Vector", "any", "XYZ:vec3", "X,Y,Z");
    add("swizzleVec2", "Swizzle Vec2", "Vector", "any", "XY:vec2", "XY:vec2,YX:vec2");
    add("normalize", "Normalize", "Vector", "any", "Vec:vec4=1.0", "Vec:vec4");
    add("length", "Length", "Vector", "any", "Vec:vec4", "Len");
    add("dot", "Dot", "Vector", "any", "A:vec4,B:vec4", "Out");
    add("distanceVec2", "Distance Vec2", "Vector", "any", "A:vec2,B:vec2", "Dist");
    add("lengthVec2", "Length Vec2", "Vector", "any", "XY:vec2", "Len");
    add("normalizeVec2", "Normalize Vec2", "Vector", "any", "XY:vec2=1.0", "XY:vec2");
    add("dotVec2", "Dot Vec2", "Vector", "any", "A:vec2,B:vec2", "Dot");
    add("addVec2", "Add Vec2", "Vector", "any", "A:vec2,B:vec2", "XY:vec2");
    add("addVec3", "Add Vec3", "Vector", "any", "A:vec3,B:vec3", "XYZ:vec3");
    add("addVec4", "Add Vec4", "Vector", "any", "A:vec4,B:vec4", "RGBA:vec4");
    add("subtractVec2", "Subtract Vec2", "Vector", "any", "A:vec2,B:vec2", "XY:vec2");
    add("subtractVec3", "Subtract Vec3", "Vector", "any", "A:vec3,B:vec3", "XYZ:vec3");
    add("subtractVec4", "Subtract Vec4", "Vector", "any", "A:vec4,B:vec4", "RGBA:vec4");
    add("multiplyVec2", "Multiply Vec2", "Vector", "any", "A:vec2,B:vec2=1.0", "XY:vec2");
    add("multiplyVec3", "Multiply Vec3", "Vector", "any", "A:vec3,B:vec3=1.0", "XYZ:vec3");
    add("multiplyVec4", "Multiply Vec4", "Vector", "any", "A:vec4,B:vec4=1.0", "RGBA:vec4");
    add("divideVec2", "Divide Vec2", "Vector", "any", "A:vec2,B:vec2=1.0", "XY:vec2");
    add("divideVec3", "Divide Vec3", "Vector", "any", "A:vec3,B:vec3=1.0", "XYZ:vec3");
    add("divideVec4", "Divide Vec4", "Vector", "any", "A:vec4,B:vec4=1.0", "RGBA:vec4");
    add("crossVec3", "Cross Vec3", "Vector", "any", "A:vec3,B:vec3", "XYZ:vec3");
    add("lerpVec3", "Lerp Vec3", "Vector", "any", "A:vec3,B:vec3,T", "XYZ:vec3");
    add("rgba", "RGB + Alpha", "Vector", "any", "RGB:vec3,Alpha:float=1.0", "RGBA:vec4");
    add("lerpVec4", "Lerp Vec4", "Vector", "any", "A:vec4,B:vec4,T", "RGBA:vec4");
    add("scaleVec2", "Scale Vec2", "Vector", "any", "XY:vec2,Scale:float=1.0", "XY:vec2");
    add("scaleVec3", "Scale Vec3", "Vector", "any", "XYZ:vec3,Scale:float=1.0", "XYZ:vec3");
    add("scaleVec4", "Scale Vec4", "Vector", "any", "RGBA:vec4,Scale:float=1.0", "RGBA:vec4");
    add("desaturate", "Desaturate", "Color", "any", "Color:vec4,Amount:float=1.0", "Color:vec4");
    add("hueShift", "Hue Shift", "Color", "any", "Color:vec4,Shift:float=0.25", "Color:vec4");
    add("invertColor", "Invert Color", "Color", "any", "Color:vec4,Amount:float=1.0", "RGBA:vec4");
    add("contrast", "Contrast", "Color", "any", "Color:vec4,Amount:float=1.0", "RGBA:vec4");
    add("posterizeColor", "Posterize", "Color", "any", "Color:vec4,Steps:float=4.0", "RGBA:vec4");
    add("multiplyColor", "Multiply Color", "Color", "any", "A:vec4,B:vec4=1.0", "RGBA:vec4");
    add("blendAdd", "Blend Add", "Color", "any", "A:vec4,B:vec4", "RGBA:vec4");
    add("blendScreen", "Blend Screen", "Color", "any", "A:vec4,B:vec4", "RGBA:vec4");
    add("blendOverlay", "Blend Overlay", "Color", "any", "A:vec4,B:vec4=0.5", "RGBA:vec4");
    add("brightness", "Brightness", "Color", "any", "Color:vec4,Amount:float=1.0", "RGBA:vec4");
    add("gammaCorrect", "Gamma Correct", "Color", "any", "Color:vec4,Gamma:float=2.2", "RGBA:vec4");
    add("labColorConvert", "Lab Convert", "Color", "any", "Color:vec4=1.0,From,To:float=1.0", "Color:vec4");
    add("labComplementary", "Lab Complementary", "Color", "any", "Color:vec4=1.0", "RGBA:vec4");
    add("labSplitScheme", "Lab Split Scheme", "Color", "any", "Color:vec4=1.0,Angle:float=120.0", "+Angle:vec4,-Angle:vec4");
    add("labDualScheme", "Lab Dual Scheme", "Color", "any", "Color:vec4=1.0,Angle:float=90.0", "+Angle:vec4,Opposite:vec4,Opposite +Angle:vec4");
    add("compositeAlpha", "Composite", "Composite", "any", "A:vec4=1.0,B:vec4,Mode", "RGBA:vec4");
    add("effectMix", "Effect Mix", "Composite", "any", "Base:vec4,Effect:vec4,Mask:float=1.0,Opacity:float=1.0", "RGBA:vec4");
    add("alphaMask", "Alpha Mask", "Composite", "any", "Color:vec4,Threshold:float=0.01,Soft:float=0.01,Invert", "Mask,RGBA:vec4");
    add("lumaMask", "Luma Mask", "Composite", "any", "Color:vec4,Threshold:float=0.5,Soft:float=0.1,Invert", "Mask");
    add("maskRange", "Mask Range", "Composite", "any", "Value,Min,Max:float=1.0,Soft:float=0.01,Invert", "Mask");
    add("colorKeyMask", "Color Key Mask", "Composite", "any", "Source:vec4,Target:vec4=red,Tolerance:float=0.12,Soft:float=0.02,Invert", "Mask,RGBA:vec4");
    add("paletteSwap", "Palette Swap", "Composite", "any", "Source:vec4,From A:vec4=red,To A:vec4=green,From B:vec4=green,To B:vec4=blue,From C:vec4=blue,To C:vec4=red,Pairs:float=1.0,Tolerance:float=0.08,Soft:float=0.02,Strength:float=1.0", "RGBA:vec4,Mask");
    add("gradientMap", "Gradient Map", "Composite", "any", "Value,Color A:vec4=black,Color B:vec4=1.0", "RGBA:vec4");
    add("maskCombine", "Mask Combine", "Composite", "any", "A:float=1.0,B:float=1.0", "Multiply,Add,Max,Min,Subtract");
    add("blendModes", "Blend Modes", "Composite", "any", "Base:vec4,Layer:vec4,Mask:float=1.0,Opacity:float=1.0", "Normal:vec4,Multiply:vec4,Screen:vec4,Overlay:vec4,Add:vec4,Difference:vec4");
    add("colorRamp", "Color Ramp", "Composite", "any", "Value,Low:vec4=black,Mid:vec4=gray,High:vec4=1.0,Midpoint:float=0.5", "RGBA:vec4");
    add("oneMinus", "One Minus", "Color", "any", "Val", "Out");
    add("sampleTexture", "Sample Texture", "Effect", "pixel", "Texture:Image,UV:vec2=uv", "RGBA:vec4");
    add("tilingOffset", "Tiling And Offset", "UV", "pixel", "UV:vec2=uv,Tiling:vec2=1.0,Offset:vec2", "UV:vec2");
    add("rotateUV", "Rotate UV", "UV", "pixel", "UV:vec2=uv,Angle:float=0.5", "UV:vec2");
    add("twirlUV", "Twirl UV", "UV", "pixel", "UV:vec2=uv,Strength:float=2.0", "UV:vec2");
    add("polarCoordinates", "Polar Coordinates", "UV", "pixel", "UV:vec2=uv", "Polar:vec2");
    add("zoomUV", "Zoom UV", "UV", "pixel", "UV:vec2=uv,Zoom:float=0.5", "UV:vec2");
    add("flipUV", "Flip UV", "UV", "pixel", "UV:vec2=uv", "Flip X:vec2,Flip Y:vec2,Flip XY:vec2");
    add("spriteUV", "Sprite UV", "UV", "pixel", "UV:vec2=uv,Quad:vec4=0.0 0.0 1.0 1.0", "UV:vec2");
    add("sheetUV", "Sheet UV", "UV", "pixel", "UV:vec2=uv,Quad:vec4=0.0 0.0 1.0 1.0", "UV:vec2,Mask");
    add("curvedUV", "Curved UV", "UV", "pixel", "UV:vec2=uv,Curvature:float=0.12,Soft:float=0.03", "UV:vec2,Mask");
    add("textureStrength", "Texture Strength", "Effect", "pixel", "Color:vec4=texel,Power:float=1.0,Strength:float=1.0", "RGBA:vec4");
    add("opacity2D", "Opacity", "Effect", "pixel", "Color:vec4=texel,Opacity:float=0.5", "RGBA:vec4");
    add("centeredUV", "Centered UV", "Effect", "pixel", "UV:vec2=uv", "UV - .5:vec2,Dist");
    add("fresnel2D", "Fresnel / Rim 2D", "Effect", "pixel", "UV:vec2=uv,Power:float=2.0,Intensity:float=1.0", "Mask");
    add("outline2D", "Sprite Outline", "Effect", "pixel", "Color:vec4=texel,UV:vec2=uv,Thick:float=1.0,Outline:vec4=black", "RGBA:vec4");
    add("waveDistort", "Wave Distort", "Effect", "pixel", "UV:vec2=uv,Time,Amp:float=0.01,Freq:float=20.0,Speed:float=0.1", "UV:vec2");
    add("waterDisplace", "Water Displace", "Effect", "pixel", "UV:vec2=uv,Time,Speed:float=0.5,Amp:float=0.02,Scale:float=8.0", "UV:vec2");
    add("maskedWaterDisplace", "Masked Water", "Effect", "pixel", "Color:vec4=texel,UV:vec2=uv,Time,Speed:float=0.5,Amp:float=0.02,Scale:float=8.0,Mask:float=0.5", "RGBA:vec4");
    add("waterNoiseUV", "Water Noise UV", "Effect", "pixel", "UV:vec2=uv,Time,Noise W:float=64.0,Sprite W:float=65.0,Speed:float=0.05", "Noise UV:vec2");
    add("waterDisplaceV2", "Water Displace V2", "Effect", "pixel", "UV:vec2=uv,Noise:vec4=gray,Amp:float=0.05", "UV:vec2");
    add("dissolve2D", "Dissolve", "Effect", "pixel", "Color:vec4=texel,UV:vec2=uv,Cut:float=0.4,Soft:float=0.05,Edge:vec4=red", "RGBA:vec4");
    add("hitFlash", "Hit Flash", "Effect", "pixel", "Color:vec4=texel,Flash:vec4=1.0,Amount:float=0.5", "RGBA:vec4");
    add("vignette", "Vignette", "Effect", "pixel", "Color:vec4=texel,UV:vec2=uv,Power:float=0.8,Soft:float=0.3", "RGBA:vec4");
    add("pixelate", "Pixelate", "Effect", "pixel", "UV:vec2=uv,Amount:float=4.0", "UV:vec2");
    add("chromaticAberration", "Chromatic Aberration", "Effect", "pixel", "UV:vec2=uv,Amount:float=0.01,Offset:vec2", "RGBA:vec4");
    add("scanlines", "Scanlines", "Effect", "pixel", "Color:vec4=texel,UV:vec2=uv,Lines:float=80.0,Strength:float=0.35", "RGBA:vec4");
    add("normalLight", "Normal Light", "Effect", "pixel", "Color:vec4=texel,Normal:vec4=0.5 0.5 1.0 1.0,UV:vec2=uv,Light Pos:vec2=0.3 0.25,Height:float=0.3,Radius:float=0.9,Light:vec4=1.0 0.9 0.7 1.0,Ambient:float=0.3,Shine:float=0.5,Bump:vec2=1.0", "RGBA:vec4");
    add("distortionUV", "Distortion UV", "Effect", "pixel", "UV:vec2=uv,Push:vec4=0.5 0.5 0.5 1.0,Strength:float=0.06", "UV:vec2");
    add("spriteTextureSample", "Sprite Texture Sample", "Fake 3D", "pixel", "UV:vec2=uv,Mask:float=1.0", "RGBA:vec4");
    add("billboardUV", "Billboard UV", "Fake 3D", "pixel", "UV:vec2=uv,Tilt:vec2=tilt,Perspective:float=0.45,Scale:vec2=1.0,Pivot:vec2=0.5", "UV:vec2,Mask,Depth");
    add("parallaxUV", "Parallax UV", "Fake 3D", "pixel", "UV:vec2=uv,Height:float=0.5,View:vec2=view,Strength:float=0.06,Center:float=0.5", "UV:vec2,Offset:vec2");
    add("fakeDepthShade", "Fake Depth Shade", "Fake 3D", "pixel", "Color:vec4=texel,Depth:float=0.5,Mask:float=1.0,Light:vec2=light,Ambient:float=0.82,Light Amt:float=0.35,Rim Amt:float=0.18", "RGBA:vec4");
    add("billboardShadow", "Billboard Shadow", "Fake 3D", "pixel", "UV:vec2=uv,Mask:float=1.0,Depth:float=0.5,Offset:vec2=shadow,Soft:float=0.14,Opacity:float=0.42,Color:vec4=black", "RGBA:vec4,Mask");
    add("atlasSliceUV", "Atlas Slice UV", "Fake 3D", "pixel", "UV:vec2=uv,Slice,Columns:float=4.0,Rows:float=4.0", "UV:vec2,Mask,Depth");
    add("stackedSpriteSample", "Stacked Sprite Sample", "Fake 3D", "pixel", "Atlas:Image,UV:vec2=uv,Columns:float=4.0,Rows:float=4.0,Layers:float=8.0,View:vec2=view,Depth Amt:float=0.08,Alpha Cut:float=0.01", "RGBA:vec4,Mask,Depth");
    add("complexConjugate", "Complex Conjugate", "Complex", "any", "A:vec2=0.5 0.25", "A*:vec2");
    add("complexReciprocal", "Complex Reciprocal", "Complex", "any", "A:vec2=1.0 0.0", "1 / A:vec2");
    add("complexMultiply", "Complex Multiply", "Complex", "any", "A:vec2=1.0 0.0,B:vec2=0.0 1.0", "A x B:vec2");
    add("complexDivide", "Complex Divide", "Complex", "any", "A:vec2=1.0 0.0,B:vec2=1.0 0.0", "A / B:vec2");
    add("complexExp", "Complex Exp", "Complex", "any", "A:vec2=0.0 1.0", "e^A:vec2");
    add("complexLog", "Complex Log", "Complex", "any", "A:vec2=1.0 0.0", "log(A):vec2");
    add("complexPower", "Complex Power", "Complex", "any", "A:vec2=0.5,B:vec2=2.0 0.0", "A^B:vec2");
    add("quaternionInverse", "Quaternion Inverse", "Quaternion", "any", "Q:vec4=0.0 0.0 0.0 1.0", "Q^-1:vec4");
    add("quaternionFromEuler", "Quaternion From Euler", "Quaternion", "any", "Euler Deg:vec3", "Q:vec4");
    add("quaternionFromAngleAxis", "Quaternion From Angle Axis", "Quaternion", "any", "Angle Deg:float=45.0,Axis:vec3=0.0 0.0 1.0", "Q:vec4");
    add("quaternionToAngleAxis", "Quaternion To Angle Axis", "Quaternion", "any", "Q:vec4=0.0 0.0 0.0 1.0", "Angle Deg,Axis:vec3");
    add("quaternionFromToRotation", "Quaternion From To Rotation", "Quaternion", "any", "From:vec3=1.0 0.0 0.0,To:vec3=0.0 1.0 0.0", "Q:vec4");
    add("quaternionMultiply", "Quaternion Multiply", "Quaternion", "any", "P:vec4=0.0 0.0 0.0 1.0,Q:vec4=0.0 0.0 0.0 1.0", "P x Q:vec4");
    add("quaternionRotateVector", "Quaternion Rotate Vector", "Quaternion", "any", "Vector:vec3=1.0 0.0 0.0,Q:vec4=0.0 0.0 0.0 1.0", "XYZ:vec3");
    add("quaternionSlerp", "Quaternion Slerp", "Quaternion", "any", "P:vec4=0.0 0.0 0.0 1.0,Q:vec4=0.0 0.0 0.0 1.0,T:float=0.5", "Q:vec4");
    add("reflectionSymmetry", "Reflection Symmetry", "Symmetry", "pixel", "UV:vec2=uv,Position:vec2=0.5,Direction:vec2=0.0 1.0,Glide", "UV:vec2");
    add("rotationSymmetry", "Rotation Symmetry", "Symmetry", "pixel", "UV:vec2=uv,Position:vec2=0.5,Angle Rad,Order:float=6.0", "UV:vec2");
    add("tilingSymmetry", "Tiling Symmetry", "Symmetry", "pixel", "UV:vec2=uv,Cell Size:float=0.25,Offset,Mode", "Tile UV:vec2,Cell Index:vec2,Cell Pos:vec2");
    add("randomIntegerRange", "Random Integer Range", "Random", "any", "Seed:vec2,Min,Max:float=10.0", "Int");
    add("randomCircle", "Random Circle", "Random", "any", "Seed:vec2,Mode", "XY:vec2");
    add("randomSphere", "Random Sphere", "Random", "any", "Seed:vec2,Mode", "XYZ:vec3");
    add("randomRotation", "Random Rotation", "Random", "any", "Seed:vec2", "Q:vec4");
    add("randomColor", "Random Color", "Random", "any", "Seed:vec2,Min HSV:vec3=0.0 0.55 0.75,Max HSV:vec3=1.0", "RGB:vec3,HSV:vec3");
    add("simpleNoise", "Simple Noise", "Noise", "pixel", "UV:vec2=uv", "Noise");
    add("gradientNoise", "Gradient Noise", "Noise", "pixel", "UV:vec2=uv,Scale:float=8.0", "Noise");
    add("fBMNoise", "FBM Noise", "Noise", "pixel", "UV:vec2=uv,Scale:float=8.0", "Noise");
    add("truchetTiles", "Truchet Tiles", "Noise", "pixel", "Position:vec2=uv,Size:float=0.18,Variants:float=2.0,Seed:float=1.0,Tile Mode,Rotate:float=1.0,Reflect:float=1.0,Width:float=0.08,Time,Scroll:vec2", "Tile UV:vec2,Index,Mask");
    add("ripple", "Ripple", "Noise", "pixel", "UV:vec2=uv,Time,Freq:float=20.0,Amp:float=0.01", "UV:vec2");
    add("voronoiCells", "Voronoi Cells", "Noise", "pixel", "UV:vec2=uv,Scale:float=8.0", "Cells");
    add("checkerboard", "Checkerboard", "Noise", "pixel", "UV:vec2=uv,Scale:float=8.0", "Mask");
    add("patternZigZag", "Zig Zag", "Pattern", "pixel", "UV:vec2=uv,Widths:vec2=0.1,Wavelength:float=0.5,Amplitude:float=0.1", "Mask");
    add("patternSineWaves", "Sine Waves", "Pattern", "pixel", "UV:vec2=uv,Widths:vec2=0.1,Wavelength:float=0.5,Amplitude:float=0.1", "Mask");
    add("patternRoundWaves", "Round Waves", "Pattern", "pixel", "UV:vec2=uv,Widths:vec2=0.1,Wavelength:float=0.5,Amplitude:float=0.1", "Mask");
    add("patternDots", "Dots", "Pattern", "pixel", "UV:vec2=uv,Spacing:vec2=0.2,Offset:float=0.1,Radius:float=0.05", "Mask");
    add("patternSpiral", "Spiral", "Pattern", "pixel", "UV:vec2=uv,Widths:vec2=0.1", "Mask");
    add("patternWhirl", "Whirl", "Pattern", "pixel", "UV:vec2=uv,Widths:vec2=30.0,Whirl:float=80.0", "Mask");
    add("halftoneMono", "Halftone Mono", "Halftone", "pixel", "Base:float=0.5,UV:vec2=uv,Offset:vec2=0.01 0.0,Scale:float=1.0,Mode", "Mask");
    add("halftoneColor", "Halftone Color", "Halftone", "pixel", "Color:vec4=1.0,UV:vec2=uv,Offset R:vec2=0.01 0.0,Offset G:vec2=0.00866 0.005,Offset B:vec2=0.005 0.00866,Scale:float=1.0,Mode", "RGBA:vec4");
    add("pixelPoint", "Pixel Point", "Pixel Perfect", "pixel", "UV:vec2=uv,Position:vec2=0.5", "Mask");
    add("pixelPointGrid", "Pixel Point Grid", "Pixel Perfect", "pixel", "UV:vec2=uv,Position:vec2=0.5,Width:float=0.1", "Mask");
    add("pixelRay", "Pixel Ray", "Pixel Perfect", "pixel", "UV:vec2=uv,Position:vec2=0.5,Direction:vec2=1.0 0.0", "Mask");
    add("pixelRays", "Pixel Rays", "Pixel Perfect", "pixel", "UV:vec2=uv,Position:vec2=0.5,Direction:vec2=1.0 0.0,Width:float=0.1", "Mask");
    add("pixelLine", "Pixel Line", "Pixel Perfect", "pixel", "UV:vec2=uv,A:vec2=0.2 0.25,B:vec2=0.8 0.75", "Mask");
    add("pixelLines", "Pixel Lines", "Pixel Perfect", "pixel", "UV:vec2=uv,A:vec2=0.2 0.25,B:vec2=0.8 0.75,Width:float=0.1", "Mask");
    add("pixelCircle", "Pixel Circle", "Pixel Perfect", "pixel", "UV:vec2=uv,Center:vec2=0.5,Radius:float=0.35", "Mask");
    add("pixelPolygon", "Pixel Polygon", "Pixel Perfect", "pixel", "UV:vec2=uv,Center:vec2=0.5,Radius:float=0.35,Sides:float=6.0,Angle", "Mask");
    add("sDFLine", "SDF Line", "SDF", "pixel", "UV:vec2=uv,Position:float=0.5,Width:float=0.1", "SDF");
    add("sDFCircle", "SDF Circle", "SDF", "pixel", "UV:vec2=uv,Position:vec2=0.5,Radius:float=0.25", "SDF");
    add("sDFRect", "SDF Rectangle", "SDF", "pixel", "UV:vec2=uv,Position:vec2=0.5,Width:float=0.5,Height:float=0.5,Corner R", "SDF");
    add("sDFPolygon", "SDF Polygon", "SDF", "pixel", "UV:vec2=uv,Position:vec2=0.5,Radius:float=0.25,Sides:float=6.0,Corner R", "SDF");
    add("sDFSample", "SDF Sample", "SDF", "pixel", "SDF,Offset", "Mask");
    add("sDFSampleStrip", "SDF Sample Strip", "SDF", "pixel", "SDF,Min:float=-0.05,Max:float=0.05", "Mask");
    add("sDFBoolean", "SDF Boolean", "SDF", "any", "A,B", "Union,Intersect,Diff A-B");
    add("sDFSoftBoolean", "SDF Soft Boolean", "SDF", "any", "A,B,Smooth:float=0.1", "Union,Intersect,Diff A-B");
    add("fragmentOutput", "Fragment Output", "Stage outputs", "pixel", "Color:vec4", "");
    add("vertexPosition", "Vertex Position", "LÖVE Inputs", "vertex", "", "Pos:vec4");
    add("vertexWave2D", "Vertex Wave 2D", "Vertex", "vertex", "Pos:vec4=position,Time,Amp:float=1.0,Freq:float=1.0", "Pos:vec4");
    add("transformMatrix", "Position Matrix", "LÖVE Inputs", "vertex", "", "Mat:mat4");
    add("matVecMul", "Mat × Vec", "Vertex", "vertex", "Mat:mat4=matrix,Vec:vec4=position", "Out:vec4");
    add("vertexOutput", "Vertex Output", "Vertex", "vertex", "Pos:vec4", "");
    add("matVec3Mul", "Mat3 × Vec3", "Vector", "any", "Mat:mat3=1.0,Vec:vec3", "XYZ:vec3");
    // LÖVE 11.5 shader prelude. The compatibility names are also valid
    // in authored shaders. Keep them searchable without duplicating cards.
    for (id, title, stage, symbol, alias, ty, outputs) in [
        ("screenSize", "Screen Size", "any", "love_ScreenSize", "", "vec4", "Width,Height,Size:vec2,Raw:vec4"),
        ("viewFromLocal", "Transform Matrix", "any", "ViewSpaceFromLocal", "TransformMatrix", "mat4", "Mat:mat4"),
        ("clipFromView", "Projection Matrix", "any", "ClipSpaceFromView", "ProjectionMatrix", "mat4", "Mat:mat4"),
        ("clipFromLocal", "Transform Projection", "any", "ClipSpaceFromLocal", "TransformProjectionMatrix", "mat4", "Mat:mat4"),
        ("normalMatrix", "Normal Matrix", "any", "ViewNormalFromLocal", "NormalMatrix", "mat3", "Mat:mat3"),
        ("meshColor", "Vertex Color", "vertex", "VertexColor", "", "vec4", "RGBA:vec4"),
        ("constantColor", "Constant Color", "vertex", "ConstantColor", "", "vec4", "RGBA:vec4"),
        ("vertexTexCoord", "Vertex TexCoord", "vertex", "VertexTexCoord", "", "vec4", "UV:vec4"),
    ] {
        items.push(Operation {
            love: Some(LoveInput { symbol, alias, ty }),
            ..operation(id, title, "LÖVE Inputs", stage, "", outputs)
        });
    }
    items
}

pub(super) fn supplied(name: &str, stage: &str) -> Option<&'static Operation> {
    operations().iter().rev().find(|op| {
        (op.stage == "any" || op.stage == stage) && op.love.is_some_and(|v| v.matches(name))
    })
}
