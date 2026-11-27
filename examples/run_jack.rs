//! Runs one of the checked-in Jack examples in the Hack computer simulator.
//!
//! Usage:
//! - `cargo run --example run_jack -- arithmetic`
//! - `cargo run --example run_jack -- strings`

use std::error::Error;
use std::fs;
use std::path::Path;

use csdiy_eocs::assembler::assemble;
use csdiy_eocs::computer::Computer;
use csdiy_eocs::gate::parse_bits;
use csdiy_eocs::jack_language::compiler::compile_sources;
use csdiy_eocs::virtual_machine::translator::{VmFile, translate};

fn main() -> Result<(), Box<dyn Error>> {
    let example_name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "arithmetic".to_owned());

    let source_names = match example_name.as_str() {
        "arithmetic" => vec!["Main.jack", "Sys.jack"],
        "strings" => vec!["Main.jack", "String.jack", "Sys.jack"],
        _ => {
            return Err(format!(
                "unknown example '{example_name}'; choose 'arithmetic' or 'strings'"
            )
            .into());
        }
    };

    let example_directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("jack")
        .join(&example_name);
    let mut jack_sources = Vec::with_capacity(source_names.len());
    for source_name in source_names {
        jack_sources.push(fs::read_to_string(example_directory.join(source_name))?);
    }
    let jack_source_refs: Vec<&str> = jack_sources.iter().map(String::as_str).collect();
    let compiled_classes = compile_sources(&jack_source_refs)?;

    let mut vm_files: Vec<VmFile<'_>> = compiled_classes
        .iter()
        .map(|class| VmFile {
            name: &class.class_name,
            source: &class.vm_code,
        })
        .collect();

    let memory_source = if example_name == "strings" {
        Some(fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples")
                .join("jack-runtime")
                .join("Memory.vm"),
        )?)
    } else {
        None
    };
    if let Some(memory_source) = &memory_source {
        vm_files.push(VmFile {
            name: "Memory",
            source: memory_source,
        });
    }

    let assembly = translate(&vm_files)?;
    let machine_code = assemble(&assembly)?;
    let program = machine_code
        .lines()
        .map(parse_bits)
        .collect::<Result<Vec<_>, _>>()?;
    let computer = run_program(&program);

    if example_name == "strings" {
        println!("stringLength = {}", read_static(&computer, 0));
        println!("firstCharacter = {}", read_static(&computer, 1));
        println!("secondCharacter = {}", read_static(&computer, 2));
        println!("thirdCharacter = {}", read_static(&computer, 3));
    } else {
        println!("result = {}", read_static(&computer, 0));
        println!("iterations = {}", read_static(&computer, 1));
    }

    Ok(())
}

fn run_program(program: &[[bool; 16]]) -> Computer {
    let mut computer = Computer::new(program);
    for _ in 0..3000 {
        computer.tick(false);
    }
    computer
}

fn read_static(computer: &Computer, index: usize) -> u16 {
    let mut address_value = 16 + index;
    let mut address = [false; 15];
    for bit in &mut address {
        *bit = address_value % 2 == 1;
        address_value /= 2;
    }

    let mut value = 0u32;
    let mut place = 1u32;
    for bit in computer.memory().read(address) {
        if bit {
            value += place;
        }
        place *= 2;
    }
    value as u16
}
