//! Lexical analysis for Jack, corresponding to the tokenizer stage in Chapter 10.
//!
//! The tokenizer turns source text into a stream of keywords, symbols, identifiers,
//! integer constants, and string constants, ignoring whitespace and comments. Each
//! token retains its source position so later syntax and semantic errors can point
//! back to the input.

use super::CompileError;

/// A Jack token and its 1-based position in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

/// The lexical category and value of a Jack token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Keyword(String),
    JackSymbol(char),
    Identifier(String),
    IntegerConstant(u16),
    StringConstant(String),
}

/// Converts Jack source text into tokens, ignoring whitespace and comments.
pub fn tokenize(source: &str) -> Result<Vec<Token>, CompileError> {
    Scanner::new(source).tokenize()
}

struct Scanner {
    characters: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
}

impl Scanner {
    fn new(source: &str) -> Self {
        Self {
            characters: source.chars().collect(),
            index: 0,
            line: 1,
            column: 1,
        }
    }

    fn tokenize(mut self) -> Result<Vec<Token>, CompileError> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace_and_comments()?;
            let Some(character) = self.current() else {
                return Ok(tokens);
            };

            let line = self.line;
            let column = self.column;

            if is_identifier_start(character) {
                tokens.push(self.read_identifier(line, column));
            } else if character.is_ascii_digit() {
                tokens.push(self.read_integer(line, column)?);
            } else if character == '"' {
                tokens.push(self.read_string(line, column)?);
            } else if is_jack_symbol(character) {
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::JackSymbol(character),
                    line,
                    column,
                });
            } else {
                return Err(CompileError::new(
                    line,
                    column,
                    format!("invalid character {character:?}"),
                ));
            }
        }
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), CompileError> {
        loop {
            while let Some(character) = self.current() {
                if !character.is_whitespace() {
                    break;
                }
                self.advance();
            }

            if self.current() != Some('/') {
                return Ok(());
            }

            match self.next_character() {
                Some('/') => self.skip_line_comment(),
                Some('*') => self.skip_block_comment()?,
                _ => return Ok(()),
            }
        }
    }

    fn skip_line_comment(&mut self) {
        self.advance();
        self.advance();

        while let Some(character) = self.current() {
            if character == '\n' || character == '\r' {
                break;
            }
            self.advance();
        }
    }

    fn skip_block_comment(&mut self) -> Result<(), CompileError> {
        let line = self.line;
        let column = self.column;
        self.advance();
        self.advance();

        loop {
            match (self.current(), self.next_character()) {
                (Some('*'), Some('/')) => {
                    self.advance();
                    self.advance();
                    return Ok(());
                }
                (Some(_), _) => {
                    self.advance();
                }
                (None, _) => {
                    return Err(CompileError::new(
                        line,
                        column,
                        "unterminated block comment".to_owned(),
                    ));
                }
            }
        }
    }

    fn read_identifier(&mut self, line: usize, column: usize) -> Token {
        let mut value = String::new();

        while let Some(character) = self.current() {
            if !is_identifier_part(character) {
                break;
            }
            value.push(character);
            self.advance();
        }

        let kind = if is_keyword(&value) {
            TokenKind::Keyword(value)
        } else {
            TokenKind::Identifier(value)
        };

        Token { kind, line, column }
    }

    fn read_integer(&mut self, line: usize, column: usize) -> Result<Token, CompileError> {
        let mut value = String::new();

        while let Some(character) = self.current() {
            if !character.is_ascii_digit() {
                break;
            }
            value.push(character);
            self.advance();
        }

        let integer = value.parse::<u16>().ok().filter(|value| *value <= 32767);
        match integer {
            Some(value) => Ok(Token {
                kind: TokenKind::IntegerConstant(value),
                line,
                column,
            }),
            None => Err(CompileError::new(
                line,
                column,
                "integer constant must be between 0 and 32767".to_owned(),
            )),
        }
    }

    fn read_string(&mut self, line: usize, column: usize) -> Result<Token, CompileError> {
        self.advance();
        let mut value = String::new();

        loop {
            match self.current() {
                Some('"') => {
                    self.advance();
                    return Ok(Token {
                        kind: TokenKind::StringConstant(value),
                        line,
                        column,
                    });
                }
                Some('\n' | '\r') => {
                    return Err(CompileError::new(
                        self.line,
                        self.column,
                        "string constant cannot contain a newline".to_owned(),
                    ));
                }
                Some(character) => {
                    value.push(character);
                    self.advance();
                }
                None => {
                    return Err(CompileError::new(
                        line,
                        column,
                        "unterminated string constant".to_owned(),
                    ));
                }
            }
        }
    }

    fn current(&self) -> Option<char> {
        self.characters.get(self.index).copied()
    }

    fn next_character(&self) -> Option<char> {
        self.characters.get(self.index + 1).copied()
    }

    fn advance(&mut self) {
        // If current is last character, return
        let Some(character) = self.current() else {
            return;
        };

        // treats \r\n as one line break, and handles either character alone as a line break too
        // If newline characters, increment index, line, reset column to 1
        // otherwise increment index and column
        if character == '\r' {
            self.index += 1;
            // \r\n
            if self.current() == Some('\n') {
                self.index += 1;
            }
            // \r
            self.line += 1;
            self.column = 1;
            // \n
        } else if character == '\n' {
            self.index += 1;
            self.line += 1;
            self.column = 1;
            // non-newline
        } else {
            self.index += 1;
            self.column += 1;
        }
    }
}

