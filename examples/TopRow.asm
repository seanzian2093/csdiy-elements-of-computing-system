// Fill the top row of the Hack screen with black pixels.
@SCREEN
D=A
@screenAddress
M=D
@32
D=A
@remainingWords
M=D

(FILL)
@screenAddress
A=M
M=-1
@screenAddress
M=M+1
@remainingWords
MD=M-1
@FILL
D;JGT

(END)
@END
0;JMP
