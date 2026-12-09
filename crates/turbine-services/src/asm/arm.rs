//! ARM64 (AArch64) and ARM32 (ARM/Thumb) registers and opcodes.

use super::{OpDoc, RegDoc};

pub fn lookup_arm64_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    match l.as_str() {
        "sp" | "wsp" => return Some(RegDoc {
            name: l,
            kind: "Stack Pointer".into(),
            size: "64-bit (16-byte aligned)".into(),
            role: "Current stack pointer. Must be 16-byte aligned whenever used as a memory base.".into(),
            aliases: Some("wsp (32-bit view)".into()),
            abi: Some("Callee-preserved (AAPCS64)".into()),
        }),
        "xzr" | "wzr" => return Some(RegDoc {
            name: l.clone(),
            kind: "Zero Register".into(),
            size: if l == "xzr" { "64-bit" } else { "32-bit" }.into(),
            role: "Always reads as 0; writes are discarded.".into(),
            aliases: Some("xzr (64-bit), wzr (32-bit)".into()),
            abi: None,
        }),
        "fp" => return Some(RegDoc {
            name: "fp (x29)".into(),
            kind: "Frame Pointer".into(),
            size: "64-bit".into(),
            role: "Points to the current stack frame record `(prev_fp, saved_lr)`.".into(),
            aliases: Some("x29".into()),
            abi: Some("Callee-saved (AAPCS64)".into()),
        }),
        "lr" => return Some(RegDoc {
            name: "lr (x30)".into(),
            kind: "Link Register".into(),
            size: "64-bit".into(),
            role: "Holds return address written by `bl`/`blr`; used by `ret`.".into(),
            aliases: Some("x30".into()),
            abi: Some("Caller-saved (must be saved by non-leaf functions)".into()),
        }),
        "pc" => return Some(RegDoc {
            name: "pc".into(),
            kind: "Program Counter".into(),
            size: "64-bit".into(),
            role: "Address of the current instruction (not directly writable; read via `adr`/`adrp`).".into(),
            aliases: None,
            abi: None,
        }),
        _ => {}
    }

    // x0..x30 and w0..w30
    if let Some((is_64, n_str)) = l.strip_prefix('x').map(|s| (true, s)).or_else(|| l.strip_prefix('w').map(|s| (false, s))) {
        if let Ok(n) = n_str.parse::<u8>() {
            if n <= 30 {
                let abi = match n {
                    0 => "1st argument & return value; caller-saved",
                    1..=7 => "Argument / result register (arg 2..8); caller-saved",
                    8 => "Indirect result location; Linux ARM64 syscall number; caller-saved",
                    9..=15 => "Caller-saved temporary",
                    16 | 17 => "Intra-procedure-call scratch (IP0/IP1); caller-saved; macOS syscall # in x16",
                    18 => "Platform register (reserved on macOS/Windows; caller-saved on Linux)",
                    19..=28 => "Callee-saved register",
                    29 => "Frame pointer (`fp`); callee-saved",
                    30 => "Link register (`lr`); return address",
                    _ => "",
                };
                return Some(RegDoc {
                    name: l,
                    kind: "General-purpose Register".into(),
                    size: if is_64 { "64-bit" } else { "32-bit (writes zero-extend to xN)" }.into(),
                    role: format!("AArch64 general-purpose register `x{n}` ({}).", if is_64 { "64-bit" } else { "lower 32 bits" }),
                    aliases: Some(format!("x{n} (64-bit), w{n} (32-bit)")),
                    abi: Some(abi.into()),
                });
            }
        }
    }

    // SIMD/FP: v0..v31, q0..q31, d0..d31, s0..s31, h0..h31, b0..b31
    if let Some((prefix, size)) = l.chars().next().and_then(|c| match c {
        'v' => Some(('v', "128-bit NEON/FP vector")),
        'q' => Some(('q', "128-bit quad FP/SIMD")),
        'd' => Some(('d', "64-bit double FP")),
        's' => Some(('s', "32-bit single FP")),
        'h' => Some(('h', "16-bit half FP")),
        'b' => Some(('b', "8-bit scalar")),
        _ => None,
    }) {
        if let Ok(n) = l[1..].parse::<u8>() {
            if n <= 31 {
                let abi = match n {
                    0..=7 => "FP/SIMD argument & return register; caller-saved",
                    8..=15 => "Lower 64 bits (`d8..d15`) callee-saved; upper 64 bits caller-saved",
                    _ => "Caller-saved FP/SIMD temporary",
                };
                return Some(RegDoc {
                    name: l,
                    kind: "FP / NEON Vector Register".into(),
                    size: size.into(),
                    role: format!("Floating-point / NEON register #{n} (`{prefix}{n}`)."),
                    aliases: Some(format!("v{n}/q{n} (128), d{n} (64), s{n} (32), h{n} (16), b{n} (8)")),
                    abi: Some(abi.into()),
                });
            }
        }
    }
    None
}

