//! Adapts a preview copy of desktop GLSL to GLSL ES 3.00.
//!
//! Desktop LÖVE compiles GLSL 3.30, which turns whole numbers into floats
//! where a float is needed and accepts default values on externs. GLES has
//! neither. Every change stays on its own line, so compiler messages keep
//! pointing at the author's lines. The same conversions can also be applied to
//! the author's file, so one shader works on desktop, mobile and web.
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};
use tree_sitter::Node;

/// An extern or uniform, with the default value its declaration gives it.
#[derive(Debug, PartialEq)]
pub(super) struct Declared {
    pub(super) bytes: Range<usize>,
    pub(super) name: String,
    pub(super) ty: String,
    pub(super) external: bool,
    pub(super) default: Option<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    /// A scalar or vector: 'f', 'i', 'u' or 'b', and its size.
    Vector(char, usize),
    /// Columns and rows.
    Matrix(usize, usize),
    Array(Box<Ty>),
    Named(String),
}
use Ty::{Array, Matrix, Named, Vector};
const FLOAT: Ty = Vector('f', 1);
const INT: Ty = Vector('i', 1);
const BOOL: Ty = Vector('b', 1);

impl Ty {
    fn parse(name: &str) -> Self {
        let size = |rest: &str| match rest {
            "2" => Some(2),
            "3" => Some(3),
            "4" => Some(4),
            _ => None,
        };
        match name {
            "float" | "number" => return FLOAT,
            "int" => return INT,
            "uint" => return Vector('u', 1),
            "bool" => return BOOL,
            _ => {}
        }
        for (prefix, base) in [("vec", 'f'), ("ivec", 'i'), ("uvec", 'u'), ("bvec", 'b')] {
            if let Some(n) = name.strip_prefix(prefix).and_then(size) {
                return Vector(base, n);
            }
        }
        if let Some(rest) = name.strip_prefix("mat") {
            let (columns, rows) = rest.split_once('x').unwrap_or((rest, rest));
            if let (Some(columns), Some(rows)) = (size(columns), size(rows)) {
                return Matrix(columns, rows);
            }
        }
        Named(name.to_owned())
    }

    fn float_based(&self) -> bool {
        matches!(self, Vector('f', _) | Matrix(..))
    }

    /// The float type a whole number becomes.
    fn widened(&self) -> Option<Self> {
        match self {
            Vector('i' | 'u', n) => Some(Vector('f', *n)),
            _ => None,
        }
    }
}

struct Signature {
    parameters: Vec<(Ty, bool)>,
    output: Ty,
}

struct Macro {
    parameters: Option<Vec<String>>,
    body: String,
    /// Offset of the body in the shader.
    start: usize,
}

type Edit = (Range<usize>, String);

/// GLSL 3 allows loops that end at run time, so an input can make one run
/// forever and reset the GPU. These loops stop here in a preview.
pub(super) const STEPS: &str =
    "highp int tuaProbe_steps = 0; bool tuaProbe_step() { return tuaProbe_steps++ < 20000; }\n";

struct Walk<'a> {
    source: &'a str,
    scopes: Vec<BTreeMap<String, Option<Ty>>>,
    functions: &'a BTreeMap<String, Vec<Signature>>,
    structs: &'a BTreeMap<String, Vec<(String, Ty)>>,
    macros: &'a BTreeMap<String, Macro>,
    /// Changes to macro bodies, from the first use that resolves them.
    bodies: BTreeMap<String, Vec<Edit>>,
    edits: Vec<Edit>,
    /// Limits for loops that may not end and checks of array indexes, for
    /// previews only.
    loops: Vec<Edit>,
    /// Remove the `f` of `1.0f`, which GLSL ES 1.00 rejects.
    suffixes: bool,
    output: Option<Ty>,
    expanding: BTreeSet<String>,
}

/// LÖVE's and GLSL's own variables.
fn supplied(name: &str) -> Option<Ty> {
    Some(match name {
        "VaryingTexCoord" | "VaryingColor" | "love_ScreenSize" | "gl_FragCoord"
        | "VertexPosition" | "VertexTexCoord" | "VertexColor" | "ConstantColor"
        | "love_PixelColor" | "gl_FragColor" | "gl_Position" | "love_Position" => Vector('f', 4),
        "love_PixelCoord" | "gl_PointCoord" => Vector('f', 2),
        "love_Canvases" => Array(Box::new(Vector('f', 4))),
        "TransformMatrix"
        | "ProjectionMatrix"
        | "TransformProjectionMatrix"
        | "ViewSpaceFromLocal"
        | "ClipSpaceFromView"
        | "ClipSpaceFromLocal" => Matrix(4, 4),
        "NormalMatrix" | "ViewNormalFromLocal" => Matrix(3, 3),
        "gl_VertexID" | "gl_InstanceID" | "love_VertexID" | "love_InstanceID" => INT,
        "gl_FrontFacing" => BOOL,
        "gl_FragDepth" | "gl_PointSize" => FLOAT,
        // A literal being tuned in the editor.
        _ if name.starts_with("tuaProbeK") => FLOAT,
        _ => return None,
    })
}

fn literal(text: &str) -> Ty {
    let hex = text.starts_with("0x") || text.starts_with("0X");
    if text.ends_with(['u', 'U']) {
        Vector('u', 1)
    } else if !hex && text.contains(['.', 'e', 'E', 'f', 'F']) {
        FLOAT
    } else {
        INT
    }
}

impl<'a> Walk<'a> {
    fn text(&self, node: Node<'_>) -> &'a str {
        &self.source[node.byte_range()]
    }

    fn children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .filter(|n| n.kind() != "comment")
            .collect()
    }

