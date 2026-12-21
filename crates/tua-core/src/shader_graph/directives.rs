//! What a shader's directives mean for a source edit. An edit is proven for
//! every preprocessor configuration by rules instead of by listing them.
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use tree_sitter::Node;

use super::{expansion::Macros, macros, parse, ShaderPatch};

/// The directive that keeps a shader's connections in GLSL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    /// One-based line.
    pub line: usize,
    pub directive: String,
    pub reason: &'static str,
}

/// The source with comments blanked out. Byte offsets and lines are unchanged.
pub(super) fn uncommented(source: &str) -> String {
    let mut bytes = source.as_bytes().to_vec();
    let (mut i, mut line, mut block) = (0, false, false);
    while i < bytes.len() {
        let pair = |a, b| source.as_bytes()[i..].starts_with(&[a, b]);
        if matches!(bytes[i], b'\n' | b'\r') {
            line = false;
            i += 1;
        } else if block && pair(b'*', b'/') {
            bytes[i..i + 2].fill(b' ');
            block = false;
            i += 2;
        } else if !line && !block && (pair(b'/', b'/') || pair(b'/', b'*')) {
            (line, block) = (pair(b'/', b'/'), pair(b'/', b'*'));
            bytes[i..i + 2].fill(b' ');
            i += 2;
        } else {
            if line || block {
                bytes[i] = b' ';
            }
            i += 1;
        }
    }
    String::from_utf8(bytes).expect("whole characters are blanked")
}

/// A conditional block and the branch inside it.
type Path = Vec<(usize, usize)>;
/// Block numbers for the two stages, above every line number.
const VERTEX: usize = usize::MAX - 1;
/// Names that LÖVE's own shader code reads.
const ENGINE: [&str; 8] = [
    "MainTex",
    "VaryingTexCoord",
    "VaryingColor",
    "VertexPosition",
    "VertexTexCoord",
    "VertexColor",
    "ConstantColor",
    "Texel",
];

/// Whether no configuration compiles both branches. A unit has one stage.
fn apart(a: &Path, b: &Path) -> bool {
    let stage = |path: &Path| path.iter().find(|b| b.0 >= VERTEX && b.1 == 0).copied();
    a.iter().any(|x| b.iter().any(|y| x.0 == y.0 && x.1 != y.1))
        || stage(a).zip(stage(b)).is_some_and(|(a, b)| a != b)
}

struct Line {
    word: String,
    /// Without comments and continuations.
    text: String,
    bytes: Range<usize>,
    /// The branches after this directive.
    path: Path,
    continued: bool,
    /// The same directive in the source before an edit.
    id: usize,
}

enum Surrounds {
    Stage,
    Declarations,
    Statements,
}

struct Directives {
    code: String,
    lines: Vec<Line>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
}

impl Directives {
    fn read(source: &str) -> Self {
        let code = uncommented(source);
        let mut lines: Vec<Line> = Vec::new();
        let (mut start, mut continued) = (0, false);
        for raw in code.split_inclusive('\n') {
            let bytes = start..start + raw.trim_end_matches(['\r', '\n']).len();
            start += raw.len();
            let text = code[bytes.clone()].trim_end();
            let body = text.strip_suffix('\\').unwrap_or(text).trim();
            if continued {
                let last = lines.last_mut().expect("a directive was continued");
                last.text = format!("{} {body}", last.text);
                last.bytes.end = bytes.end;
                last.continued = true;
            } else if text.contains('#') {
                let rest = body.strip_prefix('#').unwrap_or_default().trim_start();
                lines.push(Line {
                    word: macros::name(rest).to_owned(),
                    text: body.to_owned(),
                    bytes,
                    path: Path::new(),
                    continued: false,
                    id: lines.len(),
                });
            }
            continued = text.ends_with('\\') && (continued || text.contains('#'));
        }
        let mut result = Self { code, lines };
        result.branch();
        result
    }

    fn branch(&mut self) {
        let mut path = Path::new();
        for line in &mut self.lines {
            match line.word.as_str() {
                "if" | "ifdef" | "ifndef" => path.push((line.block(), 0)),
                "elif" | "else" => {
                    if let Some(last) = path.last_mut() {
                        last.1 += 1;
                    }
                }
                "endif" => {
                    path.pop();
                }
                _ => {}
            }
            line.path.clone_from(&path);
        }
    }

