//! Shared helpers for running Jack OS tests in the Hack computer simulator.

use std::error::Error;

use crate::assembler::assemble;
use crate::computer::Computer;
use crate::gate::{Bits, parse_bits};
use crate::jack_language::compiler::compile_sources;
use crate::virtual_machine::translator::{VmFile, translate};

pub(crate) struct JackTestComputer {
    computer: Computer,
}

impl JackTestComputer {
    pub(crate) fn from_jack_sources(
        jack_sources: &[&str],
        runtime_vm_files: &[VmFile<'_>],
    ) -> Result<Self, Box<dyn Error>> {
        let compiled_classes = compile_sources(jack_sources)?;
        let mut vm_files: Vec<VmFile<'_>> = compiled_classes
            .iter()
            .map(|class| VmFile {
                name: &class.class_name,
                source: &class.vm_code,
            })
            .collect();
        vm_files.extend(runtime_vm_files.iter().copied());

        let assembly = translate(&vm_files)?;
        Self::from_hack_assembly(&assembly)
    }

    pub(crate) fn from_hack_assembly(assembly: &str) -> Result<Self, Box<dyn Error>> {
        let machine_code = assemble(assembly)?;
        let program: Vec<Bits> = machine_code
            .lines()
            .map(parse_bits)
            .collect::<Result<_, _>>()?;
        Ok(Self {
            computer: Computer::new(&program),
        })
    }

    pub(crate) fn run_cycles(&mut self, cycles: usize) {
        for _ in 0..cycles {
            self.computer.tick(false);
        }
    }

    pub(crate) fn run_until_static_nonzero(&mut self, index: usize, max_cycles: usize) -> bool {
        if self.read_static(index) != 0 {
            return true;
        }

        let mut remaining_cycles = max_cycles;
        while remaining_cycles > 0 {
            let cycles_to_run = if remaining_cycles < 100 {
                remaining_cycles
            } else {
                100
            };
            self.run_cycles(cycles_to_run);
            remaining_cycles -= cycles_to_run;
            if self.read_static(index) != 0 {
                return true;
            }
        }
        false
    }

    pub(crate) fn run_until_static_value(
        &mut self,
        index: usize,
        value: u16,
        max_cycles: usize,
    ) -> bool {
        if self.read_static(index) == value {
            return true;
        }

        let mut remaining_cycles = max_cycles;
        while remaining_cycles > 0 {
            let cycles_to_run = if remaining_cycles < 100 {
                remaining_cycles
            } else {
                100
            };
            self.run_cycles(cycles_to_run);
            remaining_cycles -= cycles_to_run;
            if self.read_static(index) == value {
                return true;
            }
        }
        false
    }

    /// Reads a static variable by its symbol index in the assembler's RAM table.
    ///
    /// Static variables are assigned addresses starting at RAM[16]. Tests should
    /// supply their VM files in the same order used to assign those symbols.
    pub(crate) fn read_static(&self, index: usize) -> u16 {
        self.read_ram(16 + index)
    }

    pub(crate) fn read_ram(&self, address: usize) -> u16 {
        let mut address_value = address;
        let mut address_bits = [false; 15];
        // Convert decimal numeric RAM address to 15-bit address format
        // e.g., 5, binary 101, becomes[true, false, true, ...]
        for bit in &mut address_bits {
            *bit = address_value % 2 == 1;
            address_value /= 2;
        }

        // Define as u32 to handle u16 safely
        let mut value = 0u32;
        let mut place = 1u32;
        for bit in self.computer.memory().read(address_bits) {
            if bit {
                value += place;
            }
            place *= 2;
        }
        value as u16
    }

    pub(crate) fn screen_pixel(&self, x: usize, y: usize) -> bool {
        self.computer.memory().screen().get_pixel(x, y)
    }

    pub(crate) fn press_key(&mut self, key_code: u16) {
        self.computer
            .memory_mut()
            .keyboard_mut()
            .press_key(word_bits(key_code));
    }

    pub(crate) fn release_key(&mut self) {
        self.computer.memory_mut().keyboard_mut().release_key();
    }
}

fn word_bits(mut value: u16) -> Bits {
    std::array::from_fn(|_| {
        let bit = value % 2 == 1;
        value /= 2;
        bit
    })
}

#[cfg(test)]
mod tests {
    use super::JackTestComputer;

