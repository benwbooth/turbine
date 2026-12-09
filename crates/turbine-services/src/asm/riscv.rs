//! RISC-V (RV32/RV64) and LoongArch (LA32/LA64) registers and opcodes.

use super::{OpDoc, RegDoc};

pub fn lookup_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().to_ascii_lowercase();
    let (abi_name, x_name, role, saver) = match l.as_str() {
        "zero" | "x0" => ("zero", "x0", "Hard-wired zero; reads as 0, writes ignored.", "Constant 0"),
        "ra" | "x1" => ("ra", "x1", "Return address (written by `jal`/`jalr`).", "Caller-saved"),
        "sp" | "x2" => ("sp", "x2", "Stack pointer (16-byte aligned in standard ABI).", "Callee-saved"),
        "gp" | "x3" => ("gp", "x3", "Global pointer (for linker relaxation).", "Unallocatable"),
        "tp" | "x4" => ("tp", "x4", "Thread pointer (thread-local storage).", "Unallocatable"),
        "t0" | "x5" => ("t0", "x5", "Temporary / alternate link register.", "Caller-saved"),
        "t1" | "x6" => ("t1", "x6", "Temporary register.", "Caller-saved"),
        "t2" | "x7" => ("t2", "x7", "Temporary register.", "Caller-saved"),
        "s0" | "fp" | "x8" => ("s0 / fp", "x8", "Saved register 0 / frame pointer.", "Callee-saved"),
        "s1" | "x9" => ("s1", "x9", "Saved register 1.", "Callee-saved"),
        "a0" | "x10" => ("a0", "x10", "1st function argument / 1st return value.", "Caller-saved"),
        "a1" | "x11" => ("a1", "x11", "2nd function argument / 2nd return value.", "Caller-saved"),
        "a2" | "x12" => ("a2", "x12", "3rd function argument.", "Caller-saved"),
        "a3" | "x13" => ("a3", "x13", "4th function argument.", "Caller-saved"),
        "a4" | "x14" => ("a4", "x14", "5th function argument.", "Caller-saved"),
        "a5" | "x15" => ("a5", "x15", "6th function argument.", "Caller-saved"),
        "a6" | "x16" => ("a6", "x16", "7th function argument.", "Caller-saved"),
        "a7" | "x17" => ("a7", "x17", "8th function argument; Linux RISC-V syscall number.", "Caller-saved"),
        "s2" | "x18" => ("s2", "x18", "Saved register 2.", "Callee-saved"),
        "s3" | "x19" => ("s3", "x19", "Saved register 3.", "Callee-saved"),
        "s4" | "x20" => ("s4", "x20", "Saved register 4.", "Callee-saved"),
        "s5" | "x21" => ("s5", "x21", "Saved register 5.", "Callee-saved"),
        "s6" | "x22" => ("s6", "x22", "Saved register 6.", "Callee-saved"),
        "s7" | "x23" => ("s7", "x23", "Saved register 7.", "Callee-saved"),
        "s8" | "x24" => ("s8", "x24", "Saved register 8.", "Callee-saved"),
        "s9" | "x25" => ("s9", "x25", "Saved register 9.", "Callee-saved"),
        "s10" | "x26" => ("s10", "x26", "Saved register 10.", "Callee-saved"),
        "s11" | "x27" => ("s11", "x27", "Saved register 11.", "Callee-saved"),
        "t3" | "x28" => ("t3", "x28", "Temporary register 3.", "Caller-saved"),
        "t4" | "x29" => ("t4", "x29", "Temporary register 4.", "Caller-saved"),
        "t5" | "x30" => ("t5", "x30", "Temporary register 5.", "Caller-saved"),
        "t6" | "x31" => ("t6", "x31", "Temporary register 6.", "Caller-saved"),
        _ => return lookup_riscv_fp_reg(&l),
    };
    Some(RegDoc {
        name: format!("{abi_name} ({x_name})"),
        kind: "Integer Register".into(),
        size: "XLEN (32/64-bit)".into(),
        role: role.into(),
        aliases: Some(format!("{abi_name}, {x_name}")),
        abi: Some(saver.into()),
    })
}