    /// The first directive that can change the meaning of an edit, besides the
    /// stage blocks that start at these offsets.
    fn lock(&self, source: &str, blocks: &[usize]) -> Option<Lock> {
        let mut first = None;
        let problems = self.problems(source, false);
        let conditions = self.conditions(source);
        for line in &self.lines {
            let reason = match line.word.as_str() {
                "pragma" if line.text.starts_with("#pragma language ") => continue,
                "ifdef"
                    if line.stage().is_some()
                        && blocks.iter().any(|at| line.bytes.contains(at)) =>
                {
                    continue
                }
                "endif" => continue,
                "define" | "undef" => match problems.get(self.defined(line)) {
                    Some(reason) => reason,
                    None => continue,
                },
                "if" | "ifdef" | "ifndef" | "elif" | "else" => match conditions.get(&line.id) {
                    Some(Surrounds::Declarations | Surrounds::Stage) if line.stage().is_some() => {
                        "is not a complete block with only its own entry function"
                    }
                    Some(Surrounds::Stage) => "can replace a whole stage function",
                    Some(_) => continue,
                    None => "does not surround complete statements",
                },
                _ => "is not a directive Tua can follow",
            };
            let lock = Lock {
                line: self.number(line),
                directive: source[line.bytes.clone()]
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
                reason,
            };
            // Name a stage block only when nothing else is in the way.
            if line.stage().is_none() {
                return Some(lock);
            }
            first.get_or_insert(lock);
        }
        first.or_else(|| {
            let line = self.lines.iter().rfind(|line| line.word == "endif")?;
            let count = |words: &[&str]| {
                let all = self.lines.iter();
                all.filter(|l| words.contains(&l.word.as_str())).count()
            };
            (count(&["endif"]) != count(&["if", "ifdef", "ifndef"])).then(|| Lock {
                line: self.number(line),
                directive: line.text.clone(),
                reason: "has no matching start",
            })
        })
    }

