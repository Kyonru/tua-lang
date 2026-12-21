//! What a macro stands for where the shader uses it. A body is read as one
//! expression, never by replacing text, so a card shows what GLSL calculates.
use std::collections::{BTreeMap, BTreeSet};

use tree_sitter::Node;

use super::{macros, parse, ports, sockets};

type Type = &'static str;

enum Expr {
    Literal(Option<Type>),
    Name(String),
    Call(String, Vec<Expr>),
    Group(Box<Expr>),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    /// An operator with its operands, also `?:`.
    Operation(&'static str, String, Vec<Expr>),
}

struct Definition {
    parameters: Option<Vec<String>>,
    body: Result<Expr, &'static str>,
}

/// Every `#define` in a shader, by name, and the types of its uniforms.
pub(super) struct Macros(BTreeMap<String, Vec<Definition>>, BTreeMap<String, Type>);

const STATEMENT: &str = "contains a statement";
const CALL: &str = "calls a function that can change other values";
const UNCLEAR: &str = "can change what a name means";

/// Built-in functions without a card. None of them can write a value.
const PURE: &str = "texture2D texture2DProj texture2DLod textureCube texture textureLod textureSize texelFetch inversesqrt exp2 log2 faceforward refract matrixCompMult transpose inverse determinant lessThan lessThanEqual greaterThan greaterThanEqual equal notEqual any all not round roundEven trunc isnan isinf sinh cosh tanh asinh acosh atanh dFdx dFdy fwidth gammaToLinear linearToGamma gammaCorrectColor unGammaCorrectColor floatBitsToInt floatBitsToUint intBitsToFloat uintBitsToFloat";

pub(super) fn built_in(name: &str) -> bool {
    ports::constructor(name)
        || PURE.split(' ').any(|word| word == name)
        || (1..=4).any(|arity| ports::signature(name, arity).is_some())
}

impl Expr {
    fn read(text: &str) -> Result<Self, &'static str> {
        if text.trim().is_empty() {
            return Err("has no value");
        }
        if text.contains(';') {
            return Err(STATEMENT);
        }
        let start = "float tuaBody = ";
        let source = format!("{start}{};", text.trim());
        let tree = parse(&source).map_err(|_| UNCLEAR)?;
        let end = source.len() - 1;
        if tree.root_node().has_error() {
            return Err(UNCLEAR);
        }
        // The value has to be the whole body: `a, b` declares a second name.
        let mut node = tree
            .root_node()
            .descendant_for_byte_range(start.len(), end)
            .ok_or(UNCLEAR)?;
        while node
            .parent()
            .is_some_and(|p| p.byte_range() == node.byte_range())
        {
            node = node.parent().expect("checked above");
        }
        if node.byte_range() != (start.len()..end) {
            return Err(UNCLEAR);
        }
        Self::from(node, &source)
    }

