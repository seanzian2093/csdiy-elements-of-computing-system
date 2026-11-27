//! Translates VM source files into Hack assembly.
//!
//! The translator implements the stack, memory, program-flow, and function-call
//! commands described in Chapter 7 and 8. It adds bootstrap code that calls
//! `Sys.init`; programs must therefore supply that function.

use std::collections::HashSet;

/// One VM source file. `name` is its file name without the `.vm` extension.
#[derive(Debug, Clone, Copy)]
pub struct VmFile<'a> {
    pub name: &'a str,
    pub source: &'a str,
}

/// An error found while parsing or translating VM source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmError {
    pub file: String,
    pub line: usize,
    pub message: String,
}

impl VmError {
    fn new(file: &str, line: usize, message: impl Into<String>) -> Self {
        Self {
            file: file.to_owned(),
            line,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for VmError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl std::error::Error for VmError {}

/// Translates VM files into one Hack assembly program with bootstrap code.
///
/// The input must contain exactly one `Sys.init` function. Static variables use
/// their VM file's name, while branch labels are scoped to their function.
pub fn translate(files: &[VmFile<'_>]) -> Result<String, VmError> {
    if files.is_empty() {
        return Err(VmError::new(
            "<input>",
            1,
            "at least one VM file is required",
        ));
    }

    let mut file_names = HashSet::new();
    let mut function_names = HashSet::new();
    let mut parsed_files = Vec::with_capacity(files.len());
    let mut has_sys_init = false;

    for file in files {
        if !is_vm_symbol(file.name) {
            return Err(VmError::new(
                file.name,
                1,
                "VM file name is not a valid assembly symbol",
            ));
        }
        if !file_names.insert(file.name) {
            return Err(VmError::new(file.name, 1, "duplicate VM file name"));
        }

        let commands = parse_file(file)?;
        for command in &commands {
            if let Command::Function { name, .. } = &command.command {
                if !function_names.insert(name.clone()) {
                    return Err(VmError::new(
                        file.name,
                        command.line,
                        format!("duplicate function '{name}'"),
                    ));
                }
                if name == "Sys.init" {
                    has_sys_init = true;
                }
            }
        }
        parsed_files.push(commands);
    }

    if !has_sys_init {
        return Err(VmError::new(
            "<program>",
            1,
            "VM program must define function 'Sys.init'",
        ));
    }

    for (file, commands) in files.iter().zip(&parsed_files) {
        for command in commands {
            if let Command::Call { name, .. } = &command.command
                && !function_names.contains(name)
            {
                return Err(VmError::new(
                    file.name,
                    command.line,
                    format!("called function '{name}' is not defined; include its VM source file"),
                ));
            }
        }
    }

    let mut writer = CodeWriter::new();
    writer.write_bootstrap();
    for (file, commands) in files.iter().zip(&parsed_files) {
        for command in commands {
            writer.write_command(file.name, &command.command);
        }
    }
    Ok(writer.commands.join("\n"))
}

#[derive(Debug)]
struct LocatedCommand {
    line: usize,
    command: Command,
}

#[derive(Debug, Clone, Copy)]
enum Segment {
    Argument,
    Local,
    Static,
    Constant,
    This,
    That,
    Pointer,
    Temp,
}

#[derive(Debug)]
enum Command {
    Arithmetic(&'static str),
    Push(Segment, usize),
    Pop(Segment, usize),
    Label(String),
    Goto(String),
    IfGoto(String),
    Function { name: String, locals: usize },
    Call { name: String, arguments: usize },
    Return,
}

fn parse_file(file: &VmFile<'_>) -> Result<Vec<LocatedCommand>, VmError> {
    let mut commands = Vec::new();
    let mut current_function: Option<String> = None;
    let mut labels = HashSet::new();
    let mut label_references = Vec::new();

    for (line_index, source_line) in file.source.lines().enumerate() {
        let line_number = line_index + 1;
        let source = source_line.split("//").next().unwrap_or("").trim();
        if source.is_empty() {
            continue;
        }
        let words: Vec<&str> = source.split_whitespace().collect();

        let command = match words.as_slice() {
            ["push", segment, index] => {
                let segment = parse_segment(file.name, line_number, segment, true)?;
                let index = parse_index(file.name, line_number, index)?;
                if matches!(segment, Segment::Pointer) && index > 1 {
                    return Err(VmError::new(
                        file.name,
                        line_number,
                        "pointer segment index must be 0 or 1",
                    ));
                }
                if matches!(segment, Segment::Temp) && index > 7 {
                    return Err(VmError::new(
                        file.name,
                        line_number,
                        "temp segment index must be between 0 and 7",
                    ));
                }
                require_function(file.name, line_number, &current_function)?;
                Command::Push(segment, index)
            }
            ["pop", segment, index] => {
                let segment = parse_segment(file.name, line_number, segment, false)?;
                let index = parse_index(file.name, line_number, index)?;
                if matches!(segment, Segment::Pointer) && index > 1 {
                    return Err(VmError::new(
                        file.name,
                        line_number,
                        "pointer segment index must be 0 or 1",
                    ));
                }
                if matches!(segment, Segment::Temp) && index > 7 {
                    return Err(VmError::new(
                        file.name,
                        line_number,
                        "temp segment index must be between 0 and 7",
                    ));
                }
                require_function(file.name, line_number, &current_function)?;
                Command::Pop(segment, index)
            }
            ["label", label] => {
                let function = require_function(file.name, line_number, &current_function)?;
                validate_symbol(file.name, line_number, label)?;
                let scoped_label = scoped_label(function, label);
                if !labels.insert(scoped_label.clone()) {
                    return Err(VmError::new(
                        file.name,
                        line_number,
                        format!("duplicate label '{label}' in function '{function}'"),
                    ));
                }
                Command::Label(scoped_label)
            }
            ["goto", label] => {
                let function = require_function(file.name, line_number, &current_function)?;
                validate_symbol(file.name, line_number, label)?;
                let scoped_label = scoped_label(function, label);
                label_references.push((line_number, label.to_string(), scoped_label.clone()));
                Command::Goto(scoped_label)
            }
            ["if-goto", label] => {
                let function = require_function(file.name, line_number, &current_function)?;
                validate_symbol(file.name, line_number, label)?;
                let scoped_label = scoped_label(function, label);
                label_references.push((line_number, label.to_string(), scoped_label.clone()));
                Command::IfGoto(scoped_label)
            }
            ["function", name, locals] => {
                validate_symbol(file.name, line_number, name)?;
                let locals = parse_index(file.name, line_number, locals)?;
                current_function = Some((*name).to_owned());
                Command::Function {
                    name: (*name).to_owned(),
                    locals,
                }
            }
            ["call", name, arguments] => {
                validate_symbol(file.name, line_number, name)?;
                let arguments = parse_index(file.name, line_number, arguments)?;
                require_function(file.name, line_number, &current_function)?;
                Command::Call {
                    name: (*name).to_owned(),
                    arguments,
                }
            }
            ["return"] => {
                require_function(file.name, line_number, &current_function)?;
                Command::Return
            }
            [operation] => {
                require_function(file.name, line_number, &current_function)?;
                match *operation {
                    "add" => Command::Arithmetic("add"),
                    "sub" => Command::Arithmetic("sub"),
                    "neg" => Command::Arithmetic("neg"),
                    "eq" => Command::Arithmetic("eq"),
                    "gt" => Command::Arithmetic("gt"),
                    "lt" => Command::Arithmetic("lt"),
                    "and" => Command::Arithmetic("and"),
                    "or" => Command::Arithmetic("or"),
                    "not" => Command::Arithmetic("not"),
                    _ => {
                        return Err(VmError::new(
                            file.name,
                            line_number,
                            format!("unknown VM command '{operation}'"),
                        ));
                    }
                }
            }
            _ => {
                return Err(VmError::new(
                    file.name,
                    line_number,
                    "invalid command or wrong number of arguments",
                ));
            }
        };
        commands.push(LocatedCommand {
            line: line_number,
            command,
        });
    }

    for (line, label, scoped) in label_references {
        if !labels.contains(&scoped) {
            return Err(VmError::new(
                file.name,
                line,
                format!("label '{label}' is not defined in its function"),
            ));
        }
    }
    Ok(commands)
}

fn parse_segment(
    file: &str,
    line: usize,
    name: &str,
    allow_constant: bool,
) -> Result<Segment, VmError> {
    match name {
        "argument" => Ok(Segment::Argument),
        "local" => Ok(Segment::Local),
        "static" => Ok(Segment::Static),
        "constant" if allow_constant => Ok(Segment::Constant),
        "constant" => Err(VmError::new(
            file,
            line,
            "constant segment cannot be used with pop",
        )),
        "this" => Ok(Segment::This),
        "that" => Ok(Segment::That),
        "pointer" => Ok(Segment::Pointer),
        "temp" => Ok(Segment::Temp),
        _ => Err(VmError::new(
            file,
            line,
            format!("unknown VM memory segment '{name}'"),
        )),
    }
}

fn parse_index(file: &str, line: usize, text: &str) -> Result<usize, VmError> {
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit()) {
        return Err(VmError::new(
            file,
            line,
            format!("expected a non-negative integer, found '{text}'"),
        ));
    }
    let index = text
        .parse::<usize>()
        .map_err(|_| VmError::new(file, line, format!("integer '{text}' is too large")))?;
    if index > 32767 {
        return Err(VmError::new(
            file,
            line,
            "integer argument exceeds the 15-bit VM range",
        ));
    }
    Ok(index)
}

fn require_function<'a>(
    file: &str,
    line: usize,
    current_function: &'a Option<String>,
) -> Result<&'a str, VmError> {
    current_function.as_deref().ok_or_else(|| {
        VmError::new(
            file,
            line,
            "VM command appears before a function declaration",
        )
    })
}

fn validate_symbol(file: &str, line: usize, name: &str) -> Result<(), VmError> {
    if is_vm_symbol(name) {
        Ok(())
    } else {
        Err(VmError::new(
            file,
            line,
            format!("invalid VM symbol '{name}'"),
        ))
    }
}

fn is_vm_symbol(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || matches!(first, '_' | '.' | ':'))
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | ':')
        })
}

