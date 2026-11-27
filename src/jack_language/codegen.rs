//! Generates VM commands for Jack expressions and statements, following the
//! code-generation stage described in Chapter 11.
//!
//! The generator uses parsed ASTs and symbol tables to emit complete VM functions,
//! including local counts, method or constructor setup, and known class signatures.

use super::CompileError;
use super::ast::{
    BinaryOperator, Class, Expression, Identifier, KeywordConstant, Statement, SubroutineCall,
    SubroutineDeclaration, SubroutineKind, Type, UnaryOperator,
};
use super::symbol_table::{Symbol, SymbolTables, VmSegment};

/// Generates a complete VM function for a named Jack subroutine.
///
/// This includes local allocation and the method or constructor prologue.
pub fn generate_subroutine(
    class: &Class,
    symbols: &SymbolTables,
    subroutine_name: &str,
) -> Result<String, CompileError> {
    generate_subroutine_for_classes(class, symbols, subroutine_name, std::slice::from_ref(class))
}

pub(super) fn generate_subroutine_for_classes(
    class: &Class,
    symbols: &SymbolTables,
    subroutine_name: &str,
    classes: &[Class],
) -> Result<String, CompileError> {
    let subroutine = find_subroutine(class, subroutine_name)?;

    validate_subroutine_returns(class, subroutine)?;
    let subroutine_symbols = symbols.subroutine(subroutine_name).ok_or_else(|| {
        CompileError::new(
            subroutine.name.line,
            subroutine.name.column,
            format!("missing symbol table for subroutine '{subroutine_name}'"),
        )
    })?;

    let mut commands = vec![format!(
        "function {}.{} {}",
        class.name.name,
        subroutine.name.name,
        subroutine_symbols.count(VmSegment::Local)
    )];

    match subroutine.kind {
        SubroutineKind::Function => {}
        SubroutineKind::Method => {
            commands.push("push argument 0".to_owned());
            commands.push("pop pointer 0".to_owned());
        }
        SubroutineKind::Constructor => {
            commands.push(format!(
                "push constant {}",
                symbols.class_scope.count(VmSegment::This)
            ));
            commands.push("call Memory.alloc 1".to_owned());
            commands.push("pop pointer 0".to_owned());
        }
    }

    commands.extend(
        generate_statements_for_classes(class, symbols, subroutine_name, classes)?
            .lines()
            .map(str::to_owned),
    );
    Ok(commands.join("\n"))
}

/// Generates the VM statement body for a named subroutine, without its function
/// declaration or method/constructor prologue.
pub fn generate_statements(
    class: &Class,
    symbols: &SymbolTables,
    subroutine_name: &str,
) -> Result<String, CompileError> {
    generate_statements_for_classes(class, symbols, subroutine_name, std::slice::from_ref(class))
}

fn generate_statements_for_classes(
    class: &Class,
    symbols: &SymbolTables,
    subroutine_name: &str,
    classes: &[Class],
) -> Result<String, CompileError> {
    let subroutine = find_subroutine(class, subroutine_name)?;

    if symbols.subroutine(subroutine_name).is_none() {
        return Err(CompileError::new(
            subroutine.name.line,
            subroutine.name.column,
            format!("missing symbol table for subroutine '{subroutine_name}'"),
        ));
    }

    let mut generator = CodeGenerator {
        class,
        symbols,
        classes,
        subroutine_name,
        subroutine_kind: subroutine.kind,
        commands: Vec::new(),
        next_label: 0,
    };
    generator.compile_statements(&subroutine.body.statements)?;
    Ok(generator.commands.join("\n"))
}

fn find_subroutine<'a>(
    class: &'a Class,
    subroutine_name: &str,
) -> Result<&'a SubroutineDeclaration, CompileError> {
    class
        .subroutines
        .iter()
        .find(|subroutine| subroutine.name.name == subroutine_name)
        .ok_or_else(|| {
            CompileError::new(
                class.name.line,
                class.name.column,
                format!("unknown subroutine '{subroutine_name}'"),
            )
        })
}

fn validate_subroutine_returns(
    class: &Class,
    subroutine: &SubroutineDeclaration,
) -> Result<(), CompileError> {
    if subroutine.kind == SubroutineKind::Constructor
        && subroutine.return_type != Type::Class(class.name.name.clone())
    {
        return Err(CompileError::new(
            subroutine.name.line,
            subroutine.name.column,
            "constructor return type must be its class type".to_owned(),
        ));
    }

    validate_return_statements(
        &subroutine.body.statements,
        subroutine.kind,
        &subroutine.return_type,
    )
}

