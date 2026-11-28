# Jack Operating System Implementation Plan

## Goal and scope

Implement the Jack OS described in Chapter 12 of *The Elements of Computing
Systems*. This is a small runtime and standard library written in Jack, not a
general-purpose operating system. It provides memory and math services, strings
and arrays, screen and keyboard access, text output, and program startup services.

The OS should compile with this repository's Jack compiler, produce VM files that
the VM translator can link, and support small programs running in the Hack computer
simulator.

## Current starting point

- The Jack compiler and VM-to-Hack translator are implemented.
- The translator starts at `Sys.init` and reports calls to functions whose VM
  implementation was not supplied.
- `examples/jack-runtime/Memory.vm` contains a minimal bump allocator for examples.
  It does not implement `peek`, `poke`, or `deAlloc`.
- `examples/jack/strings/String.jack` is a small demonstration class, not the full
  Jack `String` library.
- `examples/run_jack.rs` runs example programs and reads static variables, but does
  not display the simulated screen or provide keyboard input.

Keep the current examples as demonstrations. Develop the OS classes separately,
for example under `examples/jack-os/`, so that their APIs and runtime files do not
become confused with the smaller example implementations.

## Steps

### 1. Prepare OS testing support

- Add small Jack test programs that call OS routines and store results in static
  variables.
- Extend the runner or add test helpers to inspect screen pixels and inject keyboard
  press/release events through the computer simulator.
- Compile OS classes together with each test program, then pass every generated VM
  class to the translator.
- Keep each test focused on one OS class or behavior.

**Implemented:** `src/test_support.rs` provides a shared simulator harness for
compiling Jack sources with additional VM runtime files, running a fixed number of
cycles or until a Jack test sets a completion flag (with a cycle limit), reading
static/RAM values, inspecting screen pixels, and injecting keyboard events.
`examples/jack-os/tests/memory/` includes a focused Jack test program that stores
array values in statics. Tests cover the harness pipeline and device access. The
suite passed before adding completion flags; this change has not been rerun.

**Complete when:** Tests can compile and execute a Jack program with supplied OS VM
files and inspect its results without requiring manual simulator interaction.

### 2. Implement `Memory`

- Add the Jack `Memory` class with `init`, `peek`, `poke`, `alloc`, and `deAlloc`.
- Implement `peek` and `poke` using the Jack array-reference technique for direct
  access to Hack RAM.
- Begin with a simple allocator that advances a heap pointer from RAM address 2048.
- Add deallocation and reuse using a free list; document whether allocation uses
  first-fit or best-fit.
- Check invalid addresses, allocation sizes, and heap exhaustion. Define these
  behaviors consistently with the available Jack OS error mechanism.
- Test ordinary RAM, heap allocation, adjacent allocations, and freeing/reusing a
  block.

**Implemented:** `examples/jack-os/Memory.jack` provides direct RAM/device access,
a heap beginning at RAM address 2048, and a first-fit free list. Blocks use a
two-word header; freed blocks are reused whole, without splitting or coalescing.
Invalid `peek` addresses return zero, invalid `poke` and `deAlloc` requests are
ignored, and invalid or exhausted allocations return `null` because `Sys.error`
has not been implemented yet. Zero-size allocations return a valid pointer with no
payload. Heap growth stops before screen memory. The focused test covers RAM access,
adjacent allocations, reuse, zero/negative/oversized allocations, and invalid
addresses. The suite passed before adding completion flags; this change has not
been rerun.

The heap follows the conventional Hack layout beginning at 2048; it assumes the VM
stack remains below that address. This allocator does not detect stack overflow.

**Complete when:** Memory routines pass focused tests and allocations stay within
the heap region below screen memory, assuming the VM stack remains below 2048.

### 3. Implement `Array`

- Add `Array.new(size)` using `Memory.alloc`.
- Add `Array.dispose()` using `Memory.deAlloc`.
- Test zero and ordinary sizes, stored values, and disposal.

**Implemented:** `examples/jack-os/Array.jack` delegates allocation to `Memory.alloc`
and disposal to `Memory.deAlloc`. A focused simulator test covers zero- and
nonzero-sized arrays, reading and writing elements, and reusing a disposed block.
The suite passed before adding completion flags; this change has not been rerun.