fn scoped_label(function: &str, label: &str) -> String {
    format!("{function}${label}")
}

struct CodeWriter {
    commands: Vec<String>,
    next_return_label: usize,
    next_comparison_label: usize,
}

impl CodeWriter {
    fn new() -> Self {
        Self {
            commands: Vec::new(),
            next_return_label: 0,
            next_comparison_label: 0,
        }
    }

    fn write_bootstrap(&mut self) {
        self.commands.extend([
            "@256".to_owned(),
            "D=A".to_owned(),
            "@SP".to_owned(),
            "M=D".to_owned(),
        ]);
        self.write_call("Sys.init", 0);
        self.commands.extend([
            "(__VM$BOOTSTRAP_END)".to_owned(),
            "@__VM$BOOTSTRAP_END".to_owned(),
            "0;JMP".to_owned(),
        ]);
    }

    fn write_command(&mut self, file_name: &str, command: &Command) {
        match command {
            Command::Arithmetic(operation) => self.write_arithmetic(operation),
            Command::Push(segment, index) => self.write_push(file_name, segment, *index),
            Command::Pop(segment, index) => self.write_pop(file_name, segment, *index),
            Command::Label(label) => self.commands.push(format!("({label})")),
            Command::Goto(label) => {
                self.commands.push(format!("@{label}"));
                self.commands.push("0;JMP".to_owned());
            }
            Command::IfGoto(label) => {
                self.pop_to_d();
                self.commands.push(format!("@{label}"));
                self.commands.push("D;JNE".to_owned());
            }
            Command::Function { name, locals } => {
                self.commands.push(format!("({name})"));
                for _ in 0..*locals {
                    self.write_push_constant(0);
                }
            }
            Command::Call { name, arguments } => self.write_call(name, *arguments),
            Command::Return => self.write_return(),
        }
    }