fn validate_return_statements(
    statements: &[Statement],
    subroutine_kind: SubroutineKind,
    return_type: &Type,
) -> Result<(), CompileError> {
    for statement in statements {
        match statement {
            Statement::Return {
                expression,
                line,
                column,
            } => {
                let returns_this = match expression {
                    Some(expression) => is_this_expression(expression),
                    None => false,
                };
                if subroutine_kind == SubroutineKind::Constructor && !returns_this {
                    return Err(CompileError::new(
                        *line,
                        *column,
                        "constructor must return this".to_owned(),
                    ));
                }
                match (return_type, expression) {
                    (Type::Void, Some(_)) => {
                        return Err(CompileError::new(
                            *line,
                            *column,
                            "void subroutine cannot return a value".to_owned(),
                        ));
                    }
                    (Type::Void, None) => {}
                    (_, None) => {
                        return Err(CompileError::new(
                            *line,
                            *column,
                            "non-void subroutine must return a value".to_owned(),
                        ));
                    }
                    _ => {}
                }
            }
            Statement::If {
                then_statements,
                else_statements,
                ..
            } => {
                validate_return_statements(then_statements, subroutine_kind, return_type)?;
                if let Some(else_statements) = else_statements {
                    validate_return_statements(else_statements, subroutine_kind, return_type)?;
                }
            }
            Statement::While { statements, .. } => {
                validate_return_statements(statements, subroutine_kind, return_type)?;
            }
            Statement::Let { .. } | Statement::Do(_) => {}
        }
    }
    Ok(())
}

fn is_this_expression(expression: &Expression) -> bool {
    match expression {
        Expression::KeywordConstant {
            value: KeywordConstant::This,
            ..
        } => true,
        Expression::Parenthesized(inner) => is_this_expression(inner),
        _ => false,
    }
}

struct CodeGenerator<'a> {
    class: &'a Class,
    symbols: &'a SymbolTables,
    classes: &'a [Class],
    subroutine_name: &'a str,
    subroutine_kind: SubroutineKind,
    commands: Vec<String>,
    next_label: usize,
}

