// Compute 7 + 5 and keep the result in RAM.
@7
D=A
@5
D=D+A
@result
M=D

// Draw a 3x5 glyph scaled to 12x20 pixels at screen position (240, 118).
// Each group of four screen words repeats one glyph row vertically.

// Digit 1, row 1: 010.
@240
D=A
@20175
M=D
@20207
M=D
@20239
M=D
@20271
M=D

// Digit 1, row 2: 110.
@255
D=A
@20303
M=D
@20335
M=D
@20367
M=D
@20399
M=D

// Digit 1, row 3: 010.
@240
D=A
@20431
M=D
@20463
M=D
@20495
M=D
@20527
M=D

// Digit 1, row 4: 010.
@240
D=A
@20559
M=D
@20591
M=D
@20623
M=D
@20655
M=D

// Digit 1, row 5: 111.
@4095
D=A
@20687
M=D
@20719
M=D
@20751
M=D
@20783
M=D

// Digit 2, row 1: 111.
@4095
D=A
@20177
M=D
@20209
M=D
@20241
M=D
@20273
M=D

// Digit 2, row 2: 001.
@3840
D=A
@20305
M=D
@20337
M=D
@20369
M=D
@20401
M=D

// Digit 2, row 3: 111.
@4095
D=A
@20433
M=D
@20465
M=D
@20497
M=D
@20529
M=D

// Digit 2, row 4: 100.
@15
D=A
@20561
M=D
@20593
M=D
@20625
M=D
@20657
M=D

// Digit 2, row 5: 111.
@4095
D=A
@20689
M=D
@20721
M=D
@20753
M=D
@20785
M=D

(END)
@END
0;JMP
