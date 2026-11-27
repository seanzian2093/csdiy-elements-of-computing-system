//! Jack variable scopes and VM storage assignments, corresponding to part of
//! Chapter 11.
//!
//! A class scope holds `static` and `field` variables, while each subroutine has its
//! own `argument` and `local` variables. Definitions receive indexes within their VM
//! segments. The compiler uses these assignments when mapping variable references
//! and declarations to VM memory operations.

use std::collections::HashMap;

use super::CompileError;
use super::ast::{
    Class, ClassVariableKind, Expression, Identifier, Statement, SubroutineKind, Type,
};

/// A VM memory segment assigned to a Jack variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmSegment {
    Static,
    This,
    Argument,
    Local,
}

/// The type, VM segment, and index assigned to a declared variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub var_type: Type,
    pub segment: VmSegment,
    pub index: usize,
}

/// Variables declared in one scope, with independent indexes for each VM segment.
#[derive(Debug, Default)]
pub struct SymbolTable {
    symbols: HashMap<String, Symbol>,
    static_count: usize,
    field_count: usize,
    argument_count: usize,
    local_count: usize,
}

impl SymbolTable {
    /// Looks up a variable declared in this scope.
    pub fn get(&self, name: &str) -> Option<&Symbol> {
        self.symbols.get(name)
    }

    /// Returns the number of VM segment slots used in this scope.
    pub fn count(&self, segment: VmSegment) -> usize {
        match segment {
            VmSegment::Static => self.static_count,
            VmSegment::This => self.field_count,
            VmSegment::Argument => self.argument_count,
            VmSegment::Local => self.local_count,
        }
    }

    fn define(
        &mut self,
        identifier: &Identifier,
        var_type: &Type,
        segment: VmSegment,
    ) -> Result<(), CompileError> {
        if self.symbols.contains_key(&identifier.name) {
            return Err(CompileError::new(
                identifier.line,
                identifier.column,
                format!("duplicate declaration of variable '{}'", identifier.name),
            ));
        }

        let index = match segment {
            VmSegment::Static => next_index(&mut self.static_count),
            VmSegment::This => next_index(&mut self.field_count),
            VmSegment::Argument => next_index(&mut self.argument_count),
            VmSegment::Local => next_index(&mut self.local_count),
        };
        self.symbols.insert(
            identifier.name.clone(),
            Symbol {
                var_type: var_type.clone(),
                segment,
                index,
            },
        );
        Ok(())
    }
}

/// A subroutine's local and argument variables.
#[derive(Debug)]
pub struct SubroutineSymbols {
    pub kind: SubroutineKind,
    table: SymbolTable,
}

impl SubroutineSymbols {
    /// Looks up a variable declared in this subroutine.
    pub fn get(&self, name: &str) -> Option<&Symbol> {
        self.table.get(name)
    }

    /// Returns the number of VM segment slots used in this subroutine.
    pub fn count(&self, segment: VmSegment) -> usize {
        self.table.count(segment)
    }
}

/// The class scope and all of its independent subroutine scopes.
#[derive(Debug)]
pub struct SymbolTables {
    pub class_scope: SymbolTable,
    pub subroutine_scopes: HashMap<String, SubroutineSymbols>,
}

impl SymbolTables {
    /// Looks up a variable, preferring subroutine scope over class scope.
    ///
    /// Field variables are not visible from functions.
    pub fn lookup(&self, subroutine_name: &str, variable_name: &str) -> Option<&Symbol> {
        let subroutine = self.subroutine_scopes.get(subroutine_name)?;
        if let Some(symbol) = subroutine.get(variable_name) {
            return Some(symbol);
        }

        let symbol = self.class_scope.get(variable_name)?;
        if subroutine.kind == SubroutineKind::Function && symbol.segment == VmSegment::This {
            return None;
        }
        Some(symbol)
    }

    /// Looks up the symbol table for a named subroutine.
    pub fn subroutine(&self, name: &str) -> Option<&SubroutineSymbols> {
        self.subroutine_scopes.get(name)
    }
}

/// Builds variable scopes, assigns VM segment indexes, and validates variable uses.
pub fn build(class: &Class) -> Result<SymbolTables, CompileError> {
    let mut tables = SymbolTables {
        class_scope: SymbolTable::default(),
        subroutine_scopes: HashMap::new(),
    };

    for declaration in &class.class_variables {
        let segment = match declaration.kind {
            ClassVariableKind::Static => VmSegment::Static,
            ClassVariableKind::Field => VmSegment::This,
        };
        for name in &declaration.names {
            tables
                .class_scope
                .define(name, &declaration.var_type, segment)?;
        }
    }

    for subroutine in &class.subroutines {
        if tables.subroutine_scopes.contains_key(&subroutine.name.name) {
            return Err(CompileError::new(
                subroutine.name.line,
                subroutine.name.column,
                format!(
                    "duplicate declaration of subroutine '{}'",
                    subroutine.name.name
                ),
            ));
        }

        let mut table = SymbolTable::default();
        if subroutine.kind == SubroutineKind::Method {
            table.argument_count = 1;
        }

        for parameter in &subroutine.parameters {
            table.define(&parameter.name, &parameter.var_type, VmSegment::Argument)?;
        }

        for declaration in &subroutine.body.variables {
            for name in &declaration.names {
                table.define(name, &declaration.var_type, VmSegment::Local)?;
            }
        }

        validate_statements(
            &subroutine.body.statements,
            &tables.class_scope,
            &table,
            subroutine.kind,
        )?;

        tables.subroutine_scopes.insert(
            subroutine.name.name.clone(),
            SubroutineSymbols {
                kind: subroutine.kind,
                table,
            },
        );
    }

    Ok(tables)
}