    fn field<'t>(node: Node<'t>, name: &str) -> Option<Node<'t>> {
        node.child_by_field_name(name)
    }

    /// Make `node` the float type `want` when it is a whole number.
    fn convert(&mut self, node: Node<'_>, have: &Option<Ty>, want: &Ty) {
        let Some(widened) = have.as_ref().and_then(Ty::widened) else {
            return;
        };
        if widened != *want {
            return;
        }
        let range = node.byte_range();
        let text = self.text(node);
        if node.kind() == "number_literal" && text.bytes().all(|b| b.is_ascii_digit()) {
            self.edits.push((range.end..range.end, ".0".into()));
            return;
        }
        let Vector(_, size) = widened else { return };
        let name = ["float", "vec2", "vec3", "vec4"][size - 1];
        self.edits
            .push((range.start..range.start, format!("{name}(")));
        self.edits.push((range.end..range.end, ")".into()));
    }

    /// Widen `node` to floats, whatever its size.
    fn widen(&mut self, node: Node<'_>, have: &mut Option<Ty>) {
        if let Some(wide) = have.as_ref().and_then(Ty::widened) {
            self.convert(node, have, &wide);
            *have = Some(wide);
        }
    }

    fn lookup(&mut self, name: &str) -> Option<Ty> {
        if self.macros.contains_key(name) {
            return self.expand(name, &[]);
        }
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return ty.clone();
            }
        }
        supplied(name)
    }

    /// The type of a macro where it is used. The body is adapted in place.
    fn expand(&mut self, name: &str, arguments: &[Option<Ty>]) -> Option<Ty> {
        let definition = self.macros.get(name)?;
        if !self.expanding.insert(name.to_owned()) {
            return None;
        }
        const OPEN: &str = "void f(){x=(";
        let wrapped = format!("{OPEN}{});}}", definition.body);
        let result = super::super::parse(&wrapped).ok().and_then(|tree| {
            let root = tree.root_node();
            if root.has_error() {
                return None;
            }
            let value = root
                .named_descendant_for_byte_range(
                    OPEN.len() - 1,
                    OPEN.len() - 1 + definition.body.len() + 2,
                )
                .filter(|n| n.kind() == "parenthesized_expression")?;
            let mut walk = Walk {
                source: &wrapped,
                scopes: self.scopes.clone(),
                functions: self.functions,
                structs: self.structs,
                macros: self.macros,
                bodies: BTreeMap::new(),
                edits: Vec::new(),
                loops: Vec::new(),
                suffixes: self.suffixes,
                output: None,
                expanding: self.expanding.clone(),
            };
            let parameters = definition.parameters.iter().flatten();
            walk.scopes.push(
                parameters
                    .zip(arguments.iter().cloned().chain(std::iter::repeat(None)))
                    .map(|(name, ty)| (name.clone(), ty))
                    .collect(),
            );
            let ty = walk.visit(value);
            let edits = walk
                .edits
                .into_iter()
                .map(|(range, text)| {
                    let shift = |at: usize| at + definition.start - OPEN.len();
                    (shift(range.start)..shift(range.end), text)
                })
                .collect::<Vec<_>>();
            for (name, edits) in walk.bodies {
                self.bodies.entry(name).or_insert(edits);
            }
            if ty.is_some() {
                self.bodies.entry(name.to_owned()).or_insert(edits);
            }
            ty
        });
        self.expanding.remove(name);
        result
    }

    fn declared(&self, node: Node<'_>) -> Option<Ty> {
        let specifier = if node.kind() == "type_specifier" {
            node
        } else {
            Self::children(node)
                .into_iter()
                .find(|n| n.kind() == "type_specifier")?
        };
        let name = self
            .text(specifier)
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .next()?;
        let base = Ty::parse(name);
        Some(
            if Self::children(specifier)
                .iter()
                .any(|n| n.kind() == "array_specifier")
            {
                Array(Box::new(base))
            } else {
                base
            },
        )
    }

    fn declare(&mut self, name: &str, ty: Option<Ty>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope
                .entry(name.to_owned())
                // Two preprocessor branches may declare it differently.
                .and_modify(|known| {
                    if *known != ty {
                        *known = None;
                    }
                })
                .or_insert(ty);
        }
    }

    fn declarators(&mut self, list: Node<'_>) {
        let mut base = None;
        for declarator in Self::children(list) {
            if declarator.kind() != "declarator" {
                continue;
            }
            let parts = Self::children(declarator);
            if let Some(ty) = parts.iter().find(|n| n.kind() == "type") {
                base = self.declared(*ty);
            }
            let array = parts.iter().any(|n| n.kind() == "array_specifier");
            let ty = base
                .clone()
                .map(|ty| if array { Array(Box::new(ty)) } else { ty });
            if let Some(value) = Self::field(declarator, "value") {
                let have = self.visit(value);
                if let Some(want) = &ty {
                    self.convert(value, &have, want);
                }
            }
            if let Some(name) = Self::field(declarator, "name") {
                self.declare(self.text(name), ty);
            }
        }
    }

    fn arguments<'t>(&mut self, call: Node<'t>) -> (Vec<Node<'t>>, Vec<Option<Ty>>) {
        let nodes = Self::field(call, "arguments")
            .map(Self::children)
            .unwrap_or_default();
        let types = nodes.iter().map(|&n| self.visit(n)).collect();
        (nodes, types)
    }

    fn call(&mut self, node: Node<'_>) -> Option<Ty> {
        let callee = Self::field(node, "function")?;
        if callee.kind() == "type_specifier" {
            let ty = self.declared(callee);
            let (nodes, types) = self.arguments(node);
            if let Some(Array(element)) = &ty {
                for (&n, have) in nodes.iter().zip(&types) {
                    self.convert(n, have, element);
                }
            }
            if let Some(Named(name)) = &ty {
                if let Some(fields) = self.structs.get(name) {
                    for ((&n, have), (_, want)) in nodes.iter().zip(&types).zip(fields) {
                        self.convert(n, have, want);
                    }
                }
            }
            return ty;
        }
        if callee.kind() == "field_expression" {
            self.visit(callee);
            return Some(INT); // array.length()
        }
        let name = self.text(callee);
        let (nodes, mut types) = self.arguments(node);
        if self.macros.contains_key(name) {
            return self.expand(name, &types);
        }
        // A preview records this value where the shader computes it.
        if name == "tuaProbe_at" {
            return types.pop().flatten();
        }
        if let Some(fields) = self.structs.get(name) {
            for ((&n, have), (_, want)) in nodes.iter().zip(&types).zip(fields) {
                self.convert(n, have, want);
            }
            return Some(Named(name.to_owned()));
        }
        let functions = self.functions;
        if let Some(overloads) = functions.get(name) {
            let fits = |s: &&Signature, exact: bool| {
                s.parameters.len() == types.len()
                    && s.parameters.iter().zip(&types).all(|((want, out), have)| {
                        have.as_ref().is_none_or(|have| {
                            have == want || !exact && !out && have.widened().as_ref() == Some(want)
                        })
                    })
            };
            let mut found: Vec<_> = overloads.iter().filter(|s| fits(s, true)).collect();
            if found.is_empty() {
                found = overloads.iter().filter(|s| fits(s, false)).collect();
            }
            let chosen = *found.first()?;
            if found.iter().any(|s| s.output != chosen.output) {
                return None;
            }
            if found.len() == 1 {
                for ((&n, have), (want, _)) in nodes.iter().zip(&types).zip(&chosen.parameters) {
                    self.convert(n, have, want);
                }
            }
            return Some(chosen.output.clone());
        }
        let first = types.first().cloned().flatten();
        let whole = |t: &Option<Ty>| matches!(t, Some(Vector('i' | 'u', _)));
        match name {
            "Texel" | "texture" | "texture2D" | "texture3D" | "textureCube" | "texture2DLod"
            | "textureCubeLod" | "textureLod" | "texture2DProj" | "textureProj" | "textureGrad"
            | "textureOffset" | "VideoTexel" => {
                let until = if name == "textureOffset" {
                    2
                } else {
                    nodes.len()
                };
                for i in 0..until.min(nodes.len()) {
                    self.widen(nodes[i], &mut types[i]);
                }
                Some(Vector('f', 4))
            }
            "texelFetch" => Some(Vector('f', 4)),
            "textureSize" => match first? {
                Named(sampler) => Some(Vector(
                    'i',
                    if sampler.contains("3D")
                        || sampler.contains("Array")
                        || sampler == "VolumeImage"
                    {
                        3
                    } else {
                        2
                    },
                )),
                _ => None,
            },
            "abs" | "sign" | "min" | "max" | "clamp" if types.iter().all(whole) => first,
            "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh"
            | "asinh" | "acosh" | "atanh" | "radians" | "degrees" | "pow" | "exp" | "log"
            | "exp2" | "log2" | "sqrt" | "inversesqrt" | "abs" | "sign" | "floor" | "trunc"
            | "round" | "roundEven" | "ceil" | "fract" | "mod" | "min" | "max" | "clamp"
            | "mix" | "step" | "smoothstep" | "normalize" | "faceforward" | "reflect"
            | "refract" | "dFdx" | "dFdy" | "fwidth" | "cross" | "length" | "distance" | "dot" => {
                for i in 0..nodes.len() {
                    self.widen(nodes[i], &mut types[i]);
                }
                if matches!(name, "length" | "distance" | "dot") {
                    return Some(FLOAT);
                }
                if types.iter().any(Option::is_none) && matches!(first, None | Some(FLOAT)) {
                    return None;
                }
                types
                    .into_iter()
                    .flatten()
                    .filter(|t| matches!(t, Vector('f', _)))
                    .max_by_key(|t| if let Vector(_, n) = t { *n } else { 0 })
            }
            "lessThan" | "lessThanEqual" | "greaterThan" | "greaterThanEqual" | "equal"
            | "notEqual" => {
                if types.iter().flatten().any(Ty::float_based) {
                    for i in 0..nodes.len() {
                        self.widen(nodes[i], &mut types[i]);
                    }
                }
                match types.into_iter().flatten().next()? {
                    Vector(_, n) => Some(Vector('b', n)),
                    _ => None,
                }
            }
            "any" | "all" => Some(BOOL),
            "isnan" | "isinf" => match first? {
                Vector(_, n) => Some(Vector('b', n)),
                _ => None,
            },
            "not" | "inverse" | "matrixCompMult" => first,
            "transpose" => match first? {
                Matrix(columns, rows) => Some(Matrix(rows, columns)),
                _ => None,
            },
            "determinant" => Some(FLOAT),
            _ => None,
        }
    }

    fn binary(&mut self, node: Node<'_>) -> Option<Ty> {
        let (left, right) = (Self::field(node, "left")?, Self::field(node, "right")?);
        let operator = Self::field(node, "operator")
            .map(|n| self.text(n))
            .unwrap_or_default();
        let (mut a, mut b) = (self.visit(left), self.visit(right));
        if matches!(operator, "&&" | "||" | "^^") {
            return Some(BOOL);
        }
        if matches!(
            operator,
            "+" | "-" | "*" | "/" | "<" | ">" | "<=" | ">=" | "==" | "!="
        ) {
            if a.as_ref().is_some_and(Ty::float_based) {
                self.widen(right, &mut b);
            } else if b.as_ref().is_some_and(Ty::float_based) {
                self.widen(left, &mut a);
            }
        }
        match operator {
            "<" | ">" | "<=" | ">=" | "==" | "!=" => Some(BOOL),
            "+" | "-" | "*" | "/" => Some(match (a?, b?) {
                (Matrix(_, rows), Vector('f', n)) if n > 1 && operator == "*" => Vector('f', rows),
                (Vector('f', n), Matrix(columns, _)) if n > 1 && operator == "*" => {
                    Vector('f', columns)
                }
                (Matrix(_, rows), Matrix(columns, _)) if operator == "*" => Matrix(columns, rows),
                (Vector(base, 1), other @ Vector(..)) if other != Vector(base, 1) => other,
                (Vector('f', 1), other @ Matrix(..)) => other,
                (a, _) => a,
            }),
            _ => a,
        }
    }

    /// Adapt everything inside `node` and return its type when it is known.
    fn visit(&mut self, node: Node<'_>) -> Option<Ty> {
        match node.kind() {
            "number_literal" => {
                let text = self.text(node);
                let ty = literal(text);
                if self.suffixes && ty == FLOAT && text.ends_with(['f', 'F']) {
                    let end = node.end_byte();
                    self.edits.push((end - 1..end, String::new()));
                }
                Some(ty)
            }
            "true" | "false" | "bool_literal" => Some(BOOL),
            "identifier" => self.lookup(self.text(node)),
            "parenthesized_expression" => {
                let inner = *Self::children(node).first()?;
                self.visit(inner)
            }
            "comma_expression" => {
                self.visit(Self::field(node, "left")?);
                self.visit(Self::field(node, "right")?)
            }
            "unary_expression" | "update_expression" => self.visit(Self::field(node, "argument")?),
            "binary_expression" => self.binary(node),
            "assignment_expression" => {
                let (left, right) = (Self::field(node, "left")?, Self::field(node, "right")?);
                let want = self.visit(left);
                let mut have = self.visit(right);
                match &want {
                    Some(Vector('f', n)) if have == Some(Vector('i', *n)) => {
                        self.convert(right, &have, &Vector('f', *n));
                    }
                    // `v *= 2` scales a vector or a matrix.
                    Some(want) if want.float_based() && self.compound(node) => {
                        self.widen(right, &mut have);
                    }
                    _ => {}
                }
                want
            }
            "conditional_expression" => {
                self.visit(Self::field(node, "condition")?);
                let (yes, no) = (
                    Self::field(node, "consequence")?,
                    Self::field(node, "alternative")?,
                );
                let (mut a, mut b) = (self.visit(yes), self.visit(no));
                if a.as_ref().is_some_and(Ty::float_based) {
                    self.widen(no, &mut b);
                } else if b.as_ref().is_some_and(Ty::float_based) {
                    self.widen(yes, &mut a);
                }
                a.or(b)
            }
            "field_expression" => {
                let of = self.visit(Self::field(node, "argument")?)?;
                let field = self.text(Self::field(node, "field")?);
                match of {
                    Vector(base, _) if field.len() <= 4 => Some(Vector(base, field.len())),
                    Named(name) => self
                        .structs
                        .get(&name)?
                        .iter()
                        .find(|(name, _)| name == field)
                        .map(|(_, ty)| ty.clone()),
                    _ => None,
                }
            }
            "subscript_expression" => {
                let of = self.visit(Self::field(node, "argument")?);
                if let Some(index) = Self::field(node, "index") {
                    let ty = self.visit(index);
                    self.watch(node, index, &of, &ty);
                }
                match of? {
                    Array(element) => Some(*element),
                    Vector(base, _) => Some(Vector(base, 1)),
                    Matrix(_, rows) => Some(Vector('f', rows)),
                    Named(_) => None,
                }
            }
            "function_call" => self.call(node),
            "return_statement" => {
                let value = *Self::children(node).first()?;
                let have = self.visit(value);
                if let Some(want) = self.output.clone() {
                    self.convert(value, &have, &want);
                }
                None
            }
            "declarator_list" => {
                self.declarators(node);
                None
            }
            "function_definition" => {
                let declarator = Self::children(node)
                    .into_iter()
                    .find(|n| n.kind() == "function_declarator")?;
                self.output = Self::field(declarator, "return_type").and_then(|t| self.declared(t));
                self.scopes.push(BTreeMap::new());
                if let Some(parameters) = Self::field(declarator, "parameters") {
                    for (name, ty, _) in self.parameters(parameters) {
                        self.declare(name, Some(ty));
                    }
                }
                for child in Self::children(node) {
                    if child.kind() == "compound_statement" {
                        self.visit(child);
                    }
                }
                self.scopes.pop();
                None
            }
            // Macro bodies are adapted where they are used.
            "preproc_def"
            | "preproc_function_def"
            | "function_declarator"
            | "struct_specifier"
            | "type"
            | "type_specifier"
            | "array_specifier" => None,
            kind => {
                let scoped = matches!(kind, "compound_statement" | "for_statement");
                if scoped {
                    self.scopes.push(BTreeMap::new());
                }
                for child in Self::children(node) {
                    self.visit(child);
                }
                if scoped {
                    self.scopes.pop();
                }
                if matches!(kind, "for_statement" | "while_statement" | "do_statement") {
                    self.limit(node);
                }
                None
            }
        }
    }

    /// Notice an index outside its array, which reads or writes something
    /// different on each graphics card. Outputs, samplers and constants need a
    /// constant index, so they stay as written.
    fn watch(&mut self, node: Node<'_>, index: Node<'_>, of: &Option<Ty>, ty: &Option<Ty>) {
        let Some(Array(element)) = of else { return };
        let data = match element.as_ref() {
            Named(name) => self.structs.contains_key(name),
            _ => true,
        };
        let array = Self::field(node, "argument")
            .filter(|n| n.kind() == "identifier")
            .map(|n| self.text(n))
            .filter(|name| *name != "love_Canvases" && !self.macros.contains_key(*name));
        let mut current = node;
        let constant = loop {
            match current.parent() {
                Some(p) if matches!(p.kind(), "declaration" | "local_declaration") => {
                    break self.text(p).starts_with("const");
                }
                Some(p) => current = p,
                None => break false,
            }
        };
        let (Some(array), INT) = (array, ty.clone().unwrap_or(BOOL)) else {
            return;
        };
        if !data || constant || !mentions_name(index) {
            return;
        }
        let line = node.start_position().row + 1;
        let (start, end) = (index.start_byte(), index.end_byte());
        self.loops.push((start..start, "tuaProbe_index(".into()));
        self.loops
            .push((end..end, format!(", {array}.length(), {line})")));
    }

    /// End a loop after `STEPS` unless it plainly counts to a number.
    fn limit(&mut self, node: Node<'_>) {
        match Self::field(node, "condition") {
            Some(condition) if !self.counts(node, condition) => {
                let at = condition.start_byte();
                self.loops.push((at..at, "(".into()));
                let at = condition.end_byte();
                self.loops.push((at..at, ") && tuaProbe_step()".into()));
            }
            None if node.kind() == "for_statement" => {
                if let Some(first) = self.text(node).find(';') {
                    let at = node.start_byte() + first + 1;
                    self.loops.push((at..at, "tuaProbe_step()".into()));
                }
            }
            _ => {}
        }
    }

    /// `for (int i = 0; i < 8; i++)`, whose body leaves `i` alone.
    fn counts(&self, node: Node<'_>, condition: Node<'_>) -> bool {
        let number = |n: Node<'_>| {
            let text = self.text(n);
            let text = self.macros.get(text).map_or(text, |m| m.body.trim());
            text.trim_end_matches(['f', 'F']).parse::<f64>().ok()
        };
        let (Some(index), Some(end), Some(update), Some(body)) = (
            Self::field(condition, "left").filter(|n| n.kind() == "identifier"),
            Self::field(condition, "right"),
            Self::field(node, "update"),
            Self::field(node, "body"),
        ) else {
            return false;
        };
        let index = self.text(index);
        let changes = |n: Node<'_>| {
            let target = match n.kind() {
                "assignment_expression" => Self::field(n, "left"),
                "update_expression" => Self::field(n, "argument"),
                // A function can write through `out` and `inout`.
                "argument_list" => {
                    return Self::children(n).iter().any(|&n| self.text(n) == index)
                        && Self::field(n.parent().unwrap_or(n), "function")
                            .is_some_and(|f| self.functions.contains_key(self.text(f)));
                }
                _ => None,
            };
            target.is_some_and(|n| self.text(n) == index)
        };
        let steps = changes(update)
            && match update.kind() {
                "assignment_expression" => {
                    self.compound(update)
                        && Self::field(update, "right")
                            .and_then(number)
                            .is_some_and(|by| by != 0.0)
                }
                _ => true,
            };
        let mut stack = vec![body];
        while let Some(n) = stack.pop() {
            if changes(n) {
                return false;
            }
            stack.extend(Self::children(n));
        }
        node.kind() == "for_statement" && steps && number(end).is_some()
    }

    fn compound(&self, assignment: Node<'_>) -> bool {
        Self::field(assignment, "operator").is_some_and(|n| self.text(n).len() > 1)
    }

    /// Name, type and whether a call writes to it.
    fn parameters(&self, list: Node<'_>) -> Vec<(&'a str, Ty, bool)> {
        Self::children(list)
            .into_iter()
            .filter(|n| n.kind() == "parameter_declaration")
            .filter_map(|n| {
                let ty = self.declared(n)?;
                let array = Self::children(n)
                    .iter()
                    .any(|n| n.kind() == "array_specifier");
                let out = self
                    .text(n)
                    .split_whitespace()
                    .any(|word| matches!(word, "out" | "inout"));
                Some((
                    Self::field(n, "name").map_or("", |n| self.text(n)),
                    if array { Array(Box::new(ty)) } else { ty },
                    out,
                ))
            })
            .collect()
    }
}

