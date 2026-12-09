//! Retro & classic architectures: Intel 8080/8085, Zilog Z80 / Game Boy SM83,
//! MOS 6502/65C02/65816, Motorola 6800/6809, Motorola 68000 (m68k),
//! DEC PDP-11, MIPS, PowerPC, SPARC, and AVR.

use super::{OpDoc, RegDoc};

// ---------------------------------------------------------------------------
// MOS 6502 / 65C02 / 65816
// ---------------------------------------------------------------------------

pub fn lookup_6502_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    let (name, kind, size, role) = match l.as_str() {
        "a" => ("A", "Accumulator", "8-bit (16-bit on 65816)", "Primary arithmetic, logic, and load/store register."),
        "x" => ("X", "Index Register X", "8-bit (16-bit on 65816)", "Loop counter, indexed addressing (`addr,X`, `($zp,X)`), and stack transfer (`txs`/`tsx`)."),
        "y" => ("Y", "Index Register Y", "8-bit (16-bit on 65816)", "Loop counter and indexed addressing (`addr,Y`, `($zp),Y`)."),
        "s" | "sp" => ("S / SP", "Stack Pointer", "8-bit (page $01)", "Offset into hardware stack at `$0100–$01FF` (grows downward)."),
        "p" | "sr" => ("P", "Processor Status", "8-bit", "Flags: `N` (negative), `V` (overflow), `-`, `B` (break), `D` (decimal), `I` (IRQ disable), `Z` (zero), `C` (carry)."),
        "pc" => ("PC", "Program Counter", "16-bit", "Address of the next instruction byte."),
        _ => return None,
    };
    Some(RegDoc { name: name.into(), kind: kind.into(), size: size.into(), role: role.into(), aliases: None, abi: None })
}

pub fn lookup_6502_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op, flags) = match l.as_str() {
        "lda" => ("Load Accumulator", "lda #imm / $zp / $abs [,X|,Y] / ($zp),Y", "A ← M", "N, Z"),
        "ldx" => ("Load X Register", "ldx #imm / $zp / $abs [,Y]", "X ← M", "N, Z"),
        "ldy" => ("Load Y Register", "ldy #imm / $zp / $abs [,X]", "Y ← M", "N, Z"),
        "sta" => ("Store Accumulator", "sta $zp / $abs [,X|,Y] / ($zp),Y", "M ← A", "None"),
        "stx" => ("Store X Register", "stx $zp / $abs [,Y]", "M ← X", "None"),
        "sty" => ("Store Y Register", "sty $zp / $abs [,X]", "M ← Y", "None"),
        "stz" => ("Store Zero (65C02)", "stz $zp / $abs [,X]", "M ← 0", "None"),
        "tax" => ("Transfer A to X", "tax", "X ← A", "N, Z"),
        "tay" => ("Transfer A to Y", "tay", "Y ← A", "N, Z"),
        "txa" => ("Transfer X to A", "txa", "A ← X", "N, Z"),
        "tya" => ("Transfer Y to A", "tya", "A ← Y", "N, Z"),
        "tsx" => ("Transfer Stack Pointer to X", "tsx", "X ← S", "N, Z"),
        "txs" => ("Transfer X to Stack Pointer", "txs", "S ← X", "None"),
        "pha" => ("Push Accumulator", "pha", "Stack[S--] ← A", "None"),
        "pla" => ("Pull Accumulator", "pla", "A ← Stack[++S]", "N, Z"),
        "php" => ("Push Processor Status", "php", "Stack[S--] ← P", "None"),
        "plp" => ("Pull Processor Status", "plp", "P ← Stack[++S]", "All flags"),
        "phx" | "phy" | "plx" | "ply" => ("Push/Pull X or Y (65C02)", "phx / phy / plx / ply", "Push or pull X/Y on stack", "N, Z on pull"),
        "adc" => ("Add with Carry", "adc #imm / $zp / $abs ...", "A ← A + M + C", "N, V, Z, C"),
        "sbc" => ("Subtract with Borrow (Carry)", "sbc #imm / $zp / $abs ...", "A ← A - M - (1 - C)", "N, V, Z, C"),
        "and" => ("Logical AND with A", "and #imm / $zp / $abs ...", "A ← A & M", "N, Z"),
        "ora" => ("Logical Inclusive OR with A", "ora #imm / $zp / $abs ...", "A ← A | M", "N, Z"),
        "eor" => ("Logical Exclusive OR with A", "eor #imm / $zp / $abs ...", "A ← A ^ M", "N, Z"),
        "bit" => ("Bit Test", "bit $zp / $abs", "Z ← (A & M)==0; N ← M[7]; V ← M[6]", "N, V, Z"),
        "cmp" => ("Compare Accumulator", "cmp #imm / $zp / $abs ...", "flags ← A - M", "N, Z, C"),
        "cpx" => ("Compare X Register", "cpx #imm / $zp / $abs", "flags ← X - M", "N, Z, C"),
        "cpy" => ("Compare Y Register", "cpy #imm / $zp / $abs", "flags ← Y - M", "N, Z, C"),
        "inc" => ("Increment Memory", "inc $zp / $abs [,X]", "M ← M + 1", "N, Z"),
        "dec" => ("Decrement Memory", "dec $zp / $abs [,X]", "M ← M - 1", "N, Z"),
        "inx" => ("Increment X", "inx", "X ← X + 1", "N, Z"),
        "iny" => ("Increment Y", "iny", "Y ← Y + 1", "N, Z"),
        "dex" => ("Decrement X", "dex", "X ← X - 1", "N, Z"),
        "dey" => ("Decrement Y", "dey", "Y ← Y - 1", "N, Z"),
        "asl" => ("Arithmetic Shift Left", "asl [A | $zp | $abs]", "C ← bit7; op ← op << 1", "N, Z, C"),
        "lsr" => ("Logical Shift Right", "lsr [A | $zp | $abs]", "C ← bit0; op ← op >> 1", "N=0, Z, C"),
        "rol" => ("Rotate Left through Carry", "rol [A | $zp | $abs]", "Rotate left through C", "N, Z, C"),
        "ror" => ("Rotate Right through Carry", "ror [A | $zp | $abs]", "Rotate right through C", "N, Z, C"),
        "jmp" => ("Jump", "jmp $abs / ($abs)", "PC ← target", "None"),
        "jsr" => ("Jump to Subroutine", "jsr $abs", "Push PC-1; PC ← target", "None"),
        "rts" => ("Return from Subroutine", "rts", "Pull PC; PC ← PC + 1", "None"),
        "rti" => ("Return from Interrupt", "rti", "Pull P; Pull PC", "All flags"),
        "bcc" => ("Branch if Carry Clear", "bcc label", "if C == 0: PC ← label", "Reads C"),
        "bcs" => ("Branch if Carry Set", "bcs label", "if C == 1: PC ← label", "Reads C"),
        "beq" => ("Branch if Equal (Zero)", "beq label", "if Z == 1: PC ← label", "Reads Z"),
        "bne" => ("Branch if Not Equal (Non-Zero)", "bne label", "if Z == 0: PC ← label", "Reads Z"),
        "bmi" => ("Branch if Minus (Negative)", "bmi label", "if N == 1: PC ← label", "Reads N"),
        "bpl" => ("Branch if Plus (Positive)", "bpl label", "if N == 0: PC ← label", "Reads N"),
        "bvc" => ("Branch if Overflow Clear", "bvc label", "if V == 0: PC ← label", "Reads V"),
        "bvs" => ("Branch if Overflow Set", "bvs label", "if V == 1: PC ← label", "Reads V"),
        "bra" => ("Branch Always (65C02)", "bra label", "PC ← label (relative)", "None"),
        "clc" => ("Clear Carry Flag", "clc", "C ← 0", "C=0"),
        "sec" => ("Set Carry Flag", "sec", "C ← 1", "C=1"),
        "cli" => ("Clear Interrupt Disable (enable IRQs)", "cli", "I ← 0", "I=0"),
        "sei" => ("Set Interrupt Disable (mask IRQs)", "sei", "I ← 1", "I=1"),
        "cld" => ("Clear Decimal Mode", "cld", "D ← 0", "D=0"),
        "sed" => ("Set Decimal (BCD) Mode", "sed", "D ← 1", "D=1"),
        "clv" => ("Clear Overflow Flag", "clv", "V ← 0", "V=0"),
        "brk" => ("Force Software Interrupt", "brk", "Push PC+2, P; jump via IRQ/BRK vector `$FFFE`", "I=1"),
        "nop" => ("No Operation", "nop", "2 cycles, does nothing", "None"),
        "sep" | "rep" => ("Set / Reset Processor Status Bits (65816)", "sep/rep #imm8", "Sets or clears bits in P (8/16-bit M/X mode)", "P"),
        "xba" => ("Exchange B and A Accumulator Bytes (65816)", "xba", "Swaps high and low bytes of 16-bit C accumulator", "N, Z"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: Some(flags.into()), notes: None })
}