**Complete when:** Jack programs can create and use arrays through the OS API.

### 4. Implement `Math`

- Implement `init`, `abs`, `min`, and `max`.
- Implement `multiply` and `divide` with bounded algorithms appropriate for 16-bit
  values, including negative operands and edge cases.
- Implement integer `sqrt` with a bounded search.
- Avoid relying on the Math routines from their own implementations unless the
  dependency is intentional.
- Define and test behavior for division by zero and values outside the supported
  result range.

**Implemented:** `examples/jack-os/Math.jack` provides all planned routines. It uses
repeated addition/subtraction for multiplication and division, and subtracts
successive odd numbers for integer square root. Division by zero and square roots
of negative values return zero. Arithmetic follows 16-bit wraparound, so the
unrepresentable absolute value of -32768 and -32768 / -1 both remain -32768. A
focused simulator test covers signed values, division by zero, overflow, and square
root boundaries. The suite passed before adding completion flags; this change has
not been rerun.

**Complete when:** Arithmetic routines have focused tests for positive, negative,
zero, boundary, and overflow-related inputs.

### 5. Implement `String`

- Replace the demonstration class with the Chapter 12 API.
- Store characters in an array and track both current length and maximum capacity.
- Implement construction, disposal, length, character access and mutation,
  append/erase operations, integer conversion, and the backspace, quote, and newline
  character functions.
- Check capacity and index boundaries.
- Test empty strings, appending to capacity, mutation, erasure, and integer
  conversions.

**Implemented:** `examples/jack-os/String.jack` provides the Chapter 12 API using
the OS `Array` and `Math` classes. Invalid character indexes return zero or are
ignored; appending at capacity is ignored, and `setInt` leaves the string unchanged
if the complete value will not fit. `intValue` returns zero for empty or malformed
text, and integer arithmetic follows the 16-bit behavior of the VM. The focused
simulator test covers character operations, capacity, integer conversions,
character constants, and disposal/reuse. This implementation and its test have not
been run.

**Complete when:** String operations work without depending on the example-only
implementation.

### 6. Implement `Screen`

- Add the Chapter 12 screen API, including color, clear, pixel, line, rectangle, and
  circle operations.
- Use the Hack screen memory map through `Memory.peek` and `Memory.poke`.
- Handle coordinate limits and avoid arithmetic overflow in drawing algorithms.
- Test the screen memory map and boundary coordinates by inspecting simulator pixels.

**Implemented:** `examples/jack-os/Screen.jack` implements the Chapter 12 color,
clear, pixel, line, filled-rectangle, and circle operations. Pixel reads and writes
use `Memory.peek` and `Memory.poke`; `clearScreen` writes the contiguous screen
memory range directly. Invalid coordinates are ignored; circles with radii above
255 are ignored to keep drawing arithmetic within range. A simulator test checks
color changes, screen corners, and shape pixels. Clearing is covered by a
separate ignored simulator test because the Jack implementation writes all 8,192
screen words and the cycle-level simulator makes that test slow. Run it explicitly
with `cargo test runs_jack_screen_clear -- --ignored`. Neither test has been run.

**Complete when:** Drawing routines modify the expected screen pixels in the
simulator.

### 7. Implement `Output`

- Add cursor management, cursor movement, character/string/integer output, newline,
  and backspace operations.
- Draw characters using a clearly defined bitmap representation and screen routines.
- Test cursor boundaries, line wrapping, clearing, and representative characters.

**Implemented:** `examples/jack-os/Output.jack` provides cursor movement,
character, string, and integer printing, newline, and backspace. It uses a
readable 3-by-5 bitmap font for printable ASCII; lowercase letters display as
uppercase. Text occupies a 64-column by 23-row grid of 8-by-11-pixel cells.
Invalid cursor positions are ignored, backspace erases the prior glyph, and
advancing past the last row clears the screen and returns to the top. A simulator
test covers glyph pixels, cursor wrapping and bounds, string/integer printing, and
backspace clearing. The test has not been run.

