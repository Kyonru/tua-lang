use super::*;

impl Context<'_> {
    // Move only complete expressions. Captures must have a resolved type and
    // binding, and each initializer must be evaluated at its old position.
    fn captures(&self, roots: &[usize], region: Range<usize>) -> Result<Vec<(String, String)>> {
        let mut inputs = Vec::new();
        for &root in roots {
            self.pure(root)?;
            for idx in std::iter::once(root).chain(self.within(root)) {
                let n = self.n(idx);
                // The new function can read a value macro by its name.
                if n.kind != "identifier"
                    || n.constant.is_some()
                    || n.parent.is_some_and(|p| self.n(p).kind == "function_call")
                {
                    continue;
                }
                let s = n.socket.ok_or(UNSAFE)?;
                if s.binding
                    .is_some_and(|b| region.contains(&self.n(b).bytes.start))
                {
                    continue;
                }
                let capture = (s.ty.to_owned(), self.text(idx).to_owned());
                if !inputs.contains(&capture) {
                    inputs.push(capture);
                }
            }
        }
        Ok(inputs)
    }

    pub(super) fn extract(&self, edit: &SubgraphEdit) -> Result<ShaderPatch> {
        self.name(&edit.name)?;
        if !(1..=64).contains(&edit.selection.len()) {
            return Err("Select up to 64 connected operations.");
        }
        let mut ids = edit
            .selection
            .iter()
            .map(|id| self.index(id))
            .collect::<Result<Vec<_>>>()?;
        ids.sort_unstable();
        let mut roots: Vec<usize> = Vec::new();
        for i in ids {
            if !roots
                .last()
                .is_some_and(|&r| self.n(r).bytes.contains(&self.n(i).bytes.start))
            {
                roots.push(i);
            }
        }
        let owner = self.ancestor(roots[0], "function_definition")?;
        let statements = self.statements(owner)?;
        let nl = self.nl;
        let name = &edit.name;
        let insert = self.n(owner).bytes.start;
        let mut used = BTreeSet::new();
        // Declaration cards and their initializer cards identify the same
        // value. Never absorb an intervening, unselected statement.
        let locals = roots
            .iter()
            .map(|&i| {
                let stmt = self.ancestor(i, "local_declaration").ok()?;
                let (ty, key, value) = self.local(stmt).ok()?;
                let value = value?;
                (stmt == i || value == i).then_some((stmt, ty, key, value))
            })
            .collect::<Option<Vec<_>>>();
        let mut extra = vec![];
        // Record offsets as we emit the body. Equal expressions in different
        // argument slots or initializers must keep distinct identities.
        let mut moved = Vec::new();
        let (range, results, inputs, body) = if let Some(locals) = locals {
            let first = locals[0].0;
            let pos = statements.iter().position(|&s| s == first).ok_or(UNSAFE)?;
            if !locals
                .iter()
                .enumerate()
                .all(|(j, item)| statements.get(pos + j) == Some(&item.0))
            {
                return Err("Select consecutive local declarations in the same function.");
            }
            let span = self.n(first).bytes.start..self.n(locals.last().unwrap().0).bytes.end;
            let mut values = vec![];
            let mut results = vec![];
            for &(_, ty, key, value) in &locals {
                if self.n(value).socket.is_none_or(|s| s.ty != self.text(ty)) {
                    return Err(UNSAFE);
                }
                values.push(value);
                let mut escapes = false;
                for j in self.within(owner).filter(|&j| {
                    j != key && self.n(j).kind == "identifier" && self.text(j) == self.text(key)
                }) {
                    let s = self
                        .n(j)
                        .socket
                        .filter(|s| s.binding == Some(value))
                        .ok_or(UNSAFE)?;
                    if self.n(j).bytes.start >= span.end {
                        let read_field = self.n(j).parent.is_some_and(|p| {
                            self.n(p).kind == "field_expression"
                                && self.n(p).socket.is_some_and(|field| field.input)
                        });
                        if !s.input && !read_field {
                            return Err(UNSAFE);
                        }
                        escapes = true;
                    }
                }
                if escapes {
                    results.push((self.text(ty).to_string(), self.text(key).to_string()));
                }
            }
            if results.is_empty() {
                return Err("Select a value used outside the selection.");
            }
            let inputs = self.captures(&values, span.clone())?;
            moved.push((first, span.end, 0));
            let body = self.source[span.clone()].to_string();
            (span, results, inputs, body)
        } else {
            let first = self.n(roots[0]).socket.filter(|s| s.input).ok_or(UNSAFE)?;
            let stmt = *statements
                .iter()
                .find(|&&i| self.n(i).bytes.start == first.statement)
                .ok_or(UNSAFE)?;
            let text = self.text(stmt);
            if !matches!(self.n(stmt).kind, "return_statement" | "local_declaration")
                || text.contains('?')
                || text.contains("&&")
                || text.contains("||")
                || self.within(stmt).any(|i| {
                    matches!(
                        self.n(i).kind,
                        "update_expression" | "assignment_expression"
                    ) || self.n(i).kind == "function_call"
                        && self.n(i).builtin.is_none()
                        && self.n(i).parameters.is_none()
                        && self.n(i).callee.is_none()
                })
            {
                return Err(UNSAFE);
            }
            // Moving part of a statement ahead of a sibling call is safe
            // only when that call and its dependencies are also pure.
            let value = *self.children[stmt].last().ok_or(UNSAFE)?;
            let value = if self.n(stmt).kind == "local_declaration" {
                self.local(stmt)?.2.ok_or(UNSAFE)?
            } else {
                value
            };
            self.pure(value)?;
            for i in self.within(stmt) {
                if let Some(def) = self.n(i).callee {
                    self.dependencies(def)?;
                }
            }
            let span = first.statement..first.statement;
            let inputs = self.captures(&roots, span.clone())?;
            let mut results = vec![];
            let mut body = String::new();
            for &i in &roots {
                let s = self
                    .n(i)
                    .socket
                    .filter(|s| s.input && s.statement == first.statement && value_type(s.ty))
                    .ok_or(UNSAFE)?;
                let local = self.fresh("tuaResult", &mut used);
                if !body.is_empty() {
                    body.push_str(&format!("{nl}    "));
                }
                body.push_str(&format!("{} {local} = ", s.ty));
                moved.push((i, self.n(i).bytes.end, body.len()));
                body.push_str(self.text(i));
                body.push(';');
                extra.push((self.n(i).bytes.clone(), local.clone()));
                results.push((s.ty.to_owned(), local));
            }
            (span, results, inputs, body)
        };
        let mut params = inputs
            .iter()
            .map(|(ty, key)| format!("{ty} {key}"))
            .collect::<Vec<_>>();
        let mut args = inputs.into_iter().map(|(_, key)| key).collect::<Vec<_>>();
        let mut lines = vec![];
        let (ty, key) = &results[0];
        let mut helper = body;
        for (t, k) in &results[1..] {
            let port = self.fresh("tuaOut", &mut used);
            params.push(format!("out {t} {port}"));
            args.push(k.clone());
            helper.push_str(&format!("{nl}    {port} = {k};"));
            lines.push(format!("{t} {k};"));
        }
        let header = format!("{ty} {name}({}){nl}{{{nl}    ", params.join(", "));
        helper = format!("{header}{helper}{nl}    return {key};{nl}}}{nl}{nl}");
        lines.push(format!("{ty} {key} = {name}({});", args.join(", ")));
        if range.is_empty() {
            lines.push(String::new());
        }
        let separator = format!("{nl}{}", self.indent(range.start));
        extra.push((insert..insert, helper));
        extra.push((range, lines.join(&separator)));
        let mut patch = self.patch(extra)?;
        for (first, end, offset) in moved {
            let base = self.n(first).bytes.start;
            for n in self.graph.nodes[first..]
                .iter()
                .take_while(|n| n.bytes.start < end)
            {
                let start = header.len() + offset + (n.bytes.start - base);
                patch
                    .extracted_ranges
                    .push((n.id.clone(), n.kind, start..start + n.bytes.len()));
            }
        }
        Ok(patch)
    }
}
