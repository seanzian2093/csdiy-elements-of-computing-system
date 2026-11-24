// Draw a checkerboard of alternating pixels.
@SCREEN
D=A
@screenAddress
M=D
@21845
D=A
@pattern
M=D
@256
D=A
@remainingRows
M=D

(ROW)
@32
D=A
@remainingWords
M=D

(WORD)
@pattern
D=M
@screenAddress
A=M
M=D
@screenAddress
M=M+1
@remainingWords
MD=M-1
@WORD
D;JGT
@pattern
M=!M
@remainingRows
MD=M-1
@ROW
D;JGT

(END)
@END
0;JMP
