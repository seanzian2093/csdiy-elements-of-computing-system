//! Recursive-descent syntax analysis for Jack, corresponding to Chapter 10.
//!
//! The parser recognizes classes, declarations, statements, calls, and expressions
//! according to the Jack grammar and returns the AST defined in [`super::ast`].
//! Chapter 10 presents XML as a testable representation of this syntax tree; this
//! implementation returns Rust AST values instead. Code generation is a separate
//! compiler stage, as introduced in Chapter 11.

use super::CompileError;
use super::ast::{
    BinaryOperator, Class, ClassVariableDeclaration, ClassVariableKind, Expression, Identifier,
    KeywordConstant, Parameter, Statement, SubroutineBody, SubroutineCall, SubroutineDeclaration,
    SubroutineKind, Type, UnaryOperator, VariableDeclaration,
};
use super::tokenizer::{Token, TokenKind, tokenize};

/// Parses one Jack class source file into a syntax tree.
///
/// Binary operators have equal precedence and are grouped from left to right. Explicit
/// parentheses are retained in the syntax tree.
pub fn parse(source: &str) -> Result<Class, CompileError> {
    let tokens = tokenize(source)?;
    let (end_line, end_column) = source_end_position(source);
    Parser::new(&tokens, end_line, end_column).parse_class()
}

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
    end_line: usize,
    end_column: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token], end_line: usize, end_column: usize) -> Self {
        Self {
            tokens,
            index: 0,
            end_line,
            end_column,
        }
    }

    fn parse_class(mut self) -> Result<Class, CompileError> {
        self.expect_keyword("class")?;
        let name = self.expect_identifier()?;
        self.expect_symbol('{')?;

        let mut class_variables = Vec::new();
        while self.at_keyword("static") || self.at_keyword("field") {
            class_variables.push(self.parse_class_variable()?);
        }

        let mut subroutines = Vec::new();
        while self.at_keyword("constructor")
            || self.at_keyword("function")
            || self.at_keyword("method")
        {
            subroutines.push(self.parse_subroutine()?);
        }

        if subroutines.is_empty() {
            return Err(self.error_expected("at least one subroutine declaration"));
        }

        self.expect_symbol('}')?;
        if !self.at_end() {
            return Err(self.error_expected("end of file"));
        }

        Ok(Class {
            name,
            class_variables,
            subroutines,
        })
    }

    fn parse_class_variable(&mut self) -> Result<ClassVariableDeclaration, CompileError> {
        let kind = if self.take_keyword("static") {
            ClassVariableKind::Static
        } else {
            self.expect_keyword("field")?;
            ClassVariableKind::Field
        };
        let var_type = self.parse_type()?;
        let names = self.parse_variable_names()?;
        self.expect_symbol(';')?;

        Ok(ClassVariableDeclaration {
            kind,
            var_type,
            names,
        })
    }

    fn parse_subroutine(&mut self) -> Result<SubroutineDeclaration, CompileError> {
        let kind = if self.take_keyword("constructor") {
            SubroutineKind::Constructor
        } else if self.take_keyword("function") {
            SubroutineKind::Function
        } else {
            self.expect_keyword("method")?;
            SubroutineKind::Method
        };

        let return_type = if self.take_keyword("void") {
            Type::Void
        } else {
            self.parse_type()?
        };
        let name = self.expect_identifier()?;

        self.expect_symbol('(')?;
        let parameters = self.parse_parameter_list()?;
        self.expect_symbol(')')?;
        let body = self.parse_subroutine_body()?;

        Ok(SubroutineDeclaration {
            kind,
            return_type,
            name,
            parameters,
            body,
        })
    }

    fn parse_parameter_list(&mut self) -> Result<Vec<Parameter>, CompileError> {
        let mut parameters = Vec::new();
        if self.at_symbol(')') {
            return Ok(parameters);
        }

        loop {
            let var_type = self.parse_type()?;
            let name = self.expect_identifier()?;
            parameters.push(Parameter { var_type, name });

            if !self.take_symbol(',') {
                return Ok(parameters);
            }
        }
    }

    fn parse_subroutine_body(&mut self) -> Result<SubroutineBody, CompileError> {
        self.expect_symbol('{')?;

        let mut variables = Vec::new();
        while self.at_keyword("var") {
            variables.push(self.parse_variable_declaration()?);
        }
        let statements = self.parse_statements()?;
        self.expect_symbol('}')?;

        Ok(SubroutineBody {
            variables,
            statements,
        })
    }

    fn parse_variable_declaration(&mut self) -> Result<VariableDeclaration, CompileError> {
        self.expect_keyword("var")?;
        let var_type = self.parse_type()?;
        let names = self.parse_variable_names()?;
        self.expect_symbol(';')?;

        Ok(VariableDeclaration { var_type, names })
    }

    fn parse_variable_names(&mut self) -> Result<Vec<Identifier>, CompileError> {
        let mut names = vec![self.expect_identifier()?];
        while self.take_symbol(',') {
            names.push(self.expect_identifier()?);
        }
        Ok(names)
    }

    fn parse_type(&mut self) -> Result<Type, CompileError> {
        let var_type = match self.current_kind().cloned() {
            Some(TokenKind::Keyword(keyword)) if keyword == "int" => {
                self.advance();
                Type::Int
            }
            Some(TokenKind::Keyword(keyword)) if keyword == "char" => {
                self.advance();
                Type::Char
            }
            Some(TokenKind::Keyword(keyword)) if keyword == "boolean" => {
                self.advance();
                Type::Boolean
            }
            Some(TokenKind::Identifier(_)) => Type::Class(self.expect_identifier()?.name),
            _ => return Err(self.error_expected("a type")),
        };
        Ok(var_type)
    }

    fn parse_statements(&mut self) -> Result<Vec<Statement>, CompileError> {
        let mut statements = Vec::new();
        while !self.at_end() && !self.at_symbol('}') {
            statements.push(self.parse_statement()?);
        }
        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, CompileError> {
        if self.take_keyword("let") {
            self.parse_let_statement()
        } else if self.take_keyword("if") {
            self.parse_if_statement()
        } else if self.take_keyword("while") {
            self.parse_while_statement()
        } else if self.take_keyword("do") {
            let call = self.parse_subroutine_call()?;
            self.expect_symbol(';')?;
            Ok(Statement::Do(call))
        } else if self.take_keyword("return") {
            self.parse_return_statement()
        } else {
            Err(self.error_expected("a statement"))
        }
    }

    fn parse_let_statement(&mut self) -> Result<Statement, CompileError> {
        let name = self.expect_identifier()?;
        let index = if self.take_symbol('[') {
            let expression = self.parse_expression()?;
            self.expect_symbol(']')?;
            Some(expression)
        } else {
            None
        };

        self.expect_symbol('=')?;
        let value = self.parse_expression()?;
        self.expect_symbol(';')?;
        Ok(Statement::Let { name, index, value })
    }

    fn parse_if_statement(&mut self) -> Result<Statement, CompileError> {
        self.expect_symbol('(')?;
        let condition = self.parse_expression()?;
        self.expect_symbol(')')?;
        self.expect_symbol('{')?;
        let then_statements = self.parse_statements()?;
        self.expect_symbol('}')?;

        let else_statements = if self.take_keyword("else") {
            self.expect_symbol('{')?;
            let statements = self.parse_statements()?;
            self.expect_symbol('}')?;
            Some(statements)
        } else {
            None
        };

        Ok(Statement::If {
            condition,
            then_statements,
            else_statements,
        })
    }

    fn parse_while_statement(&mut self) -> Result<Statement, CompileError> {
        self.expect_symbol('(')?;
        let condition = self.parse_expression()?;
        self.expect_symbol(')')?;
        self.expect_symbol('{')?;
        let statements = self.parse_statements()?;
        self.expect_symbol('}')?;
        Ok(Statement::While {
            condition,
            statements,
        })
    }

    fn parse_return_statement(&mut self) -> Result<Statement, CompileError> {
        let Some(token) = self.tokens.get(self.index.saturating_sub(1)) else {
            return Err(self.error_expected("a return statement"));
        };
        let line = token.line;
        let column = token.column;
        let expression = if self.at_symbol(';') {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect_symbol(';')?;
        Ok(Statement::Return {
            expression,
            line,
            column,
        })
    }

    fn parse_expression(&mut self) -> Result<Expression, CompileError> {
        let mut expression = self.parse_term()?;

        while let Some(operator) = self.current_binary_operator() {
            self.advance();
            let right = self.parse_term()?;
            expression = Expression::Binary {
                left: Box::new(expression),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    fn parse_term(&mut self) -> Result<Expression, CompileError> {
        match self.current_kind().cloned() {
            Some(TokenKind::IntegerConstant(value)) => {
                self.advance();
                Ok(Expression::IntegerConstant(value))
            }
            Some(TokenKind::StringConstant(value)) => {
                let Some(token) = self.current_token() else {
                    return Err(self.error_expected("a string constant"));
                };
                let line = token.line;
                let column = token.column;
                self.advance();
                Ok(Expression::StringConstant {
                    value,
                    line,
                    column,
                })
            }
            Some(TokenKind::Keyword(keyword)) => {
                let constant = match keyword.as_str() {
                    "true" => KeywordConstant::True,
                    "false" => KeywordConstant::False,
                    "null" => KeywordConstant::Null,
                    "this" => KeywordConstant::This,
                    _ => return Err(self.error_expected("an expression term")),
                };
                let Some(token) = self.current_token() else {
                    return Err(self.error_expected("a keyword constant"));
                };
                let line = token.line;
                let column = token.column;
                self.advance();
                Ok(Expression::KeywordConstant {
                    value: constant,
                    line,
                    column,
                })
            }
            Some(TokenKind::Identifier(_)) => {
                let name = self.expect_identifier()?;
                self.parse_identifier_term(name)
            }
            Some(TokenKind::JackSymbol('(')) => {
                self.advance();
                let expression = self.parse_expression()?;
                self.expect_symbol(')')?;
                Ok(Expression::Parenthesized(Box::new(expression)))
            }
            Some(TokenKind::JackSymbol(operator @ ('-' | '~'))) => {
                self.advance();
                let operand = self.parse_term()?;
                let operator = if operator == '-' {
                    UnaryOperator::Negate
                } else {
                    UnaryOperator::Not
                };
                Ok(Expression::Unary {
                    operator,
                    operand: Box::new(operand),
                })
            }
            _ => Err(self.error_expected("an expression term")),
        }
    }

    fn parse_identifier_term(&mut self, name: Identifier) -> Result<Expression, CompileError> {
        if self.take_symbol('[') {
            let index = self.parse_expression()?;
            self.expect_symbol(']')?;
            Ok(Expression::ArrayAccess {
                name,
                index: Box::new(index),
            })
        } else if self.at_symbol('(') || self.at_symbol('.') {
            Ok(Expression::Call(
                self.parse_subroutine_call_after_name(name)?,
            ))
        } else {
            Ok(Expression::Variable(name))
        }
    }

    fn parse_subroutine_call(&mut self) -> Result<SubroutineCall, CompileError> {
        let name = self.expect_identifier()?;
        self.parse_subroutine_call_after_name(name)
    }

    fn parse_subroutine_call_after_name(
        &mut self,
        first_name: Identifier,
    ) -> Result<SubroutineCall, CompileError> {
        let (receiver, name) = if self.take_symbol('.') {
            (Some(first_name), self.expect_identifier()?)
        } else {
            (None, first_name)
        };

        self.expect_symbol('(')?;
        let mut arguments = Vec::new();
        if !self.at_symbol(')') {
            loop {
                arguments.push(self.parse_expression()?);
                if !self.take_symbol(',') {
                    break;
                }
            }
        }
        self.expect_symbol(')')?;

        Ok(SubroutineCall {
            receiver,
            name,
            arguments,
        })
    }

    fn current_binary_operator(&self) -> Option<BinaryOperator> {
        match self.current_kind() {
            Some(TokenKind::JackSymbol('+')) => Some(BinaryOperator::Add),
            Some(TokenKind::JackSymbol('-')) => Some(BinaryOperator::Subtract),
            Some(TokenKind::JackSymbol('*')) => Some(BinaryOperator::Multiply),
            Some(TokenKind::JackSymbol('/')) => Some(BinaryOperator::Divide),
            Some(TokenKind::JackSymbol('&')) => Some(BinaryOperator::And),
            Some(TokenKind::JackSymbol('|')) => Some(BinaryOperator::Or),
            Some(TokenKind::JackSymbol('<')) => Some(BinaryOperator::LessThan),
            Some(TokenKind::JackSymbol('>')) => Some(BinaryOperator::GreaterThan),
            Some(TokenKind::JackSymbol('=')) => Some(BinaryOperator::Equal),
            _ => None,
        }
    }

    fn expect_identifier(&mut self) -> Result<Identifier, CompileError> {
        let identifier = match self.current_token() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                line,
                column,
            }) => Identifier {
                name: name.clone(),
                line: *line,
                column: *column,
            },
            _ => return Err(self.error_expected("an identifier")),
        };
        self.advance();
        Ok(identifier)
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<(), CompileError> {
        if self.take_keyword(keyword) {
            Ok(())
        } else {
            Err(self.error_expected(&format!("keyword '{keyword}'")))
        }
    }

    fn expect_symbol(&mut self, symbol: char) -> Result<(), CompileError> {
        if self.take_symbol(symbol) {
            Ok(())
        } else {
            Err(self.error_expected(&format!("symbol '{symbol}'")))
        }
    }

    fn take_keyword(&mut self, keyword: &str) -> bool {
        if self.at_keyword(keyword) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        matches!(self.current_kind(), Some(TokenKind::Keyword(value)) if value.as_str() == keyword)
    }

    fn take_symbol(&mut self, symbol: char) -> bool {
        if self.at_symbol(symbol) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at_symbol(&self, symbol: char) -> bool {
        matches!(self.current_kind(), Some(TokenKind::JackSymbol(value)) if *value == symbol)
    }

    fn current_kind(&self) -> Option<&TokenKind> {
        self.tokens.get(self.index).map(|token| &token.kind)
    }

    fn current_token(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn at_end(&self) -> bool {
        self.index == self.tokens.len()
    }

    fn advance(&mut self) {
        if !self.at_end() {
            self.index += 1;
        }
    }

    fn error_expected(&self, expected: &str) -> CompileError {
        match self.current_token() {
            Some(token) => CompileError::new(
                token.line,
                token.column,
                format!("expected {expected}, found {}", describe_token(&token.kind)),
            ),
            None => CompileError::new(
                self.end_line,
                self.end_column,
                format!("expected {expected}, found end of file"),
            ),
        }
    }
}

fn describe_token(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Keyword(value) => format!("keyword '{value}'"),
        TokenKind::JackSymbol(value) => format!("symbol '{value}'"),
        TokenKind::Identifier(value) => format!("identifier '{value}'"),
        TokenKind::IntegerConstant(value) => format!("integer constant {value}"),
        TokenKind::StringConstant(_) => "string constant".to_owned(),
    }
}

fn source_end_position(source: &str) -> (usize, usize) {
    let characters: Vec<char> = source.chars().collect();
    let mut index = 0;
    let mut line = 1;
    let mut column = 1;

    while index < characters.len() {
        if characters[index] == '\r' {
            index += 1;
            if characters.get(index) == Some(&'\n') {
                index += 1;
            }
            line += 1;
            column = 1;
        } else if characters[index] == '\n' {
            index += 1;
            line += 1;
            column = 1;
        } else {
            index += 1;
            column += 1;
        }
    }

    (line, column)
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::jack_language::ast::{
        BinaryOperator, ClassVariableKind, Expression, KeywordConstant, Statement, SubroutineKind,
        Type,
    };

    #[test]
    fn parses_class_declarations_and_subroutine_signatures() {
        let class = parse(
            "class Main { static int count; field Array values; \
             constructor Main new(int size) { var int index; return this; } \
             function void main(boolean enabled) { return; } }",
        )
        .unwrap();

        assert_eq!(class.name.name, "Main");
        assert_eq!(class.class_variables.len(), 2);
        assert_eq!(class.class_variables[0].kind, ClassVariableKind::Static);
        assert_eq!(class.class_variables[1].kind, ClassVariableKind::Field);
        assert_eq!(class.subroutines[0].kind, SubroutineKind::Constructor);
        assert_eq!(
            class.subroutines[0].return_type,
            Type::Class("Main".to_owned())
        );
        assert_eq!(
            class.subroutines[0].body.variables[0].names[0].name,
            "index"
        );
        assert_eq!(class.subroutines[1].parameters[0].var_type, Type::Boolean);
    }

    #[test]
    fn parses_statements_calls_arrays_and_constants() {
        let class = parse(
            "class Main { function void main() { \
             var Array values; var int index; \
             let index = 0; let values[index] = 12; \
             if (true) { do Output.printInt(values[index]); } else { while (~false) { let index = index + 1; } } \
             return; } }",
        )
        .unwrap();

        let statements = &class.subroutines[0].body.statements;
        assert!(matches!(statements[0], Statement::Let { .. }));
        assert!(matches!(
            statements[1],
            Statement::Let { index: Some(_), .. }
        ));

        match &statements[2] {
            Statement::If {
                condition,
                then_statements,
                else_statements,
            } => {
                assert!(matches!(
                    condition,
                    Expression::KeywordConstant {
                        value: KeywordConstant::True,
                        ..
                    }
                ));
                assert!(matches!(then_statements[0], Statement::Do(_)));
                assert!(matches!(
                    else_statements.as_ref().unwrap()[0],
                    Statement::While { .. }
                ));
            }
            _ => panic!("expected if statement"),
        }
    }

    #[test]
    fn groups_binary_operators_left_to_right_and_preserves_parentheses() {
        let class = parse(
            "class Main { function void main() { \
             var int value; let value = 2 + 3 * (4 - 1); return; } }",
        )
        .unwrap();

        let Statement::Let { value, .. } = &class.subroutines[0].body.statements[0] else {
            panic!("expected let statement");
        };
        let Expression::Binary {
            left,
            operator: BinaryOperator::Multiply,
            right,
        } = value
        else {
            panic!("expected multiplication at the root");
        };
        assert!(matches!(
            left.as_ref(),
            Expression::Binary {
                operator: BinaryOperator::Add,
                ..
            }
        ));
        assert!(matches!(right.as_ref(), Expression::Parenthesized(_)));
    }

    #[test]
    fn reports_unexpected_tokens_and_missing_delimiters() {
        let missing_brace = parse("class Main { function void main() { return; }").unwrap_err();
        assert!(missing_brace.message.contains("symbol '}'"));
        assert_eq!(missing_brace.line, 1);
        assert_eq!(
            missing_brace.column,
            "class Main { function void main() { return; }".len() + 1
        );

        let invalid_type =
            parse("class Main { function void main() { var void value; return; } }").unwrap_err();
        assert!(invalid_type.message.contains("a type"));
        assert!(invalid_type.message.contains("keyword 'void'"));
    }

    #[test]
    fn requires_a_subroutine_and_rejects_trailing_tokens() {
        let no_subroutine = parse("class Empty { }").unwrap_err();
        assert!(no_subroutine.message.contains("at least one subroutine"));

        let trailing = parse("class Main { function void main() { return; } } extra").unwrap_err();
        assert!(trailing.message.contains("end of file"));
        assert!(trailing.message.contains("identifier 'extra'"));
    }
}