    /// What each conditional directive surrounds. One that splits a statement
    /// is left out.
    fn conditions(&self, source: &str) -> BTreeMap<usize, Surrounds> {
        let mut found = BTreeMap::new();
        let conditional = |line: &&Line| line.word.starts_with("if") || line.word.starts_with("el");
        let starts: BTreeMap<_, _> = self
            .lines
            .iter()
            .filter(conditional)
            .filter_map(|l| Some((l.bytes.start + self.code[l.bytes.clone()].find('#')?, l.id)))
            .collect();
        if starts.is_empty() {
            return found;
        }
        let Some(tree) = parse(source).ok().filter(|t| !t.root_node().has_error()) else {
            return found;
        };
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
            let (Some(id), Some(parent)) = (starts.get(&node.start_byte()), node.parent()) else {
                continue;
            };
            let place = parent.kind();
            if node.kind().starts_with("preproc_")
                && (place.starts_with("preproc_")
                    || matches!(
                        place,
                        "translation_unit" | "statement_list" | "compound_statement"
                    ))
            {
                let surrounds = if has_entry(node, source) {
                    Surrounds::Stage
                } else if place == "translation_unit" {
                    Surrounds::Declarations
                } else {
                    Surrounds::Statements
                };
                found.insert(*id, surrounds);
            }
        }
        found
    }

    fn number(&self, line: &Line) -> usize {
        self.code[..line.bytes.start].matches('\n').count() + 1
    }

    fn describe(&self, id: usize) -> String {
        let line = &self.lines[id];
        let mut words = line.text.split_whitespace();
        let (word, name) = (words.next(), words.next().unwrap_or_default());
        format!(
            "{} {} on line {}",
            word.unwrap_or_default(),
            name.split('(').next().unwrap_or_default(),
            self.number(line)
        )
    }

    /// Number this edited source's directives like the source it came from.
    /// Only a new stage block may be added.
    fn align(&mut self, old: &Self) -> bool {
        let mut next = 0;
        let added = old.lines.len();
        for (i, line) in self.lines.iter_mut().enumerate() {
            if old.lines.get(next).is_some_and(|o| o.text == line.text) {
                line.id = next;
                next += 1;
            } else if line.stage().is_some() || line.word == "endif" {
                line.id = added + i;
            } else {
                return false;
            }
        }
        self.branch();
        next == added
    }

    fn before(&self, at: usize) -> &[Line] {
        &self.lines[..self.lines.partition_point(|l| l.bytes.start < at)]
    }

    fn path(&self, at: usize) -> Path {
        self.before(at)
            .last()
            .map(|l| l.path.clone())
            .unwrap_or_default()
    }

    fn plain(&self) -> bool {
        let language = |l: &Line| l.text.starts_with("#pragma language ");
        self.lines.iter().all(language)
    }

    fn defined<'a>(&self, line: &'a Line) -> &'a str {
        macros::name(line.text[1..].trim_start()[line.word.len()..].trim_start())
    }

    /// Macros that the code uses, also through other macros.
    fn used<'a>(
        &'a self,
        names: &[Name<'_>],
        definitions: &BTreeMap<&'a str, Vec<&'a Line>>,
    ) -> BTreeSet<&'a str> {
        let mut found = BTreeSet::new();
        let mut queue: Vec<_> = names
            .iter()
            .filter_map(|n| Some(*definitions.get_key_value(n.text)?.0))
            .collect();
        while let Some(name) = queue.pop() {
            if found.insert(name) {
                let reads = definitions[name].iter().flat_map(|line| line.reads());
                queue.extend(reads.filter(|read| definitions.contains_key(read)));
            }
        }
        found
    }

    /// Where a definition applies. `#ifndef PI` around `#define PI` always does.
    fn applies(&self, define: &Line) -> Path {
        let mut path = define.path.clone();
        let guard = path.last().and_then(|last| {
            let line = self.lines.iter().find(|l| l.id == last.0)?;
            Some(
                last.1 == 0
                    && line.text[1..]
                        .split_whitespace()
                        .eq(["ifndef", self.defined(define)]),
            )
        });
        if guard == Some(true) {
            path.pop();
        }
        path
    }

    /// Why each macro can do more than give a value where the shader uses it.
    /// Nothing depends on an `unused` one, or on one that only an #if tests,
    /// until an edit adds a use.
    fn problems(&self, source: &str, unused: bool) -> BTreeMap<&str, &'static str> {
        const UNCLEAR: &str = "can change what a name means";
        let definitions = self.definitions();
        let mut found = BTreeMap::new();
        if definitions.is_empty() {
            return found;
        }
        let Ok((names, _)) = names(self, source) else {
            return definitions.into_keys().map(|n| (n, UNCLEAR)).collect();
        };
        let set = |test: fn(&Name<'_>) -> bool| -> BTreeSet<&str> {
            names.iter().filter(|n| test(n)).map(|n| n.text).collect()
        };
        let (functions, writers) = (set(|n| n.function), set(|n| n.writes));
        let mut fixed = set(|n| n.fixed);
        fixed.retain(|name| !set(|n| n.scope.is_some() && !n.fixed).contains(name));
        let macros = Macros::read(&self.code);
        let used = self.used(&names, &definitions);
        // A comment that ends in a backslash can swallow the next line.
        let alone = |line: &&Line| {
            !source[..line.bytes.start]
                .trim_end_matches(['\r', '\n', ' ', '\t'])
                .ends_with('\\')
        };
        for (name, set) in definitions {
            if !set.iter().all(alone) {
                found.insert(name, UNCLEAR);
                continue;
            }
            // `#define VERTEX` is read by the #ifdef lines instead.
            let readable = macros::readable(&format!("#define {name}"));
            if !unused && readable && !used.contains(name) {
                continue;
            }
            let calls = macros.parameters(name).is_some();
            // `#define x 2.0` also replaces the x in uv.x.
            let replaces = |n: &Name<'_>| n.scope.is_some() || n.field || n.call != calls;
            let places: Vec<_> = set.iter().map(|line| self.applies(line)).collect();
            // Outside its block, a macro such as `round` is the built-in again.
            let applies =
                |n: &Name<'_>| set[0].bytes.start < n.at && self.path(n.at).starts_with(&places[0]);
            // Each branch can have its own definition.
            let repeats = || {
                let later = |i: usize| places[i + 1..].iter();
                (0..places.len()).any(|i| later(i).any(|other| !apart(&places[i], other)))
            };
            let target = macros.target(name, &fixed);
            let built_in = super::expansion::built_in(name);
            let unclear = set.iter().any(|line| line.word != "define")
                || repeats()
                || built_in && set.len() > 1
                || name.contains("__")
                || ["gl_", "GL_", "love_"].iter().any(|p| name.starts_with(p))
                || ENGINE.contains(&name)
                || super::catalog::supplied(name, "any").is_some()
                || !readable
                || super::ports::constructor(name)
                || (1..=4).any(|n| super::ports::signature(name, n).is_some())
                || names
                    .iter()
                    .filter(|n| n.text == name)
                    .any(|n| replaces(n) || target && n.written || built_in && !applies(n));
            let reason = if unclear {
                Some(UNCLEAR)
            } else {
                macros.problem(name, &functions, &writers)
            };
            if let Some(reason) = reason {
                found.insert(name, reason);
            }
        }
        found
    }

    /// Every `#define` and `#undef` of each macro.
    fn definitions(&self) -> BTreeMap<&str, Vec<&Line>> {
        let mut found: BTreeMap<&str, Vec<&Line>> = BTreeMap::new();
        for line in &self.lines {
            if matches!(line.word.as_str(), "define" | "undef") {
                let name = line.text[1..].trim_start()[line.word.len()..].trim_start();
                found.entry(macros::name(name)).or_default().push(line);
            }
        }
        found
    }
}

