# CS DIY - the Elements of Computing System

## Chapter 1 - Boolean Logic

Gates are implemented in `gate.rs`

- Nand
- Not
- And
- Or
- Xor
- Mux
- DMux
- Not16
- And16
- Or16
- Mux16

## Chapter 2 - Boolean Arithmetic

Gates are implemented in `gate.rs`

- Half Adder
- Full Adder
- 16 bit Adder
- Incrementer

## Chapter 3 - Sequential Logic

Chips are implemented in `sequentials.rs`

## Chapter 4 - Machine Language

Nothing is implemented in `machine_language.rs`, just documentation.

## Chapter 5 - Computer

Chips are implemented in `computer.rs`

## Chapter 6 - Assembler

Assembler is implemented in `assembler.rs`

## Chapter 7 & 8 - Virtual Machine

## Chapter 9 - Jack Language

## Run a Hack assembly program

Run the default checkerboard example:

```sh
cargo run
```

To load another assembly file, pass its path after `--`:

```sh
cargo run -- examples/FillScreen.asm
cargo run -- examples/seven_plus_five.asm
```

The simulator assembles the file, runs it, and displays its Hack screen until
the window is closed.

## Run a Jack program on the virtual screen

Run the printable ASCII demo:

```sh
cargo run -- --jack examples/jack-os/ascii
```

The Jack source directory contains the application and may include its own
`Sys.jack` entry point. The runner compiles those files, adds the standard
Memory, Array, Math, String, Screen, and Output classes unless the directory
provides its own class, and adds the standard `Sys` class if needed. It then
translates the VM code, assembles it, and opens the simulator screen. Other Jack
classes in the directory are compiled as application code.

Jack mode simulates larger cycle batches and skips the assembly runner's frame
delay so software-rendered output is not artificially throttled.

The demo prints the uppercase and lowercase English alphabet with
`Output.printString`. The current screen font renders lowercase letters as
uppercase. Its directory supplies a compact Screen class that batches text
glyph rows, avoiding the unused drawing routines in the full OS Screen class.
