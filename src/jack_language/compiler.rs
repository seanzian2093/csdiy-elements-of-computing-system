//! Public Jack-to-VM compilation entry points.
//!
//! A source is parsed and validated before VM text is returned. Multi-source
//! compilation makes the included class signatures available to every class while
//! still producing one VM output per class.

use super::CompileError;
use super::ast::Class;
use super::codegen::generate_subroutine_for_classes;
use super::parser::parse;
use super::symbol_table::{SymbolTables, build};

/// VM output for one compiled Jack class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledClass {
    /// Class name, conventionally used as the output file name with a `.vm` suffix.
    pub class_name: String,
    /// Complete VM function declarations and commands for this class.
    pub vm_code: String,
}

/// Compiles one Jack class source into VM commands.
pub fn compile(source: &str) -> Result<String, CompileError> {
    let mut compiled = compile_sources(&[source])?;
    match compiled.pop() {
        Some(class) => Ok(class.vm_code),
        None => Err(CompileError::new(
            1,
            1,
            "compilation produced no class output".to_owned(),
        )),
    }
}

/// Compiles multiple Jack class sources, returning one named VM output per class.
///
/// The sources may refer to each other's declared functions, methods, and
/// constructors. Calls to classes not included here remain available for Jack OS
/// routines, whose declarations are supplied by the runtime.
pub fn compile_sources(sources: &[&str]) -> Result<Vec<CompiledClass>, CompileError> {
    if sources.is_empty() {
        return Err(CompileError::new(
            1,
            1,
            "at least one Jack source is required".to_owned(),
        ));
    }

    let mut classes = Vec::with_capacity(sources.len());
    for source in sources {
        let class = parse(source)?;
        if classes
            .iter()
            .any(|existing: &Class| existing.name.name == class.name.name)
        {
            return Err(CompileError::new(
                class.name.line,
                class.name.column,
                format!("duplicate class '{}'", class.name.name),
            ));
        }
        classes.push(class);
    }

    let symbol_tables: Vec<SymbolTables> = classes.iter().map(build).collect::<Result<_, _>>()?;
    let mut compiled = Vec::with_capacity(classes.len());

    for (class, symbols) in classes.iter().zip(&symbol_tables) {
        let mut functions = Vec::with_capacity(class.subroutines.len());
        for subroutine in &class.subroutines {
            functions.push(generate_subroutine_for_classes(
                class,
                symbols,
                &subroutine.name.name,
                &classes,
            )?);
        }
        compiled.push(CompiledClass {
            class_name: class.name.name.clone(),
            vm_code: functions.join("\n"),
        });
    }

    Ok(compiled)
}

#[cfg(test)]
mod tests {
    use super::{compile, compile_sources};

    #[test]
    fn compiles_one_source_to_complete_vm_text() {
        let vm = compile("class Main { function void main() { return; } }").unwrap();

        assert_eq!(vm, "function Main.main 0\npush constant 0\nreturn");
    }

    #[test]
    fn compiles_multiple_classes_with_cross_class_calls_and_matching_outputs() {
        let compiled = compile_sources(&[
            "class Counter { field int value; \
             constructor Counter new() { let value = 0; return this; } \
             method int get() { return value; } }",
            "class Main { function int main() { var Counter counter; \
             let counter = Counter.new(); return counter.get(); } }",
        ])
        .unwrap();

        assert_eq!(compiled.len(), 2);
        assert_eq!(compiled[0].class_name, "Counter");
        assert_eq!(
            compiled[0].vm_code,
            [
                "function Counter.new 0",
                "push constant 1",
                "call Memory.alloc 1",
                "pop pointer 0",
                "push constant 0",
                "pop this 0",
                "push pointer 0",
                "return",
                "function Counter.get 0",
                "push argument 0",
                "pop pointer 0",
                "push this 0",
                "return",
            ]
            .join("\n")
        );
        assert_eq!(compiled[1].class_name, "Main");
        assert_eq!(
            compiled[1].vm_code,
            [
                "function Main.main 1",
                "call Counter.new 0",
                "pop local 0",
                "push local 0",
                "call Counter.get 1",
                "return",
            ]
            .join("\n")
        );
    }

    #[test]
    fn checks_external_class_signatures_and_keeps_os_calls_available() {
        let wrong_arity = compile_sources(&[
            "class Service { function int calculate(int value) { return value; } }",
            "class Main { function int main() { return Service.calculate(); } }",
        ])
        .unwrap_err();
        assert!(
            wrong_arity
                .message
                .contains("expects 1 argument(s), but got 0")
        );

        let unknown_subroutine = compile_sources(&[
            "class Service { function int calculate() { return 1; } }",
            "class Main { function int main() { return Service.missing(); } }",
        ])
        .unwrap_err();
        assert!(
            unknown_subroutine
                .message
                .contains("unknown subroutine 'Service.missing'")
        );

        let wrong_receiver = compile_sources(&[
            "class Service { method int calculate() { return 1; } }",
            "class Main { function int main() { return Service.calculate(); } }",
        ])
        .unwrap_err();
        assert!(
            wrong_receiver
                .message
                .contains("a method call requires an object receiver")
        );

        let os_call =
            compile("class Main { function void main() { do Output.printInt(1); return; } }")
                .unwrap();
        assert!(os_call.contains("call Output.printInt 1"));
    }

    #[test]
    fn reports_empty_inputs_invalid_source_and_duplicate_classes() {
        let empty = compile_sources(&[]).unwrap_err();
        assert!(empty.message.contains("at least one Jack source"));

        let invalid = compile("class Main { function void main( { }").unwrap_err();
        assert!(invalid.line >= 1);
        assert!(invalid.column >= 1);

        let duplicate = compile_sources(&[
            "class Main { function void first() { return; } }",
            "class Main { function void second() { return; } }",
        ])
        .unwrap_err();
        assert!(duplicate.message.contains("duplicate class 'Main'"));
    }
}