**Complete when:** Programs can render and update readable text through the Jack
output API.

### 8. Implement `Keyboard`

- Implement `keyPressed` using the Hack keyboard memory map.
- Implement character and line input, including press/release behavior, echoing,
  newline, and backspace handling.
- Implement integer input using the String and Math services.
- Use simulator input hooks to test repeatable key sequences; avoid tests that wait
  indefinitely for physical input.

**Implemented:** `examples/jack-os/Keyboard.jack` provides `keyPressed`,
`readChar`, `readLine`, and `readInt`. Blocking reads wait for a key press and
release; `readChar` echoes input, while `readLine` echoes accepted characters,
supports backspace editing, and returns on Enter. Lines are limited to 80
characters, and `readInt` returns zero for empty or malformed input through the
String conversion behavior. A simulator test injects deterministic key events
and checks character, edited-line, and integer input. It uses an Output stub to
keep the test focused on input behavior rather than slow screen rendering. The
test has not been run.

**Complete when:** Automated tests can supply keys and verify character, line, and
integer input results.

### 9. Implement `Sys`

- Make `Sys.init` initialize the OS classes in a documented order, then call
  `Main.main`.
- Implement `halt`, `error`, and `wait`.
- Ensure the VM translator bootstrap and OS startup agree on `Sys.init`.
- Test startup with a small application and test the remaining services separately.

**Implemented:** `examples/jack-os/Sys.jack` initializes Memory, Math, then
Output before invoking `Main.main`; Array and String have no global initialization,
and Keyboard has no initialization routine. It halts after the application
returns, prints `ERR` and the error code before halting on `Sys.error`, and
implements `wait` as a positive-duration busy loop (negative durations do nothing;
the duration is not calibrated to milliseconds). The VM translator already
bootstraps through `Sys.init`. Simulator tests cover startup, initialization,
wait, and error halting using an Output stub to avoid screen-rendering cost. The
tests have not been run.

**Complete when:** Programs start through the OS entry point and the system
functions behave as specified.

### 10. Run integration programs

- Compile a small application that uses memory, arrays, math, strings, screen output,
  and keyboard input.
- Supply every OS VM class required by its calls.
- Run it through the compiler, VM translator, assembler, and simulator.
- Add regression tests for any issues found during integration.

**Implemented:** `examples/jack-os/integration/Main.jack` allocates an Array,
multiplies its values, formats the result as a String, draws a screen marker at
the result's horizontal position, and reads a simulator-injected key through
Keyboard. Its test includes production Sys plus Memory, Array, Math, String,
Screen, and Keyboard. It uses the small Output stub from the Sys tests:
including the full Output renderer would make this combined program exceed Hack's
15-bit instruction address space. The real Output implementation is exercised
separately by its focused test. The integration test checks the result, key code,
string length, and screen pixels after running the full
compile/translate/assemble/simulate pipeline. The test has not been run.

**Complete when:** The OS classes compile together, all referenced VM functions are
available, and representative applications execute correctly in the simulator.

## Suggested implementation order

Implement `Memory` first because `Array`, `String`, and screen access depend on it.
`Math` can be developed independently after the test harness is ready. Then proceed
through `Array`, `String`, `Screen`, `Output`, `Keyboard`, and finally `Sys`, which
coordinates initialization and starts applications.

The textbook describes the OS as eight related classes and recommends testing each
class in isolation before running a full application. This plan follows that
incremental approach; a complete Jack OS is larger than the current example runtime.

## Running a Jack program on the virtual screen

Run the ASCII example from the repository root:

```sh
cargo run -- --jack examples/jack-os/ascii
```

The first `--` is Cargo's separator: it passes the remaining arguments to this
project's executable. The `--jack` flag selects the Jack-program workflow, and
the final argument is the directory containing the `.jack` files. The runner
compiles those files, adds the standard Memory, Array, Math, String, Screen, and
Output classes, then translates and assembles the program before opening the
simulator window. It also adds the standard `Sys` class if the directory does
not define one. Close the window to stop the simulator.

Without `--jack`, `cargo run` keeps its existing behavior: it runs the default
Hack assembly example, or the assembly file supplied as the program argument.