// ---------------------------------------------------------------------------
// Zilog Z80 / Game Boy SM83
// ---------------------------------------------------------------------------

pub fn lookup_z80_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    let (name, kind, size, role, aliases) = match l.as_str() {
        "a" => ("A", "Accumulator", "8-bit", "Primary 8-bit arithmetic and logic accumulator.", Some("High byte of AF")),
        "f" => ("F", "Flags Register", "8-bit", "Flags: `S` (sign), `Z` (zero), `H` (half-carry), `P/V` (parity/overflow), `N` (subtract), `C` (carry).", Some("Low byte of AF")),
        "b" => ("B", "General / Loop Counter", "8-bit", "Loop counter for `djnz` and high byte of `BC`.", Some("High byte of BC")),
        "c" => ("C", "General / I/O Port", "8-bit", "Low byte of `BC`; I/O port for `in r,(c)` / `out (c),r`.", Some("Low byte of BC")),
        "d" => ("D", "General-purpose", "8-bit", "High byte of 16-bit pair `DE`.", Some("High byte of DE")),
        "e" => ("E", "General-purpose", "8-bit", "Low byte of 16-bit pair `DE`.", Some("Low byte of DE")),
        "h" => ("H", "General / Address High", "8-bit", "High byte of 16-bit pointer pair `HL`.", Some("High byte of HL")),
        "l" => ("L", "General / Address Low", "8-bit", "Low byte of 16-bit pointer pair `HL`.", Some("Low byte of HL")),
        "af" => ("AF", "Register Pair", "16-bit", "Accumulator (`A`) and Flags (`F`) pair for `push`/`pop`/`ex`.", Some("A (hi), F (lo)")),
        "af'" => ("AF'", "Shadow Register Pair", "16-bit", "Alternate `AF` swapped with `ex af, af'`.", None),
        "bc" => ("BC", "Register Pair (Byte Counter)", "16-bit", "16-bit counter for block ops (`ldir`, `cpir`) and memory pointer.", Some("B (hi), C (lo)")),
        "de" => ("DE", "Register Pair (Destination)", "16-bit", "16-bit destination pointer for block copy (`ldir`/`lddr`).", Some("D (hi), E (lo)")),
        "hl" => ("HL", "Register Pair (Primary Pointer / 16-bit Acc)", "16-bit", "Primary indirect pointer `(hl)` and 16-bit arithmetic accumulator.", Some("H (hi), L (lo)")),
        "ix" => ("IX", "Index Register X", "16-bit", "16-bit index pointer supporting signed displacement `(ix+d)`.", Some("ixh, ixl (undocumented)")),
        "iy" => ("IY", "Index Register Y", "16-bit", "16-bit index pointer supporting signed displacement `(iy+d)`.", Some("iyh, iyl (undocumented)")),
        "sp" => ("SP", "Stack Pointer", "16-bit", "16-bit stack pointer (grows downward).", None),
        "i" => ("I", "Interrupt Vector Base", "8-bit", "High byte of Interrupt Mode 2 vector table address.", None),
        "r" => ("R", "Memory Refresh Counter", "8-bit", "Incremented each instruction fetch (often used as PRNG seed).", None),
        _ => return None,
    };
    Some(RegDoc { name: name.into(), kind: kind.into(), size: size.into(), role: role.into(), aliases: aliases.map(str::to_string), abi: None })
}

