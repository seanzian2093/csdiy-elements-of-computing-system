use csdiy_eocs::assembler::assemble;
use csdiy_eocs::computer::{Computer, ScreenWindow};
use csdiy_eocs::gate::{Bits, parse_bits};
use csdiy_eocs::jack_language::compiler::compile_sources;
use csdiy_eocs::virtual_machine::translator::{VmFile, translate};
use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

const DEFAULT_PROGRAM: &str = "examples/Checkerboard.asm";
const CYCLES_PER_FRAME: usize = 10_000;
const JACK_CYCLES_PER_FRAME: usize = 100_000;
const JACK_CYCLES_PER_KEYBOARD_POLL: usize = 1_000;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let (program, is_jack_program) = match arguments.as_slice() {
        [] => (load_assembly_program(Path::new(DEFAULT_PROGRAM))?, false),
        [flag, directory] if flag.as_os_str() == OsStr::new("--jack") => {
            (load_jack_directory(Path::new(directory))?, true)
        }
        [path] => (load_assembly_program(Path::new(path))?, false),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "usage: cargo run [-- <assembly-file> | -- --jack <jack-source-directory>]",
            )
            .into());
        }
    };

    let mut computer = Computer::new(&program);
    let mut window = ScreenWindow::new()?;
    let cycles_per_frame = if is_jack_program {
        JACK_CYCLES_PER_FRAME
    } else {
        CYCLES_PER_FRAME
    };

    while window.is_open() {
        let mut cycles_remaining = cycles_per_frame;
        while cycles_remaining > 0 && window.is_open() {
            let cycles_to_run =
                if is_jack_program && cycles_remaining > JACK_CYCLES_PER_KEYBOARD_POLL {
                    JACK_CYCLES_PER_KEYBOARD_POLL
                } else {
                    cycles_remaining
                };
            for _ in 0..cycles_to_run {
                computer.tick(false);
            }
            cycles_remaining -= cycles_to_run;

            if is_jack_program {
                window.poll_keyboard(computer.memory_mut().keyboard_mut());
            }
        }

        if !window.is_open() {
            break;
        }
        window.update(computer.memory().screen())?;
        if !is_jack_program {
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    Ok(())
}

fn load_assembly_program(path: &Path) -> Result<Vec<Bits>, Box<dyn Error>> {
    let source = fs::read_to_string(path)?;
    assemble_program(&source)
}

fn load_jack_directory(directory: &Path) -> Result<Vec<Bits>, Box<dyn Error>> {
    let mut source_paths = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == OsStr::new("jack"))
        {
            source_paths.push(path);
        }
    }
    source_paths.sort();

    if source_paths.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Jack source directory contains no .jack files",
        )
        .into());
    }

    let contains_class = |class_name: &str| {
        source_paths
            .iter()
            .any(|path| path.file_stem() == Some(OsStr::new(class_name)))
    };
    let mut jack_sources = source_paths
        .iter()
        .map(fs::read_to_string)
        .collect::<Result<Vec<_>, _>>()?;

    let os_directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/jack-os");
    for class_name in [
        "Memory", "Array", "Math", "String", "Screen", "Output", "Keyboard", "Sys",
    ] {
        if !contains_class(class_name) {
            jack_sources.push(fs::read_to_string(
                os_directory.join(format!("{class_name}.jack")),
            )?);
        }
    }

    let source_references: Vec<_> = jack_sources.iter().map(String::as_str).collect();
    let compiled_classes = compile_sources(&source_references)?;
    let vm_files: Vec<VmFile<'_>> = compiled_classes
        .iter()
        .map(|class| VmFile {
            name: &class.class_name,
            source: &class.vm_code,
        })
        .collect();
    let assembly = translate(&vm_files)?;
    assemble_program(&assembly)
}

fn assemble_program(source: &str) -> Result<Vec<Bits>, Box<dyn Error>> {
    let machine_code = assemble(source)?;
    let program: Vec<Bits> = machine_code
        .lines()
        .map(parse_bits)
        .collect::<Result<_, _>>()?;

    if program.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "program contains no instructions",
        )
        .into());
    }

    Ok(program)
}