    fn from(node: Node<'_>, source: &str) -> Result<Self, &'static str> {
        let text = |n: Node<'_>| source[n.byte_range()].to_owned();
        let mut cursor = node.walk();
        let children: Vec<_> = node
            .named_children(&mut cursor)
            .filter(|n| n.kind() != "comment")
            .collect();
        let nested = |n: &Node<'_>| Self::from(*n, source);
        let all = || children.iter().map(nested).collect::<Result<Vec<_>, _>>();
        let one = |n: &Node<'_>| nested(n).map(Box::new);
        Ok(match (node.kind(), children.as_slice()) {
            ("number_literal" | "bool_literal", _) => {
                let token = text(node);
                let digits = token.strip_suffix(['f', 'F', 'u', 'U']).unwrap_or(&token);
                let known = node.kind() == "bool_literal" || digits.parse::<f64>().is_ok();
                Self::Literal(known.then(|| super::wires::scalar(&token)).flatten())
            }
            ("identifier", _) => {
                let name = text(node);
                let qualifier = matches!(
                    name.as_str(),
                    "highp"
                        | "mediump"
                        | "lowp"
                        | "const"
                        | "in"
                        | "out"
                        | "inout"
                        | "varying"
                        | "uniform"
                        | "extern"
                        | "attribute"
                        | "void"
                );
                if qualifier || ports::constructor(&name) || sockets::ty(&name).is_some() {
                    return Err(UNCLEAR);
                }
                Self::Name(name)
            }
            ("parenthesized_expression", [inner]) => Self::Group(one(inner)?),
            ("field_expression", [base, field]) => Self::Field(one(base)?, text(*field)),
            ("subscript_expression", [base, index]) => Self::Index(one(base)?, one(index)?),
            ("unary_expression", [_]) => {
                Self::Operation("unary_expression", text(node)[..1].to_owned(), all()?)
            }
            ("binary_expression", [_, _]) => {
                let operator = node.child_by_field_name("operator").map(text);
                Self::Operation("binary_expression", operator.ok_or(UNCLEAR)?, all()?)
            }
            ("conditional_expression", [_, _, _]) => {
                Self::Operation("conditional_expression", String::new(), all()?)
            }
            ("function_call", [function, rest @ ..]) => {
                let mut arguments = Vec::new();
                if let [list] = rest {
                    let mut cursor = list.walk();
                    for value in list.named_children(&mut cursor) {
                        if value.kind() != "comment" {
                            arguments.push(nested(&value)?);
                        }
                    }
                }
                Self::Call(text(*function), arguments)
            }
            ("assignment_expression" | "update_expression", _) => return Err(STATEMENT),
            _ => return Err(UNCLEAR),
        })
    }

    fn operands(&self) -> Vec<&Expr> {
        match self {
            Self::Literal(_) | Self::Name(_) => Vec::new(),
            Self::Call(_, all) | Self::Operation(_, _, all) => all.iter().collect(),
            Self::Group(inner) | Self::Field(inner, _) => vec![inner],
            Self::Index(base, index) => vec![base, index],
        }
    }

    fn visit<'a>(&'a self, see: &mut impl FnMut(&'a Expr)) {
        see(self);
        for operand in self.operands() {
            operand.visit(see);
        }
    }

    /// Whether the value is the same beside any operator.
    fn atomic(&self) -> bool {
        !matches!(self, Self::Operation(..))
    }
}

/// How a function macro uses one of its parameters.
#[derive(Clone, Copy, Default)]
struct Use {
    count: usize,
    /// Every use is in parentheses or an argument, like `sin(x)`.
    whole: bool,
}

impl Macros {
    pub(super) fn read(code: &str) -> Self {
        let joined = code.replace("\\\r\n", " ").replace("\\\n", " ");
        let mut found: BTreeMap<String, Vec<Definition>> = BTreeMap::new();
        for (directive, text) in macros::directives(&joined) {
            if directive != "define" {
                continue;
            }
            let name = macros::name(text);
            let rest = &text[name.len()..];
            let rest = rest.split("//").next().unwrap_or_default();
            // A space before the parenthesis makes it part of the value.
            let call = rest.strip_prefix('(').and_then(|r| r.split_once(')'));
            let (parameters, body) = match call {
                Some((list, body)) => {
                    let names = list.split(',').map(|p| p.trim().to_owned());
                    (Some(names.filter(|p| !p.is_empty()).collect()), body)
                }
                None => (None, rest),
            };
            found.entry(name.to_owned()).or_default().push(Definition {
                parameters,
                body: Expr::read(body),
            });
        }
        Self(found, BTreeMap::new())
    }

    /// Give macros such as `#define T (time * 2.0)` the types of uniforms.
    pub(super) fn with(mut self, uniforms: BTreeMap<String, Type>) -> Self {
        self.1 = uniforms;
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub(super) fn parameters(&self, name: &str) -> Option<&[String]> {
        let [first, ..] = self.0.get(name)?.as_slice() else {
            return None;
        };
        first.parameters.as_deref()
    }

    /// The types of all macros that stand for one value.
    pub(super) fn values(&self) -> BTreeMap<&str, Type> {
        let typed = |name| Some((name, self.value(name)?));
        self.names().filter_map(typed).collect()
    }

    /// Whether a macro calls one of the shader's own functions.
    pub(super) fn opaque(&self, name: &str, functions: &BTreeSet<&str>) -> bool {
        let calls = |name: &str| !functions.is_disjoint(&self.names_in(name));
        let (mut seen, mut queue) = (BTreeSet::new(), self.reads(name));
        while let Some(next) = queue.pop_first() {
            if seen.insert(next) {
                queue.extend(self.reads(next));
            }
        }
        calls(name) || seen.into_iter().any(calls)
    }

    /// Why Tua cannot follow a macro as a value, if it cannot. The `writers`
    /// among the shader's own functions can change the values they are given.
    pub(super) fn problem(
        &self,
        name: &str,
        functions: &BTreeSet<&str>,
        writers: &BTreeSet<&str>,
    ) -> Option<&'static str> {
        for Definition { parameters, body } in self.0.get(name)? {
            let body = match body {
                Ok(body) => body,
                Err(reason) => return Some(reason),
            };
            let parameters = parameters.as_deref().unwrap_or_default();
            // `...` takes any number of inputs.
            if parameters.iter().any(|p| macros::name(p) != p) {
                return Some(UNCLEAR);
            }
            let mut problem = None;
            body.visit(&mut |part| match part {
                Expr::Call(called, _) if parameters.contains(called) => {
                    problem.get_or_insert(UNCLEAR);
                }
                Expr::Call(called, _)
                    if !self.0.contains_key(called)
                        && (writers.contains(called.as_str())
                            || !built_in(called) && !functions.contains(called.as_str())) =>
                {
                    problem.get_or_insert(CALL);
                }
                // `#define GET(c) uv.c` takes a channel, not a value.
                Expr::Field(_, field)
                    if parameters.contains(field) || self.0.contains_key(field) =>
                {
                    problem.get_or_insert(UNCLEAR);
                }
                _ => {}
            });
            if problem.is_some() {
                return problem;
            }
        }
        self.circular(name).then_some(UNCLEAR)
    }