fn lookup_riscv_fp_reg(l: &str) -> Option<RegDoc> {
    if let Some(n) = l.strip_prefix("fa").and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 7) {
        return Some(RegDoc {
            name: l.into(),
            kind: "FP Argument/Return Register".into(),
            size: "FLEN (32/64-bit)".into(),
            role: format!("Floating-point argument/return register `fa{n}` (`f{}`).", n + 10),
            aliases: Some(format!("f{}", n + 10)),
            abi: Some("Caller-saved".into()),
        });
    }
    if let Some(n) = l.strip_prefix("fs").and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 11) {
        let fnum = if n <= 1 { n + 8 } else { n + 16 };
        return Some(RegDoc {
            name: l.into(),
            kind: "FP Saved Register".into(),
            size: "FLEN (32/64-bit)".into(),
            role: format!("Floating-point saved register `fs{n}` (`f{fnum}`)."),
            aliases: Some(format!("f{fnum}")),
            abi: Some("Callee-saved".into()),
        });
    }
    if let Some(n) = l.strip_prefix("ft").and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 11) {
        return Some(RegDoc {
            name: l.into(),
            kind: "FP Temporary Register".into(),
            size: "FLEN (32/64-bit)".into(),
            role: format!("Floating-point temporary register `ft{n}`."),
            aliases: None,
            abi: Some("Caller-saved".into()),
        });
    }
    if let Some(n) = l.strip_prefix('f').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 31) {
        return Some(RegDoc {
            name: l.into(),
            kind: "Floating-point Register".into(),
            size: "FLEN (32/64-bit)".into(),
            role: format!("RISC-V floating-point register `f{n}`."),
            aliases: None,
            abi: None,
        });
    }
    None
}

