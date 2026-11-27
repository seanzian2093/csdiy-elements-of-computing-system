//! # Chapter 9 Jack Language
//!
//! ## Specification
//!
//! Jack is a small, class-based programming language. A Jack compiler translates each
//! `.jack` source file into VM commands. This chapter describes its tokens, grammar,
//! types, scopes, and subroutine behavior.
//!
//! ### Textbook chapter summaries
//!
//! **Chapter 9 — High-Level Language.** Jack is a deliberately small, class-based
//! language with primitive and object types, class and subroutine scopes, arrays,
//! expressions, statements, and constructors, methods, and functions. Its simple
//! syntax and object model are chosen to make compilation approachable. The chapter
//! also introduces the Jack OS library used by programs for math, strings, arrays,
//! input/output, memory, and execution services.
//!
//! **Chapter 10 — Compiler I: Syntax Analysis.** Compilation begins by turning source
//! text into tokens, then grouping those tokens according to a formal grammar. A
//! recursive, top-down syntax analyzer recognizes nested language constructs. The
//! chapter uses structured XML output as a way to inspect and test the resulting
//! parse, keeping syntax analysis separate from code generation.
//!
//! **Chapter 11 — Compiler II: Code Generation.** The syntax analyzer is extended
//! into a compiler that emits stack-based VM commands. A symbol table tracks each
//! variable's type, kind, scope, and index; the compilation engine maps Jack
//! constructs to VM operations for expressions, control flow, memory access, and
//! subroutine calls. The VM writer and compiler are tested by running the generated
//! code with the VM and Jack OS.
//!
//! ### Compiler boundary
//!
//! The [`compiler::compile`] entry point accepts one `.jack` source and returns its
//! VM commands as a `String`. [`compiler::compile_sources`] accepts several sources
//! together so calls between their classes can be checked, and returns a named VM
//! output for each class. Each class still produces a separate VM output:
//!
//! ```text
//! pub fn compile(source: &str) -> Result<String, CompileError>
//! pub fn compile_sources(sources: &[&str]) -> Result<Vec<CompiledClass>, CompileError>
//! ```
//!
//! Compilation errors identify a 1-based source line and column and include a
//! human-readable message. This boundary covers Jack-to-VM compilation; it does not
//! translate VM commands into Hack assembly or provide the Jack standard library.
//!
//! The [`tokenizer`] module exposes [`tokenizer::tokenize`] for converting one Jack
//! source string into located tokens.
//!
//! The [`parser`] module exposes [`parser::parse`] for parsing a source string into
//! the syntax tree types in [`ast`].
//!
//! The [`symbol_table`] module builds and validates class and subroutine variable
//! scopes from a parsed syntax tree.
//!
//! The [`codegen`] module translates subroutines into VM functions and commands.
//! The [`compiler`] module connects the stages and supports multi-class compilation.
//!
//! ### Lexical elements
//!
//! Whitespace separates tokens but is otherwise ignored. The following comments are
//! also ignored:
//!
//! - `//` through the end of the line
//! - `/*` through the next `*/`
//! - `/**` through the next `*/` (documentation comment)
//!
//! Jack symbols are:
//!
//! ```text
//! { } ( ) [ ] . , ; + - * / & | < > = ~
//! ```
//!
//! The reserved words are:
//!
//! ```text
//! class constructor function method
//! int boolean char void
//! var static field
//! let do if else while return
//! true false null this
//! ```
//!
//! Tokens also include:
//!
//! - **Integer constants:** decimal integers from `0` through `32767`. Negative values
//!   are written using the unary `-` operator.
//! - **String constants:** characters enclosed in double quotes, with no newline or
//!   double quote inside the string. The `String` library provides routines for
//!   obtaining newline and double-quote characters.
//! - **Identifiers:** a letter or underscore followed by zero or more letters, digits,
//!   or underscores. Identifiers are case-sensitive and cannot be reserved words.
//!
//! ### Program structure
//!
//! A program consists of one or more classes. By convention, each class is stored in a
//! `.jack` file with the same name as the class. Class-level variable declarations
//! precede subroutine declarations.
//!
//! ```text
//! class ClassName {
//!     classVarDec*
//!     subroutineDec+
//! }
//! ```
//!
//! The following grammar describes the syntactic structure. Names such as `className`
//! and `varName` refer to identifiers; `integerConstant` and `stringConstant` refer to
//! the corresponding token kinds. In this grammar, `*` means zero or more, `+` means
//! one or more, `|` means “or,” and square brackets around a grammar item mean that
//! the item is optional.
//! Jack's actual square-bracket symbols are written as quoted tokens.
//!
//! ```text
//! class           = "class" className "{" classVarDec* subroutineDec+ "}" ;
//! classVarDec     = ("static" | "field") type varName ("," varName)* ";" ;
//! type            = "int" | "char" | "boolean" | className ;
//! subroutineDec   = ("constructor" | "function" | "method")
//!                   ("void" | type) subroutineName
//!                   "(" parameterList ")" subroutineBody ;
//! parameterList   = [ type varName ("," type varName)* ] ;
//! subroutineBody  = "{" varDec* statements "}" ;
//! varDec          = "var" type varName ("," varName)* ";" ;
//!
//! statements      = statement* ;
//! statement       = letStatement | ifStatement | whileStatement
//!                 | doStatement | returnStatement ;
//! letStatement    = "let" varName [ "[" expression "]" ]
//!                   "=" expression ";" ;
//! ifStatement     = "if" "(" expression ")" "{" statements "}"
//!                   [ "else" "{" statements "}" ] ;
//! whileStatement  = "while" "(" expression ")" "{" statements "}" ;
//! doStatement     = "do" subroutineCall ";" ;
//! returnStatement = "return" [ expression ] ";" ;
//!
//! expression      = term (op term)* ;
//! term            = integerConstant | stringConstant | keywordConstant
//!                 | varName | varName "[" expression "]"
//!                 | subroutineCall | "(" expression ")"
//!                 | unaryOp term ;
//! subroutineCall  = subroutineName "(" expressionList ")"
//!                 | (className | varName) "." subroutineName
//!                   "(" expressionList ")" ;
//! expressionList  = [ expression ("," expression)* ] ;
//! op              = "+" | "-" | "*" | "/" | "&" | "|" | "<" | ">"
//!                 | "=" ;
//! unaryOp         = "-" | "~" ;
//! keywordConstant = "true" | "false" | "null" | "this" ;
//! ```
//!
//! ### Types and variables
//!
//! Jack has three primitive types:
//!
//! - `int`: a 16-bit, two's-complement integer.
//! - `boolean`: `false` or `true`.
//! - `char`: a Unicode character.
//!
//! A class name can be used as an object type. `Array` and `String` are classes
//! supplied by the Jack standard library, not additional primitive types. `void` is
//! permitted as a subroutine return type, not as a variable or parameter type.
//!
//! Variables must be declared before use. Their four kinds determine their lifetime
//! and visibility:
//!
//! | Kind | Declared with | Scope and purpose |
//! |:--|:--|:--|
//! | `static` | Class variable declaration | One variable shared by the class |
//! | `field` | Class variable declaration | One variable stored in each object |
//! | `argument` | Parameter list | A value passed to one subroutine call |
//! | `local` | `var` declaration | A variable belonging to one subroutine call |
//!
//! A declaration may introduce multiple names of the same type, separated by commas.
//! Static variables are shared by all instances of their class and are in scope
//! throughout the class. Each object has its own field variables; fields are in scope
//! in methods and constructors, but not in functions. Local variables exist only
//! while their subroutine is running, and parameters provide the subroutine's inputs.
//! A subroutine-scoped declaration takes precedence over a class-level declaration
//! with the same name.
//!
//! An object variable holds a reference, initially `null`; declaring it does not
//! allocate the object. Constructing the object allocates its storage. Assigning one
//! object variable to another copies the reference, not the object. Jack references
//! are represented as 16-bit values on the Hack platform.
//!
//! Jack is weakly typed. The language does not specify the result of every assignment
//! or conversion between types, and compilers may allow or reject unspecified cases.
//! Every Jack compiler is expected to allow these conversions:
//!
//! - `int` and `char` values convert to one another according to Unicode.
//! - An integer assigned to an object-reference variable is treated as a memory
//!   address.
//! - An object variable can be assigned to an `Array` variable, and vice versa.
//!
//! ### Expressions
//!
//! An expression is a term followed by zero or more operator-and-term pairs. Jack
//! does not define binary-operator priority, except that parentheses group terms.
//! For example,
//! `2 + 3 * 4` may be evaluated as `(2 + 3) * 4` or `2 + (3 * 4)`; parentheses specify
//! the intended grouping. A compiler may define and document a priority of its own.
//!
//! The operators `+`, `-`, `*`, and `/` perform integer arithmetic. `&` and `|` are
//! Boolean And and Or, and operate bitwise on integers. `<`, `>`, and `=` compare
//! values. Unary `-` performs arithmetic negation; unary `~` performs Boolean
//! negation and operates bitwise on integers. `Math.multiply` and `Math.divide`
//! provide multiplication and division.
//!
//! Arrays are one-dimensional, use zero-based indexes, and have entries with no
//! declared type; entries in one array may hold values of different types. An array
//! variable stores a reference. Declaring it does not allocate the array; call
//! `Array.new(length)` to construct one. An array element is accessed with
//! `array[index]` and may appear in an expression or on the left side of a `let`
//! statement.
//!
//! The compiler recognizes a string constant such as `"Hello"` as the contents of a
//! `String` object. String contents can be accessed and changed using the `String`
//! class methods.
//!
//! ### Statements
//!
//! - `let` assigns an expression to a variable or array element.
//! - `if` executes its first block when its expression is nonzero; an optional `else`
//!   block executes otherwise.
//! - `while` repeats its block while its expression is nonzero.
//! - `do` calls a subroutine and discards its return value.
//! - `return` ends the current subroutine. A value is returned from a non-void
//!   subroutine; a void subroutine uses `return;`. A constructor returns `this`.
//!
//! A statement block is enclosed in braces. It may contain zero or more statements.
//!
//! ### Subroutines and objects
//!
//! A class may declare three kinds of subroutine:
//!
//! - A **function** has no implicit object receiver.
//! - A **method** operates on an object. Its receiver is available as `this`.
//! - A **constructor** creates and returns an object of its class.
//!
//! A subroutine call includes parentheses even when it has no arguments. The number
//! and types of arguments must match the subroutine's parameters. Within a class, a
//! method can be called without a qualifier, using the current object as its
//! receiver. Functions and constructors are called by their fully qualified
//! `ClassName.subroutineName` names. Outside the class, a method is called through an
//! object variable as `objectName.methodName(arguments)`.
//!
//! `this` refers to the current object in a method or constructor. It is not available
//! in a function, which has no current object.
//!
//! A constructor may have any name, but its return type must be its class's type.
//! When called, it allocates storage for an object, sets `this` to that object's
//! address, and initializes the object in its body. Objects can be deallocated with
//! `Memory.deAlloc`; it is conventional for a class to provide a `dispose` method
//! that performs this operation.
//!
//! ### Program entry point and runtime
//!
//! A Jack program may contain multiple classes. It must include a `Main` class with a
//! `main` function. In the nand2tetris execution environment, the runtime starts at
//! `Main.main`; this is a runtime convention, not a special grammar rule.
//!
//! ### Standard library
//!
//! A Jack implementation includes the standard library, which supplies classes for
//! functionality beyond the language syntax:
//!
//! - `Math`: arithmetic operations.
//! - `String`: the string type and string operations.
//! - `Array`: array construction and disposal.
//! - `Output` and `Screen`: text and graphics output.
//! - `Keyboard`: keyboard input.
//! - `Memory`: memory access, allocation, and deallocation.
//! - `Sys`: initialization and other execution services.
//!
//! Compilers may emit calls to these routines, but executing the resulting VM program
//! requires the corresponding library implementation.

// This the standard Rust layout for the declaration `pub mod tokenizer`, inside file `jack_language.rs`.
// Rust looks for child modules of that file in `src/jack_language/``, so it finds `tokenizer.rs`.
pub mod ast;
pub mod codegen;
pub mod compiler;
pub mod parser;
pub mod symbol_table;
pub mod tokenizer;

/// An error encountered while compiling Jack source.
///
/// `line` and `column` are 1-based positions in the source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl CompileError {
    /// Creates a compilation error at a 1-based source position.
    pub fn new(line: usize, column: usize, message: String) -> Self {
        Self {
            line,
            column,
            message,
        }
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for CompileError {}
