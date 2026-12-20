//! A preset is a typed call with ordinary, inspectable GLSL definitions.
//! The picker, sample wrapper and draft planner share the same signatures.
use super::{
    catalog::{self, Operation, Port},
    edit_graph,
    recipes::Definitions,
    wires, ShaderGraph, ShaderGraphProject, ShaderPatch,
};
use serde::Serialize;
use std::{collections::BTreeSet, sync::LazyLock};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Serialize)]
pub struct Template {
    pub op: Operation,
    pub description: &'static str,
    pub symbol: String,
    pub helper: String,
    pub source: String,
    pub stage: String,
    #[serde(skip)]
    dependencies: Vec<&'static str>,
}

pub fn templates() -> &'static [Template] {
    static ITEMS: LazyLock<Vec<Template>> = LazyLock::new(build);
    &ITEMS
}

pub(super) fn find(id: &str) -> Option<&'static Template> {
    id.starts_with("sample:")
        .then(|| templates().iter().find(|t| t.op.id == id))?
}

pub(super) fn operation(id: &str) -> Option<&'static Operation> {
    find(id).map(|t| &t.op)
}

fn default_arg(p: &Port) -> String {
    match p.default {
        "sprite" => "image".into(),
        "uv" => "coords".into(),
        "position" => "vertex".into(),
        v if p.components.is_some() => format!("{}({})", p.ty, v.replace(' ', ", ")),
        v => v.to_owned(),
    }
}

/// Whether a preset input reads an extern the game sends: the clock, the
/// direction of a repeated draw, or an image other than the sprite.
pub(super) fn binds(p: &Port) -> bool {
    matches!(p.default, "time" | "passDirection") || (p.ty == "Image" && p.default != "sprite")
}

pub(super) fn bind(
    source: &str,
    graph: &ShaderGraph,
    owner: usize,
    p: &Port,
    defs: &mut Definitions,
) -> Result<String> {
    let name = p.default;
    let declarations = graph
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.uniform
                .as_ref()
                .is_some_and(|u| u.name == name && !u.outside.contains(&owner))
        })
        .collect::<Vec<_>>();
    if let [(index, node)] = declarations.as_slice() {
        let u = node.uniform.as_ref().unwrap();
        if *index < owner
            && !u.shadowed.contains(&owner)
            && (u.ty == p.ty || (u.ty == "number" && p.ty == "float"))
        {
            return Ok(name.into());
        }
    } else if declarations.is_empty()
        && !graph
            .nodes
            .iter()
            .any(|n| n.kind == "identifier" && &source[n.bytes.clone()] == name)
    {
        let ty = if p.ty == "float" { "number" } else { p.ty };
        let declaration = format!("extern {ty} {name};");
        if !defs.code.contains(&declaration) {
            defs.code.push(declaration);
        }
        return Ok(name.into());
    }
    Err("The preset needs its time (float), passDirection (vec2) or Image extern above this function, with no other use of the name.")
}

impl Template {
    pub(super) fn install(
        &self,
        source: &str,
        graph: &ShaderGraph,
        before: usize,
        used: &mut BTreeSet<String>,
        defs: &mut Definitions,
    ) -> Result<()> {
        if defs.contains(&self.symbol) {
            return Ok(());
        }
        let mut helper = self.helper.clone();
        for &name in &self.dependencies {
            let id = Definitions::dependency_id(name).expect("known catalog operation");
            let actual = defs.resolve(id, graph, before, used)?.unwrap();
            helper = helper.replace(&format!("{name}("), &format!("{actual}("));
        }
        if !used.insert(self.symbol.clone()) {
            let matches = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.kind == "identifier"
                        && source[n.bytes.clone()] == self.symbol
                        && n.parent
                            .is_some_and(|i| graph.nodes[i].kind != "function_call")
                })
                .count();
            if matches != 1
                || !graph.nodes.iter().any(|n| {
                    n.function.is_some()
                        && n.bytes.end <= before
                        && source[n.bytes.clone()].replace("\r\n", "\n") == helper
                })
            {
                return Err("A different or later definition uses the preset name.");
            }
        } else {
            defs.code.push(helper);
        }
        defs.remember(self.op.id, &self.symbol);
        Ok(())
    }
}

