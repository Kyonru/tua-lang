use super::*;

impl Context<'_> {
    pub(super) fn pure(&self, root: usize) -> Result<()> {
        if self.n(root).socket.is_none() {
            return Err("Unresolved expression or mismatched GLSL types.");
        }
        for i in std::iter::once(root).chain(self.within(root)) {
            let n = self.n(i);
            if n.macro_invocation && n.constant.is_none() && n.parameters.is_none()
                || matches!(
                    n.kind,
                    "update_expression"
                        | "assignment_expression"
                        | "conditional_expression"
                        | "subscript_expression"
                )
            {
                return Err(UNSAFE);
            }
            if n.kind == "function_call" {
                if let Some(def) = n.callee {
                    if self.function(def)?.ports.iter().any(|p| p.role == "out") {
                        return Err(UNSAFE);
                    }
                } else if n.builtin.is_none() && n.parameters.is_none() {
                    return Err(RECURSIVE);
                }
                if n.socket.is_none() {
                    return Err(CALL);
                }
            }
        }
        Ok(())
    }
    fn check_body(&self, owner: usize) -> Result<()> {
        let f = self.function(owner)?;
        let mut names = BTreeSet::new();
        let mut outputs = BTreeSet::new();
        for p in &f.ports {
            controls::check_identifier(self.graph, &p.name)?;
            if !names.insert(p.name.as_str()) {
                return Err("Duplicate helper parameter.");
            }
            if p.role == "out" {
                outputs.insert(p.name.as_str());
            }
        }
        let statements = self.statements(owner)?;
        let (&last, body) = statements.split_last().ok_or(UNSAFE)?;
        if self.n(last).kind != "return_statement" {
            return Err("Finish the helper with one typed return.");
        }
        for &stmt in body {
            if self.within(stmt).any(|i| {
                self.n(i).kind == "identifier"
                    && outputs.contains(self.text(i))
                    && !self.n(i).parent.is_some_and(|p| {
                        self.n(p).kind == "assignment_expression"
                            && self.children[p].first() == Some(&i)
                    })
            }) {
                return Err("Write an out parameter before reading it.");
            }
            match self.n(stmt).kind {
                "local_declaration" => {
                    let (ty, key, init) = self.local(stmt)?;
                    let init = init.ok_or(UNSAFE)?;
                    controls::check_identifier(self.graph, self.text(key))?;
                    if !names.insert(self.text(key))
                        || self.n(init).socket.is_none_or(|s| s.ty != self.text(ty))
                    {
                        return Err("Check the local name and initializer type.");
                    }
                    self.pure(init)?;
                }
                "expression_statement" => {
                    let [assign] = self.children[stmt].as_slice() else {
                        return Err(UNSAFE);
                    };
                    let [lhs, op, rhs] = self.children[*assign].as_slice() else {
                        return Err(UNSAFE);
                    };
                    if self.n(*assign).kind != "assignment_expression"
                        || self.text(*op) != "="
                        || !outputs.remove(self.text(*lhs))
                    {
                        return Err(UNSAFE);
                    }
                    self.pure(*rhs)?;
                    if !f.ports.iter().any(|p| {
                        p.name == self.text(*lhs)
                            && self.n(*rhs).socket.is_some_and(|s| s.ty == p.ty)
                    }) {
                        return Err("The out assignment has the wrong type.");
                    }
                }
                _ => return Err(UNSAFE),
            }
        }
        if !outputs.is_empty() {
            return Err("Assign every out parameter exactly once.");
        }
        let [value] = self.children[last].as_slice() else {
            return Err(UNSAFE);
        };
        self.pure(*value)?;
        if self.n(*value).socket.map(|s| s.ty) != f.output.as_deref() {
            return Err("The return expression does not match the helper result type.");
        }
        Ok(())
    }
    pub(super) fn dependencies(&self, owner: usize) -> Result<BTreeSet<usize>> {
        let mut work = vec![owner];
        let mut seen = BTreeSet::new();
        while let Some(i) = work.pop() {
            if !seen.insert(i) {
                continue;
            }
            if seen.len() > 32 {
                return Err("Select a smaller helper tree.");
            }
            for j in self.within(i).filter(|&j| {
                let n = self.n(j);
                n.kind == "function_call" && n.builtin.is_none() && n.parameters.is_none()
            }) {
                let def = self.n(j).callee.filter(|&d| d < i).ok_or(RECURSIVE)?;
                work.push(def);
            }
            self.check_body(i)?;
        }
        Ok(seen)
    }
    pub(super) fn calls(&self, owner: usize) -> Result<Vec<usize>> {
        let f = self.function(owner)?;
        let mut calls = vec![];
        let signature = self.children[owner][0];
        for (i, n) in self.graph.nodes.iter().enumerate() {
            if n.kind == "identifier" && self.text(i) == f.name && n.parent != Some(signature) {
                let call = n
                    .parent
                    .filter(|&c| self.n(c).callee == Some(owner))
                    .ok_or(CALL)?;
                if self.n(call).socket.is_none()
                    || self.ancestor(call, "function_definition")? <= owner
                {
                    return Err(CALL);
                }
                calls.push(call);
            }
        }
        Ok(calls)
    }
    pub(super) fn verify_edit(&self, edit: &SubgraphEdit) -> Result<()> {
        let owner = self
            .graph
            .nodes
            .iter()
            .position(|n| n.function.as_ref().is_some_and(|f| f.name == edit.name))
            .ok_or(CALL)?;
        self.dependencies(owner)?;
        let calls = self.calls(owner)?;
        if calls.is_empty() && edit.kind != "custom" && edit.kind != "interface" {
            return Err(CALL);
        }
        Ok(())
    }
    pub(super) fn custom(&self, edit: &SubgraphEdit) -> Result<ShaderPatch> {
        self.name(&edit.name)?;
        let code = edit.source.trim();
        if code.is_empty() || code.len() > 16384 || code.contains('#') {
            return Err("Enter a single GLSL helper of at most 16 KiB.");
        }
        let graph = edit_graph(code, None)?;
        if graph.incomplete
            || graph.truncated
            || graph.nodes.first().is_none_or(|n| {
                n.bytes != (0..code.len())
                    || n.function.as_ref().is_none_or(|f| f.name != edit.name)
            })
        {
            return Err(
                "Check GLSL syntax and the function name. Enter exactly one complete definition.",
            );
        }
        let pos = self
            .graph
            .nodes
            .iter()
            .find(|n| {
                n.function
                    .as_ref()
                    .is_some_and(|f| matches!(f.name.as_str(), "effect" | "position" | "main"))
            })
            .map_or(self.source.len(), |n| n.bytes.start);
        let nl = self.nl;
        let code = code.replace("\r\n", "\n").replace('\n', nl);
        self.patch(vec![(pos..pos, format!("{nl}{code}{nl}{nl}"))])
    }

    // Reparse the inserted statement to check the exact boundaries of each
    // argument. A typed outer call alone cannot rule out a side effect or
    // a closing parenthesis that turns part of the input into a sibling.
    pub(super) fn verify_instance(&self, edit: &SubgraphEdit, span: Range<usize>) -> Result<()> {
        let call = self
            .graph
            .nodes
            .iter()
            .position(|n| {
                span.contains(&n.bytes.start)
                    && n.callee.is_some_and(|i| {
                        self.n(i)
                            .function
                            .as_ref()
                            .is_some_and(|f| f.name == edit.name)
                    })
            })
            .ok_or(CALL)?;
        let f = self.function(self.n(call).callee.ok_or(CALL)?)?;
        let mut given = edit.arguments.iter();
        for (&arg, p) in self.args(call)?.iter().zip(&f.ports) {
            if p.role == "out" {
                continue;
            }
            if self.text(arg) != given.next().ok_or(CALL)?.trim() {
                return Err(CALL);
            }
            self.pure(arg)?;
            for i in std::iter::once(arg).chain(self.within(arg)) {
                if let Some(def) = self.n(i).callee {
                    self.dependencies(def)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn instance(&self, index: usize, edit: &SubgraphEdit) -> Result<ShaderPatch> {
        let owner = self.n(index).callee.unwrap_or(index);
        let f = self.function(owner)?;
        if f.name != edit.name || f.ports.len() > 32 {
            return Err(CALL);
        }
        self.dependencies(owner)?;
        let dest = self.index(&edit.target)?;
        if dest <= owner || self.n(dest).function.is_none() {
            return Err(RECURSIVE);
        }
        let stmt = *self.statements(dest)?.last().ok_or(UNSAFE)?;
        if self.n(stmt).kind != "return_statement" {
            return Err("Choose a function ending in a return statement.");
        }
        let mut given = edit.arguments.iter();
        let mut args = vec![];
        let mut used = BTreeSet::new();
        let mut lines = vec![];
        for p in &f.ports {
            if p.role == "out" {
                let name = self.fresh("tuaOutput", &mut used);
                lines.push(format!("{} {name};", p.ty));
                args.push(name);
            } else {
                let value = given.next().ok_or(CALL)?.trim();
                if value.is_empty()
                    || value.len() > 128
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_ .,+-()".contains(&b))
                    || value.contains("++")
                    || value.contains("--")
                {
                    return Err("Enter typed literals, constructors or in-scope values.");
                }
                args.push(value.to_owned());
            }
        }
        if given.next().is_some() {
            return Err(CALL);
        }
        let key = self.fresh("tuaResult", &mut used);
        lines.push(format!(
            "{} {key} = {}({});",
            f.output.as_ref().unwrap(),
            f.name,
            args.join(", ")
        ));
        let start = self.n(stmt).bytes.start;
        lines.push(String::new());
        self.patch(vec![(
            start..start,
            lines.join(&format!("{}{}", self.nl, self.indent(start))),
        )])
    }

    pub(super) fn detach(&self, call: usize, edit: &SubgraphEdit) -> Result<ShaderPatch> {
        self.name(&edit.name)?;
        let owner = self.n(call).callee.ok_or(CALL)?;
        if !self.calls(owner)?.contains(&call) {
            return Err(CALL);
        }
        let deps = self.dependencies(owner)?;
        let mut names: BTreeMap<usize, String> = BTreeMap::new();
        let mut used = BTreeSet::from([edit.name.clone()]);
        let mut block = String::new();
        for d in deps {
            let f = self.function(d)?;
            let fresh = if d == owner {
                edit.name.clone()
            } else {
                self.fresh("tuaPrivate", &mut used)
            };
            let mut body = self.text(d).to_owned();
            let start = self.n(d).bytes.start;
            let sig = self.children[d][0];
            let mut replacements = vec![];
            for i in self.within(d) {
                let n = self.n(i);
                if n.kind != "identifier" {
                    continue;
                }
                if n.parent == Some(sig) && self.text(i) == f.name {
                    replacements.push((n.bytes.clone(), fresh.clone()));
                } else if let Some(dep) = n.parent.and_then(|c| self.n(c).callee) {
                    replacements.push((
                        n.bytes.clone(),
                        names.get(&dep).ok_or(RECURSIVE)?.to_owned(),
                    ));
                }
            }
            for (r, text) in replacements.into_iter().rev() {
                body.replace_range(r.start - start..r.end - start, &text);
            }
            names.insert(d, fresh);
            block.push_str(&body);
            block.push_str(self.nl);
            block.push_str(self.nl);
        }
        let caller = self.ancestor(call, "function_definition")?;
        let start = self.n(caller).bytes.start;
        let mut patch = self.patch(vec![
            (start..start, block),
            (
                self.n(self.children[call][0]).bytes.clone(),
                edit.name.clone(),
            ),
        ])?;
        // Clones are emitted in definition order immediately before the
        // caller. Renaming changes lengths but preserves the syntax trees.
        // Keep the whole caller: even an untouched sibling can acquire a
        // different layout key when two identical calls become distinct.
        patch.mapped_nodes = names
            .into_keys()
            .chain([caller])
            .flat_map(|root| std::iter::once(root).chain(self.within(root)))
            .zip(caller..)
            .collect();
        Ok(patch)
    }

    pub(super) fn interface(&self, index: usize, edit: &SubgraphEdit) -> Result<ShaderPatch> {
        let owner = self.n(index).callee.unwrap_or(index);
        let f = self.function(owner)?;
        self.dependencies(owner)?;
        let calls = self.calls(owner)?;
        if f.name != edit.name {
            self.name(&edit.name)?;
        }
        if f.ports.len() != edit.ports.len()
            || edit.ports.len() > 32
            || edit.replace_inputs.iter().any(|&i| {
                i >= f.ports.len()
                    || edit.ports[i].role != "control"
                    || !(f.ports[i].role == "input"
                        || (f.ports[i].role == "control" && f.ports[i].ty != edit.ports[i].ty))
            })
        {
            return Err(CALL);
        }
        let sig = self.children[owner][0];
        let mut edits = vec![];
        let mut seen = BTreeSet::from([edit.name.as_str()]);
        let mut renames = BTreeMap::new();
        for (old, new) in f.ports.iter().zip(&edit.ports) {
            if !new.valid()
                || !seen.insert(&new.name)
                || (old.role == "out") != (new.role == "out")
                || old.role == "out" && old.ty != new.ty
            {
                return Err(
                    "Use distinct names and compatible input, control, texture or out roles.",
                );
            }
            if old.name != new.name {
                self.name(&new.name)?;
                renames.insert(old.name.as_str(), new.name.as_str());
            }
        }
        let params = edit
            .ports
            .iter()
            .map(Parameter::declaration)
            .collect::<Vec<_>>()
            .join(", ");
        let signature = format!("{} {}({params})", f.output.as_ref().unwrap(), edit.name);
        if self
            .within(sig)
            .any(|i| self.n(i).kind == "comment" && !self.text(i).starts_with("/*tua:control="))
        {
            return Err("Preserve annotated signatures in GLSL.");
        }
        edits.push((self.n(sig).bytes.clone(), signature));
        for i in self.within(owner).filter(|&i| {
            self.n(i).bytes.start >= self.n(sig).bytes.end && self.n(i).kind == "identifier"
        }) {
            if let Some(name) = renames.get(self.text(i)) {
                edits.push((self.n(i).bytes.clone(), name.to_string()));
            }
        }
        for call in calls {
            if f.name != edit.name {
                edits.push((
                    self.n(self.children[call][0]).bytes.clone(),
                    edit.name.clone(),
                ));
            }
            for (i, ((old, new), &arg)) in f
                .ports
                .iter()
                .zip(&edit.ports)
                .zip(self.args(call)?)
                .enumerate()
            {
                let replace = edit.replace_inputs.contains(&i);
                let follows_default = old.role == "control"
                    && new.role == "control"
                    && old.default != new.default
                    && old.default == self.text(arg);
                if old.ty != new.ty && !replace {
                    return Err(
                        "Changing the type requires explicitly replacing existing arguments.",
                    );
                }
                if replace || follows_default {
                    if new.role != "control" || !literal(&old.ty, self.text(arg)) {
                        return Err(
                            "A connected or computed argument cannot be replaced by a default.",
                        );
                    }
                    edits.push((self.n(arg).bytes.clone(), new.default.clone()));
                }
            }
        }
        self.patch(edits)
    }
}