pub fn lookup_arm64_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    if let Some(cc) = l.strip_prefix("b.") {
        if let Some(cond) = arm_cc(cc) {
            let params = format!("b.{cc} label");
            return Some(OpDoc {
                mnemonic: l,
                summary: format!("Branch if {cond}"),
                params,
                operation: Some(format!("if ({cond}): pc ← label")),
                flags: Some("Reads NZCV flags".into()),
                notes: None,
            });
        }
    }
    let e: (&str, &str, Option<&str>, Option<&str>) = match l.as_str() {
        "mov" => ("Move register or immediate", "mov Rd, Rn / #imm", Some("Rd ← src"), Some("None")),
        "movz" => ("Move wide with zero", "movz Rd, #imm16 [, lsl #shift]", Some("Rd ← imm16 << shift"), Some("None")),
        "movn" => ("Move wide with NOT", "movn Rd, #imm16 [, lsl #shift]", Some("Rd ← ~(imm16 << shift)"), Some("None")),
        "movk" => ("Move wide with keep", "movk Rd, #imm16 [, lsl #shift]", Some("Inserts imm16 into Rd at bit `shift`, keeping other bits"), Some("None")),
        "mvn" => ("Bitwise NOT", "mvn Rd, Rn", Some("Rd ← ~Rn"), Some("None")),
        "ldr" => ("Load register (32/64-bit)", "ldr Rt, [Rn, #off]", Some("Rt ← Mem[addr]"), Some("None")),
        "ldrb" => ("Load unsigned byte", "ldrb Wt, [Rn, #off]", Some("Wt ← ZeroExtend(Mem8[addr])"), Some("None")),
        "ldrh" => ("Load unsigned halfword (16-bit)", "ldrh Wt, [Rn, #off]", Some("Wt ← ZeroExtend(Mem16[addr])"), Some("None")),
        "ldrsb" | "ldrsh" | "ldrsw" => ("Load signed byte/halfword/word", "ldrs{b|h|w} Rt, [Rn, #off]", Some("Rt ← SignExtend(Mem[addr])"), Some("None")),
        "ldp" => ("Load pair of registers", "ldp Rt1, Rt2, [Rn, #off]", Some("Rt1 ← Mem[addr]; Rt2 ← Mem[addr + size]"), Some("None")),
        "str" => ("Store register (32/64-bit)", "str Rt, [Rn, #off]", Some("Mem[addr] ← Rt"), Some("None")),
        "strb" => ("Store byte", "strb Wt, [Rn, #off]", Some("Mem8[addr] ← Wt[7:0]"), Some("None")),
        "strh" => ("Store halfword (16-bit)", "strh Wt, [Rn, #off]", Some("Mem16[addr] ← Wt[15:0]"), Some("None")),
        "stp" => ("Store pair of registers", "stp Rt1, Rt2, [Rn, #off]", Some("Mem[addr] ← Rt1; Mem[addr + size] ← Rt2"), Some("None")),
        "adr" => ("Form PC-relative address (±1 MiB)", "adr Rd, label", Some("Rd ← pc + offset"), Some("None")),
        "adrp" => ("Form PC-relative 4 KiB page address (±4 GiB)", "adrp Rd, symbol", Some("Rd ← (pc & ~0xFFF) + (imm << 12)"), Some("None")),
        "add" => ("Add", "add Rd, Rn, Rm / #imm", Some("Rd ← Rn + op2"), Some("None")),
        "adds" => ("Add and set flags", "adds Rd, Rn, Rm / #imm", Some("Rd ← Rn + op2"), Some("N, Z, C, V")),
        "adc" => ("Add with carry", "adc Rd, Rn, Rm", Some("Rd ← Rn + Rm + C"), Some("None")),
        "sub" => ("Subtract", "sub Rd, Rn, Rm / #imm", Some("Rd ← Rn - op2"), Some("None")),
        "subs" => ("Subtract and set flags", "subs Rd, Rn, Rm / #imm", Some("Rd ← Rn - op2"), Some("N, Z, C, V")),
        "sbc" => ("Subtract with borrow", "sbc Rd, Rn, Rm", Some("Rd ← Rn - Rm - !C"), Some("None")),
        "neg" => ("Negate", "neg Rd, Rm", Some("Rd ← -Rm"), Some("None")),
        "mul" => ("Multiply", "mul Rd, Rn, Rm", Some("Rd ← Rn * Rm"), Some("None")),
        "madd" => ("Multiply-add", "madd Rd, Rn, Rm, Ra", Some("Rd ← Ra + (Rn * Rm)"), Some("None")),
        "msub" => ("Multiply-subtract", "msub Rd, Rn, Rm, Ra", Some("Rd ← Ra - (Rn * Rm)"), Some("None")),
        "sdiv" => ("Signed integer divide", "sdiv Rd, Rn, Rm", Some("Rd ← Rn / Rm (signed; 0 on div-by-0)"), Some("None")),
        "udiv" => ("Unsigned integer divide", "udiv Rd, Rn, Rm", Some("Rd ← Rn / Rm (unsigned; 0 on div-by-0)"), Some("None")),
        "and" => ("Bitwise AND", "and Rd, Rn, op2", Some("Rd ← Rn & op2"), Some("None")),
        "ands" => ("Bitwise AND and set flags", "ands Rd, Rn, op2", Some("Rd ← Rn & op2"), Some("N, Z (C=0, V=0)")),
        "orr" => ("Bitwise OR", "orr Rd, Rn, op2", Some("Rd ← Rn | op2"), Some("None")),
        "eor" => ("Bitwise exclusive OR (XOR)", "eor Rd, Rn, op2", Some("Rd ← Rn ^ op2"), Some("None")),
        "bic" => ("Bitwise bit clear (AND NOT)", "bic Rd, Rn, op2", Some("Rd ← Rn & ~op2"), Some("None")),
        "tst" => ("Bitwise test (alias for `ands xzr, ...`)", "tst Rn, op2", Some("flags ← Rn & op2"), Some("N, Z")),
        "cmp" => ("Compare (alias for `subs xzr, ...`)", "cmp Rn, op2", Some("flags ← Rn - op2"), Some("N, Z, C, V")),
        "cmn" => ("Compare negative (alias for `adds xzr, ...`)", "cmn Rn, op2", Some("flags ← Rn + op2"), Some("N, Z, C, V")),
        "lsl" => ("Logical shift left", "lsl Rd, Rn, shift", Some("Rd ← Rn << shift"), Some("None")),
        "lsr" => ("Logical shift right (unsigned)", "lsr Rd, Rn, shift", Some("Rd ← Rn >>> shift"), Some("None")),
        "asr" => ("Arithmetic shift right (signed)", "asr Rd, Rn, shift", Some("Rd ← Rn >> shift"), Some("None")),
        "ror" => ("Rotate right", "ror Rd, Rn, shift", Some("Rotates Rn right by `shift` bits"), Some("None")),
        "sxtb" | "sxth" | "sxtw" => ("Sign-extend byte/halfword/word", "sxt{b|h|w} Rd, Wn", Some("Rd ← SignExtend(Wn)"), Some("None")),
        "uxtb" | "uxth" => ("Zero-extend byte/halfword", "uxt{b|h} Rd, Wn", Some("Rd ← ZeroExtend(Wn)"), Some("None")),
        "b" => ("Unconditional branch", "b label", Some("pc ← label"), Some("None")),
        "bl" => ("Branch with link (call function)", "bl label", Some("x30 (lr) ← pc + 4; pc ← label"), Some("None")),
        "br" => ("Branch to register", "br Rn", Some("pc ← Rn"), Some("None")),
        "blr" => ("Branch with link to register (indirect call)", "blr Rn", Some("x30 (lr) ← pc + 4; pc ← Rn"), Some("None")),
        "ret" => ("Return from subroutine", "ret [Rn]", Some("pc ← Rn (defaults to x30 / lr)"), Some("None")),
        "cbz" => ("Compare and branch if zero", "cbz Rt, label", Some("if Rt == 0: pc ← label"), Some("None")),
        "cbnz" => ("Compare and branch if non-zero", "cbnz Rt, label", Some("if Rt != 0: pc ← label"), Some("None")),
        "tbz" => ("Test bit and branch if zero", "tbz Rt, #bit, label", Some("if bit(Rt, #bit) == 0: pc ← label"), Some("None")),
        "tbnz" => ("Test bit and branch if non-zero", "tbnz Rt, #bit, label", Some("if bit(Rt, #bit) != 0: pc ← label"), Some("None")),
        "csel" => ("Conditional select", "csel Rd, Rn, Rm, cond", Some("Rd ← cond ? Rn : Rm"), Some("Reads NZCV")),
        "cset" => ("Conditional set (1 or 0)", "cset Rd, cond", Some("Rd ← cond ? 1 : 0"), Some("Reads NZCV")),
        "svc" => ("Supervisor call (system call)", "svc #imm16", Some("Traps to OS kernel (Linux: syscall # in x8, args x0..x5)"), Some("None")),
        "nop" => ("No operation", "nop", Some("Does nothing"), Some("None")),
        "dmb" | "dsb" | "isb" => ("Memory / instruction synchronization barrier", "dmb / dsb / isb [option]", Some("Orders memory/instruction visibility across cores"), Some("None")),
        "fmov" => ("Floating-point move", "fmov Dd, Dn / Xn", Some("Moves FP/GP register value"), Some("None")),
        "fadd" => ("Floating-point add", "fadd Dd, Dn, Dm", Some("Dd ← Dn + Dm"), Some("FPCR/FPSR")),
        "fsub" => ("Floating-point subtract", "fsub Dd, Dn, Dm", Some("Dd ← Dn - Dm"), Some("FPCR/FPSR")),
        "fmul" => ("Floating-point multiply", "fmul Dd, Dn, Dm", Some("Dd ← Dn * Dm"), Some("FPCR/FPSR")),
        "fdiv" => ("Floating-point divide", "fdiv Dd, Dn, Dm", Some("Dd ← Dn / Dm"), Some("FPCR/FPSR")),
        "fcmp" => ("Floating-point compare", "fcmp Dn, Dm / #0.0", Some("Sets NZCV flags from Dn vs Dm"), Some("N, Z, C, V")),
        _ => return None,
    };
    Some(OpDoc {
        mnemonic: l,
        summary: e.0.into(),
        params: e.1.into(),
        operation: e.2.map(str::to_string),
        flags: e.3.map(str::to_string),
        notes: None,
    })
}

