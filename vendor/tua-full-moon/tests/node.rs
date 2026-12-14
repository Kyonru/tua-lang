use full_moon::{node::Node, parse};

#[test]
fn surrounding_trivia() {
    let ast = parse(include_str!("cases/pass/local-assignment-5/source.lua")).unwrap();
    let stmt = ast.nodes().stmts().nth(1);

    let (prev, _) = stmt.surrounding_trivia();

    let mut prev = prev.into_iter();
    assert_eq!(prev.next().unwrap().to_string(), "-- Then a comment");
    assert_eq!(prev.next().unwrap().to_string(), "\n");
    assert_eq!(prev.next(), None);
}

#[test]
fn test_similar() {
    let ast = parse("local x = 1; --[[ uh oh, filler ]] local x = 1; local x = 2;").unwrap();
    let stmts = ast.nodes().stmts().collect::<Vec<_>>();

    assert!(stmts[0].similar(stmts[1]));
    assert!(stmts[1].similar(stmts[0]));
    assert!(!stmts[0].similar(stmts[2]));
}

#[test]
fn test_tokens_collect() {
    let source = parse("local abcd = 1").unwrap();
    let tokens = source.nodes().tokens();
    assert_eq!(tokens.count(), 4);
}

#[test]
fn test_tokens_back() {
    let source = parse("local abcd = 1").unwrap();
    let mut tokens = source.nodes().tokens();
    assert_eq!(tokens.next_back().unwrap().to_string(), "1");
}

#[test]
fn surrounding_trivia_of_single_token_preserves_both_sides() {
    use full_moon::tokenizer::{Token, TokenReference, TokenType};
    let token = TokenReference::new(
        vec![Token::new(TokenType::SingleLineComment {
            comment: " before".into(),
        })],
        Token::new(TokenType::Identifier {
            identifier: "field".into(),
        }),
        vec![Token::new(TokenType::MultiLineComment {
            blocks: 0,
            comment: " after ".into(),
        })],
    );
    let (leading, trailing) = token.surrounding_trivia();
    assert_eq!(leading, token.leading_trivia().collect::<Vec<_>>());
    assert_eq!(trailing, token.trailing_trivia().collect::<Vec<_>>());
}

#[cfg(feature = "luau")]
#[test]
fn recovered_type_suffix_does_not_panic_at_lexer_end() {
    use full_moon::{parse_fallible, LuaVersion};

    for source in ["local value: number", "local value: number\u{a7}"] {
        let result = parse_fallible(source, LuaVersion::luau()).into_result();
        if source.ends_with('\u{a7}') {
            assert!(result.is_err());
        } else {
            assert!(result.is_ok());
        }
    }
}

#[cfg(feature = "luau")]
mod stock_word_boundaries {
    use full_moon::{ast::LuaVersion, parse_fallible};

    #[test]
    fn contextual_words_remain_ordinary_identifiers() {
        let source = "local is, class, protocol, enum, import = 1, 2, 3, 4, 5\nreturn is + class + protocol + enum + import\n";
        for version in [LuaVersion::lua51(), LuaVersion::luau()] {
            assert_eq!(
                parse_fallible(source, version)
                    .into_result()
                    .unwrap()
                    .to_string(),
                source
            );
        }
    }

    #[test]
    fn ordinary_ascii_word_separators_round_trip() {
        let source = "local\x0bvalue =\x0c 1\nreturn value\n";
        for version in [LuaVersion::lua51(), LuaVersion::luau()] {
            assert_eq!(
                parse_fallible(source, version)
                    .into_result()
                    .unwrap()
                    .to_string(),
                source
            );
        }
    }
}
