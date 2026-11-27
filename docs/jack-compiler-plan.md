# Jack Compiler Implementation Plan

## Goal and scope

Implement a clear, beginner-friendly Rust compiler that translates Jack source files into the VM language described in `src/virtual_machine.rs`. Use the language rules already documented in `src/jack_language.rs`.

The compiler should handle the Jack language, report understandable source errors, and emit VM commands. It does not need to optimize code or implement Jack's standard library. Running the generated VM code on the Hack computer is a separate integration milestone: the VM translator is currently specified but not implemented.

## Steps

### 1. Confirm the compiler boundary

- Compile the contents of one `.jack` source file at a time into VM command text.
- Expose the planned entry point as `compile(source: &str) -> Result<String, CompileError>`.
- Report errors with a human-readable message and 1-based source line and column.
- Limit this component to Jack-to-VM compilation; VM translation and the Jack OS remain separate.
- Keep tokenization, parsing, symbol resolution, and code generation as independently testable stages.

**Complete:** The input, output, error behavior, and supported language scope are documented in `src/jack_language.rs`. The error type is defined there; the compile function will be implemented as the later compiler stages are added.

### 2. Implement the tokenizer

- Read Jack source and produce tokens for keywords, symbols, identifiers, integer constants, and string constants.
- Ignore whitespace and all documented comment forms.
- Track source locations on tokens for later diagnostics.
- Reject invalid characters, unterminated comments or strings, and out-of-range integer constants.

**Complete:** `jack_language::tokenizer::tokenize` returns located tokens and reports lexical errors using `CompileError`. Focused unit tests cover token categories, comments, whitespace, positions, and malformed input.

### 3. Parse Jack source

- Use a small recursive-descent parser that follows the documented Jack grammar.
- Represent parsed classes, declarations, subroutines, statements, and expressions with simple Rust enums and structs.
- Check delimiters and required keywords, and report errors at the relevant token.
- Preserve explicit parentheses. This compiler treats binary operators as equal-precedence and groups them left to right; Jack itself does not specify their precedence.

**Implemented:** `jack_language::parser::parse` produces a syntax tree for one class. Unit tests cover class declarations, statements, calls, arrays, constants, expression grouping, and syntax errors; tests have not been run.

### 4. Add symbol tables

- Track class-level `static` and `field` variables separately from subroutine `argument` and `local` variables.
- Assign each variable its VM segment and index.
- Reset subroutine scope for each subroutine while retaining class scope.
- Report duplicate declarations and references to undeclared variables.

**Implemented:** `jack_language::symbol_table::build` creates independent class and subroutine scopes, assigns VM segment indexes, and reports duplicate declarations and undeclared variables with source locations. Method parameter indexes account for the implicit receiver. Tests cover indexing, shadowing, scope boundaries, and errors; tests have not been run.

### 5. Generate VM for expressions and statements

- Emit constants and variable reads/writes.
- Compile unary and binary operators, preserving explicit grouping and applying the documented compiler behavior for binary operators.
- Compile `let`, `do`, `return`, `if`/`else`, and `while`.
- Generate unique labels for branches and loops.
- Lower multiplication and division to the corresponding VM function calls.

**Implemented:** `jack_language::codegen::generate_statements` emits VM fragments for expressions and statements, including arithmetic, comparisons, control-flow labels, calls, arrays, strings, and return values. `generate_subroutine` adds complete function declarations and setup in Step 6. Unit tests cover representative output and errors; tests have not been run.

### 6. Compile subroutines and object behavior

- Emit function declarations and initialize local variables.
- Implement method argument setup, constructor allocation/initialization, and `this` handling.
- Check subroutine return rules and validate calls against available signatures.
- Ensure constructor allocation uses the class's field count and method arguments include the implicit receiver.

**Implemented:** `jack_language::codegen::generate_subroutine` emits function declarations, local counts, method receiver setup, and constructor allocation. It checks return forms, constructor rules, and available call signatures (kind, arity, and expression return use). Same-class signatures are available here; Step 7 extends the checks to classes supplied together. Unit tests cover these behaviors; tests have not been run.

### 7. Support multiple source files and verify output

- Compile each `.jack` source independently while preserving class names for VM static variables and calls.
- Make declarations from the supplied classes available to call validation.
- Add representative multi-class fixtures and compare generated VM text with expected output.
- Report clear failures for invalid input, duplicate classes, and invalid cross-class calls.

**Implemented:** `jack_language::compiler::compile` compiles one source; `compile_sources` compiles multiple sources and returns a separate named VM output for each class. Calls to supplied classes are checked against their signatures, while calls to external runtime classes such as `Output` remain supported. Focused tests cover single- and multi-class VM output and errors; tests have not been run.

**Complete when:** The compiler handles a small multi-class Jack program and emits valid VM files for each class. Run `cargo test jack_language::` and the existing project test suite to verify the implementation; validation commands have not been run.

### 8. Optional end-to-end execution

- Implement the VM translator described in `src/virtual_machine.rs` as a separate component.
- Translate generated VM into Hack assembly, then use the existing assembler and computer to run a small program.
- Provide only the Jack OS VM routines needed by the demonstration program; the complete Jack OS remains out of scope.

**Implemented:** `virtual_machine::translator::translate` parses VM files, validates commands and function-scoped labels, emits bootstrap code, and translates arithmetic, memory, flow, and function-call commands. An end-to-end test compiles a Jack program with a constructor, supplies the minimal [`Memory.alloc`](../examples/jack-runtime/Memory.vm) runtime routine, assembles the VM output, and executes it in the computer simulator. The allocator is a simple bump allocator for examples; other Jack OS routines are not included. Tests have not been run.

**Next:** See [jack-os-plan.md](./jack-os-plan.md) for the Chapter 12 runtime and standard-library implementation plan.

## Suggested order

Complete steps 1–7 to deliver the Jack-to-VM compiler. Treat step 8 as a separate project milestone because it depends on VM translation and runtime support, not just Jack parsing and code generation.