pub fn lookup_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let e: (&str, &str, Option<&str>, Option<&str>) = match l.as_str() {
        "lui" => ("Load upper immediate", "lui rd, imm20", Some("rd ← SignExtend(imm20 << 12)"), None),
        "auipc" => ("Add upper immediate to PC", "auipc rd, imm20", Some("rd ← pc + (imm20 << 12)"), None),
        "jal" => ("Jump and link", "jal [rd,] label", Some("rd ← pc + 4; pc ← label (rd defaults to ra)"), None),
        "jalr" => ("Jump and link register", "jalr rd, rs1, imm12", Some("t ← pc + 4; pc ← (rs1 + imm12) & ~1; rd ← t"), None),
        "beq" => ("Branch if equal", "beq rs1, rs2, label", Some("if rs1 == rs2: pc ← label"), None),
        "bne" => ("Branch if not equal", "bne rs1, rs2, label", Some("if rs1 != rs2: pc ← label"), None),
        "blt" => ("Branch if less than (signed)", "blt rs1, rs2, label", Some("if rs1 < rs2 (signed): pc ← label"), None),
        "bge" => ("Branch if greater or equal (signed)", "bge rs1, rs2, label", Some("if rs1 >= rs2 (signed): pc ← label"), None),
        "bltu" => ("Branch if less than (unsigned)", "bltu rs1, rs2, label", Some("if rs1 < rs2 (unsigned): pc ← label"), None),
        "bgeu" => ("Branch if greater or equal (unsigned)", "bgeu rs1, rs2, label", Some("if rs1 >= rs2 (unsigned): pc ← label"), None),
        "lb" | "lh" | "lw" | "ld" => ("Load signed byte/half/word/doubleword", "l{b|h|w|d} rd, imm(rs1)", Some("rd ← SignExtend(Mem[rs1 + imm])"), None),
        "lbu" | "lhu" | "lwu" => ("Load unsigned byte/half/word", "l{b|h|w}u rd, imm(rs1)", Some("rd ← ZeroExtend(Mem[rs1 + imm])"), None),
        "sb" | "sh" | "sw" | "sd" => ("Store byte/half/word/doubleword", "s{b|h|w|d} rs2, imm(rs1)", Some("Mem[rs1 + imm] ← rs2"), None),
        "addi" | "addiw" => ("Add immediate", "addi rd, rs1, imm12", Some("rd ← rs1 + SignExtend(imm12)"), None),
        "slti" | "sltiu" => ("Set less than immediate", "slti[u] rd, rs1, imm12", Some("rd ← (rs1 < imm12) ? 1 : 0"), None),
        "xori" => ("XOR immediate", "xori rd, rs1, imm12", Some("rd ← rs1 ^ imm12"), None),
        "ori" => ("OR immediate", "ori rd, rs1, imm12", Some("rd ← rs1 | imm12"), None),
        "andi" => ("AND immediate", "andi rd, rs1, imm12", Some("rd ← rs1 & imm12"), None),
        "slli" | "slliw" => ("Shift left logical immediate", "slli rd, rs1, shamt", Some("rd ← rs1 << shamt"), None),
        "srli" | "srliw" => ("Shift right logical immediate", "srli rd, rs1, shamt", Some("rd ← rs1 >>> shamt"), None),
        "srai" | "sraiw" => ("Shift right arithmetic immediate", "srai rd, rs1, shamt", Some("rd ← rs1 >> shamt"), None),
        "add" | "addw" => ("Add registers", "add rd, rs1, rs2", Some("rd ← rs1 + rs2"), None),
        "sub" | "subw" => ("Subtract registers", "sub rd, rs1, rs2", Some("rd ← rs1 - rs2"), None),
        "sll" | "sllw" => ("Shift left logical", "sll rd, rs1, rs2", Some("rd ← rs1 << rs2"), None),
        "slt" | "sltu" => ("Set less than (signed/unsigned)", "slt[u] rd, rs1, rs2", Some("rd ← (rs1 < rs2) ? 1 : 0"), None),
        "xor" => ("Bitwise XOR", "xor rd, rs1, rs2", Some("rd ← rs1 ^ rs2"), None),
        "srl" | "srlw" => ("Shift right logical", "srl rd, rs1, rs2", Some("rd ← rs1 >>> rs2"), None),
        "sra" | "sraw" => ("Shift right arithmetic", "sra rd, rs1, rs2", Some("rd ← rs1 >> rs2"), None),
        "or" => ("Bitwise OR", "or rd, rs1, rs2", Some("rd ← rs1 | rs2"), None),
        "and" => ("Bitwise AND", "and rd, rs1, rs2", Some("rd ← rs1 & rs2"), None),
        "mul" | "mulw" => ("Multiply (lower bits)", "mul rd, rs1, rs2", Some("rd ← (rs1 * rs2)[XLEN-1:0]"), None),
        "mulh" | "mulhu" | "mulhsu" => ("Multiply (upper bits)", "mulh* rd, rs1, rs2", Some("rd ← upper XLEN bits of rs1 * rs2"), None),
        "div" | "divu" | "divw" | "divuw" => ("Integer divide", "div[u] rd, rs1, rs2", Some("rd ← rs1 / rs2"), None),
        "rem" | "remu" | "remw" | "remuw" => ("Integer remainder", "rem[u] rd, rs1, rs2", Some("rd ← rs1 % rs2"), None),
        "ecall" => ("Environment call (syscall)", "ecall", Some("Traps to OS/SBI (Linux: syscall # in a7, args a0..a5)"), None),
        "ebreak" => ("Environment breakpoint", "ebreak", Some("Transfers control to debugger"), None),
        "fence" => ("Memory ordering fence", "fence [pred, succ]", Some("Orders prior/subsequent memory and I/O ops"), None),
        "csrrw" | "csrrs" | "csrrc" => ("Atomic CSR read/write/set/clear", "csrr{w|s|c} rd, csr, rs1", Some("Atomically reads CSR into rd and updates CSR"), None),
        // Standard pseudoinstructions
        "nop" => ("No operation (pseudo: `addi x0, x0, 0`)", "nop", Some("Does nothing"), None),
        "li" => ("Load immediate (pseudo)", "li rd, imm", Some("rd ← imm (expands to addi / lui+addi)"), None),
        "la" => ("Load symbol address (pseudo)", "la rd, symbol", Some("rd ← &symbol (PC-relative via auipc)"), None),
        "mv" => ("Copy register (pseudo: `addi rd, rs, 0`)", "mv rd, rs", Some("rd ← rs"), None),
        "not" => ("Bitwise NOT (pseudo: `xori rd, rs, -1`)", "not rd, rs", Some("rd ← ~rs"), None),
        "neg" => ("Negate (pseudo: `sub rd, x0, rs`)", "neg rd, rs", Some("rd ← -rs"), None),
        "seqz" => ("Set if equal to zero (pseudo)", "seqz rd, rs", Some("rd ← (rs == 0) ? 1 : 0"), None),
        "snez" => ("Set if not equal to zero (pseudo)", "snez rd, rs", Some("rd ← (rs != 0) ? 1 : 0"), None),
        "j" => ("Unconditional jump (pseudo: `jal x0, label`)", "j label", Some("pc ← label"), None),
        "jr" => ("Jump register (pseudo: `jalr x0, rs, 0`)", "jr rs", Some("pc ← rs"), None),
        "ret" => ("Return from function (pseudo: `jalr x0, ra, 0`)", "ret", Some("pc ← ra"), None),
        "call" => ("Call far subroutine (pseudo: `auipc+jalr`)", "call symbol", Some("ra ← next_pc; pc ← symbol"), None),
        "tail" => ("Tail call far subroutine (pseudo)", "tail symbol", Some("pc ← symbol (preserves ra)"), None),
        "beqz" => ("Branch if zero (pseudo)", "beqz rs, label", Some("if rs == 0: pc ← label"), None),
        "bnez" => ("Branch if non-zero (pseudo)", "bnez rs, label", Some("if rs != 0: pc ← label"), None),
        "blez" => ("Branch if <= 0 (pseudo)", "blez rs, label", Some("if rs <= 0: pc ← label"), None),
        "bgez" => ("Branch if >= 0 (pseudo)", "bgez rs, label", Some("if rs >= 0: pc ← label"), None),
        "bltz" => ("Branch if < 0 (pseudo)", "bltz rs, label", Some("if rs < 0: pc ← label"), None),
        "bgtz" => ("Branch if > 0 (pseudo)", "bgtz rs, label", Some("if rs > 0: pc ← label"), None),
        "bgt" | "ble" | "bgtu" | "bleu" => ("Branch comparison (pseudo)", "b{gt|le}[u] rs, rt, label", Some("Swaps operands of blt/bge"), None),
        _ => return None,
    };
    Some(OpDoc {
        mnemonic: l,
        summary: e.0.into(),
        params: e.1.into(),
        operation: e.2.map(str::to_string),
        flags: Some("None (RISC-V has no condition flags register)".into()),
        notes: e.3.map(str::to_string),
    })
}

