use csdiy_eocs::assembler::assemble;
use csdiy_eocs::computer::{Computer, ScreenWindow};
use csdiy_eocs::gate::{Bits, parse_bits};
use std::error::Error;
use std::fs;
use std::io;
use std::time::Duration;

const DEFAULT_PROGRAM: &str = "examples/Checkerboard.asm";
const CYCLES_PER_FRAME: usize = 10_000;

fn main() -> Result<(), Box<dyn Error>> {
    let program_path = std::env::args_os()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_PROGRAM.into());
    let source = fs::read_to_string(program_path)?;
    let machine_code = assemble(&source)?;
    let program: Vec<Bits> = machine_code
        .lines()
        .map(parse_bits)
        .collect::<Result<_, _>>()?;

    if program.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "assembly program contains no instructions",
        )
        .into());
    }

    let mut computer = Computer::new(&program);
    let mut window = ScreenWindow::new()?;

    while window.is_open() {
        for _ in 0..CYCLES_PER_FRAME {
            computer.tick(false);
        }

        window.update(computer.memory().screen())?;
        std::thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}