impl Line {
    /// The stage that a `#ifdef VERTEX` or `#ifdef PIXEL` block is for.
    fn stage(&self) -> Option<usize> {
        let mut words = self.text[1..].split_whitespace();
        if self.continued || words.next() != Some("ifdef") {
            return None;
        }
        let stage = match words.next()? {
            "VERTEX" => VERTEX,
            "PIXEL" => VERTEX + 1,
            _ => return None,
        };
        words.next().is_none().then_some(stage)
    }

    /// Two blocks for one stage are compiled together, so they count as one.
    fn block(&self) -> usize {
        self.stage().unwrap_or(self.id)
    }

    /// Names the macro's replacement reads, besides its own parameters.
    fn reads(&self) -> BTreeSet<&str> {
        let rest = self.text[1..].trim_start()[self.word.len()..].trim_start();
        let rest = &rest[macros::name(rest).len()..];
        let (parameters, body) = rest
            .strip_prefix('(')
            .and_then(|rest| rest.split_once(')'))
            .unwrap_or(("", rest));
        words(body)
            .filter(|word| !words(parameters).any(|p| p == *word))
            .collect()
    }
}

/// Whether the whole source is compiled in every configuration.
pub(super) fn unconditional(source: &str) -> bool {
    let directives = Directives::read(source);
    let conditional = |l: &Line| l.word.starts_with("if") || l.word.starts_with("el");
    !directives.lines.iter().any(conditional) && directives.lock(source, &[]).is_none()
}

pub(super) fn lock(source: &str, blocks: &[usize]) -> Option<Lock> {
    Directives::read(source).lock(source, blocks)
}

struct Name<'a> {
    text: &'a str,
    at: usize,
    call: bool,
    field: bool,
    /// Where a declaration of this name can be read.
    scope: Option<Range<usize>>,
    /// Declares a function, also one that can write to its inputs.
    function: bool,
    writes: bool,
    /// Declares a value that the shader cannot change.
    fixed: bool,
    /// Used where the shader, or a function it calls, can write a value.
    written: bool,
}