    /// Whether a use can be written to, such as `#define RED(v) v.r`. Values in
    /// `fixed` never change.
    pub(super) fn target(&self, name: &str, fixed: &BTreeSet<&str>) -> bool {
        self.target_at(name, fixed, 0)
    }

    fn target_at(&self, name: &str, fixed: &BTreeSet<&str>, depth: usize) -> bool {
        let mut all = self.0.get(name).into_iter().flatten();
        all.any(|definition| {
            let Ok(mut body) = definition.body.as_ref() else {
                return true;
            };
            while let Expr::Group(inner) | Expr::Field(inner, _) | Expr::Index(inner, _) = body {
                body = inner;
            }
            let (Expr::Name(read) | Expr::Call(read, _)) = body else {
                return false;
            };
            let call = matches!(body, Expr::Call(..));
            let parameters = definition.parameters.as_deref().unwrap_or_default();
            if self.0.contains_key(read) && !parameters.contains(read) {
                return depth > 16 || self.target_at(read, fixed, depth + 1);
            }
            !call && !fixed.contains(read.as_str())
        })
    }

    /// Macros that this one names.
    fn reads(&self, name: &str) -> BTreeSet<&str> {
        let mut found = self.names_in(name);
        found.retain(|read| self.0.contains_key(*read));
        found
    }

    fn names_in(&self, name: &str) -> BTreeSet<&str> {
        let mut found = BTreeSet::new();
        for definition in self.0.get(name).into_iter().flatten() {
            let Ok(body) = &definition.body else { continue };
            let parameters = definition.parameters.as_deref().unwrap_or_default();
            body.visit(&mut |part| {
                if let Expr::Name(read) | Expr::Call(read, _) = part {
                    if !parameters.contains(read) {
                        found.insert(read.as_str());
                    }
                }
            });
        }
        found
    }

    fn circular(&self, name: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut queue = self.reads(name);
        while let Some(next) = queue.pop_first() {
            if next == name {
                return true;
            }
            if seen.insert(next) {
                queue.extend(self.reads(next));
            }
        }
        false
    }

    /// The type of a macro without parameters that keeps its value beside any
    /// operator. `0.2 + 0.3` does not, and neither does a body with unknown names.
    pub(super) fn value(&self, name: &str) -> Option<Type> {
        self.value_at(name, 0).filter(|_| self.stands_alone(name))
    }

    /// Whether a use keeps its value beside any operator. `0.2 + 0.3` does not.
    pub(super) fn stands_alone(&self, name: &str) -> bool {
        let mut all = self.0.get(name).into_iter().flatten();
        all.all(|definition| self.closed(definition, 0))
    }

    fn value_at(&self, name: &str, depth: usize) -> Option<Type> {
        self.agree(name, |d| {
            if d.parameters.is_some() {
                return None;
            }
            self.ty(d.body.as_ref().ok()?, &[], depth)
        })
    }

    /// Every definition has to give the same answer.
    fn agree<T: PartialEq>(
        &self,
        name: &str,
        read: impl Fn(&Definition) -> Option<T>,
    ) -> Option<T> {
        let mut all = self.0.get(name)?.iter().map(read);
        let first = all.next()??;
        all.all(|next| next.as_ref() == Some(&first))
            .then_some(first)
    }

    /// The type of a function macro's result for these arguments. Each one says
    /// whether it keeps its value beside any operator.
    pub(super) fn call(&self, name: &str, given: &[(Type, bool)]) -> Option<Type> {
        self.call_at(name, given, 0)
            .filter(|_| self.stands_alone(name))
    }