pub fn lookup_loongarch_register(raw: &str) -> Option<RegDoc> {
    let l = raw.trim().trim_start_matches('$').to_ascii_lowercase();
    let (name, role, abi) = match l.as_str() {
        "zero" | "r0" => ("$zero ($r0)", "Hard-wired zero register.", "Constant 0"),
        "ra" | "r1" => ("$ra ($r1)", "Return address written by `bl`.", "Caller-saved"),
        "tp" | "r2" => ("$tp ($r2)", "Thread pointer (TLS).", "Reserved"),
        "sp" | "r3" => ("$sp ($r3)", "Stack pointer (16-byte aligned).", "Callee-saved"),
        "a0" | "v0" | "r4" => ("$a0 ($r4)", "1st argument / return value.", "Caller-saved"),
        "a1" | "v1" | "r5" => ("$a1 ($r5)", "2nd argument / 2nd return value.", "Caller-saved"),
        "a2" | "r6" => ("$a2 ($r6)", "3rd argument.", "Caller-saved"),
        "a3" | "r7" => ("$a3 ($r7)", "4th argument.", "Caller-saved"),
        "a4" | "r8" => ("$a4 ($r8)", "5th argument.", "Caller-saved"),
        "a5" | "r9" => ("$a5 ($r9)", "6th argument.", "Caller-saved"),
        "a6" | "r10" => ("$a6 ($r10)", "7th argument.", "Caller-saved"),
        "a7" | "r11" => ("$a7 ($r11)", "8th argument; Linux LoongArch syscall number.", "Caller-saved"),
        "fp" | "s9" | "r22" => ("$fp ($r22)", "Frame pointer.", "Callee-saved"),
        _ => {
            if let Some(n) = l.strip_prefix('t').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 8) {
                return Some(RegDoc { name: format!("$t{n}"), kind: "Temporary Register".into(), size: "64-bit".into(), role: format!("Temporary register `$t{n}`."), aliases: Some(format!("$r{}", n + 12)), abi: Some("Caller-saved".into()) });
            }
            if let Some(n) = l.strip_prefix('s').and_then(|s| s.parse::<u8>().ok()).filter(|&n| n <= 8) {
                return Some(RegDoc { name: format!("$s{n}"), kind: "Saved Register".into(), size: "64-bit".into(), role: format!("Static saved register `$s{n}`."), aliases: Some(format!("$r{}", n + 23)), abi: Some("Callee-saved".into()) });
            }
            return None;
        }
    };
    Some(RegDoc { name: name.into(), kind: "General-purpose Register".into(), size: "64-bit (LA64) / 32-bit (LA32)".into(), role: role.into(), aliases: None, abi: Some(abi.into()) })
}