pub fn lookup_z80_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op, flags) = match l.as_str() {
        "ld" => ("Load / transfer data", "ld dest, src", "dest ← src", "None"),
        "ldh" => ("Load high RAM / I/O (Game Boy SM83)", "ldh a, ($FF00+n) / ldh ($FF00+n), a", "Fast access to `$FF00–$FFFF`", "None"),
        "push" => ("Push 16-bit register pair", "push rr", "SP ← SP - 2; (SP) ← rr", "None"),
        "pop" => ("Pop 16-bit register pair", "pop rr", "rr ← (SP); SP ← SP + 2", "F if `pop af`"),
        "ex" => ("Exchange registers", "ex de, hl | ex af, af' | ex (sp), hl", "Swaps two 16-bit values", "None"),
        "exx" => ("Exchange BC, DE, HL with shadow set", "exx", "BC↔BC', DE↔DE', HL↔HL'", "None"),
        "ldi" | "ldir" => ("Block load & increment (repeat if `ldir`)", "ldi / ldir", "(de) ← (hl); hl++; de++; bc-- [repeat while bc!=0]", "H=0, N=0, P/V"),
        "ldd" | "lddr" => ("Block load & decrement (repeat if `lddr`)", "ldd / lddr", "(de) ← (hl); hl--; de--; bc-- [repeat while bc!=0]", "H=0, N=0, P/V"),
        "cpi" | "cpir" | "cpd" | "cpdr" => ("Block compare with A", "cpi / cpir / cpd / cpdr", "Compares A with (hl); advances hl; decrements bc", "S, Z, H, P/V, N=1"),
        "add" => ("Add", "add a, src | add hl, rr", "dest ← dest + src", "S, Z, H, P/V, N=0, C"),
        "adc" => ("Add with carry", "adc a, src | adc hl, rr", "dest ← dest + src + C", "S, Z, H, P/V, N=0, C"),
        "sub" => ("Subtract from A", "sub src", "A ← A - src", "S, Z, H, P/V, N=1, C"),
        "sbc" => ("Subtract with borrow", "sbc a, src | sbc hl, rr", "dest ← dest - src - C", "S, Z, H, P/V, N=1, C"),
        "and" => ("Bitwise AND with A", "and src", "A ← A & src", "S, Z, H=1, P/V, N=0, C=0"),
        "or" => ("Bitwise OR with A", "or src", "A ← A | src", "S, Z, H=0, P/V, N=0, C=0"),
        "xor" => ("Bitwise XOR with A", "xor src", "A ← A ^ src (`xor a` clears A and C)", "S, Z, H=0, P/V, N=0, C=0"),
        "cp" => ("Compare A with operand", "cp src", "flags ← A - src", "S, Z, H, P/V, N=1, C"),
        "inc" => ("Increment by 1", "inc r | inc rr", "op ← op + 1", "8-bit: S, Z, H, P/V, N=0 (16-bit: none)"),
        "dec" => ("Decrement by 1", "dec r | dec rr", "op ← op - 1", "8-bit: S, Z, H, P/V, N=1 (16-bit: none)"),
        "jp" => ("Absolute jump", "jp [cc,] addr | jp (hl)", "PC ← addr", "None"),
        "jr" => ("Relative jump (-128..+127)", "jr [cc,] label", "PC ← PC + e", "None"),
        "djnz" => ("Decrement B and jump relative if non-zero", "djnz label", "B ← B - 1; if B != 0: PC ← label", "None"),
        "call" => ("Call subroutine", "call [cc,] addr", "Push PC; PC ← addr", "None"),
        "ret" => ("Return from subroutine", "ret [cc]", "Pop PC", "None"),
        "reti" | "retn" => ("Return from interrupt / NMI", "reti / retn", "Pop PC and signal interrupt end", "None"),
        "rst" => ("Restart (1-byte call to page-0 vector)", "rst $00..$38", "Push PC; PC ← vector", "None"),
        "bit" => ("Test bit b of operand", "bit b, r/(hl)", "Z ← !bit(op, b)", "Z, H=1, N=0"),
        "set" => ("Set bit b to 1", "set b, r/(hl)", "bit(op, b) ← 1", "None"),
        "res" => ("Reset bit b to 0", "res b, r/(hl)", "bit(op, b) ← 0", "None"),
        "in" => ("Input from I/O port", "in a, (n) | in r, (c)", "r ← Port[port]", "S, Z, H, P/V, N=0 for `(c)`"),
        "out" => ("Output to I/O port", "out (n), a | out (c), r", "Port[port] ← r", "None"),
        "di" => ("Disable maskable interrupts", "di", "IFF1 ← 0; IFF2 ← 0", "None"),
        "ei" => ("Enable maskable interrupts", "ei", "IFF1 ← 1; IFF2 ← 1 (after next instruction)", "None"),
        "halt" => ("Halt CPU until interrupt", "halt", "Waits for interrupt", "None"),
        "nop" => ("No operation", "nop", "4 T-states, does nothing", "None"),
        "cpl" => ("Complement A (bitwise NOT)", "cpl", "A ← ~A", "H=1, N=1"),
        "neg" => ("Negate A (two's complement)", "neg", "A ← -A", "S, Z, H, P/V, N=1, C"),
        "daa" => ("Decimal adjust accumulator (BCD)", "daa", "Adjusts A after BCD add/sub", "S, Z, H, P/V, C"),
        "scf" | "ccf" => ("Set / Complement Carry Flag", "scf / ccf", "C ← 1 / C ← !C", "C, H, N=0"),
        "rlca" | "rla" | "rrca" | "rra" | "rlc" | "rl" | "rrc" | "rr" | "sla" | "sra" | "srl" => ("Rotate / Shift", "op r/(hl)", "Shifts or rotates operand by 1 bit", "C, Z, S, P/V"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: Some(flags.into()), notes: None })
}

// ---------------------------------------------------------------------------
// Intel 8080 / 8085
// ---------------------------------------------------------------------------

pub fn lookup_8080_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    let (name, size, role) = match l.as_str() {
        "a" => ("A", "8-bit", "Primary 8-bit accumulator."),
        "b" => ("B", "8-bit", "High byte of BC register pair."),
        "c" => ("C", "8-bit", "Low byte of BC register pair."),
        "d" => ("D", "8-bit", "High byte of DE register pair."),
        "e" => ("E", "8-bit", "Low byte of DE register pair."),
        "h" => ("H", "8-bit", "High byte of HL memory pointer pair."),
        "l" => ("L", "8-bit", "Low byte of HL memory pointer pair."),
        "m" => ("M", "8-bit (memory)", "Memory byte addressed by `HL` (`Mem[HL]`)."),
        "psw" => ("PSW", "16-bit", "Program Status Word (`A` + Flags) for `push psw` / `pop psw`."),
        "sp" => ("SP", "16-bit", "16-bit Stack Pointer."),
        _ => return None,
    };
    Some(RegDoc { name: name.into(), kind: "8080 Register".into(), size: size.into(), role: role.into(), aliases: None, abi: None })
}

pub fn lookup_8080_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "mov" => ("Move register/memory", "mov dst, src", "dst ← src"),
        "mvi" => ("Move 8-bit immediate", "mvi dst, imm8", "dst ← imm8"),
        "lxi" => ("Load 16-bit immediate into pair", "lxi rp, imm16", "rp ← imm16 (B=BC, D=DE, H=HL, SP)"),
        "lda" => ("Load A direct", "lda addr16", "A ← Mem[addr16]"),
        "sta" => ("Store A direct", "sta addr16", "Mem[addr16] ← A"),
        "lhld" => ("Load HL direct", "lhld addr16", "L ← Mem[addr]; H ← Mem[addr+1]"),
        "shld" => ("Store HL direct", "shld addr16", "Mem[addr] ← L; Mem[addr+1] ← H"),
        "dad" => ("Double add to HL", "dad rp", "HL ← HL + rp"),
        "inx" | "dcx" => ("Increment / decrement 16-bit pair", "inx/dcx rp", "rp ← rp ± 1 (no flags)"),
        "inr" | "dcr" => ("Increment / decrement 8-bit reg", "inr/dcr r", "r ← r ± 1"),
        "add" | "adi" => ("Add to A", "add r / adi imm8", "A ← A + src"),
        "sub" | "sui" => ("Subtract from A", "sub r / sui imm8", "A ← A - src"),
        "ana" | "ani" => ("AND with A", "ana r / ani imm8", "A ← A & src"),
        "ora" | "ori" => ("OR with A", "ora r / ori imm8", "A ← A | src"),
        "xra" | "xri" => ("XOR with A", "xra r / xri imm8", "A ← A ^ src"),
        "cmp" | "cpi" => ("Compare with A", "cmp r / cpi imm8", "flags ← A - src"),
        "jmp" | "jz" | "jnz" | "jc" | "jnc" | "jp" | "jm" => ("Jump (unconditional / conditional)", "j* addr16", "PC ← addr16"),
        "call" | "cz" | "cnz" | "cc" | "cnc" => ("Call subroutine", "call / c* addr16", "Push PC; PC ← addr16"),
        "ret" | "rz" | "rnz" | "rc" | "rnc" => ("Return from subroutine", "ret / r*", "Pop PC"),
        "push" | "pop" => ("Push / pop register pair", "push/pop B|D|H|PSW", "Stack transfer"),
        "xchg" => ("Exchange DE and HL", "xchg", "DE ↔ HL"),
        "xthl" => ("Exchange top of stack with HL", "xthl", "(SP) ↔ HL"),
        "pchl" => ("Jump to address in HL", "pchl", "PC ← HL"),
        "sphl" => ("Load SP from HL", "sphl", "SP ← HL"),
        "rst" => ("Restart vector call", "rst 0..7", "Push PC; PC ← n * 8"),
        "in" | "out" => ("I/O port read / write", "in/out port8", "A ↔ Port[port8]"),
        "hlt" => ("Halt processor", "hlt", "Stops until interrupt"),
        "nop" => ("No operation", "nop", "Does nothing"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: None, notes: None })
}