    fn write_arithmetic(&mut self, operation: &str) {
        match operation {
            "neg" | "not" => {
                self.commands.push("@SP".to_owned());
                self.commands.push("A=M-1".to_owned());
                if operation == "neg" {
                    self.commands.push("M=-M".to_owned());
                } else {
                    self.commands.push("M=!M".to_owned());
                }
            }
            "add" | "sub" | "and" | "or" => {
                self.commands.extend([
                    "@SP".to_owned(),
                    "AM=M-1".to_owned(),
                    "D=M".to_owned(),
                    "A=A-1".to_owned(),
                ]);
                let computation = match operation {
                    "add" => "M=D+M",
                    "sub" => "M=M-D",
                    "and" => "M=D&M",
                    _ => "M=D|M",
                };
                self.commands.push(computation.to_owned());
            }
            "eq" | "gt" | "lt" => self.write_comparison(operation),
            _ => unreachable!("parser accepts only arithmetic VM operations"),
        }
    }

    fn write_comparison(&mut self, operation: &str) {
        let number = self.next_comparison_label;
        self.next_comparison_label += 1;
        let true_label = format!("__VM$CMP_TRUE${number}");
        let false_label = format!("__VM$CMP_FALSE${number}");
        let end_label = format!("__VM$CMP_END${number}");

        self.commands.extend([
            "@SP".to_owned(),
            "AM=M-1".to_owned(),
            "D=M".to_owned(),
            "@R13".to_owned(),
            "M=D".to_owned(),
            "@SP".to_owned(),
            "AM=M-1".to_owned(),
            "D=M".to_owned(),
            "@R14".to_owned(),
            "M=D".to_owned(),
        ]);

        if operation != "eq" {
            // Subtracting opposite-sign values can overflow, so compare their signs first.
            let x_negative_label = format!("__VM$CMP_X_NEGATIVE${number}");
            let compare_same_sign_label = format!("__VM$CMP_SAME_SIGN${number}");
            let opposite_sign_result = if operation == "gt" {
                &true_label
            } else {
                &false_label
            };
            let negative_x_result = if operation == "lt" {
                &true_label
            } else {
                &false_label
            };

            self.commands.extend([
                "@R14".to_owned(),
                "D=M".to_owned(),
                format!("@{x_negative_label}"),
                "D;JLT".to_owned(),
                "@R13".to_owned(),
                "D=M".to_owned(),
                format!("@{opposite_sign_result}"),
                "D;JLT".to_owned(),
                format!("@{compare_same_sign_label}"),
                "0;JMP".to_owned(),
                format!("({x_negative_label})"),
                "@R13".to_owned(),
                "D=M".to_owned(),
                format!("@{negative_x_result}"),
                "D;JGE".to_owned(),
                format!("({compare_same_sign_label})"),
            ]);
        }

        self.commands.extend([
            "@R14".to_owned(),
            "D=M".to_owned(),
            "@R13".to_owned(),
            "D=D-M".to_owned(),
            format!("@{true_label}"),
        ]);
        let jump = match operation {
            "eq" => "D;JEQ",
            "gt" => "D;JGT",
            _ => "D;JLT",
        };
        self.commands.extend([
            jump.to_owned(),
            format!("({false_label})"),
            "@SP".to_owned(),
            "A=M".to_owned(),
            "M=0".to_owned(),
            format!("@{end_label}"),
            "0;JMP".to_owned(),
            format!("({true_label})"),
            "@SP".to_owned(),
            "A=M".to_owned(),
            "M=-1".to_owned(),
            format!("({end_label})"),
            "@SP".to_owned(),
            "M=M+1".to_owned(),
        ]);
    }