pub fn lookup_arm32_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    let (name, kind, role, aliases, abi) = match l.as_str() {
        "sp" | "r13" => ("sp (r13)", "Stack Pointer", "Points to top of stack (Full Descending by convention).", Some("r13"), Some("Callee-preserved (AAPCS)")),
        "lr" | "r14" => ("lr (r14)", "Link Register", "Stores return address on `bl`/`blx`.", Some("r14"), Some("Caller-saved")),
        "pc" | "r15" => ("pc (r15)", "Program Counter", "Current instruction address (+8 in ARM mode, +4 in Thumb).", Some("r15"), None),
        "ip" | "r12" => ("ip (r12)", "Intra-Procedure Scratch", "Linker veneer / scratch register.", Some("r12"), Some("Caller-saved")),
        "fp" | "r11" => ("fp (r11)", "Frame Pointer", "Frame pointer in ARM mode (r7 in Thumb).", Some("r11"), Some("Callee-saved")),
        "cpsr" => ("cpsr", "Current Program Status Register", "Holds condition flags (N, Z, C, V), interrupt masks (I, F), Thumb bit (T), and processor mode.", None, None),
        "spsr" => ("spsr", "Saved Program Status Register", "Copy of CPSR saved on exception entry.", None, None),
        _ => {
            if let Some(n_str) = l.strip_prefix('r') {
                if let Ok(n) = n_str.parse::<u8>() {
                    if n <= 10 {
                        let abi = match n {
                            0 => "1st argument & return value; caller-saved",
                            1..=3 => "Argument / scratch register; caller-saved",
                            7 => "Callee-saved; Linux ARM EABI syscall number; Thumb frame pointer",
                            _ => "Callee-saved (AAPCS)",
                        };
                        return Some(RegDoc {
                            name: l,
                            kind: "General-purpose Register".into(),
                            size: "32-bit".into(),
                            role: format!("ARM32 general-purpose register `r{n}`."),
                            aliases: None,
                            abi: Some(abi.into()),
                        });
                    }
                }
            }
            return None;
        }
    };
    Some(RegDoc {
        name: name.into(),
        kind: kind.into(),
        size: "32-bit".into(),
        role: role.into(),
        aliases: aliases.map(str::to_string),
        abi: abi.map(str::to_string),
    })
}