impl CodeGenerator<'_> {
    fn compile_statements(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        for statement in statements {
            self.compile_statement(statement)?;
        }
        Ok(())
    }

    fn compile_statement(&mut self, statement: &Statement) -> Result<(), CompileError> {
        match statement {
            Statement::Let { name, index, value } => {
                if let Some(index) = index {
                    self.push_variable(name)?;
                    self.compile_expression(index)?;
                    self.commands.push("add".to_owned());
                    self.compile_expression(value)?;
                    self.commands.push("pop temp 0".to_owned());
                    self.commands.push("pop pointer 1".to_owned());
                    self.commands.push("push temp 0".to_owned());
                    self.commands.push("pop that 0".to_owned());
                } else {
                    self.compile_expression(value)?;
                    let symbol = lookup_variable(self.symbols, self.subroutine_name, name)?;
                    Self::pop_symbol(&mut self.commands, symbol);
                }
            }
            Statement::If {
                condition,
                then_statements,
                else_statements,
            } => {
                let label = self.allocate_label();
                let true_label = format!("IF_TRUE{label}");
                let false_label = format!("IF_FALSE{label}");
                let end_label = format!("IF_END{label}");

                self.compile_expression(condition)?;
                self.commands.push(format!("if-goto {true_label}"));
                self.commands.push(format!("goto {false_label}"));
                self.commands.push(format!("label {true_label}"));
                self.compile_statements(then_statements)?;

                if let Some(else_statements) = else_statements {
                    self.commands.push(format!("goto {end_label}"));
                    self.commands.push(format!("label {false_label}"));
                    self.compile_statements(else_statements)?;
                    self.commands.push(format!("label {end_label}"));
                } else {
                    self.commands.push(format!("label {false_label}"));
                }
            }
            Statement::While {
                condition,
                statements,
            } => {
                let label = self.allocate_label();
                let test_label = format!("WHILE_EXP{label}");
                let body_label = format!("WHILE_BODY{label}");
                let end_label = format!("WHILE_END{label}");

                self.commands.push(format!("label {test_label}"));
                self.compile_expression(condition)?;
                self.commands.push(format!("if-goto {body_label}"));
                self.commands.push(format!("goto {end_label}"));
                self.commands.push(format!("label {body_label}"));
                self.compile_statements(statements)?;
                self.commands.push(format!("goto {test_label}"));
                self.commands.push(format!("label {end_label}"));
            }
            Statement::Do(call) => {
                self.compile_call(call, false)?;
                self.commands.push("pop temp 0".to_owned());
            }
            Statement::Return { expression, .. } => {
                if let Some(expression) = expression {
                    self.compile_expression(expression)?;
                } else {
                    self.commands.push("push constant 0".to_owned());
                }
                self.commands.push("return".to_owned());
            }
        }
        Ok(())
    }

    fn compile_expression(&mut self, expression: &Expression) -> Result<(), CompileError> {
        match expression {
            Expression::IntegerConstant(value) => {
                self.commands.push(format!("push constant {value}"));
            }
            Expression::StringConstant {
                value,
                line,
                column,
            } => self.compile_string(value, *line, *column)?,
            Expression::KeywordConstant { value, .. } => self.compile_keyword_constant(*value),
            Expression::Variable(name) => self.push_variable(name)?,
            Expression::ArrayAccess { name, index } => {
                self.push_variable(name)?;
                self.compile_expression(index)?;
                self.commands.push("add".to_owned());
                self.commands.push("pop pointer 1".to_owned());
                self.commands.push("push that 0".to_owned());
            }
            Expression::Call(call) => self.compile_call(call, true)?,
            Expression::Parenthesized(inner) => self.compile_expression(inner)?,
            Expression::Unary { operator, operand } => {
                self.compile_expression(operand)?;
                let command = match operator {
                    UnaryOperator::Negate => "neg",
                    UnaryOperator::Not => "not",
                };
                self.commands.push(command.to_owned());
            }
            Expression::Binary {
                left,
                operator,
                right,
            } => {
                self.compile_expression(left)?;
                self.compile_expression(right)?;
                self.compile_binary_operator(*operator);
            }
        }
        Ok(())
    }

    fn compile_keyword_constant(&mut self, constant: KeywordConstant) {
        match constant {
            KeywordConstant::True => {
                self.commands.push("push constant 0".to_owned());
                self.commands.push("not".to_owned());
            }
            KeywordConstant::False | KeywordConstant::Null => {
                self.commands.push("push constant 0".to_owned());
            }
            KeywordConstant::This => {
                self.commands.push("push pointer 0".to_owned());
            }
        }
    }

    fn compile_string(
        &mut self,
        value: &str,
        line: usize,
        column: usize,
    ) -> Result<(), CompileError> {
        let length = value.chars().count();
        if length > 32767 {
            return Err(CompileError::new(
                line,
                column,
                "string constant is too long for a Jack integer constant".to_owned(),
            ));
        }

        self.commands.push(format!("push constant {length}"));
        self.commands.push("call String.new 1".to_owned());
        for character in value.chars() {
            let codepoint = character as u32;
            if codepoint > 65535 {
                return Err(CompileError::new(
                    line,
                    column,
                    format!(
                        "string character U+{codepoint:04X} cannot be represented as a 16-bit VM character"
                    ),
                ));
            }
            if codepoint <= 32767 {
                self.commands.push(format!("push constant {codepoint}"));
            } else {
                self.commands
                    .push(format!("push constant {}", codepoint - 32768));
                self.commands.push("push constant 32767".to_owned());
                self.commands.push("add".to_owned());
                self.commands.push("push constant 1".to_owned());
                self.commands.push("add".to_owned());
            }
            self.commands.push("call String.appendChar 2".to_owned());
        }
        Ok(())
    }

    fn compile_binary_operator(&mut self, operator: BinaryOperator) {
        match operator {
            BinaryOperator::Add => self.commands.push("add".to_owned()),
            BinaryOperator::Subtract => self.commands.push("sub".to_owned()),
            BinaryOperator::Multiply => self.commands.push("call Math.multiply 2".to_owned()),
            BinaryOperator::Divide => self.commands.push("call Math.divide 2".to_owned()),
            BinaryOperator::And => self.commands.push("and".to_owned()),
            BinaryOperator::Or => self.commands.push("or".to_owned()),
            BinaryOperator::LessThan => self.commands.push("lt".to_owned()),
            BinaryOperator::GreaterThan => self.commands.push("gt".to_owned()),
            BinaryOperator::Equal => self.commands.push("eq".to_owned()),
        }
    }

    fn compile_call(
        &mut self,
        call: &SubroutineCall,
        value_required: bool,
    ) -> Result<(), CompileError> {
        let (function_name, implicit_arguments, signature) = match &call.receiver {
            Some(receiver) => {
                if let Some(symbol) = self
                    .symbols
                    .lookup(self.subroutine_name, &receiver.name)
                    .cloned()
                {
                    let class_name = match &symbol.var_type {
                        Type::Class(class_name) => class_name.clone(),
                        _ => {
                            return Err(self.error_at(
                                receiver,
                                format!("receiver '{}' is not an object variable", receiver.name),
                            ));
                        }
                    };
                    let signature = if let Some(target_class) = self.find_class(&class_name) {
                        let target = Self::find_target_in(target_class, call)?;
                        if target.kind != SubroutineKind::Method {
                            return Err(self.error_at(
                                &call.name,
                                "an object receiver can only call a method",
                            ));
                        }
                        Some((target.return_type.clone(), target.parameters.len()))
                    } else {
                        None
                    };
                    (format!("{class_name}.{}", call.name.name), 1, signature)
                } else {
                    let signature = if let Some(target_class) = self.find_class(&receiver.name) {
                        let target = Self::find_target_in(target_class, call)?;
                        if target.kind == SubroutineKind::Method {
                            return Err(self.error_at(
                                &call.name,
                                "a method call requires an object receiver",
                            ));
                        }
                        Some((target.return_type.clone(), target.parameters.len()))
                    } else {
                        None
                    };
                    (
                        format!("{}.{}", receiver.name, call.name.name),
                        0,
                        signature,
                    )
                }
            }
            None => {
                let target = self.find_target(call)?;
                if target.kind == SubroutineKind::Method {
                    if self.subroutine_kind == SubroutineKind::Function {
                        return Err(self.error_at(
                            &call.name,
                            "a function cannot call a method without an object receiver",
                        ));
                    }
                    (
                        format!("{}.{}", self.class.name.name, call.name.name),
                        1,
                        Some((target.return_type.clone(), target.parameters.len())),
                    )
                } else {
                    return Err(self.error_at(
                        &call.name,
                        "functions and constructors must be called with a class name",
                    ));
                }
            }
        };

        if let Some((return_type, parameter_count)) = signature {
            if parameter_count != call.arguments.len() {
                return Err(self.error_at(
                    &call.name,
                    format!(
                        "subroutine '{}' expects {parameter_count} argument(s), but got {}",
                        call.name.name,
                        call.arguments.len()
                    ),
                ));
            }
            if value_required && return_type == Type::Void {
                return Err(self.error_at(
                    &call.name,
                    format!(
                        "void subroutine '{}' cannot be used as an expression",
                        call.name.name
                    ),
                ));
            }
        }

        if implicit_arguments == 1 {
            if call.receiver.is_none() {
                self.commands.push("push pointer 0".to_owned());
            } else if let Some(receiver) = &call.receiver
                && let Some(symbol) = self.symbols.lookup(self.subroutine_name, &receiver.name)
            {
                Self::push_symbol(&mut self.commands, symbol);
            }
        }

        for argument in &call.arguments {
            self.compile_expression(argument)?;
        }
        let argument_count = call.arguments.len() + implicit_arguments;
        self.commands
            .push(format!("call {function_name} {argument_count}"));

        Ok(())
    }

    fn find_target(&self, call: &SubroutineCall) -> Result<&SubroutineDeclaration, CompileError> {
        self.class
            .subroutines
            .iter()
            .find(|subroutine| subroutine.name.name == call.name.name)
            .ok_or_else(|| {
                self.error_at(
                    &call.name,
                    format!("unknown subroutine '{}'", call.name.name),
                )
            })
    }

    fn find_class(&self, name: &str) -> Option<&Class> {
        self.classes.iter().find(|class| class.name.name == name)
    }

    fn find_target_in<'b>(
        class: &'b Class,
        call: &SubroutineCall,
    ) -> Result<&'b SubroutineDeclaration, CompileError> {
        class
            .subroutines
            .iter()
            .find(|subroutine| subroutine.name.name == call.name.name)
            .ok_or_else(|| {
                CompileError::new(
                    call.name.line,
                    call.name.column,
                    format!(
                        "unknown subroutine '{}.{}'",
                        class.name.name, call.name.name
                    ),
                )
            })
    }

    fn push_variable(&mut self, identifier: &Identifier) -> Result<(), CompileError> {
        let symbol = lookup_variable(self.symbols, self.subroutine_name, identifier)?;
        Self::push_symbol(&mut self.commands, symbol);
        Ok(())
    }

    fn push_symbol(commands: &mut Vec<String>, symbol: &Symbol) {
        commands.push(format!(
            "push {} {}",
            segment_name(symbol.segment),
            symbol.index
        ));
    }

    fn pop_symbol(commands: &mut Vec<String>, symbol: &Symbol) {
        commands.push(format!(
            "pop {} {}",
            segment_name(symbol.segment),
            symbol.index
        ));
    }

    fn allocate_label(&mut self) -> usize {
        let label = self.next_label;
        self.next_label += 1;
        label
    }

    fn error_at(&self, identifier: &Identifier, message: impl Into<String>) -> CompileError {
        CompileError::new(identifier.line, identifier.column, message.into())
    }
}