    #[test]
    fn compiles_and_runs_jack_with_the_memory_class() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/memory/Main.jack"),
            include_str!("../examples/jack-os/tests/memory/Sys.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_nonzero(12, 10000),
            "Memory test did not set its completion flag"
        );

        // Read RAM at 16+index, where `Main` class's static variables are stored
        assert_eq!(computer.read_static(0), 2050);
        assert_eq!(computer.read_static(1), 2054);
        assert_eq!(computer.read_static(2), 123);
        assert_eq!(computer.read_static(3), 456);
        assert_eq!(computer.read_static(4), 321);
        assert_eq!(computer.read_static(5), 2050);
        assert_eq!(computer.read_static(6), 789);
        assert!(computer.read_static(7) > 0);
        assert_eq!(computer.read_static(8), 0);
        assert_eq!(computer.read_static(9), 0);
        assert_eq!(computer.read_static(10), 0);
        assert_eq!(computer.read_static(11), 0);
    }

    #[test]
    fn allocates_reads_and_reuses_jack_arrays() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/array/Main.jack"),
            include_str!("../examples/jack-os/tests/array/Sys.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_nonzero(7, 10000),
            "Array test did not set its completion flag"
        );

        assert_eq!(computer.read_static(0), 2050);
        assert_eq!(computer.read_static(1), 2054);
        assert_eq!(computer.read_static(2), 123);
        assert_eq!(computer.read_static(3), 456);
        assert!(computer.read_static(4) > 0);
        assert_eq!(computer.read_static(5), 2054);
        assert_eq!(computer.read_static(6), 789);
    }

    #[test]
    fn runs_jack_math_operations() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/math/Main.jack"),
            include_str!("../examples/jack-os/tests/math/Sys.jack"),
            include_str!("../examples/jack-os/Math.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_nonzero(18, 100000),
            "Math test did not set its completion flag"
        );

        assert_eq!(computer.read_static(0), 12);
        assert_eq!(computer.read_static(1), 32768);
        assert_eq!(computer.read_static(2), 65533);
        assert_eq!(computer.read_static(3), 9);
        assert_eq!(computer.read_static(4), 42);
        assert_eq!(computer.read_static(5), 65494);
        assert_eq!(computer.read_static(6), 60000);
        assert_eq!(computer.read_static(7), 6);
        assert_eq!(computer.read_static(8), 65530);
        assert_eq!(computer.read_static(9), 65530);
        assert_eq!(computer.read_static(10), 6);
        assert_eq!(computer.read_static(11), 0);
        assert_eq!(computer.read_static(12), 65535);
        assert_eq!(computer.read_static(13), 0);
        assert_eq!(computer.read_static(14), 1);
        assert_eq!(computer.read_static(15), 3);
        assert_eq!(computer.read_static(16), 181);
        assert_eq!(computer.read_static(17), 0);
    }

    #[test]
    fn runs_jack_string_operations() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/string/Main.jack"),
            include_str!("../examples/jack-os/tests/string/Sys.jack"),
            include_str!("../examples/jack-os/String.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
            include_str!("../examples/jack-os/Math.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_nonzero(21, 100000),
            "String test did not set its completion flag"
        );

        assert_eq!(computer.read_static(0), 2050);
        assert_eq!(computer.read_static(1), 6);
        assert_eq!(computer.read_static(2), 32768);
        assert_eq!(computer.read_static(3), 45);
        assert_eq!(computer.read_static(4), 56);
        assert_eq!(computer.read_static(5), 12345);
        assert_eq!(computer.read_static(6), 2);
        assert_eq!(computer.read_static(7), 90);
        assert_eq!(computer.read_static(8), 0);
        assert_eq!(computer.read_static(9), 0);
        assert_eq!(computer.read_static(10), 67);
        assert_eq!(computer.read_static(11), 1);
        assert_eq!(computer.read_static(12), 67);
        assert_eq!(computer.read_static(13), 0);
        assert_eq!(computer.read_static(14), 0);
        assert_eq!(computer.read_static(15), 0);
        assert_eq!(computer.read_static(16), 128);
        assert_eq!(computer.read_static(17), 129);
        assert_eq!(computer.read_static(18), 34);
        assert_eq!(computer.read_static(19), computer.read_static(0));
        assert_eq!(computer.read_static(20), 0);
    }

    #[test]
    fn runs_jack_screen_operations() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/screen/Main.jack"),
            include_str!("../examples/jack-os/tests/screen/Sys.jack"),
            include_str!("../examples/jack-os/Screen.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            // 83.54s
            computer.run_until_static_nonzero(0, 1000000),
            "Screen test did not set its completion flag"
        );

        assert!(!computer.screen_pixel(0, 0));
        assert!(computer.screen_pixel(511, 255));
        assert!(computer.screen_pixel(2, 5));
        assert!(computer.screen_pixel(4, 5));
        assert!(computer.screen_pixel(8, 8));
        assert!(computer.screen_pixel(9, 9));
        assert!(computer.screen_pixel(11, 10));
        assert!(computer.screen_pixel(14, 13));
        assert!(computer.screen_pixel(20, 18));
        assert!(computer.screen_pixel(22, 20));
        assert!(!computer.screen_pixel(20, 20));
    }

    #[test]
    #[ignore = "clearScreen writes all 8,192 screen words through the cycle-level simulator"]
    fn runs_jack_screen_clear() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/screen/clear/Main.jack"),
            include_str!("../examples/jack-os/tests/screen/Sys.jack"),
            include_str!("../examples/jack-os/Screen.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_nonzero(0, 1000000),
            "Screen clear test did not set its completion flag"
        );

        assert!(!computer.screen_pixel(100, 100));
    }

    #[test]
    fn runs_jack_output_operations() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/output/Main.jack"),
            include_str!("../examples/jack-os/tests/screen/Sys.jack"),
            include_str!("../examples/jack-os/Output.jack"),
            include_str!("../examples/jack-os/String.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
            include_str!("../examples/jack-os/Math.jack"),
            include_str!("../examples/jack-os/ascii/Screen.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            // 420.26s
            computer.run_until_static_nonzero(0, 1000000),
            "Output test did not set its completion flag"
        );

        assert!(computer.screen_pixel(3, 3));
        assert!(computer.screen_pixel(507, 3));
        assert!(!computer.screen_pixel(3, 14));
        assert!(computer.screen_pixel(3, 25));
        assert!(computer.screen_pixel(10, 25));
        assert!(computer.screen_pixel(3, 60));
        assert!(computer.screen_pixel(27, 62));
    }

    #[test]
    fn runs_jack_keyboard_input() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/keyboard/Main.jack"),
            include_str!("../examples/jack-os/tests/keyboard/Sys.jack"),
            include_str!("../examples/jack-os/Keyboard.jack"),
            include_str!("../examples/jack-os/tests/keyboard/Output.jack"),
            include_str!("../examples/jack-os/String.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
            include_str!("../examples/jack-os/Math.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_value(0, 1, 100000),
            "Keyboard test did not reach readChar"
        );
        computer.press_key(67);
        computer.run_cycles(1000);
        computer.release_key();

        assert!(
            computer.run_until_static_value(0, 2, 100000),
            "Keyboard test did not finish readChar"
        );
        // Leave each key released long enough for readKey to observe the key-up state.
        computer.press_key(65);
        computer.run_cycles(5000);
        computer.release_key();
        computer.run_cycles(1000);
        computer.press_key(129);
        computer.run_cycles(5000);
        computer.release_key();
        computer.run_cycles(1000);
        computer.press_key(66);
        computer.run_cycles(5000);
        computer.release_key();
        computer.run_cycles(1000);
        computer.press_key(128);
        computer.run_cycles(5000);
        computer.release_key();

        assert!(
            computer.run_until_static_value(0, 3, 100000),
            "Keyboard test did not finish readLine"
        );
        computer.press_key(55);
        computer.run_cycles(5000);
        computer.release_key();
        computer.run_cycles(1000);
        computer.press_key(128);
        computer.run_cycles(5000);
        computer.release_key();

        assert!(
            computer.run_until_static_nonzero(6, 100000),
            "Keyboard test did not set its completion flag"
        );

        assert_eq!(computer.read_static(1), 67);
        assert_eq!(computer.read_static(2), 67);
        assert_eq!(computer.read_static(3), 1);
        assert_eq!(computer.read_static(4), 66);
        assert_eq!(computer.read_static(5), 7);
    }

    #[test]
    fn runs_jack_sys_startup_and_wait() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/sys/Main.jack"),
            include_str!("../examples/jack-os/Sys.jack"),
            include_str!("../examples/jack-os/tests/sys/Output.jack"),
            include_str!("../examples/jack-os/String.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
            include_str!("../examples/jack-os/Math.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_value(0, 2, 100000),
            "Sys.init did not run Main.main after initialization"
        );
        computer.run_cycles(1000);

        assert_eq!(computer.read_static(0), 2);
        assert_eq!(computer.read_static(1), 1);
        assert_eq!(computer.read_static(6), 2048);
    }

    #[test]
    fn sys_error_prints_and_halts() {
        let jack_sources = [
            include_str!("../examples/jack-os/tests/sys/error/Main.jack"),
            include_str!("../examples/jack-os/Sys.jack"),
            include_str!("../examples/jack-os/tests/sys/Output.jack"),
            include_str!("../examples/jack-os/String.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
            include_str!("../examples/jack-os/Math.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();

        assert!(
            computer.run_until_static_nonzero(5, 100000),
            "Sys.error did not print its error line"
        );
        computer.run_cycles(1000);

        assert_eq!(computer.read_static(0), 1);
        assert_eq!(computer.read_static(1), 1);
        assert_eq!(computer.read_static(2), 3);
        assert_eq!(computer.read_static(3), 69);
        assert_eq!(computer.read_static(4), 17);
        assert_eq!(computer.read_static(5), 1);
    }

    #[test]
    fn runs_jack_os_integration() {
        let jack_sources = [
            include_str!("../examples/jack-os/integration/Main.jack"),
            include_str!("../examples/jack-os/Sys.jack"),
            include_str!("../examples/jack-os/Memory.jack"),
            include_str!("../examples/jack-os/Array.jack"),
            include_str!("../examples/jack-os/Math.jack"),
            include_str!("../examples/jack-os/String.jack"),
            include_str!("../examples/jack-os/Screen.jack"),
            include_str!("../examples/jack-os/tests/sys/Output.jack"),
            include_str!("../examples/jack-os/Keyboard.jack"),
        ];
        let mut computer = JackTestComputer::from_jack_sources(&jack_sources, &[]).unwrap();
        computer.press_key(65);

        assert!(
            computer.run_until_static_nonzero(3, 1000000),
            "Jack OS integration program did not finish"
        );
        computer.release_key();

        assert_eq!(computer.read_static(0), 42);
        assert_eq!(computer.read_static(1), 65);
        assert_eq!(computer.read_static(2), 2);
        assert_eq!(computer.read_static(3), 1);
        assert!(!computer.screen_pixel(41, 0));
        assert!(computer.screen_pixel(42, 0));
        assert!(!computer.screen_pixel(43, 0));
    }

    #[test]
    fn can_inspect_screen_pixels_and_inject_keyboard_events() {
        let mut computer = JackTestComputer::from_hack_assembly("@1\nD=A\n@SCREEN\nM=D").unwrap();
        computer.run_cycles(4);
        assert!(computer.screen_pixel(0, 0));

        computer.press_key(65);
        assert_eq!(computer.read_ram(24576), 65);
        computer.release_key();
        assert_eq!(computer.read_ram(24576), 0);
    }
}
