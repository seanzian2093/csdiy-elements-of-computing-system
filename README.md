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

Sequential chips are implemented in `sequentials.rs`

## Chapter 4 - Machine Language

Nothing is implemented in `machine_language.rs`, just documentation.

## Chapter 5 - Computer

Computer related chips are implemented in `computer.rs`

## Chapter 6 - Assembler

Assembler is implemented in `assembler.rs`

## Chapter 7 & 8 - Virtual Machine

Translator is implemented in `virtual_machine.rs` and folder `virtual_machine`.

## Chapter 9 - Jack Language

Jack language related modules is in `jack_language.rs` and folder `jack_language`.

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
provides its own class. It also adds the standard Keyboard and `Sys` classes if
the directory does not provide them. It then translates the VM code, assembles
it, and opens the simulator screen. Other Jack classes in the directory are
compiled as application code.

Jack mode simulates larger cycle batches and skips the assembly runner's frame
delay so software-rendered output is not artificially throttled.

In Jack mode, the simulator polls host keyboard events every 1,000 simulated
cycles. The first supported held key is passed to the Jack keyboard device;
releasing it returns the device value to zero. Letters use lowercase unless
Shift is held, and the number-row keys produce their shifted punctuation with
Shift. Enter, Backspace, arrows, navigation keys, and F1-F12 use the Hack
keyboard key codes.

The demo prints the uppercase and lowercase English alphabet with
`Output.printString`. The current screen font renders lowercase letters as
uppercase. Its directory supplies a compact Screen class that batches text
glyph rows, avoiding the unused drawing routines in the full OS Screen class.

To try the Jack keyboard utilities, run:

```sh
cargo run -- --jack examples/jack-os/keyboard-demo
```

Click the simulator window. When prompted, hold a key briefly and release it.
Type a line and press Enter, then enter an integer and press Enter. The program uses
`Keyboard.readChar`, `Keyboard.readLine`, and `Keyboard.readInt`, and displays
the values it received. Releasing each key is necessary because the Jack
keyboard routines wait for a key press and release before returning.
This demo provides a smaller `Output` class with a limited font and a minimal
`Sys` class to keep the combined program within Hack's instruction ROM limit.
The font includes letters, digits, spaces, colons, and minus signs; unrecognized
characters are shown as question marks.