fn template(
    id: &'static str,
    title: &'static str,
    category: &'static str,
    description: &'static str,
    inputs: &'static str,
    body: &'static str,
) -> Template {
    let vertex = category == "Vertex";
    let mut op = catalog::operation(
        id,
        title,
        category,
        if vertex { "vertex" } else { "pixel" },
        inputs,
        "Result:vec4",
    );
    op.wire_input = None;
    op.pure = false;
    let symbol = format!("tuaPreset{}", title.replace(' ', ""));
    let params = op
        .inputs
        .iter()
        .map(|p| format!("{} {}", p.ty, p.label))
        .collect::<Vec<_>>()
        .join(", ");
    let helper = format!(
        "vec4 {symbol}({params})\n{{\n    {}\n}}",
        body.replace('\n', "\n    ")
    );
    let args = op
        .inputs
        .iter()
        .map(default_arg)
        .collect::<Vec<_>>()
        .join(", ");
    let stage = if vertex {
        format!("vec4 position(mat4 transformProjection, vec4 vertex)\n{{\n    return transformProjection * {symbol}({args});\n}}")
    } else {
        format!("vec4 effect(vec4 tint, Image image, vec2 coords, vec2 screenCoords)\n{{\n    return {symbol}({args}) * tint;\n}}")
    };
    let mut dependencies = Vec::new();
    for (i, _) in body.match_indices('(') {
        let name = body[..i]
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap();
        if name.starts_with("tua") && !dependencies.contains(&name) {
            dependencies.push(name);
        }
    }
    let mut item = Template {
        op,
        description,
        symbol,
        helper,
        stage,
        dependencies,
        source: String::new(),
    };
    let graph = ShaderGraph {
        stages: Vec::new(),
        lock: None,
        nodes: vec![],
        incomplete: false,
        truncated: false,
    };
    let mut defs = Definitions::default();
    for p in &item.op.inputs {
        if binds(p) {
            bind("", &graph, 0, p, &mut defs).unwrap();
        }
    }
    item.install("", &graph, 0, &mut BTreeSet::new(), &mut defs)
        .unwrap();
    defs.code.push(item.stage.clone());
    if vertex {
        defs.code.push("vec4 effect(vec4 tint, Image image, vec2 coords, vec2 screenCoords)\n{\n    return Texel(image, coords) * tint;\n}".into());
    }
    item.source = defs.code.join("\n\n") + "\n";
    item
}

pub(super) fn edit(
    source: &str,
    id: &str,
    mode: &str,
    key: &str,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<ShaderPatch> {
    let item = find(key).ok_or("Unknown preset.")?;
    let eol = |s: &str| {
        if source.contains("\r\n") {
            s.replace('\n', "\r\n")
        } else {
            s.to_owned()
        }
    };
    if mode == "replacePreset" {
        return wires::checked_patch(source, 0..source.len(), eol(&item.source));
    }
    let graph = edit_graph(source, project)?;
    if graph.incomplete || graph.truncated || !wires::simple_directives(source) {
        return Err("Choose a complete shader without conditional directives.");
    }
    if mode == "resetPreset" {
        return instance(source, &graph, id, key, None);
    }
    let vertex = item.op.stage == "vertex";
    let mut defs = Definitions::default();
    let mut used = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "identifier")
        .map(|n| source[n.bytes.clone()].to_owned())
        .collect();
    let (owner, span, expression) = match mode {
        "insertStage" if vertex => {
            if graph.nodes.iter().any(|n| {
                n.kind == "identifier"
                    && &source[n.bytes.clone()] == "position"
                    && n.parent
                        .is_some_and(|i| graph.nodes[i].kind == "function_declarator")
            }) {
                return Err("This shader already defines a position stage.");
            }
            (
                graph.nodes.len(),
                source.len()..source.len(),
                item.stage.clone() + "\n",
            )
        }
        "wrapPreset" if !vertex => {
            let n = graph
                .nodes
                .iter()
                .find(|n| {
                    n.id == id
                        && n.builtin
                            .as_ref()
                            .is_some_and(|b| b.title == "Texel" && b.inputs.len() == 2)
                })
                .ok_or("Select a two-input Texel.")?;
            let owner = graph
                .nodes
                .iter()
                .position(|f| f.function.is_some() && f.bytes.contains(&n.bytes.start))
                .ok_or("Choose a sample inside a function.")?;
            let sample = source[n.bytes.clone()]
                .strip_prefix("Texel")
                .and_then(|s| s.strip_suffix(')'))
                .ok_or("Expected a complete texture sample.")?;
            let mut expression = item.symbol.clone() + sample;
            for p in &item.op.inputs[2..] {
                expression.push_str(", ");
                expression.push_str(&default_arg(p));
            }
            expression.push(')');
            (owner, n.bytes.clone(), expression)
        }
        _ => return Err("Choose a matching shader stage."),
    };
    for p in &item.op.inputs {
        if binds(p) {
            bind(source, &graph, owner, p, &mut defs)?;
        }
    }
    let before = graph
        .nodes
        .get(owner)
        .map_or(source.len(), |n| n.bytes.start);
    item.install(source, &graph, before, &mut used, &mut defs)?;
    let start = if defs.code.is_empty() {
        span.start
    } else {
        before
    };
    let mut text = String::new();
    if vertex && !source.is_empty() {
        text.push_str(&eol("\n\n"));
    }
    for definition in defs.code {
        text.push_str(&eol(&definition));
        text.push_str(&eol("\n\n"));
    }
    text.push_str(&source[start..span.start]);
    text.push_str(&if vertex { eol(&expression) } else { expression });
    wires::checked_patch(source, start..span.end, text)
}

