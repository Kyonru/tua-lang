use full_moon::ast::{self, Call, Expression, FunctionArgs, Index, Prefix, Suffix, Var};
use full_moon::tokenizer::{StringLiteralQuoteType, TokenReference, TokenType};

pub(crate) fn token_text(token: &TokenReference) -> String {
    token.token().to_string().trim().to_owned()
}

/// Borrow ordinary call arguments without exposing the parser's boxed storage.
pub(crate) fn anonymous_call_arguments(call: &Call) -> Option<&FunctionArgs> {
    match call {
        Call::AnonymousCall(arguments) => Some(arguments.as_ref()),
        _ => None,
    }
}

pub(crate) fn anonymous_suffix_arguments(suffix: &Suffix) -> Option<&FunctionArgs> {
    match suffix {
        Suffix::Call(call) => anonymous_call_arguments(call),
        _ => None,
    }
}

pub(crate) fn plain_field_chain_from_var(var: &Var) -> Option<Vec<String>> {
    match var {
        Var::Name(name) => Some(vec![token_text(name)]),
        Var::Expression(expression) => plain_field_chain_from_var_expression(expression),
        _ => None,
    }
}

pub(crate) fn plain_field_chain_from_var_expression(
    expression: &ast::VarExpression,
) -> Option<Vec<String>> {
    let Prefix::Name(name) = expression.prefix() else {
        return None;
    };

    let mut parts = vec![token_text(name)];

    for suffix in expression.suffixes() {
        let Suffix::Index(Index::Dot { name, .. }) = suffix else {
            return None;
        };

        parts.push(token_text(name));
    }

    Some(parts)
}

pub(crate) fn plain_field_chain_from_expression(expression: &Expression) -> Option<Vec<String>> {
    match expression {
        Expression::Var(var) => plain_field_chain_from_var(var),
        Expression::Parentheses { expression, .. }
        | Expression::TypeAssertion { expression, .. } => {
            plain_field_chain_from_expression(expression)
        }
        _ => None,
    }
}

/// Decode static Lua string contents without changing their source token spans.
pub(crate) fn string_literal_runtime_bytes(token: &TokenReference) -> Option<Vec<u8>> {
    let TokenType::StringLiteral {
        literal,
        quote_type,
        ..
    } = token.token().token_type()
    else {
        return None;
    };

    match quote_type {
        StringLiteralQuoteType::Brackets => Some(long_string_runtime_bytes(literal.as_bytes())),
        StringLiteralQuoteType::Double | StringLiteralQuoteType::Single => {
            decode_short_string_runtime_bytes(literal.as_bytes())
        }
        _ => None,
    }
}

fn long_string_runtime_bytes(literal: &[u8]) -> Vec<u8> {
    let literal = if literal.starts_with(b"\r\n") {
        &literal[2..]
    } else if literal.starts_with(b"\n") || literal.starts_with(b"\r") {
        &literal[1..]
    } else {
        literal
    };
    let mut output = Vec::with_capacity(literal.len());
    let mut index = 0;

    while index < literal.len() {
        match literal[index] {
            b'\r' => {
                if literal.get(index + 1) == Some(&b'\n') {
                    index += 1;
                }
                output.push(b'\n');
            }
            byte => output.push(byte),
        }

        index += 1;
    }

    output
}

pub(crate) fn decode_short_string_runtime_bytes(literal: &[u8]) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(literal.len());
    let mut index = 0;

    while index < literal.len() {
        if literal[index] != b'\\' {
            output.push(literal[index]);
            index += 1;
            continue;
        }

        index += 1;
        let escaped = *literal.get(index)?;

        if escaped.is_ascii_digit() {
            let start = index;
            let end = (index + 3).min(literal.len());

            while index < end && literal[index].is_ascii_digit() {
                index += 1;
            }

            let value = std::str::from_utf8(&literal[start..index])
                .ok()?
                .parse::<u16>()
                .ok()?;
            output.push(u8::try_from(value).ok()?);
            continue;
        }

        match escaped {
            b'a' => output.push(0x07),
            b'b' => output.push(0x08),
            b'f' => output.push(0x0c),
            b'n' => output.push(b'\n'),
            b'r' => output.push(b'\r'),
            b't' => output.push(b'\t'),
            b'v' => output.push(0x0b),
            b'\\' => output.push(b'\\'),
            b'"' => output.push(b'"'),
            b'\'' => output.push(b'\''),
            b'\n' => output.push(b'\n'),
            b'\r' => {
                if literal.get(index + 1) == Some(&b'\n') {
                    index += 1;
                }
                output.push(b'\n');
            }
            b'x' => {
                let high = *literal.get(index + 1)?;
                let low = *literal.get(index + 2)?;
                output.push(hex_digit(high)? * 16 + hex_digit(low)?);
                index += 2;
            }
            b'z' => {
                while literal.get(index + 1).is_some_and(u8::is_ascii_whitespace) {
                    index += 1;
                }
            }
            _ => return None,
        }

        index += 1;
    }

    Some(output)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
