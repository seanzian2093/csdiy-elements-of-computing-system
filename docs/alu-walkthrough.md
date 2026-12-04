# ALU walkthrough: computing `D + A`

This walks through [`alu`](../src/gate_word.rs) in `gate_word.rs` with `a = D = 5`, `b = A = 3`.

```text
D = 5 = 0000 0000 0000 0101
A = 3 = 0000 0000 0000 0011
control: in_out = 0, nz = 0, iz = 0
```

## The ALU in five lines

```rust
let x = mux16(a, b, c.in_out);            // 1. pick first operand
let x = if c.nz { not16(x) } else { x };  // 2. optionally negate it
let y = if c.iz { not16(b) } else { b };  // 3. second operand, optionally inverted
let arith = add16(x, y, c.iz);            // 4. add (carry-in = iz)
let out = mux16(arith, constant, c.in_out); // 5. arithmetic result or constant
```

where `constant` is `-1` (all ones) if `iz` else `0`. Flags `z`, `n`, `p` are then derived from `out`.

Note: `mux16`, `not16`, `and16` and `or16` are implemented here as native word operations
(they are 16 identical 1-bit gates in parallel). Only `add16` is built bit by bit, because the
carry chain is the interesting structure.

## Step by step

1. **`x = mux16(D, A, 0)`**: `sel = 0` passes the first input, so `x = D = 0000 0000 0000 0101`.
2. **`nz = 0`**: no `not16`, `x` is unchanged.
3. **`iz = 0`**: no `not16`, `y = A = 0000 0000 0000 0011`.
4. **`arith = add16(x, y, carry_in = iz = 0)`**: 16 `full_adder`s, bit 0 first, each carry feeding the next stage:

   | bit | x | y | carry in | sum | carry out |
   |:---:|:-:|:-:|:--------:|:---:|:---------:|
   |  0  | 1 | 1 |    0     |  0  |     1     |
   |  1  | 0 | 1 |    1     |  0  |     1     |
   |  2  | 1 | 0 |    1     |  0  |     1     |
   |  3  | 0 | 0 |    1     |  1  |     0     |
   | 4-15| 0 | 0 |    0     |  0  |     0     |

   Result: `0000 0000 0000 1000 = 8`.
5. **`out = mux16(arith, 0, in_out = 0)`**: `sel = 0` passes `arith`, so `out = 8`.
6. **Flags**: `z = (out == 0) = 0`, `n = out is negative = 0`, `p = !z && !n = 1`.

## Inside one full adder (bit 0: `1 + 1 + 0`)

`full_adder` is two `half_adder`s plus an `or`; `half_adder(a, b) = (xor(a, b), and(a, b))`.

```text
half_adder(1, 1)   -> sum = xor(1,1) = 0, carry = and(1,1) = 1
half_adder(0, 0)   -> sum = xor(0,0) = 0, carry = and(0,0) = 0   (0 is the previous sum, 0 the carry in)
carry out = or(1, 0) = 1
```

And `xor(1, 1)` itself is four `nand`s:

```text
w1 = nand(1, 1) = 0
w2 = nand(1, w1) = 1
w3 = nand(1, w1) = 1
xor = nand(w2, w3) = 0
```

Everything bottoms out in `nand`: `not(a) = nand(a, a)`, `and = not(nand)`, `or = nand(not a, not b)`.

## Why `iz` also feeds the carry-in

Two's complement negation is `-b = not16(b) + 1`. With `iz = 1`, `y = not16(b)` and the adder's
carry-in is `1`, so `arith = x + (-b)`. For example `D - A` (`in_out = 0, nz = 0, iz = 1`):

```text
y = not16(3) = 1111 1111 1111 1100
arith = 5 + y + 1 = 2
```

(Because `in_out = 0`, the final `mux16` passes `arith`, so `out = 2`.)

## The other settings of this ALU

Only `in_out`, `nz` and `iz` exist, so the behaviour is small:

| `in_out` | `nz` | `iz` | `out` |
|:--------:|:----:|:----:|-------|
|    0     |  0   |  0   | `a + b` |
|    0     |  0   |  1   | `a - b` |
|    0     |  1   |  0   | `~a + b` |
|    0     |  1   |  1   | `~a - b` (= `~a + ~b + 1`) |
|    1     |  x   |  0   | constant `0` |
|    1     |  x   |  1   | constant `-1` |

(There is no `and16`/`or16` path inside this ALU.)