// ---------------------------------------------------------------------------
// Motorola 6800 / 6809
// ---------------------------------------------------------------------------

pub fn lookup_6809_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    let (name, size, role) = match l.as_str() {
        "a" => ("A", "8-bit", "Accumulator A (high byte of 16-bit `D`)."),
        "b" => ("B", "8-bit", "Accumulator B (low byte of 16-bit `D`)."),
        "d" => ("D", "16-bit", "16-bit accumulator formed by `A:B` (6809)."),
        "x" => ("X", "16-bit", "Index register X."),
        "y" => ("Y", "16-bit", "Index register Y (6809)."),
        "u" => ("U", "16-bit", "User stack pointer (6809)."),
        "s" | "sp" => ("S", "16-bit", "Hardware / system stack pointer."),
        "dp" => ("DP", "8-bit", "Direct Page register (high byte of direct-mode addresses)."),
        "cc" => ("CC", "8-bit", "Condition Codes (`E F H I N Z V C`)."),
        "pc" => ("PC", "16-bit", "Program Counter."),
        _ => return None,
    };
    Some(RegDoc { name: name.into(), kind: "6800/6809 Register".into(), size: size.into(), role: role.into(), aliases: None, abi: None })
}

pub fn lookup_6809_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "lda" | "ldaa" => ("Load Accumulator A", "lda #imm / addr", "A ← M"),
        "ldb" | "ldab" => ("Load Accumulator B", "ldb #imm / addr", "B ← M"),
        "ldd" | "ldx" | "ldy" | "ldu" | "lds" => ("Load 16-bit register", "ld{d|x|y|u|s} #imm16 / addr", "Reg ← Mem16"),
        "sta" | "staa" | "stb" | "stab" | "std" | "stx" | "sty" | "stu" | "sts" => ("Store register", "st* addr", "Mem ← Reg"),
        "leax" | "leay" | "leau" | "leas" => ("Load Effective Address (6809)", "lea{x|y|u|s} indexed", "Reg ← effective address"),
        "pshs" | "puls" | "pshu" | "pulu" => ("Push/Pull register list on S or U stack", "pshs/puls reglist", "Pushes or pulls chosen registers"),
        "tfr" => ("Transfer register to register (6809)", "tfr r1, r2", "r2 ← r1"),
        "exg" => ("Exchange registers (6809)", "exg r1, r2", "r1 ↔ r2"),
        "abx" => ("Add unsigned B to X", "abx", "X ← X + B"),
        "adda" | "addb" | "addd" => ("Add to A, B, or D", "add{a|b|d} op", "Acc ← Acc + op"),
        "suba" | "subb" | "subd" => ("Subtract from A, B, or D", "sub{a|b|d} op", "Acc ← Acc - op"),
        "cmpa" | "cmpb" | "cmpd" | "cmpx" | "cmpy" => ("Compare register", "cmp* op", "flags ← Reg - op"),
        "bra" | "lbra" => ("Branch always", "bra label", "PC ← label"),
        "bsr" | "lbsr" => ("Branch to subroutine", "bsr label", "Push PC; PC ← label"),
        "jsr" => ("Jump to subroutine", "jsr addr", "Push PC; PC ← addr"),
        "rts" => ("Return from subroutine", "rts", "Pull PC"),
        "rti" => ("Return from interrupt", "rti", "Pull full machine state"),
        "beq" | "bne" | "bcc" | "bcs" | "blt" | "bge" | "ble" | "bgt" | "bmi" | "bpl" => ("Conditional branch", "b* label", "PC-relative conditional branch"),
        "swi" | "swi2" | "swi3" => ("Software interrupt", "swi", "Pushes state and vectors through SWI"),
        "nop" => ("No operation", "nop", "Does nothing"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: None, notes: None })
}

// ---------------------------------------------------------------------------
// Motorola 68000 (m68k)
// ---------------------------------------------------------------------------

pub fn lookup_m68k_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().trim_start_matches('%').to_ascii_lowercase();
    if let Some(n) = l.strip_prefix('d').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 7) {
        let abi = if n <= 1 { "Scratch / return value (`d0`); caller-saved" } else { "Callee-saved (standard m68k C ABI)" };
        return Some(RegDoc { name: format!("d{n}"), kind: "Data Register".into(), size: "32-bit (.b=8, .w=16, .l=32)".into(), role: format!("68000 general-purpose data register `d{n}`."), aliases: None, abi: Some(abi.into()) });
    }
    if let Some(n) = l.strip_prefix('a').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 7) {
        let role = match n {
            6 => "Address register `a6` — conventional stack frame pointer (`link`/`unlk`).".to_string(),
            7 => "Address register `a7` — active stack pointer (`sp`, USP in user mode / SSP in supervisor).".to_string(),
            _ => format!("68000 address/pointer register `a{n}`."),
        };
        let abi = match n { 0 | 1 => "Caller-saved scratch pointer", 6 => "Frame pointer; callee-saved", 7 => "Stack pointer", _ => "Callee-saved" };
        return Some(RegDoc { name: format!("a{n}"), kind: "Address Register".into(), size: "32-bit".into(), role, aliases: (n == 7).then(|| "sp".into()), abi: Some(abi.into()) });
    }
    match l.as_str() {
        "sp" | "usp" | "ssp" => Some(RegDoc { name: l, kind: "Stack Pointer".into(), size: "32-bit".into(), role: "Alias for `a7` (User or Supervisor Stack Pointer).".into(), aliases: Some("a7".into()), abi: None }),
        "sr" | "ccr" => Some(RegDoc { name: l, kind: "Status / Condition Code Register".into(), size: "16-bit (SR) / 8-bit (CCR)".into(), role: "CCR flags: `X` (extend), `N` (negative), `Z` (zero), `V` (overflow), `C` (carry).".into(), aliases: None, abi: None }),
        "pc" => Some(RegDoc { name: "pc".into(), kind: "Program Counter".into(), size: "32-bit (24-bit bus on 68000)".into(), role: "Current instruction address; supports PC-relative addressing `label(pc)`.".into(), aliases: None, abi: None }),
        _ => None,
    }
}

