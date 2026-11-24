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