fn mentions_name(node: Node<'_>) -> bool {
    node.kind() == "identifier" || Walk::children(node).into_iter().any(mentions_name)
}

/// Every node of a kind, outside function bodies.
fn declarations<'t>(root: Node<'t>, kinds: &[&str]) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if kinds.contains(&node.kind()) {
            found.push(node);
            continue;
        }
        if node.kind() == "function_definition" {
            continue;
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    found.sort_by_key(Node::start_byte);
    found
}

/// A default made of numbers: `2.0`, `-1`, `true` or `vec2(0.5, 1.0)`.
fn constant(source: &str, node: Node<'_>, size: usize) -> Option<Vec<f32>> {
    let text = &source[node.byte_range()];
    let children = Walk::children(node);
    let values = match node.kind() {
        "number_literal" => vec![text.trim_end_matches(['f', 'F', 'u', 'U']).parse().ok()?],
        "true" | "false" | "bool_literal" => vec![f32::from(text == "true")],
        "parenthesized_expression" => constant(source, *children.first()?, size)?,
        "unary_expression" if text.starts_with('-') => {
            let value = constant(source, *children.last()?, size)?;
            value.into_iter().map(|v| -v).collect()
        }
        "function_call" if matches!(Ty::parse(text.split('(').next()?.trim()), Vector(..)) => {
            let mut values = Vec::new();
            for argument in Walk::children(node.child_by_field_name("arguments")?) {
                values.extend(constant(source, argument, 1)?);
            }
            values
        }
        _ => return None,
    };
    match values.len() {
        1 => Some(vec![values[0]; size]),
        n if n == size => Some(values),
        _ => None,
    }
}