#[rustfmt::skip]
fn build() -> Vec<Template> {
    vec![
        template("sample:texture-pass","Texture Pass","Input","Sample the sprite with its drawing tint.",
            "tex:Image,uv:vec2=uv","return Texel(tex, uv);"),
        template("sample:wave","Wave","UV","Bend both texture axes. Send time in seconds.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,strength:float=0.025,frequency:float=28.0,speed:float=1.6",
            "vec2 q = tuaWaveDistort(uv, clockTime, strength, frequency, speed);\nreturn Texel(tex, q);"),
        template("sample:hit-flash","Hit Flash","Effect","Flash the sprite without changing its alpha.",
            "tex:Image,uv:vec2=uv,flashColor:vec4=1.0 1.0 1.0 1.0,strength:float=0.65",
            "return tuaHitFlash(Texel(tex, uv), flashColor, strength);"),
        template("sample:posterize","Posterize","Color","Floor each color channel to a fixed number of steps.",
            "tex:Image,uv:vec2=uv,levels:float=4.0","return tuaPosterizeColor(Texel(tex, uv), levels);"),
        template("sample:opacity-fade","Opacity Fade","Composite","Scale alpha from zero to full opacity.",
            "tex:Image,uv:vec2=uv,opacity:float=0.45","return tuaOpacity2D(Texel(tex, uv), opacity);"),
        template("sample:fake-3d-billboard", "Fake 3D Billboard", "Fake 3D", "Tilt and shade a sprite over a soft shadow.",
            "tex:Image,uv:vec2=uv,tilt:vec2=0.28 -0.18,perspective:float=0.45,scale:vec2=0.92 0.92,shadowSoftness:float=0.16",
            r#"float mask;
float depth;
float coverage;
vec2 q = tuaBillboardUV(uv, tilt, perspective, scale, vec2(0.5), mask, depth);
vec4 sprite = tuaSpriteTextureSample(q, mask, tex);
vec4 front = tuaFakeDepthShade(sprite, depth, mask, vec2(-0.45, -0.7), 0.82, 0.35, 0.2);
vec4 shadow = tuaBillboardShadow(uv, mask, depth, vec2(0.06, 0.08), shadowSoftness, 0.36, vec4(0.0, 0.0, 0.0, 1.0), coverage);
return tuaCompositeAlpha(front, shadow, 0.0);"#),
        template("sample:outline", "Outline", "Effect", "Draw a border in screen pixels inside transparent padding.",
            "tex:Image,uv:vec2=uv,thickness:float=3.0,outlineColor:vec4=1.0 1.0 1.0 1.0",
            r#"return tuaOutline2D(Texel(tex, uv), uv, thickness, outlineColor, tex);"#),
        template("sample:dissolve", "Dissolve", "Noise", "Cut through the silhouette with a colored edge.",
            "tex:Image,uv:vec2=uv,threshold:float=0.42,softness:float=0.08,edgeColor:vec4=1.0 0.45 0.05 1.0",
            r#"return tuaDissolve2D(Texel(tex, uv), uv, threshold, softness, edgeColor);"#),
        template("sample:rim-glow", "Rim Glow", "Effect", "Tint the edges with radial falloff.",
            "tex:Image,uv:vec2=uv,intensity:float=1.2,edgePower:float=2.8,glowColor:vec4=0.25 0.8 1.0 1.0",
            r#"float rim = tuaFresnel2D(uv, edgePower, intensity);
return tuaHitFlash(Texel(tex, uv), glowColor, rim);"#),
        template("sample:pixelate", "Pixelate", "Pixel Perfect", "Snap UVs in screen pixels.",
            "tex:Image,uv:vec2=uv,amount:float=10.0",
            r#"return Texel(tex, tuaPixelate(uv, amount));"#),
        template("sample:chromatic-aberration", "Chromatic Aberration", "Effect", "Separate red and blue around a movable center.",
            "tex:Image,uv:vec2=uv,amount:float=0.006,centerOffset:vec2=0.0 0.0",
            r#"return tuaChromaticAberration(uv, amount, centerOffset, tex);"#),
        template("sample:twirl-portal", "Twirl Portal", "UV", "Twist the center by a strength in radians.",
            "tex:Image,uv:vec2=uv,strength:float=3.5",
            r#"return Texel(tex, tuaTwirlUV(uv, strength));"#),
        template("sample:rotating-texture", "Rotating Texture", "UV", "Rotate around the center in radians per second.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,speed:float=1.0",
            r#"return Texel(tex, tuaRotateUV(uv, clockTime * speed));"#),
        template("sample:tiled-offset", "Tiled Offset", "UV", "Scale and offset each axis. The image wrap mode controls repetition.",
            "tex:Image,uv:vec2=uv,tiling:vec2=2.0 2.0,offset:vec2=0.1 0.0",
            r#"return Texel(tex, tuaTilingOffset(uv, tiling, offset));"#),
        template("sample:texture-strength", "Texture Strength", "Color", "Scale RGB and sharpen the translucent edge.",
            "tex:Image,uv:vec2=uv,power:float=1.8,strength:float=1.45",
            r#"return tuaTextureStrength(Texel(tex, uv), power, strength);"#),
        template("sample:vertex-wave", "Vertex Wave", "Vertex", "Displace both axes of a subdivided mesh. Send time in seconds.",
            "point:vec4=position,clockTime:float=time,amplitude:float=12.0,frequency:float=0.035",
            r#"vec2 phase = (point.yx + clockTime * 60.0) * frequency;
return point + vec4(sin(phase.x), cos(phase.y), 0.0, 0.0) * amplitude;"#),
        template("sample:alpha-composite", "Alpha Composite", "Composite", "Composite a masked circle over a rounded rectangle.",
            "tex:Image,uv:vec2=uv,colorA:vec4=0.28 0.6 0.94 0.62,colorB:vec4=0.85 0.12 0.39 0.62,mode:float=0.0",
            r#"float a = tuaSDFCircle(uv, vec2(0.43, 0.5), 0.32);
float b = tuaSDFRect(uv, vec2(0.58, 0.5), 0.52, 0.52, 0.03);
vec4 front = tuaOpacity2D(colorA, tuaSDFSample(a, 0.0));
vec4 back = tuaOpacity2D(colorB, tuaSDFSample(b, 0.0));
return tuaCompositeAlpha(front, back, mode);"#),
        template("sample:lab-complementary", "Lab Complementary", "Color", "Mix with the opposite CIELAB color at fixed lightness.",
            "tex:Image,uv:vec2=uv,strength:float=0.45",
            r#"vec4 base = Texel(tex, uv);
return tuaHitFlash(base, tuaLabComplementary(base), strength);"#),
        template("sample:pixel-perfect-circle", "Pixel Perfect Circle", "Pixel Perfect", "Draw a colored one-pixel outline.",
            "tex:Image,uv:vec2=uv,center:vec2=0.5 0.5,radius:float=0.34,circleColor:vec4=0.1 0.95 1.0 1.0",
            r#"float mask = tuaPixelCircle(uv, center, radius);
return tuaHitFlash(Texel(tex, uv), circleColor, mask);"#),
        template("sample:halftone-dots", "Halftone Dots", "Halftone", "Layer three angled dot screens with paper and vignette.",
            "tex:Image,uv:vec2=uv,contrast:float=1.45,levels:float=4.0,scale:float=1.0,mode:float=0.0,paperMix:float=0.16",
            r#"vec4 base = tuaContrast(Texel(tex, uv), contrast);
vec4 ink = tuaPosterizeColor(base, levels);
vec4 dots = tuaHalftoneColor(ink, uv, vec2(0.012, 0.0), vec2(0.0095, 0.0065), vec2(0.006, 0.0105), scale, mode);
vec4 paper = tuaHitFlash(dots, vec4(1.0, 0.88, 0.62, 1.0), paperMix);
return tuaVignette(paper, uv, 0.28, 0.42);"#),
        template("sample:sdf-circle-mask", "SDF Circle Mask", "SDF", "Clip alpha to a movable circle.",
            "tex:Image,uv:vec2=uv,center:vec2=0.5 0.5,radius:float=0.42",
            r#"float d = tuaSDFCircle(uv, center, radius);
return tuaOpacity2D(Texel(tex, uv), tuaSDFSample(d, 0.0));"#),
        template("sample:sdf-rounded-rectangle", "SDF Rounded Rectangle", "SDF", "Clip alpha to a rounded box.",
            "tex:Image,uv:vec2=uv,center:vec2=0.5 0.5,width:float=0.58,height:float=0.36,corner:float=0.06",
            r#"float d = tuaSDFRect(uv, center, width, height, corner);
return tuaOpacity2D(Texel(tex, uv), tuaSDFSample(d, 0.0));"#),
        template("sample:sdf-ring-glow", "SDF Ring Glow", "SDF", "Tint the strip between two signed distances.",
            "tex:Image,uv:vec2=uv,center:vec2=0.5 0.5,radius:float=0.38,low:float=-0.04,high:float=0.04,glowColor:vec4=0.2 0.9 1.0 1.0",
            r#"float d = tuaSDFCircle(uv, center, radius);
return tuaHitFlash(Texel(tex, uv), glowColor, tuaSDFSampleStrip(d, low, high));"#),
        template("sample:sdf-hex-badge", "SDF Hex Badge", "SDF", "Rotate a polygon in degrees and adjust its sides.",
            "tex:Image,uv:vec2=uv,center:vec2=0.5 0.5,radius:float=0.28,sides:float=6.0,rotation:float=0.0,corner:float=0.0",
            r#"vec2 p = tuaRotateUV(uv - center + 0.5, -radians(rotation));
float d = tuaSDFPolygon(p, vec2(0.5), radius, sides, corner);
return tuaOpacity2D(Texel(tex, uv), tuaSDFSample(d, 0.0));"#),
        template("sample:sdf-crescent", "SDF Crescent", "SDF", "Cut one movable circle out of another and fill the crescent.",
            "tex:Image,uv:vec2=uv,centerA:vec2=0.45 0.5,centerB:vec2=0.6 0.5,radiusA:float=0.38,radiusB:float=0.3,fillColor:vec4=0.9 0.8 0.2 1.0",
            r#"float a = tuaSDFCircle(uv, centerA, radiusA);
float b = tuaSDFCircle(uv, centerB, radiusB);
float overlap;
float difference;
float merged = tuaSDFBoolean(a, b, overlap, difference);
return tuaOpacity2D(fillColor, tuaSDFSample(difference, 0.0));"#),
        template("sample:complex-power-warp", "Complex Power Warp", "Complex", "Raise centered UVs to a complex power.",
            "tex:Image,uv:vec2=uv,exponent:vec2=1.35 0.22,scale:float=0.9",
            r#"vec2 z = tuaComplexPower(uv - 0.5, exponent);
return Texel(tex, z * scale + 0.5);"#),
        template("sample:quaternion-uv-rotate", "Quaternion UV Rotate", "Quaternion", "Rotate texture coordinates about a 3D axis in degrees per second.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,speed:float=45.0,axis:vec3=0.0 0.0 1.0",
            r#"vec4 q = tuaQuaternionFromAngleAxis(clockTime * speed, axis);
vec3 rotated = tuaQuaternionRotateVector(vec3(uv - 0.5, 0.0), q);
return Texel(tex, rotated.xy + 0.5);"#),
        template("sample:symmetry-kaleidoscope", "Symmetry Kaleidoscope", "Symmetry", "Fold rotating sectors onto a reflection axis.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,pivot:vec2=0.5 0.5,order:float=8.0,direction:vec2=0.0 1.0,glide:float=0.04",
            r#"vec2 sector = tuaRotationSymmetry(uv, pivot, clockTime, order);
return Texel(tex, tuaReflectionSymmetry(sector, pivot, direction, glide));"#),
        template("sample:random-color-tiles", "Random Color Tiles", "Random", "Seed stable HSV colors from cell indices.",
            "tex:Image,uv:vec2=uv,tileSize:float=0.16,offset:float=0.04,mode:float=1.0,minHSV:vec3=0.52 0.55 0.78,maxHSV:vec3=0.95 1.0 1.0,alpha:float=1.0",
            r#"vec2 cell;
vec2 origin;
vec3 hsv;
vec2 localUV = tuaTilingSymmetry(uv, tileSize, offset, mode, cell, origin);
vec3 rgb = tuaRandomColor(cell, minHSV, maxHSV, hsv);
return vec4(rgb, alpha);"#),
        template("sample:checker-flash", "Checker Flash", "Pattern", "Tint alternating squares on the original sprite.",
            "tex:Image,uv:vec2=uv,scale:float=10.0,flashColor:vec4=0.2 0.9 1.0 1.0",
            r#"return tuaHitFlash(Texel(tex, uv), flashColor, tuaCheckerboard(uv, scale));"#),
        template("sample:pattern-whirl", "Pattern Whirl", "Pattern", "Overlay curved stripes on a sprite.",
            "tex:Image,uv:vec2=uv,scale:float=4.0,widths:vec2=24.0 18.0,whirl:float=95.0,patternColor:vec4=1.0 0.25 0.7 1.0",
            r#"float mask = tuaPatternWhirl((uv - 0.5) * scale, widths, whirl);
return tuaHitFlash(Texel(tex, uv), patternColor, mask);"#),
        template("sample:voronoi-energy", "Voronoi Energy", "Noise", "Use the inverse distance to fixed sites to tint the sprite.",
            "tex:Image,uv:vec2=uv,scale:float=16.0,energyColor:vec4=0.1 0.75 1.0 1.0",
            r#"return tuaHitFlash(Texel(tex, uv), energyColor, 1.0 - tuaVoronoiCells(uv, scale));"#),
        template("sample:truchet-tiles", "Truchet Tiles", "Pattern", "Scroll seeded paths over the sprite.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,tileSize:float=0.16,tileMode:float=0.0,seed:float=7.0,lineWidth:float=0.08,scroll:vec2=0.04 0.02,lineColor:vec4=0.15 0.9 1.0 1.0",
            r#"float tileIndex;
float mask;
vec2 tile = tuaTruchetTiles(uv, tileSize, 2.0, seed, tileMode, 1.0, 1.0, lineWidth, clockTime, scroll, tileIndex, mask);
return tuaHitFlash(Texel(tex, uv), lineColor, mask);"#),
        template("sample:water-shimmer", "Water Shimmer", "Effect", "Scroll smooth two-axis noise over the sprite.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,speed:float=0.18,strength:float=0.025,scale:float=10.0",
            r#"return Texel(tex, tuaWaterDisplace(uv, clockTime, speed, strength, scale));"#),
        template("sample:masked-water-shimmer", "Masked Water Shimmer", "Effect", "Keep transparent edges still by checking both source and displaced alpha.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,speed:float=0.18,strength:float=0.02,scale:float=12.0,maskThreshold:float=0.5",
            r#"return tuaMaskedWaterDisplace(Texel(tex, uv), uv, clockTime, speed, strength, scale, maskThreshold, tex);"#),
        template("sample:texture-noise-water", "Texture Noise Water", "Noise", "Requires a second image. Send noiseTexture from LÖVE and set noiseWidth and spriteWidth to the image widths in pixels.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,speed:float=0.05,strength:float=0.05,noiseMap:Image=noiseTexture,noiseWidth:float=64.0,spriteWidth:float=65.0",
            r#"vec2 q = tuaWaterNoiseUV(uv, clockTime, noiseWidth, spriteWidth, speed);
vec4 noiseColor = Texel(noiseMap, q);
return Texel(tex, tuaWaterDisplaceV2(uv, noiseColor, strength));"#),
        template("sample:blur", "Blur", "Effect", "Soften in both directions. Radius is in screen pixels.",
            "tex:Image,uv:vec2=uv,radius:float=4.0",
            r#"vec2 stride = fwidth(uv) * max(radius, 0.0) * 0.5;
vec4 sum = vec4(0.0);
float total = 0.0;
for (int y = -2; y <= 2; y++) {
    for (int x = -2; x <= 2; x++) {
        vec2 offset = vec2(float(x), float(y));
        float weight = exp(-0.5 * dot(offset, offset));
        vec4 color = Texel(tex, uv + offset * stride);
        sum += vec4(color.rgb * color.a, color.a) * weight;
        total += weight;
    }
}
return vec4(sum.rgb / max(sum.a, 0.0001), sum.a / total);"#),
        template("sample:directional-blur", "Directional Blur", "Effect", "Blur along one direction. Draw once across and once down for a wide blur.",
            "tex:Image,uv:vec2=uv,direction:vec2=1.0 0.0,radius:float=8.0",
            r#"vec2 axis = direction / max(length(direction), 0.0001);
vec2 stride = fwidth(uv) * axis * max(radius, 0.0) * 0.25;
vec4 sum = vec4(0.0);
float total = 0.0;
for (int i = -4; i <= 4; i++) {
    float offset = float(i);
    float weight = exp(-0.125 * offset * offset);
    vec4 color = Texel(tex, uv + offset * stride);
    sum += vec4(color.rgb * color.a, color.a) * weight;
    total += weight;
}
return vec4(sum.rgb / max(sum.a, 0.0001), sum.a / total);"#),
        template("sample:bloom", "Bloom", "Effect", "Make bright parts glow. Draw twice, sending passDirection across and then down, and add the result to the picture.",
            "tex:Image,uv:vec2=uv,direction:vec2=passDirection,threshold:float=0.6,radius:float=8.0,strength:float=2.0",
            r#"vec2 axis = direction / max(length(direction), 0.0001);
vec2 stride = fwidth(uv) * axis * max(radius, 0.0) / 6.0;
// The first draw keeps the bright parts. The second sets the strength.
float cut = threshold * abs(axis.x);
vec3 sum = vec3(0.0);
float total = 0.0;
for (int i = -6; i <= 6; i++) {
    float offset = float(i) / 3.0;
    float weight = exp(-0.5 * offset * offset);
    vec4 color = Texel(tex, uv + float(i) * stride);
    vec3 light = color.rgb * color.a;
    float bright = max(light.r, max(light.g, light.b));
    sum += light * (cut > 0.0 ? max(bright - cut, 0.0) / max(bright, 0.0001) : 1.0) * weight;
    total += weight;
}
return vec4(sum / total * mix(1.0, strength, abs(axis.y)), 1.0);"#),
        template("sample:crt-screen", "CRT Screen", "Effect", "Curve a picture and draw scanlines, like an old television. Best on a full-screen Canvas.",
            "tex:Image,uv:vec2=uv,curvature:float=0.12,lines:float=80.0,lineStrength:float=0.35,edgeSoftness:float=0.03",
            r#"vec2 p = uv * 2.0 - 1.0;
p += p * p.yx * p.yx * curvature;
vec2 curved = p * 0.5 + 0.5;
vec2 inside = smoothstep(vec2(0.0), vec2(max(edgeSoftness, 0.0001)), 1.0 - abs(p));
float visible = 1.0 - smoothstep(0.35, 0.5, fwidth(uv.y) * lines);
float gap = 0.5 + 0.5 * cos(fract(curved.y * lines) * 6.2831853);
vec4 color = Texel(tex, curved);
return vec4(color.rgb * (1.0 - lineStrength * gap * visible), color.a * inside.x * inside.y);"#),
        template("sample:normal-map-light", "Normal Map Light", "Effect", "Light a sprite with a normal map. Send normalTexture from LÖVE. Set the second Bump value to -1 for maps with green pointing down.",
            "tex:Image,uv:vec2=uv,normalMap:Image=normalTexture,lightPosition:vec2=0.3 0.25,lightHeight:float=0.3,lightRadius:float=0.9,lightColor:vec4=1.0 0.9 0.7 1.0,ambient:float=0.3,shine:float=0.5,bump:vec2=1.0 1.0",
            r#"vec4 base = Texel(tex, uv);
vec3 map = Texel(normalMap, uv).rgb * 2.0 - 1.0;
vec3 normal = normalize(vec3(map.x * bump.x, -map.y * bump.y, max(map.z, 0.0) + 0.0001));
vec2 toLight = lightPosition - uv;
vec3 direction = normalize(vec3(toLight, max(lightHeight, 0.0001)));
float fade = 1.0 - smoothstep(0.0, max(lightRadius, 0.0001), length(toLight));
float diffuse = max(dot(normal, direction), 0.0);
vec3 halfway = normalize(direction + vec3(0.0, 0.0, 1.0));
float glint = pow(max(dot(normal, halfway), 0.0), 24.0) * shine;
vec3 light = lightColor.rgb * fade;
return vec4(base.rgb * (ambient + light * diffuse) + light * glint, base.a);"#),
        template("sample:image-distort", "Image Distort", "Effect", "Move pixels by the red and green of a second image. Send distortTexture from LÖVE. Half red and half green means no movement.",
            "tex:Image,uv:vec2=uv,distortMap:Image=distortTexture,strength:float=0.06",
            r#"vec4 push = Texel(distortMap, uv);
return Texel(tex, uv + (push.rg * 2.0 - 1.0) * push.a * strength);"#),
        template("sample:image-palette", "Image Palette", "Color", "Pick colors from an image by brightness, dark on the left. Send paletteTexture from LÖVE. Row chooses a palette from top to bottom.",
            "tex:Image,uv:vec2=uv,paletteMap:Image=paletteTexture,row:float=0.5,strength:float=1.0",
            r#"vec4 base = Texel(tex, uv);
float bright = clamp(dot(base.rgb, vec3(0.299, 0.587, 0.114)), 0.0, 1.0);
vec4 color = Texel(paletteMap, vec2(mix(0.002, 0.998, bright), row));
return tuaHitFlash(base, color, strength);"#),
        template("sample:four-colors", "Four Colors", "Color", "Show only four colors by brightness, like an old handheld.",
            "tex:Image,uv:vec2=uv,darkest:vec4=0.06 0.22 0.06 1.0,dark:vec4=0.19 0.38 0.19 1.0,light:vec4=0.55 0.67 0.06 1.0,lightest:vec4=0.78 0.86 0.35 1.0",
            r#"vec4 base = Texel(tex, uv);
float bright = dot(base.rgb, vec3(0.299, 0.587, 0.114));
vec3 color = mix(darkest.rgb, dark.rgb, step(0.25, bright));
color = mix(color, light.rgb, step(0.5, bright));
color = mix(color, lightest.rgb, step(0.75, bright));
return vec4(color, base.a);"#),
        template("sample:light-rays", "Light Rays", "Effect", "Stretch the bright parts of a sprite away from a point.",
            "tex:Image,uv:vec2=uv,origin:vec2=0.5 0.1,reach:float=0.7,decay:float=0.94,strength:float=1.5,threshold:float=0.4",
            r#"vec4 base = Texel(tex, uv);
vec2 stride = (origin - uv) * reach / 24.0;
vec2 p = uv;
float weight = strength / 24.0;
vec3 rays = vec3(0.0);
for (int i = 0; i < 24; i++) {
    p += stride;
    vec4 color = Texel(tex, p);
    float bright = dot(color.rgb, vec3(0.299, 0.587, 0.114)) * color.a;
    rays += color.rgb * smoothstep(min(threshold, 0.999), 1.0, bright) * weight;
    weight *= decay;
}
float alpha = max(base.a, min(max(rays.r, max(rays.g, rays.b)), 1.0));
return vec4((base.rgb * base.a + rays) / max(alpha, 0.0001), alpha);"#),
        template("sample:card-foil", "Card Foil", "Effect", "A shine that sweeps across the sprite, like a foil card. Move Sweep from 0 to 1 with the mouse or a timer. Rainbow 0 shows only the Gold color.",
            "tex:Image,uv:vec2=uv,sweep:float=0.5,width:float=0.2,strength:float=0.7,rainbow:float=1.0,gold:vec4=1.0 0.8 0.35 1.0",
            r#"vec4 base = Texel(tex, uv);
float along = (uv.x + uv.y) * 0.5 - sweep;
float reach = max(width, 0.0001);
float band = 1.0 - smoothstep(0.0, reach, abs(along));
vec3 spectrum = 0.5 + 0.5 * cos(6.2831853 * (along / reach * 0.5 + vec3(0.0, 0.333, 0.667)));
vec3 shine = mix(gold.rgb, spectrum, clamp(rainbow, 0.0, 1.0));
return vec4(min(base.rgb + shine * band * strength, 1.0), base.a);"#),
        template("sample:film-grain", "Film Grain", "Effect", "Add moving grain, like old film. Size is in screen pixels.",
            "tex:Image,uv:vec2=uv,clockTime:float=time,amount:float=0.1,size:float=1.0",
            r#"vec4 base = Texel(tex, uv);
vec2 cell = floor(uv / max(fwidth(uv), vec2(0.00001)) / max(size, 1.0));
// 24 new patterns a second. Only multiplication, so every GPU agrees.
vec3 p = fract(vec3(cell.xyx) * 0.1031 + floor(clockTime * 24.0) * 0.1307);
p += dot(p, p.yzx + 33.33);
float grain = fract((p.x + p.y) * p.z) - 0.5;
return vec4(clamp(base.rgb + grain * amount, 0.0, 1.0), base.a);"#),
        template("sample:tilt-shift", "Tilt Shift", "Effect", "Keep a band sharp and blur above and below it, so a scene looks like a small model. Radius is in screen pixels.",
            "tex:Image,uv:vec2=uv,focus:float=0.5,band:float=0.15,fade:float=0.25,radius:float=6.0",
            r#"float away = abs(uv.y - focus);
float amount = smoothstep(band, band + max(fade, 0.0001), away);
vec2 stride = fwidth(uv) * max(radius, 0.0) * amount * 0.5;
vec4 sum = vec4(0.0);
float total = 0.0;
for (int y = -2; y <= 2; y++) {
    for (int x = -2; x <= 2; x++) {
        vec2 offset = vec2(float(x), float(y));
        float weight = exp(-0.5 * dot(offset, offset));
        vec4 color = Texel(tex, uv + offset * stride);
        sum += vec4(color.rgb * color.a, color.a) * weight;
        total += weight;
    }
}
return vec4(sum.rgb / max(sum.a, 0.0001), sum.a / total);"#),
        template("sample:sharpen", "Sharpen", "Effect", "Make edges crisper. Radius is in screen pixels.",
            "tex:Image,uv:vec2=uv,amount:float=0.8,radius:float=1.0",
            r#"vec4 base = Texel(tex, uv);
vec2 stride = fwidth(uv) * max(radius, 0.0);
vec4 east = Texel(tex, uv + vec2(stride.x, 0.0));
vec4 west = Texel(tex, uv - vec2(stride.x, 0.0));
vec4 south = Texel(tex, uv + vec2(0.0, stride.y));
vec4 north = Texel(tex, uv - vec2(0.0, stride.y));
vec3 around = (east.rgb * east.a + west.rgb * west.a + south.rgb * south.a + north.rgb * north.a) * 0.25;
vec3 own = base.rgb * base.a;
vec3 sharp = own + (own - around) * amount;
return vec4(clamp(sharp / max(base.a, 0.0001), 0.0, 1.0), base.a);"#),
        template("sample:color-blind-view", "Color Blind View", "Color", "Show how a color-blind player sees the picture. Kind 0 is red-blind, 1 green-blind and 2 blue-blind. Use it to check your colors.",
            "tex:Image,uv:vec2=uv,kind:float=1.0,strength:float=1.0",
            r#"vec4 base = Texel(tex, uv);
// Machado, Oliveira and Fernandes (2009), full strength, on linear light.
vec3 c = pow(base.rgb, vec3(2.2));
vec3 seen;
if (kind < 0.5) {
    seen = vec3(dot(c, vec3(0.152286, 1.052583, -0.204868)), dot(c, vec3(0.114503, 0.786281, 0.099216)), dot(c, vec3(-0.003882, -0.048116, 1.051998)));
} else if (kind < 1.5) {
    seen = vec3(dot(c, vec3(0.367322, 0.860646, -0.227968)), dot(c, vec3(0.280085, 0.672501, 0.047413)), dot(c, vec3(-0.011820, 0.042940, 0.968881)));
} else {
    seen = vec3(dot(c, vec3(1.255528, -0.076749, -0.178779)), dot(c, vec3(-0.078411, 0.930809, 0.147602)), dot(c, vec3(0.004733, 0.691367, 0.303900)));
}
seen = pow(clamp(seen, 0.0, 1.0), vec3(1.0 / 2.2));
return vec4(mix(base.rgb, seen, clamp(strength, 0.0, 1.0)), base.a);"#),
    ]
}

// Reset only literal components. Preserve argument trivia and all connected
// expressions. A texture selection names a resolved declaration, never GLSL.
pub(super) fn instance(
    source: &str,
    graph: &ShaderGraph,
    id: &str,
    key: &str,
    image: Option<(&str, &str)>,
) -> Result<ShaderPatch> {
    let item = find(key).ok_or("Unknown preset.")?;
    if graph.incomplete || graph.truncated || !wires::simple_directives(source) {
        return Err("Use a complete shader to edit a preset.");
    }
    let nodes = &graph.nodes;
    let call = nodes
        .iter()
        .position(|n| n.id == id)
        .ok_or("Select a preset call.")?;
    let def = nodes[call].callee.ok_or("Choose a resolved preset.")?;
    if source[nodes[def].bytes.clone()].replace("\r\n", "\n") != item.helper {
        return Err("This preset was customized. Edit its arguments directly.");
    }
    let owner = nodes
        .iter()
        .position(|n| n.function.is_some() && n.bytes.contains(&nodes[call].bytes.start))
        .ok_or("Choose a call inside a function.")?;
    let list = nodes
        .iter()
        .position(|n| n.parent == Some(call) && n.kind == "argument_list")
        .ok_or("Missing preset arguments.")?;
    let args = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent == Some(list) && n.kind != "comment")
        .collect::<Vec<_>>();
    if args.len() != item.op.inputs.len() {
        return Err("The preset arguments changed.");
    }
    let values = super::controls(source, graph);
    let mut edits = vec![];
    for (port, (index, n)) in item.op.inputs.iter().zip(args) {
        if let Some((slot, from)) = image {
            if port.id != slot || port.ty != "Image" {
                continue;
            }
            let (i, binding) = nodes
                .iter()
                .enumerate()
                .find(|(_, v)| v.id == from)
                .ok_or("Select an image binding.")?;
            let name = if let Some(u) = &binding.uniform {
                if i >= owner
                    || u.ty != "Image"
                    || u.shadowed.contains(&owner)
                    || nodes
                        .iter()
                        .filter_map(|v| v.uniform.as_ref())
                        .filter(|v| v.name == u.name && !v.shadowed.contains(&owner))
                        .count()
                        != 1
                {
                    return Err("Choose an unshadowed Image above the call.");
                }
                &u.name
            } else {
                let f = nodes[owner].function.as_ref().unwrap();
                let param = binding
                    .parameter_index
                    .filter(|&j| {
                        nodes[owner].bytes.contains(&binding.bytes.start)
                            && f.input_types.get(j).is_some_and(|t| t == "Image")
                    })
                    .ok_or("Select an Image parameter in this function.")?;
                &f.inputs[param]
            };
            if n.kind != "identifier" {
                return Err("Edit this texture expression in source.");
            }
            return wires::checked_patch(source, n.bytes.clone(), name.clone());
        }
        if port.ty == "Image"
            && binds(port)
            && n.kind == "identifier"
            && &source[n.bytes.clone()] != port.default
        {
            let mut defs = Definitions::default();
            let name = bind(source, graph, owner, port, &mut defs)?;
            if !defs.code.is_empty() {
                return Err("Restore the preset's Image declaration before resetting.");
            }
            edits.push((n.bytes.clone(), name));
        }
        if port.default.parse::<f32>().is_err() && port.components.is_none() {
            continue;
        }
        let Some(value) = values.iter().find(|v| v.node == index && v.ty == port.ty) else {
            continue;
        };
        for (&part, default) in value.parts.iter().zip(port.default.split_whitespace()) {
            let bytes = nodes[part].bytes.clone();
            if &source[bytes.clone()] != default {
                edits.push((bytes, default.to_owned()));
            }
        }
    }
    if image.is_some() {
        return Err("Choose a texture role.");
    }
    if edits.is_empty() {
        return Err("All editable values already use the preset defaults.");
    }
    super::controls::apply(source, edits)
}