pub fn lookup_m68k_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (base, size_note) = match l.rsplit_once('.') {
        Some((b, "b")) => (b, Some("Size `.b`: 8-bit byte.")),
        Some((b, "w")) => (b, Some("Size `.w`: 16-bit word.")),
        Some((b, "l")) => (b, Some("Size `.l`: 32-bit longword.")),
        Some((b, "s")) => (b, Some("Size `.s`: 8-bit short branch displacement.")),
        _ => (l.as_str(), None),
    };
    let (sum, params, op, flags) = match base {
        "move" => ("Copy data", "move.{b|w|l} src, dst", "dst ← src", "N, Z (V=0, C=0)"),
        "movea" => ("Move address", "movea.{w|l} src, An", "An ← SignExtend(src)", "None"),
        "moveq" => ("Move quick (8-bit signed immediate to Dn)", "moveq #imm8, Dn", "Dn ← SignExtend(imm8)", "N, Z (V=0, C=0)"),
        "movem" => ("Move multiple registers", "movem.{w|l} reglist, -(sp) | (sp)+, reglist", "Saves/restores register list", "None"),
        "lea" => ("Load effective address", "lea ea, An", "An ← &ea", "None"),
        "pea" => ("Push effective address", "pea ea", "-(sp) ← &ea", "None"),
        "exg" => ("Exchange registers", "exg Rx, Ry", "Rx ↔ Ry (32-bit)", "None"),
        "swap" => ("Swap register halves", "swap Dn", "Swaps upper and lower 16-bit words of Dn", "N, Z (V=0, C=0)"),
        "add" | "adda" | "addi" | "addq" | "addx" => ("Add", "add*.{b|w|l} src, dst", "dst ← dst + src", "X, N, Z, V, C (none for `adda`)"),
        "sub" | "suba" | "subi" | "subq" | "subx" => ("Subtract", "sub*.{b|w|l} src, dst", "dst ← dst - src", "X, N, Z, V, C (none for `suba`)"),
        "muls" | "mulu" => ("Signed / unsigned multiply", "mul{s|u}.w src, Dn", "Dn.l ← Dn.w * src.w", "N, Z (V=0, C=0)"),
        "divs" | "divu" => ("Signed / unsigned divide", "div{s|u}.w src, Dn", "Dn.w ← quot; Dn[31:16] ← rem", "N, Z, V (C=0)"),
        "neg" => ("Negate", "neg.{b|w|l} dst", "dst ← -dst", "X, N, Z, V, C"),
        "clr" => ("Clear to zero", "clr.{b|w|l} dst", "dst ← 0", "Z=1, N=0, V=0, C=0"),
        "ext" => ("Sign-extend", "ext.{w|l} Dn", "Sign-extends byte→word or word→long", "N, Z (V=0, C=0)"),
        "cmp" | "cmpa" | "cmpi" | "cmpm" => ("Compare", "cmp*.{b|w|l} src, dst", "flags ← dst - src", "N, Z, V, C"),
        "tst" => ("Test operand against zero", "tst.{b|w|l} ea", "flags ← ea - 0", "N, Z (V=0, C=0)"),
        "and" | "andi" => ("Bitwise AND", "and.{b|w|l} src, dst", "dst ← dst & src", "N, Z (V=0, C=0)"),
        "or" | "ori" => ("Bitwise OR", "or.{b|w|l} src, dst", "dst ← dst | src", "N, Z (V=0, C=0)"),
        "eor" | "eori" => ("Bitwise XOR", "eor.{b|w|l} Dn, dst", "dst ← dst ^ Dn", "N, Z (V=0, C=0)"),
        "not" => ("Bitwise NOT", "not.{b|w|l} dst", "dst ← ~dst", "N, Z (V=0, C=0)"),
        "asl" | "asr" | "lsl" | "lsr" | "rol" | "ror" => ("Shift / rotate", "op.{b|w|l} count, Dn", "Shifts or rotates operand", "X, N, Z, V, C"),
        "btst" | "bset" | "bclr" | "bchg" => ("Bit test / set / clear / toggle", "b{tst|set|clr|chg} bit, ea", "Tests (and modifies) specified bit", "Z"),
        "bra" => ("Branch always", "bra label", "PC ← label", "None"),
        "bsr" => ("Branch to subroutine", "bsr label", "-(sp) ← next_PC; PC ← label", "None"),
        "beq" | "bne" | "bge" | "bgt" | "ble" | "blt" | "bhi" | "bls" | "bcc" | "bcs" | "bmi" | "bpl" | "bvc" | "bvs" => ("Conditional branch", "b* label", "PC-relative conditional branch", "Reads CCR"),
        "dbra" | "dbf" | "dbeq" | "dbne" => ("Decrement and branch", "dbra Dn, label", "Dn.w ← Dn.w - 1; if Dn.w != -1: PC ← label", "None"),
        "jmp" => ("Jump", "jmp ea", "PC ← &ea", "None"),
        "jsr" => ("Jump to subroutine", "jsr ea", "-(sp) ← next_PC; PC ← &ea", "None"),
        "rts" => ("Return from subroutine", "rts", "PC ← (sp)+", "None"),
        "rte" => ("Return from exception", "rte", "SR ← (sp)+; PC ← (sp)+", "All flags"),
        "link" => ("Allocate stack frame", "link An, #-size", "-(sp) ← An; An ← sp; sp ← sp - size", "None"),
        "unlk" => ("Deallocate stack frame", "unlk An", "sp ← An; An ← (sp)+", "None"),
        "trap" => ("Software trap (OS call)", "trap #0..15", "Vectors through TRAP #n", "None"),
        "nop" => ("No operation", "nop", "Synchronizes pipeline, does nothing", "None"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: Some(flags.into()), notes: size_note.map(str::to_string) })
}

// ---------------------------------------------------------------------------
// DEC PDP-11
// ---------------------------------------------------------------------------

pub fn lookup_pdp11_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().trim_start_matches('%').to_ascii_lowercase();
    let (name, role) = match l.as_str() {
        "r0" => ("R0", "General-purpose register 0 (return value in Unix/C)."),
        "r1" => ("R1", "General-purpose register 1 (scratch / high word)."),
        "r2" | "r3" | "r4" => (l.as_str(), "General-purpose register (callee-saved in Unix C)."),
        "r5" => ("R5", "General-purpose register 5 (conventional frame pointer)."),
        "sp" | "r6" => ("SP (R6)", "Hardware Stack Pointer (grows downward)."),
        "pc" | "r7" => ("PC (R7)", "Program Counter (general register addressing works on PC!)."),
        _ => return None,
    };
    Some(RegDoc { name: name.to_uppercase(), kind: "PDP-11 Register".into(), size: "16-bit".into(), role: role.into(), aliases: None, abi: None })
}