/// Externs and uniforms with their defaults, in source order.
pub(super) fn declared(source: &str) -> Vec<Declared> {
    let Ok(tree) = super::super::parse(source) else {
        return Vec::new();
    };
    uniforms(source, tree.root_node())
        .into_iter()
        .map(|(declared, _)| declared)
        .collect()
}

/// Each uniform and the bytes of its default, from `=` to the value's end.
fn uniforms(source: &str, root: Node<'_>) -> Vec<(Declared, Option<Range<usize>>)> {
    let mut found = Vec::new();
    for declaration in declarations(root, &["declaration"]) {
        let text = &source[declaration.byte_range()];
        let external = text.starts_with("extern");
        if !external && !text.starts_with("uniform") {
            continue;
        }
        for list in Walk::children(declaration) {
            let mut base = String::new();
            for declarator in Walk::children(list) {
                let parts = Walk::children(declarator);
                if let Some(ty) = parts.iter().find(|n| n.kind() == "type") {
                    base = Walk::children(*ty)
                        .into_iter()
                        .find(|n| n.kind() == "type_specifier")
                        .map(|n| source[n.byte_range()].to_owned())
                        .unwrap_or_default();
                }
                let Some(name) = declarator.child_by_field_name("name") else {
                    continue;
                };
                let array = parts.iter().find(|n| n.kind() == "array_specifier");
                let ty = match array {
                    Some(array) => format!("{base}{}", &source[array.byte_range()]),
                    None => base.clone(),
                };
                let value = declarator.child_by_field_name("value");
                let default = value.and_then(|value| match Ty::parse(&ty) {
                    Vector(_, size) => constant(source, value, size),
                    _ => None,
                });
                let equals = value.and_then(|value| {
                    source[name.end_byte()..value.start_byte()]
                        .find('=')
                        .map(|at| name.end_byte() + at..value.end_byte())
                });
                found.push((
                    Declared {
                        bytes: declaration.byte_range(),
                        name: source[name.byte_range()].to_owned(),
                        ty,
                        external,
                        default,
                    },
                    equals,
                ));
            }
        }
    }
    found
}