pub fn lookup_arm32_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    if let Some(op) = lookup_arm32_base(&l, None) {
        return Some(op);
    }
    // Strip optional condition code suffix (eq, ne, lt, ge, ...) and/or flag-setting `s`.
    let mut base = l.as_str();
    let mut notes = Vec::new();
    if base.len() > 2 {
        let tail = &base[base.len() - 2..];
        if let Some(cond) = arm_cc(tail) {
            notes.push(format!("Condition `{tail}`: executes only if {cond}."));
            base = &base[..base.len() - 2];
        }
    }
    if let Some(stripped) = base.strip_suffix('s') {
        if lookup_arm32_base(stripped, None).is_some() {
            notes.push("Suffix `s`: updates CPSR condition flags (N, Z, C, V).".into());
            base = stripped;
        }
    }
    let note_str = if notes.is_empty() { None } else { Some(notes.join(" ")) };
    let mut op = lookup_arm32_base(base, note_str.as_deref())?;
    op.mnemonic = l;
    Some(op)
}

fn lookup_arm32_base(m: &str, extra: Option<&str>) -> Option<OpDoc> {
    let e: (&str, &str, Option<&str>, Option<&str>) = match m {
        "mov" => ("Move value to register", "mov Rd, Operand2", Some("Rd ← Operand2"), Some("Only with `s` suffix")),
        "mvn" => ("Move bitwise NOT", "mvn Rd, Operand2", Some("Rd ← ~Operand2"), Some("Only with `s` suffix")),
        "ldr" => ("Load 32-bit word", "ldr Rt, [Rn, #off]", Some("Rt ← Mem32[addr]"), Some("None")),
        "ldrb" => ("Load unsigned byte", "ldrb Rt, [Rn, #off]", Some("Rt ← ZeroExtend(Mem8[addr])"), Some("None")),
        "ldrh" => ("Load unsigned halfword", "ldrh Rt, [Rn, #off]", Some("Rt ← ZeroExtend(Mem16[addr])"), Some("None")),
        "str" => ("Store 32-bit word", "str Rt, [Rn, #off]", Some("Mem32[addr] ← Rt"), Some("None")),
        "strb" => ("Store byte", "strb Rt, [Rn, #off]", Some("Mem8[addr] ← Rt[7:0]"), Some("None")),
        "strh" => ("Store halfword", "strh Rt, [Rn, #off]", Some("Mem16[addr] ← Rt[15:0]"), Some("None")),
        "ldm" | "ldmfd" | "ldmia" => ("Load multiple registers", "ldmfd sp!, {reglist}", Some("Loads register list from consecutive memory words"), Some("None")),
        "stm" | "stmfd" | "stmdb" => ("Store multiple registers", "stmfd sp!, {reglist}", Some("Stores register list to consecutive memory words"), Some("None")),
        "push" => ("Push registers onto stack", "push {reglist}", Some("Alias for `stmdb sp!, {reglist}`"), Some("None")),
        "pop" => ("Pop registers from stack", "pop {reglist}", Some("Alias for `ldmia sp!, {reglist}`"), Some("None")),
        "add" => ("Add", "add Rd, Rn, Operand2", Some("Rd ← Rn + Operand2"), Some("Only with `s` suffix")),
        "adc" => ("Add with carry", "adc Rd, Rn, Operand2", Some("Rd ← Rn + Operand2 + C"), Some("Only with `s` suffix")),
        "sub" => ("Subtract", "sub Rd, Rn, Operand2", Some("Rd ← Rn - Operand2"), Some("Only with `s` suffix")),
        "sbc" => ("Subtract with carry", "sbc Rd, Rn, Operand2", Some("Rd ← Rn - Operand2 - !C"), Some("Only with `s` suffix")),
        "rsb" => ("Reverse subtract", "rsb Rd, Rn, Operand2", Some("Rd ← Operand2 - Rn"), Some("Only with `s` suffix")),
        "mul" => ("Multiply", "mul Rd, Rm, Rs", Some("Rd ← Rm * Rs"), Some("Only with `s` suffix")),
        "mla" => ("Multiply-accumulate", "mla Rd, Rm, Rs, Rn", Some("Rd ← (Rm * Rs) + Rn"), Some("Only with `s` suffix")),
        "and" => ("Bitwise AND", "and Rd, Rn, Operand2", Some("Rd ← Rn & Operand2"), Some("Only with `s` suffix")),
        "orr" => ("Bitwise OR", "orr Rd, Rn, Operand2", Some("Rd ← Rn | Operand2"), Some("Only with `s` suffix")),
        "eor" => ("Bitwise XOR", "eor Rd, Rn, Operand2", Some("Rd ← Rn ^ Operand2"), Some("Only with `s` suffix")),
        "bic" => ("Bit clear (AND NOT)", "bic Rd, Rn, Operand2", Some("Rd ← Rn & ~Operand2"), Some("Only with `s` suffix")),
        "cmp" => ("Compare", "cmp Rn, Operand2", Some("flags ← Rn - Operand2"), Some("N, Z, C, V")),
        "cmn" => ("Compare negative", "cmn Rn, Operand2", Some("flags ← Rn + Operand2"), Some("N, Z, C, V")),
        "tst" => ("Bitwise test", "tst Rn, Operand2", Some("flags ← Rn & Operand2"), Some("N, Z, C")),
        "teq" => ("Test equivalence (XOR)", "teq Rn, Operand2", Some("flags ← Rn ^ Operand2"), Some("N, Z, C")),
        "b" => ("Branch", "b label", Some("pc ← label"), Some("None")),
        "bl" => ("Branch with link (call)", "bl label", Some("lr ← next_pc; pc ← label"), Some("None")),
        "bx" => ("Branch and exchange (ARM/Thumb)", "bx Rm", Some("pc ← Rm & ~1; T ← Rm[0]"), Some("None")),
        "blx" => ("Branch with link and exchange", "blx Rm / label", Some("lr ← next_pc; switches ARM/Thumb state"), Some("None")),
        "swi" | "svc" => ("Supervisor call (syscall)", "svc #imm", Some("Traps to OS (Linux EABI: syscall # in r7, args r0..r5)"), Some("None")),
        "nop" => ("No operation", "nop", Some("Does nothing"), Some("None")),
        "adr" => ("Load PC-relative address", "adr Rd, label", Some("Rd ← pc + offset"), Some("None")),
        "clz" => ("Count leading zeros", "clz Rd, Rm", Some("Rd ← count of leading 0 bits in Rm"), Some("None")),
        _ => return None,
    };
    Some(OpDoc {
        mnemonic: m.into(),
        summary: e.0.into(),
        params: e.1.into(),
        operation: e.2.map(str::to_string),
        flags: e.3.map(str::to_string),
        notes: extra.map(str::to_string),
    })
}

fn arm_cc(cc: &str) -> Option<&'static str> {
    Some(match cc {
        "eq" => "equal (Z=1)",
        "ne" => "not equal (Z=0)",
        "cs" | "hs" => "unsigned >= / carry set (C=1)",
        "cc" | "lo" => "unsigned < / carry clear (C=0)",
        "mi" => "negative / minus (N=1)",
        "pl" => "positive or zero (N=0)",
        "vs" => "signed overflow (V=1)",
        "vc" => "no overflow (V=0)",
        "hi" => "unsigned > (C=1 && Z=0)",
        "ls" => "unsigned <= (C=0 || Z=1)",
        "ge" => "signed >= (N=V)",
        "lt" => "signed < (N!=V)",
        "gt" => "signed > (Z=0 && N=V)",
        "le" => "signed <= (Z=1 || N!=V)",
        "al" => "always",
        _ => return None,
    })
}