/// Every name outside the directives themselves, in source order.
fn names<'a>(directives: &Directives, source: &'a str) -> Result<(Vec<Name<'a>>, bool), String> {
    let tree = parse(source)?;
    let (mut found, mut stack) = (Vec::new(), vec![tree.root_node()]);
    while let Some(node) = stack.pop() {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
        let at = node.start_byte();
        if node.named_child_count() > 0
            || !node.kind().contains("identifier")
            || directives.lines.iter().any(|l| l.bytes.contains(&at))
        {
            continue;
        }
        let Some(parent) = node.parent() else {
            continue;
        };
        let is = |field| parent.child_by_field_name(field) == Some(node);
        let declared = matches!(
            parent.kind(),
            "declarator"
                | "declaration"
                | "parameter_declaration"
                | "function_declarator"
                | "struct_specifier"
        ) && (is("name") || is("instance_name"))
            || parent.kind() == "identifier_list";
        let scope = declared.then(|| scope(node));
        found.push(Name {
            function: declared && parent.kind() == "function_declarator",
            fixed: declared && fixed(node, source),
            written: written(node, source),
            writes: declared && writes(parent, source),
            text: &source[node.byte_range()],
            at,
            call: is("function"),
            field: parent.kind() == "field_expression" && is("field")
                || node.kind() == "field_identifier",
            scope,
        });
    }
    Ok((found, tree.root_node().has_error()))
}

fn writes(declarator: Node<'_>, source: &str) -> bool {
    declarator.kind() == "function_declarator"
        && words(&source[declarator.byte_range()]).any(|w| matches!(w, "out" | "inout"))
}

/// Whether LÖVE calls a function that this conditional block defines.
fn has_entry(block: Node<'_>, source: &str) -> bool {
    let mut cursor = block.walk();
    let found = block.named_children(&mut cursor).any(|node| {
        if node.kind() == "function_definition" {
            let mut cursor = node.walk();
            let mut parts = node.named_children(&mut cursor);
            let named = parts.find(|n| n.kind() == "function_declarator");
            let name = named.and_then(|n| n.child_by_field_name("name"));
            return name.is_some_and(|n| matches!(&source[n.byte_range()], "effect" | "position"));
        }
        node.kind().starts_with("preproc_") && has_entry(node, source)
    });
    found
}

fn fixed(mut node: Node<'_>, source: &str) -> bool {
    while let Some(parent) = node.parent() {
        node = parent;
        if node.kind() == "declaration" {
            let word = macros::name(&source[node.byte_range()]);
            return matches!(word, "uniform" | "extern" | "const");
        }
    }
    false
}

fn written(mut node: Node<'_>, source: &str) -> bool {
    while let Some(parent) = node.parent() {
        let is = |field| parent.child_by_field_name(field) == Some(node);
        match parent.kind() {
            "function_call" if is("function") => {}
            "parenthesized_expression" | "field_expression" => {}
            "subscript_expression" if is("argument") => {}
            "assignment_expression" => return is("left"),
            "update_expression" => return true,
            "argument_list" => {
                let call = parent
                    .parent()
                    .and_then(|p| p.child_by_field_name("function"));
                let name = call.map(|call| &source[call.byte_range()]);
                return name.is_none_or(|name| !super::expansion::built_in(name));
            }
            _ => return false,
        }
        node = parent;
    }
    false
}

fn scope(mut node: Node<'_>) -> Range<usize> {
    // A function's own name belongs to the block around its definition.
    let mut outer = node
        .parent()
        .is_some_and(|p| p.kind() == "function_declarator");
    while let Some(parent) = node.parent() {
        node = parent;
        match node.kind() {
            "function_definition" if outer => outer = false,
            "compound_statement" | "for_statement" | "function_definition" => break,
            _ => {}
        }
    }
    node.byte_range()
}

struct Facts<'a> {
    directives: &'a Directives,
    names: &'a [Name<'a>],
    definitions: BTreeMap<&'a str, Vec<&'a Line>>,
}

/// A name, its branch, and the macro that reads it when it is not written out.
type Use<'a> = (&'a str, Path, Option<usize>);