    fn write_push(&mut self, file_name: &str, segment: &Segment, index: usize) {
        match segment {
            Segment::Constant => self.write_push_constant(index),
            Segment::Static => {
                self.commands.push(format!("@{file_name}.{index}"));
                self.commands.push("D=M".to_owned());
                self.push_d();
            }
            Segment::Pointer => {
                let register = if index == 0 { "THIS" } else { "THAT" };
                self.commands.push(format!("@{register}"));
                self.commands.push("D=M".to_owned());
                self.push_d();
            }
            Segment::Temp => {
                self.commands.push(format!("@R{}", 5 + index));
                self.commands.push("D=M".to_owned());
                self.push_d();
            }
            _ => {
                let base = segment_base(segment);
                self.commands.extend([
                    format!("@{base}"),
                    "D=M".to_owned(),
                    format!("@{index}"),
                    "A=D+A".to_owned(),
                    "D=M".to_owned(),
                ]);
                self.push_d();
            }
        }
    }

    fn write_pop(&mut self, file_name: &str, segment: &Segment, index: usize) {
        match segment {
            Segment::Static => {
                self.pop_to_d();
                self.commands.push(format!("@{file_name}.{index}"));
                self.commands.push("M=D".to_owned());
            }
            Segment::Pointer => {
                self.pop_to_d();
                let register = if index == 0 { "THIS" } else { "THAT" };
                self.commands.push(format!("@{register}"));
                self.commands.push("M=D".to_owned());
            }
            Segment::Temp => {
                self.pop_to_d();
                self.commands.push(format!("@R{}", 5 + index));
                self.commands.push("M=D".to_owned());
            }
            Segment::Constant => {
                unreachable!("parser rejects pop to the constant segment")
            }
            _ => {
                let base = segment_base(segment);
                self.commands.extend([
                    format!("@{base}"),
                    "D=M".to_owned(),
                    format!("@{index}"),
                    "D=D+A".to_owned(),
                    "@R13".to_owned(),
                    "M=D".to_owned(),
                ]);
                self.pop_to_d();
                self.commands
                    .extend(["@R13".to_owned(), "A=M".to_owned(), "M=D".to_owned()]);
            }
        }
    }