pub fn lookup_pdp11_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "mov" | "movb" => ("Move word / byte", "mov[b] src, dst", "dst ← src"),
        "add" => ("Add word", "add src, dst", "dst ← dst + src"),
        "sub" => ("Subtract word", "sub src, dst", "dst ← dst - src"),
        "cmp" | "cmpb" => ("Compare", "cmp[b] src, dst", "flags ← src - dst"),
        "bit" | "bitb" => ("Bit test (AND)", "bit[b] src, dst", "flags ← src & dst"),
        "bic" | "bicb" => ("Bit clear (AND NOT)", "bic[b] src, dst", "dst ← dst & ~src"),
        "bis" | "bisb" => ("Bit set (OR)", "bis[b] src, dst", "dst ← dst | src"),
        "clr" | "clrb" => ("Clear to zero", "clr[b] dst", "dst ← 0"),
        "inc" | "incb" => ("Increment by 1", "inc[b] dst", "dst ← dst + 1"),
        "dec" | "decb" => ("Decrement by 1", "dec[b] dst", "dst ← dst - 1"),
        "tst" | "tstb" => ("Test against zero", "tst[b] dst", "flags ← dst"),
        "sob" => ("Subtract one and branch", "sob Rn, label", "Rn ← Rn - 1; if Rn != 0: PC ← label"),
        "br" | "bne" | "beq" | "bge" | "blt" | "bgt" | "ble" | "bpl" | "bmi" | "bcc" | "bcs" => ("Branch", "b* label", "PC-relative branch"),
        "jmp" => ("Jump", "jmp dst", "PC ← &dst"),
        "jsr" => ("Jump to subroutine", "jsr reg, dst", "-(sp) ← reg; reg ← PC; PC ← &dst"),
        "rts" => ("Return from subroutine", "rts reg", "PC ← reg; reg ← (sp)+"),
        "rti" => ("Return from interrupt", "rti", "PC ← (sp)+; PSW ← (sp)+"),
        "emt" | "trap" => ("Emulator / OS trap", "emt/trap code", "Vectors to OS service (Unix/RT-11 syscall)"),
        "halt" => ("Halt CPU", "halt", "Stops processor"),
        "nop" => ("No operation", "nop", "Does nothing"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: Some("N, Z, V, C".into()), notes: None })
}

// ---------------------------------------------------------------------------
// MIPS (32 / 64)
// ---------------------------------------------------------------------------

pub fn lookup_mips_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().trim_start_matches('$').to_ascii_lowercase();
    let (name, role, abi) = match l.as_str() {
        "zero" | "0" => ("$zero ($0)", "Hard-wired constant 0.", "Constant 0"),
        "at" | "1" => ("$at ($1)", "Assembler temporary (reserved for pseudoinstructions).", "Assembler-reserved"),
        "v0" | "2" => ("$v0 ($2)", "Return value / syscall number.", "Caller-saved"),
        "v1" | "3" => ("$v1 ($3)", "Second return value.", "Caller-saved"),
        "a0" | "4" => ("$a0 ($4)", "1st function argument.", "Caller-saved"),
        "a1" | "5" => ("$a1 ($5)", "2nd function argument.", "Caller-saved"),
        "a2" | "6" => ("$a2 ($6)", "3rd function argument.", "Caller-saved"),
        "a3" | "7" => ("$a3 ($7)", "4th function argument.", "Caller-saved"),
        "k0" | "26" | "k1" | "27" => ("$k0/$k1", "Reserved for OS kernel / exception handler.", "Kernel-reserved"),
        "gp" | "28" => ("$gp ($28)", "Global pointer to static data area.", "Callee-saved"),
        "sp" | "29" => ("$sp ($29)", "Stack pointer.", "Callee-saved"),
        "fp" | "s8" | "30" => ("$fp ($30)", "Frame pointer.", "Callee-saved"),
        "ra" | "31" => ("$ra ($31)", "Return address written by `jal`.", "Caller-saved"),
        "hi" | "lo" => (l.as_str(), "Special multiply/divide high/low result register (read via `mfhi`/`mflo`).", "Caller-saved"),
        _ => {
            if let Some(n) = l.strip_prefix('t').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 9) {
                return Some(RegDoc { name: format!("$t{n}"), kind: "Temporary Register".into(), size: "32/64-bit".into(), role: format!("Temporary register `$t{n}`."), aliases: None, abi: Some("Caller-saved".into()) });
            }
            if let Some(n) = l.strip_prefix('s').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 7) {
                return Some(RegDoc { name: format!("$s{n}"), kind: "Saved Register".into(), size: "32/64-bit".into(), role: format!("Saved register `$s{n}`."), aliases: None, abi: Some("Callee-saved".into()) });
            }
            return None;
        }
    };
    Some(RegDoc { name: name.into(), kind: "MIPS Register".into(), size: "32/64-bit".into(), role: role.into(), aliases: None, abi: Some(abi.into()) })
}

pub fn lookup_mips_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "add" | "addu" => ("Add registers (trapping / non-trapping)", "addu rd, rs, rt", "rd ← rs + rt"),
        "addi" | "addiu" => ("Add 16-bit signed immediate", "addiu rt, rs, imm16", "rt ← rs + SignExtend(imm16)"),
        "sub" | "subu" => ("Subtract registers", "subu rd, rs, rt", "rd ← rs - rt"),
        "mul" => ("Multiply (low 32 bits to rd)", "mul rd, rs, rt", "rd ← rs * rt"),
        "mult" | "multu" => ("Multiply into HI:LO", "mult[u] rs, rt", "HI:LO ← rs * rt"),
        "div" | "divu" => ("Divide into LO (quot) and HI (rem)", "div[u] rs, rt", "LO ← rs / rt; HI ← rs % rt"),
        "mfhi" | "mflo" => ("Move from HI / LO", "mfhi / mflo rd", "rd ← HI / LO"),
        "and" | "andi" => ("Bitwise AND", "and[i] rd, rs, src", "rd ← rs & src"),
        "or" | "ori" => ("Bitwise OR", "or[i] rd, rs, src", "rd ← rs | src"),
        "xor" | "xori" => ("Bitwise XOR", "xor[i] rd, rs, src", "rd ← rs ^ src"),
        "nor" => ("Bitwise NOR", "nor rd, rs, rt", "rd ← ~(rs | rt)"),
        "sll" | "sllv" => ("Shift left logical", "sll rd, rt, shamt", "rd ← rt << shamt"),
        "srl" | "srlv" => ("Shift right logical", "srl rd, rt, shamt", "rd ← rt >>> shamt"),
        "sra" | "srav" => ("Shift right arithmetic", "sra rd, rt, shamt", "rd ← rt >> shamt"),
        "slt" | "sltu" | "slti" | "sltiu" => ("Set less than", "slt* rd, rs, op", "rd ← (rs < op) ? 1 : 0"),
        "lui" => ("Load upper immediate", "lui rt, imm16", "rt ← imm16 << 16"),
        "lw" | "lh" | "lhu" | "lb" | "lbu" => ("Load from memory", "l* rt, off(rs)", "rt ← Mem[rs + off]"),
        "sw" | "sh" | "sb" => ("Store to memory", "s* rt, off(rs)", "Mem[rs + off] ← rt"),
        "beq" | "bne" => ("Branch if equal / not equal", "beq/bne rs, rt, label", "Conditional branch (note branch delay slot!)"),
        "blez" | "bgtz" | "bltz" | "bgez" => ("Branch compare with zero", "b*z rs, label", "Conditional branch against 0"),
        "j" => ("Unconditional jump", "j target", "PC ← target"),
        "jal" => ("Jump and link (call)", "jal target", "$ra ← PC + 8; PC ← target"),
        "jr" => ("Jump register", "jr rs", "PC ← rs (`jr $ra` returns)"),
        "jalr" => ("Jump and link register", "jalr [rd,] rs", "rd ← PC + 8; PC ← rs"),
        "syscall" => ("System call", "syscall", "Traps to OS (syscall # in $v0, args $a0..$a3)"),
        "nop" => ("No operation (`sll $0, $0, 0`)", "nop", "Does nothing"),
        "li" => ("Load immediate (pseudo)", "li rt, imm", "rt ← imm"),
        "la" => ("Load address (pseudo)", "la rt, symbol", "rt ← &symbol"),
        "move" => ("Copy register (pseudo)", "move rd, rs", "rd ← rs"),
        "blt" | "ble" | "bgt" | "bge" | "beqz" | "bnez" => ("Branch comparison (pseudo)", "b* rs, rt, label", "Expands to `slt` + `bne`/`beq`"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: Some("None (MIPS has no condition flags register)".into()), notes: None })
}