/// The same shader for GLSL ES 3.00, or nothing when it cannot be parsed.
pub(super) fn adapt(source: &str) -> Option<String> {
    let started = start_globals(source);
    let source = started.as_deref().unwrap_or(source);
    let tree = super::super::parse(source).ok()?;
    let root = tree.root_node();
    let (mut edits, loops) = conversions(source, root, false);
    for (uniform, equals) in uniforms(source, root) {
        if let (Some(_), Some(range)) = (uniform.default, equals) {
            edits.retain(|(at, _)| at.start < range.start || at.end > range.end);
            edits.push((range, String::new()));
        }
    }
    edits.extend(loops);
    Some(apply(source, edits))
}

/// `source` with a limit on every loop that may not end and a check of array
/// indexes. Nothing when it needs neither.
pub(super) fn limited(source: &str) -> Option<String> {
    let tree = super::super::parse(source).ok()?;
    let (_, loops) = conversions(source, tree.root_node(), false);
    (!loops.is_empty()).then(|| apply(source, loops))
}

/// The author's shader with the conversions desktop GLSL makes by itself
/// written out, as mobile and web need them. Nothing when it needs none.
pub(in crate::shader_graph) fn portable(source: &str) -> Option<String> {
    let tree = super::super::parse(source).ok()?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    // GLSL ES 3.00 accepts `1.0f`.
    let modern = source.trim_start().starts_with("#pragma language glsl3");
    let (edits, _) = conversions(source, root, !modern);
    (!edits.is_empty()).then(|| apply(source, edits))
}