    fn write_push_constant(&mut self, value: usize) {
        self.commands.push(format!("@{value}"));
        self.commands.push("D=A".to_owned());
        self.push_d();
    }

    fn push_d(&mut self) {
        self.commands.extend([
            "@SP".to_owned(),
            "A=M".to_owned(),
            "M=D".to_owned(),
            "@SP".to_owned(),
            "M=M+1".to_owned(),
        ]);
    }

    fn pop_to_d(&mut self) {
        self.commands
            .extend(["@SP".to_owned(), "AM=M-1".to_owned(), "D=M".to_owned()]);
    }

    fn write_call(&mut self, function: &str, argument_count: usize) {
        let return_label = format!("__VM$RETURN${}", self.next_return_label);
        self.next_return_label += 1;

        self.commands
            .extend([format!("@{return_label}"), "D=A".to_owned()]);
        self.push_d();
        for register in ["LCL", "ARG", "THIS", "THAT"] {
            self.commands.push(format!("@{register}"));
            self.commands.push("D=M".to_owned());
            self.push_d();
        }
        self.commands.extend([
            "@SP".to_owned(),
            "D=M".to_owned(),
            format!("@{argument_count}"),
            "D=D-A".to_owned(),
            "@5".to_owned(),
            "D=D-A".to_owned(),
            "@ARG".to_owned(),
            "M=D".to_owned(),
            "@SP".to_owned(),
            "D=M".to_owned(),
            "@LCL".to_owned(),
            "M=D".to_owned(),
            format!("@{function}"),
            "0;JMP".to_owned(),
            format!("({return_label})"),
        ]);
    }

    fn write_return(&mut self) {
        self.commands.extend([
            "@LCL".to_owned(),
            "D=M".to_owned(),
            "@R13".to_owned(),
            "M=D".to_owned(),
            "@5".to_owned(),
            "A=D-A".to_owned(),
            "D=M".to_owned(),
            "@R14".to_owned(),
            "M=D".to_owned(),
        ]);
        self.pop_to_d();
        self.commands.extend([
            "@ARG".to_owned(),
            "A=M".to_owned(),
            "M=D".to_owned(),
            "@ARG".to_owned(),
            "D=M".to_owned(),
            "@SP".to_owned(),
            "M=D+1".to_owned(),
        ]);
        for register in ["THAT", "THIS", "ARG", "LCL"] {
            self.commands.extend([
                "@R13".to_owned(),
                "AM=M-1".to_owned(),
                "D=M".to_owned(),
                format!("@{register}"),
                "M=D".to_owned(),
            ]);
        }
        self.commands
            .extend(["@R14".to_owned(), "A=M".to_owned(), "0;JMP".to_owned()]);
    }
}