// ---------------------------------------------------------------------------
// PowerPC (PPC32 / PPC64)
// ---------------------------------------------------------------------------

pub fn lookup_ppc_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().trim_start_matches('%').to_ascii_lowercase();
    match l.as_str() {
        "lr" => return Some(RegDoc { name: "LR".into(), kind: "Link Register".into(), size: "32/64-bit".into(), role: "Return address written by `bl`; branched to by `blr`.".into(), aliases: None, abi: None }),
        "ctr" => return Some(RegDoc { name: "CTR".into(), kind: "Count Register".into(), size: "32/64-bit".into(), role: "Loop counter (`bdnz`) or indirect branch target (`bctr`).".into(), aliases: None, abi: None }),
        "xer" => return Some(RegDoc { name: "XER".into(), kind: "Fixed-Point Exception Register".into(), size: "32-bit".into(), role: "Holds Carry (CA), Overflow (OV), Summary Overflow (SO).".into(), aliases: None, abi: None }),
        "cr" | "cr0" | "cr1" | "cr2" | "cr3" | "cr4" | "cr5" | "cr6" | "cr7" => return Some(RegDoc { name: l.to_uppercase(), kind: "Condition Register".into(), size: "4-bit field (32-bit CR)".into(), role: "Holds LT, GT, EQ, SO comparison bits.".into(), aliases: None, abi: None }),
        _ => {}
    }
    if let Some(n) = l.strip_prefix('r').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 31) {
        let abi = match n {
            0 => "Volatile scratch (often used with `mflr r0`)",
            1 => "Stack pointer (`sp`)",
            2 => "TOC / small-data pointer",
            3 => "1st argument & return value; caller-saved",
            4..=10 => "Argument register; caller-saved",
            11 | 12 => "Volatile scratch; caller-saved",
            13 => "Thread / small-data pointer",
            _ => "Non-volatile (callee-saved)",
        };
        return Some(RegDoc { name: format!("r{n}"), kind: "General-purpose Register".into(), size: "32/64-bit".into(), role: format!("PowerPC general-purpose register `r{n}`."), aliases: None, abi: Some(abi.into()) });
    }
    None
}

pub fn lookup_ppc_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let base = l.trim_end_matches('.');
    let (sum, params, op) = match base {
        "li" => ("Load 16-bit immediate", "li rD, imm16", "rD ← SignExtend(imm16)"),
        "lis" => ("Load immediate shifted", "lis rD, imm16", "rD ← imm16 << 16"),
        "mr" => ("Move register (`or rA, rS, rS`)", "mr rA, rS", "rA ← rS"),
        "addi" => ("Add immediate", "addi rD, rA, simm16", "rD ← (rA|0) + simm16"),
        "addis" => ("Add immediate shifted", "addis rD, rA, simm16", "rD ← (rA|0) + (simm16 << 16)"),
        "add" => ("Add registers", "add rD, rA, rB", "rD ← rA + rB"),
        "subf" => ("Subtract from", "subf rD, rA, rB", "rD ← rB - rA"),
        "lwz" | "lhz" | "lbz" | "ld" => ("Load and zero", "lwz/ld rD, d(rA)", "rD ← Mem[rA + d]"),
        "stw" | "sth" | "stb" | "std" => ("Store", "stw/std rS, d(rA)", "Mem[rA + d] ← rS"),
        "stwu" | "stdu" => ("Store with update (stack frame push)", "stwu rS, d(rA)", "EA ← rA + d; Mem[EA] ← rS; rA ← EA"),
        "mflr" => ("Move from Link Register", "mflr rD", "rD ← LR"),
        "mtlr" => ("Move to Link Register", "mtlr rS", "LR ← rS"),
        "mtctr" => ("Move to Count Register", "mtctr rS", "CTR ← rS"),
        "cmpwi" | "cmpw" | "cmpdi" | "cmpd" => ("Compare signed", "cmp{w|d}[i] [crN,] rA, op", "Sets CR field from rA vs op"),
        "b" => ("Unconditional branch", "b label", "PC ← label"),
        "bl" => ("Branch and link (call)", "bl label", "LR ← next_PC; PC ← label"),
        "blr" => ("Branch to Link Register (return)", "blr", "PC ← LR"),
        "bctr" | "bctrl" => ("Branch to Count Register", "bctr[l]", "PC ← CTR"),
        "beq" | "bne" | "blt" | "bgt" | "ble" | "bge" | "bdnz" => ("Conditional / counter branch", "b* label", "Conditional branch on CR or CTR"),
        "sc" => ("System call", "sc", "Traps to OS kernel (Linux: syscall # in r0, args r3..r8)"),
        "nop" => ("No operation (`ori 0, 0, 0`)", "nop", "Does nothing"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: None, notes: None })
}

// ---------------------------------------------------------------------------
// SPARC (32 / 64)
// ---------------------------------------------------------------------------