fn lookup_variable<'a>(
    symbols: &'a SymbolTables,
    subroutine_name: &str,
    identifier: &Identifier,
) -> Result<&'a Symbol, CompileError> {
    symbols
        .lookup(subroutine_name, &identifier.name)
        .ok_or_else(|| {
            CompileError::new(
                identifier.line,
                identifier.column,
                format!("undeclared or unavailable variable '{}'", identifier.name),
            )
        })
}

fn segment_name(segment: VmSegment) -> &'static str {
    match segment {
        VmSegment::Static => "static",
        VmSegment::This => "this",
        VmSegment::Argument => "argument",
        VmSegment::Local => "local",
    }
}

#[cfg(test)]
mod tests {
    use super::{generate_statements, generate_subroutine};
    use crate::jack_language::parser::parse;
    use crate::jack_language::symbol_table::build;

    fn generate(
        source: &str,
        subroutine_name: &str,
    ) -> Result<String, crate::jack_language::CompileError> {
        let class = parse(source)?;
        let symbols = build(&class)?;
        generate_statements(&class, &symbols, subroutine_name)
    }

    fn generate_full(
        source: &str,
        subroutine_name: &str,
    ) -> Result<String, crate::jack_language::CompileError> {
        let class = parse(source)?;
        let symbols = build(&class)?;
        generate_subroutine(&class, &symbols, subroutine_name)
    }