fn segment_base(segment: &Segment) -> &'static str {
    match segment {
        Segment::Argument => "ARG",
        Segment::Local => "LCL",
        Segment::This => "THIS",
        Segment::That => "THAT",
        Segment::Static | Segment::Constant | Segment::Pointer | Segment::Temp => {
            unreachable!("these segments have direct VM translations")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VmFile, translate};
    use crate::assembler::assemble;
    use crate::computer::Computer;
    use crate::gate::{Bits, parse_bits};
    use crate::jack_language::compiler::compile_sources;

    #[test]
    fn translates_arithmetic_memory_access_and_function_calls() {
        let file = VmFile {
            name: "Sys",
            source: "function Sys.init 0\npush constant 7\npush constant 5\nadd\nreturn",
        };
        let assembly = translate(&[file]).unwrap();

        assert!(assembly.starts_with("@256\nD=A\n@SP\nM=D"));
        assert!(assembly.contains("@Sys.init\n0;JMP"));
        assert!(assembly.contains("M=D+M"));
        assert!(assembly.contains("(__VM$RETURN$"));
        assert!(assembly.contains("@R14\nA=M\n0;JMP"));
    }

    #[test]
    fn reports_invalid_commands_and_missing_bootstrap_function() {
        let invalid = translate(&[VmFile {
            name: "Sys",
            source: "function Sys.init 0\npop constant 0",
        }])
        .unwrap_err();
        assert!(
            invalid
                .message
                .contains("constant segment cannot be used with pop")
        );
        assert_eq!(invalid.line, 2);

        let missing_init = translate(&[VmFile {
            name: "Main",
            source: "function Main.main 0\npush constant 0\nreturn",
        }])
        .unwrap_err();
        assert!(
            missing_init
                .message
                .contains("must define function 'Sys.init'")
        );

        let missing_function = translate(&[VmFile {
            name: "Sys",
            source: "function Sys.init 0\ncall Output.printInt 1\nreturn",
        }])
        .unwrap_err();
        assert!(
            missing_function
                .message
                .contains("include its VM source file")
        );
    }

    #[test]
    fn compiles_assembles_and_runs_a_jack_program() {
        let classes = compile_sources(&[
            "class Main { static int result; field int value; \
             constructor Main new() { let value = 13; return this; } \
             method int get() { return value; } \
             function void main() { var Main item; let item = Main.new(); \
             if (32767 > -1) { let result = item.get(); } \
             else { let result = 0; } return; } }",
            "class Sys { function void init() { do Main.main(); \
             while (true) { } return; } }",
        ])
        .unwrap();

        let mut files: Vec<VmFile<'_>> = classes
            .iter()
            .map(|class| VmFile {
                name: &class.class_name,
                source: &class.vm_code,
            })
            .collect();
        files.push(VmFile {
            name: "Memory",
            source: include_str!("../../examples/jack-runtime/Memory.vm"),
        });

        let assembly = translate(&files).unwrap();
        let machine_code = assemble(&assembly).unwrap();
        let program: Vec<Bits> = machine_code
            .lines()
            .map(|line| parse_bits(line).unwrap())
            .collect();
        let mut computer = Computer::new(&program);
        let result_address = address(16);
        let expected_result = parse_bits("0000_0000_0000_1101").unwrap();

        for _ in 0..3000 {
            computer.tick(false);
            if computer.memory().read(result_address) == expected_result {
                break;
            }
        }

        assert_eq!(
            computer.memory().read(result_address),
            expected_result,
            "Main.result was not written by the executed Jack program"
        );
    }

    fn address(mut value: usize) -> [bool; 15] {
        let mut bits = [false; 15];
        for bit in &mut bits {
            *bit = value % 2 == 1;
            value /= 2;
        }
        bits
    }
}
