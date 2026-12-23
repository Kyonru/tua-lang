//! Name the closest valid choice in two upstream Luau type errors whose
//! messages already list every choice: a missing key in a table type printed
//! in full, and a string literal outside a union of string literals. Input
//! action names and generated level prefab keys reach both.

/// The message with a closing suggestion, or `None` when Luau already made
/// one, the message lists no choices, or no choice is close.
pub(super) fn with_suggestion(message: &str) -> Option<String> {
    if message.contains("Did you mean") {
        return None;
    }
    let best = missing_key(message).or_else(|| literal_outside_union(message))?;
    Some(format!("{message}.  Did you mean {best}?"))
}

// "Key 'tre' not found in table '{ rock: Placements, tree: Placements }'"
fn missing_key(message: &str) -> Option<String> {
    let rest = message.strip_prefix("Key '")?;
    let (key, table) = rest.split_once("' not found in table '")?;
    let table = table.strip_suffix('\'')?;
    let names = table_keys(table)?;
    closest(key, names.iter().map(String::as_str)).map(|name| format!("'{name}'"))
}

// Type '"jmp"' could not be converted into '"jump" | "left"', on one line or,
// for long types, with each type on its own indented line.
fn literal_outside_union(message: &str) -> Option<String> {
    let rest = message.strip_prefix("Type")?.trim_start();
    let (literal, rest) = quoted(rest.strip_prefix('\'')?)?;
    let rest = rest.strip_prefix('\'')?.trim_start();
    let union = rest
        .strip_prefix("could not be converted into")?
        .trim_start()
        .strip_prefix('\'')?
        .strip_suffix('\'')?;
    let members = literal_union(union)?;
    closest(&literal, members.iter().map(String::as_str)).map(|name| format!("\"{name}\""))
}

/// A double-quoted string as Luau prints it, and the text after it.
fn quoted(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('"')?.char_indices();
    let mut value = String::new();
    while let Some((index, c)) = chars.next() {
        match c {
            '"' => return Some((value, &text[index + 2..])),
            '\\' => value.push(chars.next()?.1),
            c => value.push(c),
        }
    }
    None
}

/// The members of a union made only of string literals and perhaps `nil`.
fn literal_union(text: &str) -> Option<Vec<String>> {
    let text = text
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(")?"))
        .unwrap_or(text);
    let mut members = Vec::new();
    let mut rest = text;
    loop {
        rest = if let Some(after) = rest.strip_prefix("nil") {
            after
        } else {
            let (member, after) = quoted(rest)?;
            members.push(member);
            after
        };
        if rest.is_empty() {
            return (!members.is_empty()).then_some(members);
        }
        rest = rest.strip_prefix(" | ")?;
    }
}

/// The property names of a table type printed in full, skipping indexers.
fn table_keys(text: &str) -> Option<Vec<String>> {
    let inner = text.strip_prefix('{')?.strip_suffix('}')?;
    let inner = inner
        .strip_prefix('|')
        .and_then(|i| i.strip_suffix('|'))
        .unwrap_or(inner);
    let mut keys = Vec::new();
    let (mut depth, mut start, mut in_string, mut escaped) = (0i32, 0, false, false);
    let mut fields = Vec::new();
    for (index, c) in inner.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                fields.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    fields.push(&inner[start..]);
    for field in fields {
        let field = field.trim();
        let field = field
            .strip_prefix("read ")
            .or_else(|| field.strip_prefix("write "))
            .unwrap_or(field);
        if let Some(bracketed) = field.strip_prefix('[') {
            if let Some((name, rest)) = quoted(bracketed) {
                if rest.starts_with("]:") {
                    keys.push(name);
                }
            }
        } else if let Some((name, _)) = field.split_once(':') {
            let mut chars = name.chars();
            if chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                keys.push(name.to_owned());
            }
        }
    }
    (!keys.is_empty()).then_some(keys)
}

/// Edits between two names, counting a swap of neighboring letters as one.
fn typo_distance(left: &str, right: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (left.chars().collect(), right.chars().collect());
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

/// The closest name within two edits, and within a third of the longer
/// name's length, so short names do not suggest unrelated ones.
fn closest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let length = name.chars().count();
    let (candidate, distance) = candidates
        .filter(|candidate| *candidate != name)
        .map(|candidate| (candidate, typo_distance(name, candidate)))
        .min_by_key(|(candidate, distance)| (*distance, *candidate))?;
    let longest = length.max(candidate.chars().count());
    (distance <= 2 && distance * 3 <= longest).then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::with_suggestion;

    #[test]
    fn a_missing_key_names_the_closest_listed_key() {
        let message = "Key 'tre' not found in table '{ rock: Placements, [\"sea-glass\"]: Placements, tree: Placements }'";
        assert_eq!(
            with_suggestion(message).as_deref(),
            Some(&*format!("{message}.  Did you mean 'tree'?"))
        );
        let message = "Key 'psot' not found in table '{ post: Placements, reed: Placements }'";
        assert!(with_suggestion(message)
            .unwrap()
            .ends_with("Did you mean 'post'?"));
        let message = "Key 'sea-glas' not found in table '{ rock: Placements, [\"sea-glass\"]: Placements, tree: Placements }'";
        assert!(with_suggestion(message)
            .unwrap()
            .ends_with("Did you mean 'sea-glass'?"));
        // Nested tables, functions and strings do not split fields.
        let message = "Key 'nme' not found in table '{ name: string, pos: { x: number, y: number }, f: (a: number, b: string) -> (), tag: \"a, b: c\" }'";
        assert!(with_suggestion(message)
            .unwrap()
            .ends_with("Did you mean 'name'?"));
    }

    #[test]
    fn a_literal_outside_a_union_names_the_closest_member() {
        let message = "Type '\"jmp\"' could not be converted into '\"jump\" | \"left\"'";
        assert_eq!(
            with_suggestion(message).as_deref(),
            Some(&*format!("{message}.  Did you mean \"jump\"?"))
        );
        let message = "Type\n\t'\"rocks\"'\ncould not be converted into\n\t'(\"cabin\" | \"rock\" | \"tree\")?'";
        assert!(with_suggestion(message)
            .unwrap()
            .ends_with("Did you mean \"rock\"?"));
    }

    #[test]
    fn other_messages_stay_as_they_are() {
        for message in [
            // Luau suggested already.
            "Key 'Tree' not found in table '{ tree: Placements }'.  Did you mean 'tree'?",
            // A named table type lists no keys.
            "Key 'tre' not found in table 'Placed'",
            // Nothing is close.
            "Key 'zebra' not found in table '{ rock: Placements, tree: Placements }'",
            // A one-letter change is too much to guess in a two-letter name.
            "Type '\"uq\"' could not be converted into '\"up\" | \"down\"'",
            // A union of other types.
            "Type '\"tre\"' could not be converted into '\"tree\" | number'",
            "Type 'string' could not be converted into '\"jump\" | \"left\"'",
        ] {
            assert_eq!(with_suggestion(message), None, "{message}");
        }
    }
}