/// Desktop GLSL starts globals from uniforms and other globals. GLSL ES needs
/// constants, so entry functions set these first. The declarations keep their
/// lines; the new function follows the shader, inside the same conditions.
fn start_globals(source: &str) -> Option<String> {
    let tree = super::super::parse(source).ok()?;
    let root = tree.root_node();
    let macros = definitions(source, root);
    let known = constants(source, root);
    let mut edits: Vec<Edit> = Vec::new();
    let mut starts = Vec::new();
    for declaration in declarations(root, &["declaration"]) {
        for list in Walk::children(declaration) {
            let declarators = Walk::children(list);
            let Some(ty) = declarators
                .first()
                .and_then(|n| Walk::children(*n).into_iter().find(|n| n.kind() == "type"))
            else {
                continue;
            };
            // Constants, uniforms and varyings start as they are.
            let stored = source[ty.byte_range()]
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .any(|word| {
                    matches!(
                        word,
                        "const" | "uniform" | "extern" | "varying" | "attribute" | "in" | "out"
                    )
                });
            if stored {
                continue;
            }
            for declarator in declarators {
                let (Some(name), Some(value)) = (
                    declarator.child_by_field_name("name"),
                    declarator.child_by_field_name("value"),
                ) else {
                    continue;
                };
                // An array without a size takes it from its value.
                let unsized_array = source[name.end_byte()..value.start_byte()]
                    .split_whitespace()
                    .collect::<String>()
                    .contains("[]");
                if unsized_array || fixed(source, value, &known, &macros) {
                    continue;
                }
                let equals = source[..value.start_byte()].rfind('=')?;
                edits.push((equals..value.end_byte(), String::new()));
                let value = source[value.byte_range()].replace(['\r', '\n'], " ");
                starts.push((
                    declaration.start_byte(),
                    format!("{} = {value};", &source[name.byte_range()]),
                ));
            }
        }
    }
    if starts.is_empty() || starts.iter().any(|(_, start)| start.contains("//")) {
        return None;
    }
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        let directive = line.trim_start();
        if let Some(word) = directive.strip_prefix('#') {
            let word = word.trim_start();
            if ["if", "el", "endif"].iter().any(|w| word.starts_with(w)) {
                starts.push((at, directive.trim_end().to_owned()));
            }
        }
        at += line.len();
    }
    starts.sort_by_key(|(at, _)| *at);
    for function in declarations(root, &["function_definition"]) {
        let children = Walk::children(function);
        let entry = children
            .iter()
            .filter_map(|n| n.child_by_field_name("name"))
            .any(|n| matches!(&source[n.byte_range()], "effect" | "position"));
        if let Some(body) = children
            .iter()
            .find(|n| entry && n.kind() == "compound_statement")
        {
            let at = body.start_byte() + 1;
            edits.push((at..at, " tuaProbe_start();".into()));
        }
    }
    let lines: Vec<_> = starts.into_iter().map(|(_, line)| line).collect();
    Some(format!(
        "{}\nvoid tuaProbe_start() {{\n{}\n}}\n",
        apply(source, edits),
        lines.join("\n")
    ))
}

/// The shader's own macros, from their first definitions.
fn definitions(source: &str, root: Node<'_>) -> BTreeMap<String, Macro> {
    let mut macros = BTreeMap::new();
    for node in declarations(root, &["preproc_def", "preproc_function_def"]) {
        let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            continue;
        };
        let body = &source[value.byte_range()];
        let body = body.split("//").next().unwrap_or_default().trim_end();
        macros
            .entry(source[name.byte_range()].to_owned())
            .or_insert(Macro {
                parameters: node.child_by_field_name("parameters").map(|list| {
                    Walk::children(list)
                        .into_iter()
                        .map(|n| source[n.byte_range()].to_owned())
                        .collect()
                }),
                body: body.to_owned(),
                start: value.start_byte(),
            });
    }
    macros
}

/// Names with the same value everywhere: `const` globals and structs. Calls to
/// the shader's own functions are never constant.
fn constants(source: &str, root: Node<'_>) -> BTreeMap<String, bool> {
    let mut known = BTreeMap::new();
    for declaration in declarations(root, &["declaration"]) {
        let constant = source[declaration.byte_range()].starts_with("const");
        for list in Walk::children(declaration) {
            for declarator in Walk::children(list) {
                if let Some(name) = declarator.child_by_field_name("name") {
                    known.insert(source[name.byte_range()].to_owned(), constant);
                }
            }
        }
    }
    for (kinds, constant) in [
        (&["struct_specifier", "struct_definition"][..], true),
        (&["function_declarator"][..], false),
    ] {
        for node in declarations(root, kinds) {
            if let Some(name) = node.child_by_field_name("name") {
                known.insert(source[name.byte_range()].to_owned(), constant);
            }
        }
    }
    for function in declarations(root, &["function_definition"]) {
        for name in Walk::children(function)
            .iter()
            .filter_map(|n| n.child_by_field_name("name"))
        {
            known.insert(source[name.byte_range()].to_owned(), false);
        }
    }
    known
}

/// Whether GLSL ES accepts `value` as a global's initial value.
fn fixed(
    source: &str,
    value: Node<'_>,
    known: &BTreeMap<String, bool>,
    macros: &BTreeMap<String, Macro>,
) -> bool {
    let mut stack = vec![(value, false)];
    while let Some((node, call)) = stack.pop() {
        if node.kind() == "identifier"
            && !fixed_name(&source[node.byte_range()], call, known, macros, 0)
        {
            return false;
        }
        let function = node.child_by_field_name("function");
        stack.extend(
            Walk::children(node)
                .into_iter()
                .map(|n| (n, Some(n) == function)),
        );
    }
    true
}

/// A name is constant when the shader says so, and a built-in function is when
/// its arguments are. Every word of a macro must be constant.
fn fixed_name(
    name: &str,
    call: bool,
    known: &BTreeMap<String, bool>,
    macros: &BTreeMap<String, Macro>,
    depth: usize,
) -> bool {
    let Some(definition) = macros.get(name).filter(|_| depth < 8) else {
        return known.get(name).copied().unwrap_or(call);
    };
    definition
        .body
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
        .all(|word| {
            let parameters = definition.parameters.iter().flatten();
            let call = definition.body.contains(&format!("{word}("));
            parameters.into_iter().any(|p| p == word)
                || fixed_name(word, call, known, macros, depth + 1)
        })
}