impl<'a> Facts<'a> {
    fn new(directives: &'a Directives, names: &'a [Name<'a>]) -> Self {
        Self {
            directives,
            names,
            definitions: directives.definitions(),
        }
    }

    /// Each macro use, with how many directives have set that macro so far.
    fn macro_uses(&self) -> BTreeMap<(&'a str, usize), Vec<&'a Name<'a>>> {
        let mut uses: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for name in self.names {
            if let Some(set) = self.definitions.get(name.text) {
                let count = set.iter().filter(|l| l.bytes.start < name.at).count();
                uses.entry((name.text, count)).or_default().push(name);
            }
        }
        uses
    }

    /// The names a macro reads, also through other macros, and the definition
    /// that writes each one.
    fn reads(&self, name: &str) -> BTreeMap<&'a str, usize> {
        let (mut found, mut seen) = (BTreeMap::new(), BTreeSet::new());
        let mut queue = vec![name];
        while let Some(name) = queue.pop() {
            for line in self.definitions.get(name).into_iter().flatten() {
                if line.word != "define" || !seen.insert(line.id) {
                    continue;
                }
                for word in line.reads() {
                    found.entry(word).or_insert(line.id);
                    queue.push(word);
                }
            }
        }
        found
    }

    fn visible(&self, text: &str, at: usize, path: &Path) -> bool {
        self.names.iter().any(|d| {
            d.text == text
                && d.at < at
                && d.scope.as_ref().is_some_and(|s| s.contains(&at))
                && path.starts_with(&self.directives.path(d.at))
        })
    }

    /// Uses of a declared name that some configuration leaves undeclared.
    fn unseen(&self, declared: &BTreeSet<&str>) -> BTreeMap<Use<'a>, Vec<usize>> {
        let mut found: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for name in self.names.iter().filter(|n| n.scope.is_none() && !n.field) {
            let path = self.directives.path(name.at);
            let own = (name.text, None);
            let reads = self.reads(name.text).into_iter();
            for (text, by) in reads.map(|(t, id)| (t, Some(id))).chain([own]) {
                if declared.contains(text) && !self.visible(text, name.at, &path) {
                    let key = (text, path.clone(), by);
                    found.entry(key).or_default().push(name.at);
                }
            }
        }
        found
    }

    /// Pairs of declarations that one configuration can compile together.
    fn repeated(&self) -> BTreeMap<&'a str, usize> {
        let mut found = BTreeMap::new();
        let declared: Vec<_> = self
            .names
            .iter()
            .filter_map(|n| Some((n, n.scope.as_ref()?, self.directives.path(n.at))))
            .collect();
        for (i, (a, scope, path)) in declared.iter().enumerate() {
            for (b, other, at) in &declared[i + 1..] {
                if a.text == b.text && scope == other && !apart(path, at) {
                    *found.entry(a.text).or_default() += 1;
                }
            }
        }
        found
    }

    /// How often each name that a used macro reads is declared.
    fn captured(&self) -> BTreeMap<&'a str, (usize, usize)> {
        let mut found = BTreeMap::new();
        for name in self.names.iter().filter(|n| n.scope.is_none()) {
            for (word, id) in self.reads(name.text) {
                found.entry(word).or_insert_with(|| {
                    let declared = |n: &&Name<'_>| n.text == word && n.scope.is_some();
                    (self.names.iter().filter(declared).count(), id)
                });
            }
        }
        found
    }
}