    #[test]
    fn generates_vm_for_variables_arithmetic_and_return() {
        let vm = generate(
            "class Main { function int sum(int left, int right) { \
             var int result; let result = left + right * 2; return result; } }",
            "sum",
        )
        .unwrap();

        assert_eq!(
            vm,
            [
                "push argument 0",
                "push argument 1",
                "add",
                "push constant 2",
                "call Math.multiply 2",
                "pop local 0",
                "push local 0",
                "return",
            ]
            .join("\n")
        );
    }

    #[test]
    fn generates_unique_control_flow_labels_and_void_return_value() {
        let vm = generate(
            "class Main { function void run(boolean enabled) { \
             if (enabled) { let enabled = false; } else { let enabled = true; } \
             while (enabled) { let enabled = false; } return; } }",
            "run",
        )
        .unwrap();

        assert!(vm.contains("if-goto IF_TRUE0\ngoto IF_FALSE0\nlabel IF_TRUE0"));
        assert!(vm.contains("label IF_FALSE0"));
        assert!(vm.contains("label IF_END0"));
        assert!(vm.contains("label WHILE_EXP1"));
        assert!(vm.contains("if-goto WHILE_BODY1"));
        assert!(vm.contains("goto WHILE_END1"));
        assert!(vm.ends_with("push constant 0\nreturn"));
    }

    #[test]
    fn generates_array_access_string_constants_and_subroutine_calls() {
        let vm = generate(
            "class Main { function void run(Array values, int index) { \
             var int value; let value = values[index]; let values[index] = value; \
             do Output.printString(\"Hi\"); do Math.multiply(value, 2); return; } }",
            "run",
        )
        .unwrap();

        assert!(vm.contains(
            "push argument 0\npush argument 1\nadd\npop pointer 1\npush that 0\npop local 0"
        ));
        assert!(vm.contains(
            "push constant 2\ncall String.new 1\npush constant 72\ncall String.appendChar 2\npush constant 105\ncall String.appendChar 2\ncall Output.printString 1"
        ));
        assert!(vm.contains(
            "push argument 0\npush argument 1\nadd\npush local 0\npop temp 0\npop pointer 1\npush temp 0\npop that 0"
        ));
        assert!(vm.contains("call Math.multiply 2\npop temp 0"));
    }