/// Conversions to floats, and limits for loops that may not end.
fn conversions(source: &str, root: Node<'_>, suffixes: bool) -> (Vec<Edit>, Vec<Edit>) {
    let macros = definitions(source, root);
    let (mut functions, mut structs) = (BTreeMap::new(), BTreeMap::new());
    let reader = Walk {
        source,
        scopes: Vec::new(),
        functions: &BTreeMap::new(),
        structs: &BTreeMap::new(),
        macros: &BTreeMap::new(),
        bodies: BTreeMap::new(),
        edits: Vec::new(),
        loops: Vec::new(),
        suffixes,
        output: None,
        expanding: BTreeSet::new(),
    };
    for node in declarations(root, &["function_definition"]) {
        let Some(declarator) = Walk::children(node)
            .into_iter()
            .find(|n| n.kind() == "function_declarator")
        else {
            continue;
        };
        let (Some(name), Some(output)) = (
            declarator.child_by_field_name("name"),
            declarator
                .child_by_field_name("return_type")
                .and_then(|t| reader.declared(t)),
        ) else {
            continue;
        };
        functions
            .entry(source[name.byte_range()].to_owned())
            .or_insert_with(Vec::new)
            .push(Signature {
                parameters: declarator
                    .child_by_field_name("parameters")
                    .map(|list| {
                        let list = reader.parameters(list);
                        list.into_iter().map(|(_, ty, out)| (ty, out)).collect()
                    })
                    .unwrap_or_default(),
                output,
            });
    }
    for node in declarations(root, &["struct_specifier", "struct_definition"]) {
        let Some(name) = node.child_by_field_name("name") else {
            continue;
        };
        let mut fields = Vec::new();
        let mut stack = Walk::children(node);
        stack.reverse();
        while let Some(part) = stack.pop() {
            if part.kind() != "field_declaration" {
                let mut inner = Walk::children(part);
                inner.reverse();
                stack.extend(inner);
                continue;
            }
            let text = &source[part.byte_range()];
            let words: Vec<_> = text
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .filter(|w| !w.is_empty() && !matches!(*w, "highp" | "mediump" | "lowp"))
                .collect();
            if let [ty, names @ ..] = words.as_slice() {
                for name in names {
                    fields.push((
                        (*name).to_owned(),
                        if text.contains('[') {
                            Array(Box::new(Ty::parse(ty)))
                        } else {
                            Ty::parse(ty)
                        },
                    ));
                }
            }
        }
        structs.insert(source[name.byte_range()].to_owned(), fields);
    }

    let mut walk = Walk {
        functions: &functions,
        structs: &structs,
        macros: &macros,
        scopes: vec![BTreeMap::new()],
        ..reader
    };
    walk.visit(root);
    let mut edits = walk.edits;
    edits.extend(walk.bodies.into_values().flatten());
    (edits, walk.loops)
}

