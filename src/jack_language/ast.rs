//! Syntax-tree data types shared by the parser and later compiler stages.
//!
//! Chapter 10 describes recognizing Jack's nested declarations, statements, and
//! expressions as structured syntax. Chapter 11 builds on that structure to generate
//! VM code that preserves the program's meaning.

/// A Jack class and its declarations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub name: Identifier,
    pub class_variables: Vec<ClassVariableDeclaration>,
    pub subroutines: Vec<SubroutineDeclaration>,
}

/// An identifier and its 1-based location in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identifier {
    pub name: String,
    pub line: usize,
    pub column: usize,
}

/// Whether a class-level variable is shared or belongs to each object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassVariableKind {
    Static,
    Field,
}

/// A class-level variable declaration. One declaration may name multiple variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassVariableDeclaration {
    pub kind: ClassVariableKind,
    pub var_type: Type,
    pub names: Vec<Identifier>,
}

/// A Jack type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Int,
    Char,
    Boolean,
    Class(String),
    Void,
}

/// The kind, signature, and body of a subroutine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubroutineDeclaration {
    pub kind: SubroutineKind,
    pub return_type: Type,
    pub name: Identifier,
    pub parameters: Vec<Parameter>,
    pub body: SubroutineBody,
}

/// Whether a subroutine is a constructor, function, or method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubroutineKind {
    Constructor,
    Function,
    Method,
}

/// A named subroutine parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub var_type: Type,
    pub name: Identifier,
}

/// A local variable declaration. One declaration may name multiple variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableDeclaration {
    pub var_type: Type,
    pub names: Vec<Identifier>,
}

/// Local declarations and statements in a subroutine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubroutineBody {
    pub variables: Vec<VariableDeclaration>,
    pub statements: Vec<Statement>,
}

/// A Jack statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Let {
        name: Identifier,
        index: Option<Expression>,
        value: Expression,
    },
    If {
        condition: Expression,
        then_statements: Vec<Statement>,
        else_statements: Option<Vec<Statement>>,
    },
    While {
        condition: Expression,
        statements: Vec<Statement>,
    },
    Do(SubroutineCall),
    Return {
        expression: Option<Expression>,
        line: usize,
        column: usize,
    },
}

/// A Jack expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    IntegerConstant(u16),
    StringConstant {
        value: String,
        line: usize,
        column: usize,
    },
    KeywordConstant {
        value: KeywordConstant,
        line: usize,
        column: usize,
    },
    Variable(Identifier),
    ArrayAccess {
        name: Identifier,
        index: Box<Expression>,
    },
    Call(SubroutineCall),
    Parenthesized(Box<Expression>),
    Unary {
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
    },
}

/// A Jack keyword constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeywordConstant {
    True,
    False,
    Null,
    This,
}

/// An arithmetic or bitwise unary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Not,
}

/// A Jack binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    And,
    Or,
    LessThan,
    GreaterThan,
    Equal,
}

/// A subroutine call. A receiver is present for qualified calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubroutineCall {
    pub receiver: Option<Identifier>,
    pub name: Identifier,
    pub arguments: Vec<Expression>,
}