/// Refuse an edit that means something else in any preprocessor configuration.
pub(super) fn verify(source: &str, patch: &ShaderPatch) -> Result<(), String> {
    let old = Directives::read(source);
    if old.plain() {
        return Ok(());
    }
    let mut edited = source.to_owned();
    edited.replace_range(patch.bytes.clone(), &patch.new_text);
    let mut new = Directives::read(&edited);
    if !new.align(&old) {
        return Err("This edit would change a directive. Change it in GLSL.".into());
    }
    let (before, broken) = names(&old, source)?;
    let (after, error) = names(&new, &edited)?;
    if broken || error {
        return Err("This connection requires a source edit.".into());
    }
    // Words such as PRECISION are not names, so count them.
    let qualifiers = macros::qualifiers(&old.code);
    let counts = |d: &Directives| {
        let mut found: BTreeMap<String, usize> = BTreeMap::new();
        for word in words(&d.code).filter(|w| qualifiers.contains_key(w)) {
            *found.entry(word.to_owned()).or_default() += 1;
        }
        found
    };
    let before_edit = counts(&old);
    for (word, count) in counts(&new) {
        if count > before_edit.get(&word).copied().unwrap_or(0) {
            return Err(format!(
                "{word} is a macro, so it cannot be used as a name here. Edit this in GLSL."
            ));
        }
    }
    let (was, now) = (Facts::new(&old, &before), Facts::new(&new, &after));

    let assigns = macros::mutating(&old.code);
    for name in was.names.iter().chain(now.names) {
        let Some(set) = was.definitions.get(name.text) else {
            continue;
        };
        if let Some(line) = set
            .iter()
            .find(|l| assigns.contains(name.text) || l.text.contains(';'))
        {
            return Err(format!(
                "{} contains a statement, so values can change where the graph cannot see it. Edit this shader in GLSL.",
                old.describe(line.id)
            ));
        }
    }

    let (problems, all) = (old.problems(source, true), Macros::read(&old.code));
    let (macros_were, macros_are) = (was.macro_uses(), now.macro_uses());
    for (key, uses) in &macros_are {
        if uses.len() <= macros_were.get(key).map_or(0, Vec::len) {
            continue;
        }
        let set = &was.definitions[key.0];
        let text = old.describe(set[0].id);
        if set.len() > 1 {
            return Err(format!(
                "{} is not its only definition, so it can have another value here. Edit this in GLSL.",
                text
            ));
        }
        let call = all.parameters(key.0).is_some();
        if problems.contains_key(key.0)
            || !all.stands_alone(key.0)
            || uses
                .iter()
                .any(|n| n.call != call || n.field || n.scope.is_some())
        {
            return Err(format!(
                "{text} replaces that name, so this edit would not do what the card shows. Edit this in GLSL."
            ));
        }
        // A calculation also needs every macro it is built from.
        for name in was.reads(key.0).into_keys().chain([key.0]) {
            let (Some(old_lines), Some(new_lines)) =
                (was.definitions.get(name), now.definitions.get(name))
            else {
                continue;
            };
            let enclosing = old.applies(old_lines[0]);
            let applies = |n: &&Name<'_>| {
                new_lines[0].bytes.start < n.at && new.path(n.at).starts_with(&enclosing)
            };
            if old_lines.len() > 1 || !uses.iter().all(applies) {
                return Err(format!(
                    "{} does not always apply here. Edit this in GLSL.",
                    old.describe(old_lines[0].id)
                ));
            }
        }
    }

    let (read_before, read_after) = (was.captured(), now.captured());
    for (name, (count, id)) in &read_after {
        if read_before.get(name).is_some_and(|(old, _)| old != count) {
            return Err(format!(
                "{} uses {name}, so its declaration cannot change here. Edit it in GLSL.",
                old.describe(*id)
            ));
        }
    }

    let (twice, again) = (was.repeated(), now.repeated());
    for (name, count) in again {
        if count > twice.get(name).copied().unwrap_or(0) {
            return Err(format!(
                "{name} is already declared in some versions of this shader. Choose another name."
            ));
        }
    }

    let declared: BTreeSet<_> = before
        .iter()
        .chain(&after)
        .filter(|n| n.scope.is_some())
        .map(|n| n.text)
        .collect();
    let unseen = was.unseen(&declared);
    for ((name, path, by), uses) in now.unseen(&declared) {
        let key = (name, path.clone(), by);
        if uses.len() <= unseen.get(&key).map_or(0, Vec::len) {
            continue;
        }
        if let Some(id) = by {
            return Err(format!(
                "{} uses {name}, which is not declared here. Edit this in GLSL.",
                old.describe(id)
            ));
        }
        // Name the block that hides the declaration.
        let block = after
            .iter()
            .filter(|n| n.text == name && n.scope.is_some())
            .find_map(|n| {
                let at = new.path(n.at);
                let same = at.iter().zip(&path).take_while(|(a, b)| a == b).count();
                let block = at.get(same)?.0;
                old.lines.iter().position(|l| l.block() == block)
            });
        return Err(match block {
            Some(id) => format!(
                "{name} is declared inside {}, so it does not exist here in every version of this shader.",
                old.describe(id)
            ),
            None => format!("{name} would be used without its declaration."),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