fn is_identifier_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

fn is_identifier_part(character: char) -> bool {
    is_identifier_start(character) || character.is_ascii_digit()
}

fn is_jack_symbol(character: char) -> bool {
    matches!(
        character,
        '{' | '}'
            | '('
            | ')'
            | '['
            | ']'
            | '.'
            | ','
            | ';'
            | '+'
            | '-'
            | '*'
            | '/'
            | '&'
            | '|'
            | '<'
            | '>'
            | '='
            | '~'
    )
}

fn is_keyword(value: &str) -> bool {
    matches!(
        value,
        "class"
            | "constructor"
            | "function"
            | "method"
            | "int"
            | "boolean"
            | "char"
            | "void"
            | "var"
            | "static"
            | "field"
            | "let"
            | "do"
            | "if"
            | "else"
            | "while"
            | "return"
            | "true"
            | "false"
            | "null"
            | "this"
    )
}

#[cfg(test)]
mod tests {
    use super::{Token, TokenKind, tokenize};
    use crate::jack_language::CompileError;

    #[test]
    fn tokenizes_each_token_kind() {
        let tokens = tokenize("class Example { let count = 32767; do f(\"Hi\"); }").unwrap();

        assert_eq!(
            tokens,
            vec![
                token(TokenKind::Keyword("class".to_owned()), 1, 1),
                token(TokenKind::Identifier("Example".to_owned()), 1, 7),
                token(TokenKind::JackSymbol('{'), 1, 15),
                token(TokenKind::Keyword("let".to_owned()), 1, 17),
                token(TokenKind::Identifier("count".to_owned()), 1, 21),
                token(TokenKind::JackSymbol('='), 1, 27),
                token(TokenKind::IntegerConstant(32767), 1, 29),
                token(TokenKind::JackSymbol(';'), 1, 34),
                token(TokenKind::Keyword("do".to_owned()), 1, 36),
                token(TokenKind::Identifier("f".to_owned()), 1, 39),
                token(TokenKind::JackSymbol('('), 1, 40),
                token(TokenKind::StringConstant("Hi".to_owned()), 1, 41),
                token(TokenKind::JackSymbol(')'), 1, 45),
                token(TokenKind::JackSymbol(';'), 1, 46),
                token(TokenKind::JackSymbol('}'), 1, 48),
            ]
        );
    }

    #[test]
    fn ignores_whitespace_and_all_comment_forms() {
        let tokens =
            tokenize("// line comment\r\nclass /* block comment */ Example /** API comment */ { }")
                .unwrap();

        assert_eq!(
            tokens,
            vec![
                token(TokenKind::Keyword("class".to_owned()), 2, 1),
                token(TokenKind::Identifier("Example".to_owned()), 2, 27),
                token(TokenKind::JackSymbol('{'), 2, 54),
                token(TokenKind::JackSymbol('}'), 2, 56),
            ]
        );
    }

    #[test]
    fn tracks_positions_across_newlines() {
        let tokens = tokenize("class A {\n  return;\r\n}").unwrap();

        assert_eq!(tokens[3].line, 2);
        assert_eq!(tokens[3].column, 3);
        assert_eq!(tokens[5].line, 3);
        assert_eq!(tokens[5].column, 1);
    }

    #[test]
    fn rejects_invalid_characters_with_location() {
        let error = tokenize("class A {\n  #\n}").unwrap_err();

        assert_eq!(
            error,
            CompileError::new(2, 3, "invalid character '#'".to_owned())
        );
    }

    #[test]
    fn rejects_unterminated_comments_and_strings() {
        let comment_error = tokenize("/* comment").unwrap_err();
        assert_eq!(comment_error.line, 1);
        assert_eq!(comment_error.column, 1);
        assert!(comment_error.message.contains("unterminated"));

        let string_error = tokenize("\"unfinished").unwrap_err();
        assert_eq!(string_error.line, 1);
        assert_eq!(string_error.column, 1);
        assert!(string_error.message.contains("unterminated"));

        let newline_error = tokenize("\"first\nsecond\"").unwrap_err();
        assert_eq!(newline_error.line, 1);
        assert_eq!(newline_error.column, 7);
        assert!(newline_error.message.contains("newline"));
    }

    #[test]
    fn rejects_integer_constants_outside_the_jack_range() {
        let error = tokenize("32768").unwrap_err();

        assert_eq!(error.line, 1);
        assert_eq!(error.column, 1);
        assert!(error.message.contains("0 and 32767"));
        assert!(tokenize(&"9".repeat(100)).is_err());
    }

    fn token(kind: TokenKind, line: usize, column: usize) -> Token {
        Token { kind, line, column }
    }
}