/// Apply insertions and removals. Conversions are found from the inside out,
/// so of two that open together the later one goes first, and of two that
/// close together the earlier one does.
fn apply(source: &str, edits: Vec<Edit>) -> String {
    let mut out = source.to_owned();
    let mut ordered: Vec<(usize, Edit)> = edits.into_iter().enumerate().collect();
    ordered.sort_by(|(i, (a, x)), (j, (b, y))| {
        let opens = |text: &str| text.ends_with('(');
        a.start.cmp(&b.start).then_with(|| {
            opens(x)
                .cmp(&opens(y))
                .then(if opens(x) { j.cmp(i) } else { i.cmp(j) })
        })
    });
    for (_, (range, text)) in ordered.into_iter().rev() {
        out.replace_range(range, &text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(before: &str, after: &str) {
        assert_eq!(adapt(before).unwrap(), after);
        assert_eq!(before.lines().count(), after.lines().count());
    }

    #[test]
    fn whole_numbers_become_floats_only_where_glsl_converts_them() {
        check(
            "float f(float x, int n) { for (int i = 0; i < 4; i++) { x += i * 2; } return x > 1 ? 1 : -x * n; }",
            "float f(float x, int n) { for (int i = 0; i < 4; i++) { x += float(i * 2); } return x > 1.0 ? 1.0 : -x * float(n); }",
        );
        // Integer division happens before the conversion, as on desktop.
        check(
            "void f(vec2 p) { float a = 1 / 2, b = 3; p.xy *= 2; a = f2(1); p = vec2(1, 2) * 2 - 1; }",
            "void f(vec2 p) { float a = float(1 / 2), b = 3.0; p.xy *= 2.0; a = f2(1); p = vec2(1, 2) * 2.0 - 1.0; }",
        );
        check(
            "void f(vec3 c) { c = max(c, 0) + mix(c, c, 1); int n = max(1, 2); float g = pow(2, 3) + c[0] * 2; }",
            "void f(vec3 c) { c = max(c, 0.0) + mix(c, c, 1.0); int n = max(1, 2); float g = pow(2.0, 3.0) + c[0] * 2.0; }",
        );
    }

    #[test]
    fn texture_sizes_are_whole_numbers() {
        check(
            "extern Image map;\nextern ArrayImage all;\nvoid f() { vec2 px = vec2(1) / textureSize(map, 0); vec3 s = 1 / textureSize(all, 0) * 2.0; }",
            "extern Image map;\nextern ArrayImage all;\nvoid f() { vec2 px = vec2(1) / vec2(textureSize(map, 0)); vec3 s = vec3(1 / textureSize(all, 0)) * 2.0; }",
        );
    }

    #[test]
    fn loops_that_may_not_end_have_a_limit() {
        check(
            "#define N 8\nvoid f(float d) { for (int i = 0; i < N; i++) {} for (float i = 0; i < d; i++) {} for (;;) { break; } while (d > 1) d -= 1; }",
            "#define N 8\nvoid f(float d) { for (int i = 0; i < N; i++) {} for (float i = 0.0; (i < d) && tuaProbe_step(); i++) {} for (;tuaProbe_step();) { break; } while ((d > 1.0) && tuaProbe_step()) d -= 1.0; }",
        );
    }

    #[test]
    fn calls_convert_to_the_overload_they_match() {
        check(
            "float g(float a, inout float b) { return a; }\nint h(int a) { return a; }\nfloat h(float a) { return a; }\nvoid f(float x) { g(1, x); x = h(2) + h(2.0); }",
            "float g(float a, inout float b) { return a; }\nint h(int a) { return a; }\nfloat h(float a) { return a; }\nvoid f(float x) { g(1.0, x); x = float(h(2)) + h(2.0); }",
        );
        check(
            "struct Ray { vec3 at; float far; };\nconst float K[2] = float[2](1, 2);\nvoid f() { Ray r = Ray(vec3(0), 5); r.far = 2 * K[1]; }",
            "struct Ray { vec3 at; float far; };\nconst float K[2] = float[2](1.0, 2.0);\nvoid f() { Ray r = Ray(vec3(0), 5.0); r.far = 2.0 * K[1]; }",
        );
    }

    #[test]
    fn macros_are_converted_where_they_are_used() {
        check(
            "#define STEPS 4\n#define TAU (2 * 3.14) // turn\n#define SAT(v) clamp(v, 0, 1)\nvoid f(float x) { for (int i = 0; i < STEPS; i++) x = SAT(x / STEPS) * TAU; }",
            "#define STEPS 4\n#define TAU (2.0 * 3.14) // turn\n#define SAT(v) clamp(v, 0.0, 1.0)\nvoid f(float x) { for (int i = 0; i < STEPS; i++) x = SAT(x / float(STEPS)) * TAU; }",
        );
    }

    #[test]
    fn defaults_leave_the_declaration_and_are_reported() {
        let source = "extern number a = 2;\nuniform highp vec2 b = vec2(-1.0, 3.0f), c;\nextern vec3 d = vec3(0.5);\nextern float e = sqrt(2.0);\nuniform vec2 off[3];";
        check(
            source,
            "extern number a ;\nuniform highp vec2 b , c;\nextern vec3 d ;\nextern float e = sqrt(2.0);\nuniform vec2 off[3];",
        );
        let found: Vec<_> = declared(source)
            .into_iter()
            .map(|d| (d.name, d.ty, d.external, d.default))
            .collect();
        let row = |name: &str, ty: &str, external, default: Option<&[f32]>| {
            (
                name.to_owned(),
                ty.to_owned(),
                external,
                default.map(<[f32]>::to_vec),
            )
        };
        assert_eq!(
            found,
            [
                row("a", "number", true, Some(&[2.0])),
                row("b", "vec2", false, Some(&[-1.0, 3.0])),
                row("c", "vec2", false, None),
                row("d", "vec3", true, Some(&[0.5; 3])),
                row("e", "float", true, None),
                row("off", "vec2[3]", false, None),
            ]
        );
    }

    #[test]
    fn loops_whose_steps_are_unknown_have_a_limit() {
        // A zero step, a body that moves the index, and an out argument.
        for (source, limited_loop) in [
            (
                "void f(float d) { for (float i = 0.0; i < 1.0; i += d) {} }",
                true,
            ),
            ("void f() { for (int i = 0; i < 9; i++) { i = 0; } }", true),
            (
                "void g(inout int n) { n--; }\nvoid f() { for (int i = 0; i < 9; i++) g(i); }",
                true,
            ),
            ("void f() { for (int i = 0; i < 9; i += 0) {} }", true),
            ("void f() { do {} while (true); }", true),
            (
                "void f() { for (float i = 0.0; i < 1.0f; i += 0.5) { float j = i; } }",
                false,
            ),
        ] {
            assert_eq!(limited(source).is_some(), limited_loop, "{source}");
        }
    }

    #[test]
    fn array_indexes_are_checked_against_their_length() {
        check(
            "#define N 1\nextern float all[4];\nvoid f(int i) {\n  const float K[2] = float[2](1.0, 2.0);\n  float a = all[i] + all[2] + K[i + 1];\n  const float b = K[N];\n  love_Canvases[N] = vec4(a);\n}",
            "#define N 1\nextern float all[4];\nvoid f(int i) {\n  const float K[2] = float[2](1.0, 2.0);\n  float a = all[tuaProbe_index(i, all.length(), 5)] + all[2] + K[tuaProbe_index(i + 1, K.length(), 5)];\n  const float b = K[N];\n  love_Canvases[N] = vec4(a);\n}",
        );
    }

    #[test]
    fn globals_start_where_entry_functions_begin() {
        check_start(
            "extern vec2 size;\nvec2 px = 1 / size, zero = vec2(0.0);\n#ifdef WIDE\nfloat w = px.x * 2;\n#endif\nconst float K = 1.0;\nvec4 effect(vec4 c, Image t, vec2 u, vec2 s) { return vec4(px, zero); }\n",
            "extern vec2 size;\nvec2 px , zero = vec2(0.0);\n#ifdef WIDE\nfloat w ;\n#endif\nconst float K = 1.0;\nvec4 effect(vec4 c, Image t, vec2 u, vec2 s) { tuaProbe_start(); return vec4(px, zero); }\n\nvoid tuaProbe_start() {\npx = 1.0 / size;\n#ifdef WIDE\nw = px.x * 2.0;\n#endif\n}\n",
        );
        // Constants already work, also through macros and structs.
        for source in [
            "float a = 1.0;\nvoid f() {}",
            "#define N 2.0\n#define SQ(v) pow(v, N)\nconst float K = N;\nfloat a = SQ(K) + sin(K);",
            "struct Light { vec3 at; };\nLight all[] = Light[](Light(vec3(1.0)));",
        ] {
            assert_eq!(start_globals(source), None, "{source}");
        }
        assert!(start_globals("#define PX (1.0 / love_ScreenSize.x)\nfloat a = PX;").is_some());
    }

    fn check_start(before: &str, after: &str) {
        assert_eq!(adapt(before).unwrap(), after);
    }

    #[test]
    fn the_authors_file_gets_only_conversions() {
        let source = "extern float size = 2;\nvec4 effect(vec4 c, Image t, vec2 u, vec2 s) {\n  float a = 1.5f * 2; // keep 2\n  while (a < size) a += 1;\n  return c * a;\n}\n";
        assert_eq!(
            portable(source).unwrap(),
            "extern float size = 2.0;\nvec4 effect(vec4 c, Image t, vec2 u, vec2 s) {\n  float a = 1.5 * 2.0; // keep 2\n  while (a < size) a += 1.0;\n  return c * a;\n}\n"
        );
        assert_eq!(portable("float f(float a) { return a * 2.0; }"), None);
        assert_eq!(portable("float f(float a) { return a * 2"), None);
        // GLSL ES 3.00 accepts the suffix.
        assert_eq!(
            portable("#pragma language glsl3\nfloat f() { return 1.5f; }"),
            None
        );
    }
}