    fn call_at(&self, name: &str, given: &[(Type, bool)], depth: usize) -> Option<Type> {
        self.agree(name, |d| {
            let parameters = d.parameters.as_ref()?;
            if parameters.len() != given.len() {
                return None;
            }
            let body = d.body.as_ref().ok()?;
            for (parameter, (_, atomic)) in parameters.iter().zip(given) {
                if !atomic && !self.usage(body, parameter, depth).whole {
                    return None;
                }
            }
            let known: Vec<_> = parameters
                .iter()
                .map(String::as_str)
                .zip(given.iter().map(|g| g.0))
                .collect();
            self.ty(body, &known, depth)
        })
    }

    fn ty(&self, body: &Expr, known: &[(&str, Type)], depth: usize) -> Option<Type> {
        if depth > 16 {
            return None;
        }
        let of = |part: &Expr| self.ty(part, known, depth + 1);
        match body {
            Expr::Literal(ty) => *ty,
            Expr::Name(name) => match known.iter().find(|(p, _)| p == name) {
                Some((_, ty)) => Some(*ty),
                None if self.0.contains_key(name) => self.value_at(name, depth + 1),
                None => self.1.get(name).copied(),
            },
            Expr::Group(inner) => of(inner),
            Expr::Field(base, field) => sockets::swizzle(of(base)?, field),
            Expr::Index(..) => None,
            Expr::Operation(kind, operator, operands) => {
                let types = operands.iter().map(of).collect::<Option<Vec<_>>>()?;
                sockets::loose(kind, Some(operator), "", &types)
            }
            Expr::Call(name, arguments) => {
                let types = arguments.iter().map(of).collect::<Option<Vec<_>>>()?;
                if self.0.contains_key(name) {
                    let given: Vec<_> = types
                        .into_iter()
                        .zip(arguments.iter().map(Expr::atomic))
                        .collect();
                    return self.call_at(name, &given, depth + 1);
                }
                sockets::loose("function_call", None, name, &types)
            }
        }
    }

    fn closed(&self, definition: &Definition, depth: usize) -> bool {
        let parameters = definition.parameters.as_deref().unwrap_or_default();
        let body = definition.body.as_ref();
        depth < 16 && body.is_ok_and(|body| self.keeps(body, parameters, depth))
    }

    fn keeps(&self, body: &Expr, parameters: &[String], depth: usize) -> bool {
        let named = |name: &String| {
            let all = self.0.get(name).into_iter().flatten();
            !parameters.contains(name) && all.into_iter().all(|d| self.closed(d, depth + 1))
        };
        match body {
            Expr::Literal(_) | Expr::Group(_) => true,
            Expr::Name(name) | Expr::Call(name, _) => named(name),
            Expr::Field(inner, _) | Expr::Index(inner, _) => self.keeps(inner, parameters, depth),
            Expr::Operation("unary_expression", _, inner) => {
                self.keeps(&inner[0], parameters, depth)
            }
            Expr::Operation(..) => false,
        }
    }

    fn usage(&self, body: &Expr, parameter: &str, depth: usize) -> Use {
        let mut found = Use {
            count: 0,
            whole: true,
        };
        if depth > 16 {
            return Use::default();
        }
        let is = |part: &Expr| matches!(part, Expr::Name(name) if name == parameter);
        if is(body) {
            return Use {
                count: 1,
                whole: false,
            };
        }
        for (i, part) in body.operands().into_iter().enumerate() {
            let mut inner = self.usage(part, parameter, depth + 1);
            if is(part) {
                inner.whole = match body {
                    Expr::Group(_) => true,
                    Expr::Index(..) => i == 1,
                    Expr::Call(name, _) if self.0.contains_key(name) => {
                        let nested = self.parameter(name, i, depth + 1);
                        inner.count = nested.count;
                        nested.whole
                    }
                    Expr::Call(..) => true,
                    _ => false,
                };
            } else if let Expr::Call(name, _) = body {
                // Another macro can repeat what it is given.
                if self.0.contains_key(name) {
                    inner.count *= self.parameter(name, i, depth + 1).count;
                }
            }
            found.count += inner.count;
            found.whole &= inner.whole || inner.count == 0;
        }
        found
    }

    fn parameter(&self, name: &str, index: usize, depth: usize) -> Use {
        self.agree(name, |d| {
            let parameter = d.parameters.as_ref()?.get(index)?;
            let found = self.usage(d.body.as_ref().ok()?, parameter, depth);
            Some((found.count, found.whole))
        })
        .map_or(Use::default(), |(count, whole)| Use { count, whole })
    }

    /// Whether the macro calculates an argument exactly once.
    pub(super) fn connects(&self, name: &str, index: usize) -> bool {
        let found = self.parameter(name, index, 0);
        found.whole && found.count == 1
    }
}