pub fn lookup_sparc_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().trim_start_matches('%').to_ascii_lowercase();
    match l.as_str() {
        "g0" => return Some(RegDoc { name: "%g0".into(), kind: "Global Zero Register".into(), size: "32/64-bit".into(), role: "Hard-wired 0; writes discarded.".into(), aliases: None, abi: None }),
        "sp" => return Some(RegDoc { name: "%sp (%o6)".into(), kind: "Stack Pointer".into(), size: "32/64-bit".into(), role: "Stack pointer (alias for `%o6`).".into(), aliases: Some("%o6".into()), abi: None }),
        "fp" => return Some(RegDoc { name: "%fp (%i6)".into(), kind: "Frame Pointer".into(), size: "32/64-bit".into(), role: "Frame pointer (alias for `%i6`).".into(), aliases: Some("%i6".into()), abi: None }),
        _ => {}
    }
    if let Some((prefix, kind, desc)) = l.chars().next().and_then(|c| match c {
        'g' => Some(('g', "Global Register", "Shared across all register windows.")),
        'o' => Some(('o', "Out Register", "Outgoing args / caller return values (becomes callee's `%i0..%i7` after `save`).")),
        'l' => Some(('l', "Local Register", "Private to the current register window.")),
        'i' => Some(('i', "In Register", "Incoming args / return value in `%i0` (`%i7` = return address - 8).")),
        _ => None,
    }) {
        if let Ok(n) = l[1..].parse::<u8>() {
            if n <= 7 {
                return Some(RegDoc { name: format!("%{prefix}{n}"), kind: kind.into(), size: "32/64-bit".into(), role: desc.into(), aliases: None, abi: None });
            }
        }
    }
    None
}

pub fn lookup_sparc_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "sethi" => ("Set high 22 bits", "sethi %hi(val), rd", "rd ← imm22 << 10"),
        "save" => ("Rotate register window & allocate frame", "save %sp, -frame, %sp", "Shifts %o→%i and allocates stack"),
        "restore" => ("Restore caller's register window", "restore [rs1, op2, rd]", "Reverses `save` (often in `ret` delay slot)"),
        "mov" => ("Move value (`or %g0, src, dst`)", "mov src, dst", "dst ← src"),
        "add" | "addcc" => ("Add", "add[cc] rs1, op2, rd", "rd ← rs1 + op2"),
        "sub" | "subcc" => ("Subtract", "sub[cc] rs1, op2, rd", "rd ← rs1 - op2"),
        "cmp" => ("Compare (`subcc rs1, op2, %g0`)", "cmp rs1, op2", "flags ← rs1 - op2"),
        "or" | "and" | "xor" => ("Bitwise logic", "op rs1, op2, rd", "rd ← rs1 op op2"),
        "ld" | "lduw" | "ldx" | "ldub" => ("Load from memory", "ld* [addr], rd", "rd ← Mem[addr]"),
        "st" | "stw" | "stx" | "stb" => ("Store to memory", "st* rd, [addr]", "Mem[addr] ← rd"),
        "call" => ("Call subroutine", "call label", "%o7 ← PC; PC ← label (has delay slot)"),
        "ret" => ("Return from function (`jmpl %i7+8, %g0`)", "ret", "Returns to caller (followed by `restore`)"),
        "retl" => ("Return from leaf function (`jmpl %o7+8, %g0`)", "retl", "Returns without register window"),
        "ba" | "be" | "bne" | "bg" | "bge" | "bl" | "ble" => ("Branch", "b* label", "PC-relative branch (has delay slot)"),
        "ta" => ("Trap always (syscall)", "ta imm", "Software trap (e.g. `ta 0x10` Linux SPARC syscall)"),
        "nop" => ("No operation", "nop", "Does nothing (often fills delay slot)"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: None, notes: None })
}

// ---------------------------------------------------------------------------
// AVR (ATmega / Arduino)
// ---------------------------------------------------------------------------

pub fn lookup_avr_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    match l.as_str() {
        "x" | "y" | "z" => {
            let pair = match l.as_str() { "x" => "r27:r26", "y" => "r29:r28", _ => "r31:r30" };
            return Some(RegDoc { name: l.to_uppercase(), kind: "16-bit Pointer Pair".into(), size: "16-bit".into(), role: format!("Indirect addressing pointer (`{pair}`)."), aliases: Some(pair.into()), abi: None });
        }
        "sreg" => return Some(RegDoc { name: "SREG".into(), kind: "Status Register".into(), size: "8-bit".into(), role: "Flags: `I T H S V N Z C`.".into(), aliases: None, abi: None }),
        _ => {}
    }
    if let Some(n) = l.strip_prefix('r').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 31) {
        let extra = if n >= 16 { "Supports immediate instructions (`ldi`, `cpi`, `ori`, `andi`)." } else { "Lower register (no `ldi` immediate load)." };
        return Some(RegDoc { name: format!("r{n}"), kind: "AVR Working Register".into(), size: "8-bit".into(), role: format!("AVR register `r{n}`. {extra}"), aliases: None, abi: None });
    }
    None
}

pub fn lookup_avr_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "ldi" => ("Load 8-bit immediate", "ldi Rd, K (r16..r31)", "Rd ← K"),
        "mov" | "movw" => ("Copy register / register pair", "mov[w] Rd, Rr", "Rd ← Rr"),
        "ld" | "lds" | "ldd" | "lpm" => ("Load from SRAM / Flash", "ld/lds/lpm Rd, addr", "Rd ← Mem[addr]"),
        "st" | "sts" | "std" => ("Store to SRAM", "st/sts addr, Rr", "Mem[addr] ← Rr"),
        "in" => ("Read I/O register", "in Rd, P", "Rd ← IO[P]"),
        "out" => ("Write I/O register", "out P, Rr", "IO[P] ← Rr"),
        "sbi" => ("Set bit in I/O register", "sbi P, b", "IO[P][b] ← 1"),
        "cbi" => ("Clear bit in I/O register", "cbi P, b", "IO[P][b] ← 0"),
        "sbic" | "sbis" => ("Skip next instruction if I/O bit clear/set", "sbi{c|s} P, b", "Skips if IO[P][b] == 0/1"),
        "add" | "adc" => ("Add / add with carry", "add/adc Rd, Rr", "Rd ← Rd + Rr [+ C]"),
        "sub" | "sbc" | "subi" => ("Subtract", "sub/subi Rd, op", "Rd ← Rd - op"),
        "inc" | "dec" => ("Increment / decrement", "inc/dec Rd", "Rd ← Rd ± 1"),
        "and" | "andi" | "or" | "ori" | "eor" => ("Bitwise logic", "op Rd, src", "Rd ← Rd op src"),
        "cp" | "cpi" | "cpc" => ("Compare", "cp[i|c] Rd, op", "flags ← Rd - op"),
        "clr" => ("Clear register (`eor Rd, Rd`)", "clr Rd", "Rd ← 0"),
        "ser" => ("Set all bits (`ldi Rd, 0xFF`)", "ser Rd", "Rd ← 0xFF"),
        "rjmp" | "jmp" => ("Relative / absolute jump", "rjmp/jmp label", "PC ← label"),
        "rcall" | "call" => ("Relative / absolute call", "rcall/call label", "Push PC; PC ← label"),
        "ret" | "reti" => ("Return from subroutine / interrupt", "ret / reti", "Pop PC"),
        "breq" | "brne" | "brlo" | "brsh" | "brlt" | "brge" | "brcc" | "brcs" => ("Conditional branch", "br* label", "PC-relative conditional branch"),
        "push" | "pop" => ("Push / pop register", "push/pop Rr", "Stack transfer"),
        "sei" | "cli" => ("Enable / disable global interrupts", "sei / cli", "SREG.I ← 1 / 0"),
        "nop" => ("No operation", "nop", "1 cycle, does nothing"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: None, notes: None })
}