    #[test]
    fn passes_object_receivers_as_implicit_arguments() {
        let vm = generate(
            "class Main { method void advance(int amount) { return; } \
             function void run(Main target) { do target.advance(1); return; } }",
            "run",
        )
        .unwrap();

        assert!(vm.contains("push argument 0\npush constant 1\ncall Main.advance 2"));
    }

    #[test]
    fn reports_unrepresentable_string_characters_at_the_literal() {
        let source =
            "class Main { function void run() { do Output.printString(\"😀\"); return; } }";
        let error = generate(source, "run").unwrap_err();

        assert!(error.message.contains("cannot be represented"));
        assert_eq!(error.line, 1);
        assert_eq!(error.column, source.find('"').unwrap() + 1);
    }

    #[test]
    fn reports_unknown_subroutine_in_a_call() {
        let error = generate(
            "class Main { function void run() { do missing(); return; } }",
            "run",
        )
        .unwrap_err();

        assert!(error.message.contains("unknown subroutine 'missing'"));
    }

    #[test]
    fn emits_function_declarations_and_method_prologues() {
        let function = generate_full(
            "class Main { function void run() { var int first, second; return; } }",
            "run",
        )
        .unwrap();
        assert!(function.starts_with("function Main.run 2\n"));

        let method = generate_full(
            "class Main { method void run(int value) { return; } }",
            "run",
        )
        .unwrap();
        assert!(method.starts_with(
            "function Main.run 0\npush argument 0\npop pointer 0\npush constant 0\nreturn"
        ));
    }

    #[test]
    fn allocates_constructor_storage_from_the_field_count() {
        let vm = generate_full(
            "class Main { field int first, second; constructor Main new() { return this; } }",
            "new",
        )
        .unwrap();

        assert!(vm.starts_with(
            "function Main.new 0\npush constant 2\ncall Memory.alloc 1\npop pointer 0"
        ));
        assert!(vm.ends_with("push pointer 0\nreturn"));
    }

    #[test]
    fn validates_return_forms_and_constructor_type() {
        let void_return =
            generate_full("class Main { function void run() { return 1; } }", "run").unwrap_err();
        assert!(
            void_return
                .message
                .contains("void subroutine cannot return a value")
        );

        let missing_value =
            generate_full("class Main { function int run() { return; } }", "run").unwrap_err();
        assert!(missing_value.message.contains("must return a value"));

        let wrong_constructor_return = generate_full(
            "class Main { constructor int new() { return this; } }",
            "new",
        )
        .unwrap_err();
        assert!(
            wrong_constructor_return
                .message
                .contains("constructor return type")
        );

        let wrong_constructor_value =
            generate_full("class Main { constructor Main new() { return 0; } }", "new")
                .unwrap_err();
        assert!(
            wrong_constructor_value
                .message
                .contains("constructor must return this")
        );
    }

    #[test]
    fn checks_argument_count_against_local_subroutine_signatures() {
        let error = generate(
            "class Main { function void target(int value) { return; } \
             function void run() { do Main.target(); return; } }",
            "run",
        )
        .unwrap_err();

        assert!(error.message.contains("expects 1 argument(s), but got 0"));
    }

    #[test]
    fn validates_call_kind_and_void_expression_use() {
        let wrong_call_kind = generate(
            "class Main { method void target() { return; } \
             function void run() { do Main.target(); return; } }",
            "run",
        )
        .unwrap_err();
        assert!(
            wrong_call_kind
                .message
                .contains("a method call requires an object receiver")
        );

        let void_expression = generate(
            "class Main { function void target() { return; } \
             function void run() { var int value; let value = Main.target(); return; } }",
            "run",
        )
        .unwrap_err();
        assert!(
            void_expression
                .message
                .contains("cannot be used as an expression")
        );
    }

    #[test]
    fn unqualified_method_calls_pass_the_current_object() {
        let vm = generate(
            "class Main { method void target() { return; } \
             method void run() { do target(); return; } }",
            "run",
        )
        .unwrap();

        assert!(vm.contains("push pointer 0\ncall Main.target 1\npop temp 0"));
    }
}