pub fn lookup_loongarch_opcode(raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let (sum, params, op) = match l.as_str() {
        "addi.w" | "addi.d" => ("Add 12-bit signed immediate", "addi.{w|d} rd, rj, si12", "rd ← rj + si12"),
        "add.w" | "add.d" => ("Add registers", "add.{w|d} rd, rj, rk", "rd ← rj + rk"),
        "sub.w" | "sub.d" => ("Subtract registers", "sub.{w|d} rd, rj, rk", "rd ← rj - rk"),
        "ld.b" | "ld.h" | "ld.w" | "ld.d" | "ld.bu" | "ld.hu" | "ld.wu" => ("Load from memory", "ld.{b|h|w|d}[u] rd, rj, si12", "rd ← Mem[rj + si12]"),
        "st.b" | "st.h" | "st.w" | "st.d" => ("Store to memory", "st.{b|h|w|d} rd, rj, si12", "Mem[rj + si12] ← rd"),
        "lu12i.w" => ("Load upper 20-bit immediate", "lu12i.w rd, si20", "rd ← SignExtend(si20 << 12)"),
        "pcalau12i" => ("PC-aligned add upper immediate", "pcalau12i rd, si20", "rd ← (pc & ~0xFFF) + (si20 << 12)"),
        "ori" | "andi" | "xori" => ("Bitwise immediate op", "{or|and|xor}i rd, rj, ui12", "rd ← rj op ui12"),
        "b" => ("Unconditional branch", "b label", "pc ← label"),
        "bl" => ("Branch and link (call)", "bl label", "$ra ← pc + 4; pc ← label"),
        "jirl" => ("Jump indirect and link", "jirl rd, rj, offs16", "rd ← pc + 4; pc ← rj + offs16 (`jr $ra` is `jirl $zero, $ra, 0`)"),
        "beq" | "bne" | "blt" | "bge" | "bltu" | "bgeu" => ("Conditional branch", "b{eq|ne|lt|ge}[u] rj, rd, label", "Conditional PC-relative branch"),
        "syscall" => ("System call", "syscall code", "Traps to OS kernel (Linux: syscall # in $a7, args $a0..$a5)"),
        "move" => ("Copy register (pseudo)", "move rd, rj", "rd ← rj"),
        "li.w" | "li.d" => ("Load immediate (pseudo)", "li.{w|d} rd, imm", "rd ← imm"),
        "ret" => ("Return (pseudo: `jirl $zero, $ra, 0`)", "ret", "pc ← $ra"),
        _ => return None,
    };
    Some(OpDoc { mnemonic: l, summary: sum.into(), params: params.into(), operation: Some(op.into()), flags: Some("None".into()), notes: None })
}