fn next_index(count: &mut usize) -> usize {
    let index = *count;
    *count += 1;
    index
}

fn validate_statements(
    statements: &[Statement],
    class_scope: &SymbolTable,
    subroutine_scope: &SymbolTable,
    subroutine_kind: SubroutineKind,
) -> Result<(), CompileError> {
    for statement in statements {
        match statement {
            Statement::Let { name, index, value } => {
                validate_variable(name, class_scope, subroutine_scope, subroutine_kind)?;
                if let Some(index) = index {
                    validate_expression(index, class_scope, subroutine_scope, subroutine_kind)?;
                }
                validate_expression(value, class_scope, subroutine_scope, subroutine_kind)?;
            }
            Statement::If {
                condition,
                then_statements,
                else_statements,
            } => {
                validate_expression(condition, class_scope, subroutine_scope, subroutine_kind)?;
                validate_statements(
                    then_statements,
                    class_scope,
                    subroutine_scope,
                    subroutine_kind,
                )?;
                if let Some(statements) = else_statements {
                    validate_statements(
                        statements,
                        class_scope,
                        subroutine_scope,
                        subroutine_kind,
                    )?;
                }
            }
            Statement::While {
                condition,
                statements,
            } => {
                validate_expression(condition, class_scope, subroutine_scope, subroutine_kind)?;
                validate_statements(statements, class_scope, subroutine_scope, subroutine_kind)?;
            }
            Statement::Do(call) => {
                validate_call(call, class_scope, subroutine_scope, subroutine_kind)?;
            }
            Statement::Return { expression, .. } => {
                if let Some(expression) = expression {
                    validate_expression(
                        expression,
                        class_scope,
                        subroutine_scope,
                        subroutine_kind,
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn validate_expression(
    expression: &Expression,
    class_scope: &SymbolTable,
    subroutine_scope: &SymbolTable,
    subroutine_kind: SubroutineKind,
) -> Result<(), CompileError> {
    match expression {
        Expression::IntegerConstant(_) | Expression::StringConstant { .. } => Ok(()),
        Expression::KeywordConstant {
            value: super::ast::KeywordConstant::This,
            line,
            column,
        } if subroutine_kind == SubroutineKind::Function => Err(CompileError::new(
            *line,
            *column,
            "the 'this' keyword cannot be used in a function".to_owned(),
        )),
        Expression::KeywordConstant { .. } => Ok(()),
        Expression::Variable(name) => {
            validate_variable(name, class_scope, subroutine_scope, subroutine_kind)
        }
        Expression::ArrayAccess { name, index } => {
            validate_variable(name, class_scope, subroutine_scope, subroutine_kind)?;
            validate_expression(index, class_scope, subroutine_scope, subroutine_kind)
        }
        Expression::Call(call) => {
            validate_call(call, class_scope, subroutine_scope, subroutine_kind)
        }
        Expression::Parenthesized(inner) => {
            validate_expression(inner, class_scope, subroutine_scope, subroutine_kind)
        }
        Expression::Unary { operand, .. } => {
            validate_expression(operand, class_scope, subroutine_scope, subroutine_kind)
        }
        Expression::Binary { left, right, .. } => {
            validate_expression(left, class_scope, subroutine_scope, subroutine_kind)?;
            validate_expression(right, class_scope, subroutine_scope, subroutine_kind)
        }
    }
}

fn validate_call(
    call: &super::ast::SubroutineCall,
    class_scope: &SymbolTable,
    subroutine_scope: &SymbolTable,
    subroutine_kind: SubroutineKind,
) -> Result<(), CompileError> {
    if let Some(receiver) = &call.receiver {
        let is_variable = subroutine_scope.get(&receiver.name).is_some()
            || class_scope.get(&receiver.name).is_some();
        if is_variable {
            validate_variable(receiver, class_scope, subroutine_scope, subroutine_kind)?;
        }
    }

    for argument in &call.arguments {
        validate_expression(argument, class_scope, subroutine_scope, subroutine_kind)?;
    }
    Ok(())
}

fn validate_variable(
    identifier: &Identifier,
    class_scope: &SymbolTable,
    subroutine_scope: &SymbolTable,
    subroutine_kind: SubroutineKind,
) -> Result<(), CompileError> {
    if subroutine_scope.get(&identifier.name).is_some() {
        return Ok(());
    }

    if let Some(symbol) = class_scope.get(&identifier.name) {
        if subroutine_kind == SubroutineKind::Function && symbol.segment == VmSegment::This {
            return Err(CompileError::new(
                identifier.line,
                identifier.column,
                format!(
                    "field variable '{}' cannot be used in a function",
                    identifier.name
                ),
            ));
        }
        return Ok(());
    }

    Err(CompileError::new(
        identifier.line,
        identifier.column,
        format!("undeclared variable '{}'", identifier.name),
    ))
}

#[cfg(test)]
mod tests {
    use super::{VmSegment, build};
    use crate::jack_language::parser::parse;

    #[test]
    fn assigns_indexes_by_segment_and_resets_subroutine_scopes() {
        let class = parse(
            "class Main { static int first, second; field int item; \
             function void run(int input) { var int value; let value = input + first; return; } \
             method void update(int input) { var int value; let value = item + input; return; } }",
        )
        .unwrap();
        let tables = build(&class).unwrap();

        assert_eq!(
            tables.class_scope.get("first").unwrap().segment,
            VmSegment::Static
        );
        assert_eq!(tables.class_scope.get("first").unwrap().index, 0);
        assert_eq!(tables.class_scope.get("second").unwrap().index, 1);
        assert_eq!(
            tables.class_scope.get("item").unwrap().segment,
            VmSegment::This
        );
        assert_eq!(tables.class_scope.get("item").unwrap().index, 0);
        assert_eq!(tables.class_scope.count(VmSegment::Static), 2);
        assert_eq!(tables.class_scope.count(VmSegment::This), 1);

        let function = tables.subroutine("run").unwrap();
        assert_eq!(function.get("input").unwrap().segment, VmSegment::Argument);
        assert_eq!(function.get("input").unwrap().index, 0);
        assert_eq!(function.get("value").unwrap().segment, VmSegment::Local);
        assert_eq!(function.get("value").unwrap().index, 0);
        assert_eq!(function.count(VmSegment::Local), 1);

        let method = tables.subroutine("update").unwrap();
        assert_eq!(method.get("input").unwrap().segment, VmSegment::Argument);
        assert_eq!(method.get("input").unwrap().index, 1);
        assert_eq!(method.get("value").unwrap().index, 0);
        assert_eq!(method.count(VmSegment::Argument), 2);
        assert_eq!(tables.lookup("run", "item"), None);
        assert_eq!(
            tables.lookup("update", "item").unwrap().segment,
            VmSegment::This
        );
    }

    #[test]
    fn subroutine_variables_shadow_class_variables() {
        let class = parse(
            "class Main { field int value; \
             method void run() { var int value; let value = 2; return; } }",
        )
        .unwrap();
        let tables = build(&class).unwrap();

        assert_eq!(
            tables.lookup("run", "value").unwrap().segment,
            VmSegment::Local
        );
        assert_eq!(
            tables.class_scope.get("value").unwrap().segment,
            VmSegment::This
        );
    }

    #[test]
    fn reports_duplicate_and_undeclared_variables_at_their_source_location() {
        let duplicate = parse(
            "class Main { static int value; field int value; \
             function void run() { return; } }",
        )
        .unwrap();
        let duplicate_error = build(&duplicate).unwrap_err();
        assert!(duplicate_error.message.contains("duplicate declaration"));
        assert_eq!(duplicate_error.line, 1);
        assert_eq!(duplicate_error.column, 42);

        let undeclared = parse(
            "class Main { function void run() { var int value; \
             let value = missing; return; } }",
        )
        .unwrap();
        let error = build(&undeclared).unwrap_err();
        assert!(error.message.contains("undeclared variable 'missing'"));
        assert_eq!(error.line, 1);
        assert_eq!(error.column, 63);
    }

    #[test]
    fn rejects_parameter_local_duplicates_and_field_use_in_functions() {
        let duplicate =
            parse("class Main { function void run(int value) { var int value; return; } }")
                .unwrap();
        let error = build(&duplicate).unwrap_err();
        assert!(
            error
                .message
                .contains("duplicate declaration of variable 'value'")
        );

        let field_use =
            parse("class Main { field int value; function int run() { return value; } }").unwrap();
        let error = build(&field_use).unwrap_err();
        assert!(error.message.contains("field variable 'value'"));
        assert!(error.message.contains("cannot be used in a function"));
    }

    #[test]
    fn rejects_this_in_functions() {
        let source = "class Main { function Main current() { return this; } }";
        let class = parse(source).unwrap();
        let error = build(&class).unwrap_err();

        assert!(
            error
                .message
                .contains("'this' keyword cannot be used in a function")
        );
        assert_eq!(error.line, 1);
        assert_eq!(error.column, source.find("this").unwrap() + 1);
    }
}
