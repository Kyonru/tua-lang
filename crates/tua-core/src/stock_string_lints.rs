//! Literal checks for the stock Lua and LuaJIT string library.

pub(crate) fn validate_printf_format(format: &[u8]) -> Option<String> {
    let mut characters = format.iter().copied().map(char::from).peekable();
    while let Some(character) = characters.next() {
        if character != '%' {
            continue;
        }
        if characters.next_if_eq(&'%').is_some() {
            continue;
        }

        while characters
            .peek()
            .is_some_and(|character| "-+ #0".contains(*character))
        {
            characters.next();
        }

        let mut width_digits = 0usize;
        while characters.peek().is_some_and(char::is_ascii_digit) && width_digits < 2 {
            characters.next();
            width_digits += 1;
        }

        if characters.next_if_eq(&'.').is_some() {
            let mut precision_digits = 0usize;
            while characters.peek().is_some_and(char::is_ascii_digit) && precision_digits < 2 {
                characters.next();
                precision_digits += 1;
            }
        }
        if characters.peek().is_some_and(char::is_ascii_digit) {
            return Some("format width or precision exceeds two digits".to_owned());
        }

        let Some(specifier) = characters.next() else {
            return Some("unfinished format specifier".to_owned());
        };
        if !"aAcdiouxXeEfgGqsp".contains(specifier) {
            return Some(format!("invalid format specifier `%{specifier}`"));
        }
    }
    None
}

pub(crate) fn validate_lua_pattern(bytes: &[u8]) -> Result<usize, String> {
    const MAGIC: &[u8] = b"^$()%.[]*+-?)";
    const CLASSES: &[u8] = b"acdglpsuwxz";

    let mut open_captures = Vec::new();
    let mut total_captures = 0usize;
    let mut index = 0usize;

    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                index += 1;
                let Some(&escaped) = bytes.get(index) else {
                    return Err("unfinished character class".to_owned());
                };

                if escaped.is_ascii_digit() {
                    if escaped == b'0' {
                        return Err("capture references must be between `%1` and `%9`".to_owned());
                    }

                    let capture = usize::from(escaped - b'0');
                    if capture > total_captures {
                        return Err(format!("capture reference `%{capture}` does not exist"));
                    }
                    if open_captures.contains(&capture) {
                        return Err(format!(
                            "capture reference `%{capture}` must refer to a closed capture"
                        ));
                    }
                } else if escaped.is_ascii_alphabetic() {
                    match escaped {
                        b'b' => {
                            if index + 2 >= bytes.len() {
                                return Err(
                                    "balanced match `%b` requires two delimiter characters"
                                        .to_owned(),
                                );
                            }
                            index += 2;
                        }
                        b'f' if bytes.get(index + 1) != Some(&b'[') => {
                            return Err(
                                "frontier pattern `%f` must be followed by a character class"
                                    .to_owned(),
                            );
                        }
                        b'f' => {}
                        class if !CLASSES.contains(&class.to_ascii_lowercase()) => {
                            return Err(format!(
                                "unknown character class `%{}`",
                                char::from(escaped)
                            ));
                        }
                        _ => {}
                    }
                } else if !MAGIC.contains(&escaped) {
                    return Err(format!(
                        "`%{}` does not escape a Lua pattern magic character",
                        char::from(escaped)
                    ));
                }
            }
            b'[' => {
                let mut end = index + 1;

                if bytes.get(end) == Some(&b'^') {
                    end += 1;
                }
                if bytes.get(end) == Some(&b']') {
                    end += 1;
                }

                while end < bytes.len() && bytes[end] != b']' {
                    if bytes[end] == b'%' && end + 1 < bytes.len() {
                        end += 1;
                    }
                    end += 1;
                }

                if end == bytes.len() {
                    return Err("character class is missing a closing `]`".to_owned());
                }

                validate_lua_pattern_set(&bytes[index + 1..end], MAGIC, CLASSES)?;
                index = end;
            }
            b'(' => {
                total_captures += 1;
                open_captures.push(total_captures);
            }
            b')' => {
                open_captures
                    .pop()
                    .ok_or_else(|| "unexpected `)` without a matching `(`".to_owned())?;
            }
            _ => {}
        }

        index += 1;
    }

    if !open_captures.is_empty() {
        Err("capture is missing a closing `)`".to_owned())
    } else {
        Ok(total_captures)
    }
}

fn validate_lua_pattern_set(set: &[u8], magic: &[u8], classes: &[u8]) -> Result<(), String> {
    let mut index = 0usize;

    while index < set.len() {
        if set[index] == b'%' {
            index += 1;
            let Some(&escaped) = set.get(index) else {
                return Err("unfinished character class".to_owned());
            };

            if escaped.is_ascii_digit() {
                return Err("character classes cannot contain capture references".to_owned());
            }
            if escaped.is_ascii_alphabetic() {
                if !classes.contains(&escaped.to_ascii_lowercase()) {
                    return Err(format!(
                        "unknown character class `%{}`",
                        char::from(escaped)
                    ));
                }
            } else if !magic.contains(&escaped) {
                return Err(format!(
                    "`%{}` does not escape a Lua pattern magic character",
                    char::from(escaped)
                ));
            }

            if set.get(index + 1) == Some(&b'-') {
                return Err("character ranges cannot include character classes".to_owned());
            }
        } else if set[index] == b'-' && set.get(index + 1) == Some(&b'%') {
            return Err("character ranges cannot include character classes".to_owned());
        }

        index += 1;
    }

    Ok(())
}

pub(crate) fn validate_lua_replacement(bytes: &[u8], captures: Option<usize>) -> Option<String> {
    let mut index = 0usize;

    while index < bytes.len() {
        if bytes[index] != b'%' {
            index += 1;
            continue;
        }

        index += 1;
        let Some(&escaped) = bytes.get(index) else {
            return Some("unfinished `%` replacement".to_owned());
        };
        if escaped.is_ascii_digit() && escaped != b'0' {
            let capture = usize::from(escaped - b'0');
            if captures.is_some_and(|count| capture > count) {
                return Some(format!("capture reference `%{capture}` does not exist"));
            }
        }

        index += 1;
    }

    None
}
