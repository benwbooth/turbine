//! Assembly source analysis and hover tooltips.
//!
//! Autodetects the target machine architecture and syntax dialect from the
//! file's directives, registers, and instructions, indexes location labels,
//! variables/data declarations, constants/equates, macros, and externs, and
//! formats rich Markdown tooltips for registers, opcodes (with parameters and
//! flags), labels, variables, directives, and numeric literals.

pub mod arm;
pub mod retro;
pub mod riscv;
pub mod x86;

use std::collections::HashMap;
use std::path::Path;

/// Detected target machine architecture (retro 1970s through modern 2020s).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    X86_64,
    X86_32,
    X86_16,
    Arm64,
    Arm32,
    RiscV,
    LoongArch,
    Mips,
    PowerPc,
    Sparc,
    Avr,
    Mos6502,
    Z80,
    I8080,
    M6809,
    M68k,
    Pdp11,
}

impl Arch {
    pub fn name(self) -> &'static str {
        match self {
            Self::X86_64 => "x86-64",
            Self::X86_32 => "x86-32",
            Self::X86_16 => "x86-16",
            Self::Arm64 => "ARM64",
            Self::Arm32 => "ARM32",
            Self::RiscV => "RISC-V",
            Self::LoongArch => "LoongArch",
            Self::Mips => "MIPS",
            Self::PowerPc => "PowerPC",
            Self::Sparc => "SPARC",
            Self::Avr => "AVR",
            Self::Mos6502 => "6502",
            Self::Z80 => "Z80",
            Self::I8080 => "8080/8085",
            Self::M6809 => "6800/6809",
            Self::M68k => "m68k",
            Self::Pdp11 => "PDP-11",
        }
    }

    pub fn is_x86(self) -> bool {
        matches!(self, Self::X86_64 | Self::X86_32 | Self::X86_16)
    }
}

/// Assembly syntax dialect (matters most for x86 operand order and prefixes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Intel,
    Att,
    Generic,
}

/// Autodetected machine type and syntax dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectedArch {
    pub arch: Arch,
    pub syntax: Syntax,
}

impl DetectedArch {
    pub fn label(self) -> String {
        match (self.arch.is_x86(), self.syntax) {
            (true, Syntax::Intel) => format!("{} (Intel)", self.arch.name()),
            (true, Syntax::Att) => format!("{} (AT&T)", self.arch.name()),
            _ => self.arch.name().to_string(),
        }
    }
}

/// Register documentation returned by architecture tables.
#[derive(Debug, Clone)]
pub struct RegDoc {
    pub name: String,
    pub kind: String,
    pub size: String,
    pub role: String,
    pub aliases: Option<String>,
    pub abi: Option<String>,
}

/// Opcode documentation returned by architecture tables.
#[derive(Debug, Clone)]
pub struct OpDoc {
    pub mnemonic: String,
    pub summary: String,
    pub params: String,
    pub operation: Option<String>,
    pub flags: Option<String>,
    pub notes: Option<String>,
}

/// A rendered assembly tooltip and the hovered token's byte range on its line.
#[derive(Debug, Clone)]
pub struct AsmHover {
    pub markdown: String,
    pub detected: DetectedArch,
    /// Byte range `(start, end)` of the hovered token on its line.
    pub byte_range: (usize, usize),
}

/// Whether a file (by syntax language id or path extension) is assembly source.
pub fn is_asm(lang: Option<&str>, path: Option<&Path>) -> bool {
    if let Some(l) = lang {
        if matches!(
            l.to_ascii_lowercase().as_str(),
            "asm" | "nasm" | "gas" | "masm" | "tasm" | "fasm" | "arm" | "arm64" | "aarch64"
                | "riscv" | "mips" | "6502" | "z80" | "m68k" | "assembly"
        ) {
            return true;
        }
    }
    if let Some(ext) = path.and_then(|p| p.extension()).and_then(|e| e.to_str()) {
        if matches!(
            ext.to_ascii_lowercase().as_str(),
            "asm" | "s" | "nasm" | "s65" | "a65" | "6502" | "z80" | "m68k" | "68k"
        ) {
            return true;
        }
    }
    false
}

/// Autodetect target architecture and syntax dialect from the file's text and path.
pub fn detect_arch(source: &str, path: Option<&Path>) -> DetectedArch {
    let mut scores: [i32; 17] = [0; 17];
    let mut att_score: i32 = 0;
    let mut intel_score: i32 = 0;

    let idx = |a: Arch| -> usize {
        match a {
            Arch::X86_64 => 0,
            Arch::X86_32 => 1,
            Arch::X86_16 => 2,
            Arch::Arm64 => 3,
            Arch::Arm32 => 4,
            Arch::RiscV => 5,
            Arch::LoongArch => 6,
            Arch::Mips => 7,
            Arch::PowerPc => 8,
            Arch::Sparc => 9,
            Arch::Avr => 10,
            Arch::Mos6502 => 11,
            Arch::Z80 => 12,
            Arch::I8080 => 13,
            Arch::M6809 => 14,
            Arch::M68k => 15,
            Arch::Pdp11 => 16,
        }
    };
    let all = [
        Arch::X86_64, Arch::X86_32, Arch::X86_16,
        Arch::Arm64, Arch::Arm32, Arch::RiscV, Arch::LoongArch,
        Arch::Mips, Arch::PowerPc, Arch::Sparc, Arch::Avr,
        Arch::Mos6502, Arch::Z80, Arch::I8080, Arch::M6809, Arch::M68k, Arch::Pdp11,
    ];

    // Path extension hints.
    if let Some(ext) = path.and_then(|p| p.extension()).and_then(|e| e.to_str()) {
        match ext.to_ascii_lowercase().as_str() {
            "nasm" => {
                scores[idx(Arch::X86_64)] += 6;
                intel_score += 20;
            }
            "s65" | "a65" | "6502" => scores[idx(Arch::Mos6502)] += 40,
            "z80" => scores[idx(Arch::Z80)] += 40,
            "m68k" | "68k" => scores[idx(Arch::M68k)] += 40,
            "mac" | "pdp" => scores[idx(Arch::Pdp11)] += 25,
            "avr" => scores[idx(Arch::Avr)] += 40,
            _ => {}
        }
    }

    let mut saw_x86_64_reg = false;
    let mut saw_x86_32_reg = false;
    let mut saw_x86_16_reg = false;

    for raw in source.lines().take(2000) {
        let code = strip_comment_loose(raw).trim();
        if code.is_empty() {
            continue;
        }
        let lower = code.to_ascii_lowercase();

        // Explicit directives (strongest signals).
        if lower.contains(".intel_syntax") {
            intel_score += 50;
            scores[idx(Arch::X86_64)] += 4;
        }
        if lower.contains(".att_syntax") {
            att_score += 50;
            scores[idx(Arch::X86_64)] += 4;
        }
        if has_directive(&lower, &["bits 16", "use16", ".code16", ".8086", ".186", ".286"])
            || lower.contains(".model tiny")
            || lower.contains(".model small")
            || lower.contains(".model medium")
            || lower.contains(".model compact")
            || lower.contains(".model large")
            || lower.contains("org 0x100")
            || lower.contains("org 100h")
            || lower.contains("org 0x7c00")
            || lower.contains("org 7c00h")
        {
            scores[idx(Arch::X86_16)] += 50;
            intel_score += 10;
        }
        if has_directive(&lower, &["bits 32", "use32", ".code32", ".386", ".486", ".586", ".686"])
            || lower.contains(".model flat")
        {
            scores[idx(Arch::X86_32)] += 50;
            intel_score += 10;
        }
        if has_directive(&lower, &["bits 64", "use64", ".code64", "default rel"])
            || lower.contains("format elf64")
            || lower.contains("format pe64")
        {
            scores[idx(Arch::X86_64)] += 50;
            intel_score += 10;
        }
        if lower.contains(".arch armv8") || lower.contains(".arch aarch64") || lower.contains("aarch64") {
            scores[idx(Arch::Arm64)] += 50;
        }
        if lower.contains(".arch armv7")
            || lower.contains(".arch armv6")
            || lower.starts_with(".thumb")
            || lower.starts_with(".arm")
            || lower.contains(".syntax unified")
            || lower.starts_with(".eabi_attribute")
        {
            scores[idx(Arch::Arm32)] += 45;
        }
        if lower.starts_with(".option rvc")
            || lower.starts_with(".option norvc")
            || lower.contains("\"rv32")
            || lower.contains("\"rv64")
        {
            scores[idx(Arch::RiscV)] += 50;
        }
        if lower.starts_with(".set noreorder")
            || lower.starts_with(".set reorder")
            || lower.starts_with(".abicalls")
            || lower.starts_with(".ent ")
            || lower.starts_with(".frame ")
        {
            scores[idx(Arch::Mips)] += 45;
        }
        if lower.contains("processor 6502")
            || lower.starts_with(".p02")
            || lower.starts_with(".p816")
            || lower.contains(".cpu 6502")
            || lower.contains(".setcpu \"6502")
        {
            scores[idx(Arch::Mos6502)] += 50;
        }
        if lower.contains("cpu z80") || lower.starts_with(".z80") || lower.contains("device zxspectrum") {
            scores[idx(Arch::Z80)] += 50;
        }
        if lower.contains("mc68000") || lower.contains("machine 68000") || lower.contains("68000") {
            scores[idx(Arch::M68k)] += 35;
        }
        if lower.contains("atmega") || lower.contains(".device at") || lower.contains("m328pdef") {
            scores[idx(Arch::Avr)] += 45;
        }
        if lower.contains("loongarch") {
            scores[idx(Arch::LoongArch)] += 50;
        }

        // Token-level evidence.
        for tok in lower.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '%' | '$' | '.' | '\'')) {
            if tok.is_empty() {
                continue;
            }
            // `%reg` — AT&T x86 OR SPARC (`%g0..%g7`, `%o0..%o7`, `%l0..%l7`, `%i0..%i7`).
            if let Some(r) = tok.strip_prefix('%') {
                if is_x86_64_only_reg(r) {
                    scores[idx(Arch::X86_64)] += 8;
                    att_score += 8;
                    saw_x86_64_reg = true;
                } else if is_x86_32_reg(r) {
                    scores[idx(Arch::X86_32)] += 6;
                    scores[idx(Arch::X86_64)] += 2;
                    att_score += 8;
                    saw_x86_32_reg = true;
                } else if is_x86_16_reg(r) {
                    scores[idx(Arch::X86_16)] += 4;
                    att_score += 6;
                    saw_x86_16_reg = true;
                } else if matches!(
                    r,
                    "g0" | "g1" | "g2" | "g3" | "g4" | "g5" | "g6" | "g7"
                        | "o0" | "o1" | "o2" | "o3" | "o4" | "o5" | "o6" | "o7"
                        | "l0" | "l1" | "l2" | "l3" | "l4" | "l5" | "l6" | "l7"
                        | "i0" | "i1" | "i2" | "i3" | "i4" | "i5" | "i6" | "i7"
                ) {
                    scores[idx(Arch::Sparc)] += 9;
                }
                continue;
            }
            // `$reg` — MIPS or LoongArch
            if let Some(r) = tok.strip_prefix('$') {
                if matches!(r, "v0" | "v1" | "k0" | "k1" | "gp" | "at") {
                    scores[idx(Arch::Mips)] += 10;
                    continue;
                }
                if matches!(r, "a4" | "a5" | "a6" | "a7" | "tp") {
                    scores[idx(Arch::LoongArch)] += 10;
                    continue;
                }
                if matches!(
                    r,
                    "zero" | "a0" | "a1" | "a2" | "a3" | "t0" | "t1" | "t2" | "t3"
                        | "t4" | "t5" | "t6" | "t7" | "t8" | "t9" | "s0" | "s1" | "s2" | "s3" | "s4" | "s5"
                        | "s6" | "s7" | "sp" | "fp" | "ra"
                ) {
                    scores[idx(Arch::Mips)] += 7;
                    scores[idx(Arch::LoongArch)] += 5;
                    continue;
                }
            }

            // x86 registers (Intel syntax).
            if is_x86_64_only_reg(tok) {
                scores[idx(Arch::X86_64)] += 7;
                intel_score += 3;
                saw_x86_64_reg = true;
            } else if is_x86_32_reg(tok) {
                scores[idx(Arch::X86_32)] += 5;
                scores[idx(Arch::X86_64)] += 2;
                intel_score += 2;
                saw_x86_32_reg = true;
            } else if is_x86_16_reg(tok) {
                scores[idx(Arch::X86_16)] += 3;
                intel_score += 1;
                saw_x86_16_reg = true;
            }

            // x86 AT&T suffixed mnemonics.
            if matches!(tok, "movq" | "pushq" | "popq" | "addq" | "subq" | "leaq" | "cmpq" | "xorq" | "retq" | "callq") {
                scores[idx(Arch::X86_64)] += 9;
                att_score += 8;
            } else if matches!(tok, "movl" | "pushl" | "popl" | "addl" | "subl" | "leal" | "cmpl" | "xorl") {
                scores[idx(Arch::X86_32)] += 5;
                scores[idx(Arch::X86_64)] += 3;
                att_score += 6;
            }

            // x86 Intel keywords.
            if matches!(tok, "dword" | "qword" | "ptr" | "resb" | "resw" | "resd" | "resq") {
                intel_score += 5;
                if tok == "qword" || tok == "resq" {
                    scores[idx(Arch::X86_64)] += 4;
                }
            }
            if matches!(tok, "syscall" | "cdqe" | "cqo" | "movsxd") {
                scores[idx(Arch::X86_64)] += 6;
            }

            // ARM64 registers & instructions.
            if is_arm64_reg(tok) {
                scores[idx(Arch::Arm64)] += 6;
            }
            if matches!(tok, "stp" | "ldp" | "adrp" | "cbz" | "cbnz" | "tbz" | "tbnz" | "movz" | "movk" | "csel" | "cset" | "svc") {
                scores[idx(Arch::Arm64)] += 7;
            }

            // ARM32 registers & instructions.
            if matches!(tok, "r0" | "r1" | "r2" | "r3" | "r4" | "r5" | "r6" | "r7" | "cpsr" | "spsr") {
                scores[idx(Arch::Arm32)] += 4;
            }
            if matches!(tok, "stmfd" | "ldmfd" | "stmdb" | "ldmia" | "bx" | "blx" | "rsb" | "swi" | "teq") {
                scores[idx(Arch::Arm32)] += 8;
            }

            // RISC-V registers & instructions.
            if matches!(
                tok,
                "zero" | "ra" | "gp" | "tp" | "t0" | "t1" | "t2" | "t3" | "t4" | "t5" | "t6"
                    | "s0" | "s1" | "s2" | "s3" | "s4" | "s5" | "s6" | "s7" | "s8" | "s9" | "s10" | "s11"
                    | "a0" | "a1" | "a2" | "a3" | "a4" | "a5" | "a6" | "a7"
            ) {
                scores[idx(Arch::RiscV)] += 3;
            }
            if matches!(tok, "addi" | "auipc" | "jalr" | "ecall" | "ebreak" | "slti" | "sltiu" | "slli" | "srli" | "srai" | "beqz" | "bnez" | "mv" | "sd" | "ld") {
                scores[idx(Arch::RiscV)] += 6;
            }

            // LoongArch instructions.
            if matches!(tok, "addi.d" | "addi.w" | "ld.d" | "ld.w" | "st.d" | "st.w" | "lu12i.w" | "pcalau12i" | "jirl") {
                scores[idx(Arch::LoongArch)] += 12;
            }

            // PowerPC instructions.
            if matches!(tok, "lwz" | "stw" | "stwu" | "stdu" | "mflr" | "mtlr" | "mtctr" | "blr" | "bctr" | "cmpwi" | "cmpdi" | "addis" | "lis" | "bdnz" | "mr") {
                scores[idx(Arch::PowerPc)] += 9;
            }

            // SPARC instructions.
            if matches!(tok, "sethi" | "retl" | "restore" | "addcc" | "subcc" | "lduw" | "ta") {
                scores[idx(Arch::Sparc)] += 9;
            }

            // AVR instructions.
            if matches!(tok, "ldi" | "lds" | "sts" | "sbi" | "cbi" | "sbic" | "sbis" | "rjmp" | "rcall" | "brne" | "breq" | "lpm") {
                scores[idx(Arch::Avr)] += 9;
            }
            if matches!(tok, "r16" | "r17" | "r18" | "r19" | "r20" | "r21" | "r22" | "r23" | "r24" | "r25" | "r26" | "r27" | "r28" | "r29" | "r30" | "r31") {
                scores[idx(Arch::Avr)] += 4;
                scores[idx(Arch::PowerPc)] += 3;
            }

            // 6502 instructions.
            if matches!(
                tok,
                "lda" | "ldx" | "ldy" | "sta" | "stx" | "sty" | "pha" | "pla" | "php" | "plp"
                    | "tax" | "tay" | "txa" | "tya" | "tsx" | "txs" | "inx" | "iny" | "dex" | "dey"
                    | "sec" | "clc" | "sei" | "cli" | "sed" | "cld" | "clv" | "cpx" | "cpy"
                    | "bcc" | "bcs" | "bmi" | "bpl" | "bvc" | "bvs" | "rti" | "brk"
            ) {
                scores[idx(Arch::Mos6502)] += 7;
            }

            // 8080/8085 instructions.
            if matches!(tok, "mvi" | "lxi" | "lhld" | "shld" | "dad" | "inx" | "dcx" | "inr" | "dcr" | "pchl" | "sphl" | "xchg" | "xthl" | "ani" | "ori" | "xri" | "cpi" | "adi" | "sui" | "psw") {
                scores[idx(Arch::I8080)] += 9;
            }

            // 6800/6809 instructions.
            if matches!(tok, "ldaa" | "ldab" | "staa" | "stab" | "leax" | "leay" | "leau" | "leas" | "pshs" | "puls" | "pshu" | "pulu" | "tfr" | "abx" | "ldd" | "std" | "ldu" | "stu" | "swi2") {
                scores[idx(Arch::M6809)] += 10;
            }

            // Z80 / Game Boy SM83 registers & instructions.
            if matches!(tok, "hl" | "de" | "bc" | "af" | "af'" | "ix" | "iy") {
                scores[idx(Arch::Z80)] += 6;
            }
            if matches!(tok, "djnz" | "ldir" | "lddr" | "cpir" | "exx" | "jp" | "jr" | "reti" | "retn" | "rst" | "ldh") {
                scores[idx(Arch::Z80)] += 8;
            }

            // m68k registers & instructions.
            if matches!(tok, "d0" | "d1" | "d2" | "d3" | "d4" | "d5" | "d6" | "d7" | "a0" | "a1" | "a2" | "a3" | "a4" | "a5" | "a6" | "a7") {
                if tok.starts_with('d') {
                    scores[idx(Arch::M68k)] += 6;
                } else {
                    scores[idx(Arch::M68k)] += 2;
                }
            }
            if matches!(
                tok,
                "move.b" | "move.w" | "move.l" | "movea.l" | "movea.w" | "movem.l" | "moveq"
                    | "add.b" | "add.w" | "add.l" | "sub.b" | "sub.w" | "sub.l"
                    | "cmp.b" | "cmp.w" | "cmp.l" | "tst.b" | "tst.w" | "tst.l"
                    | "clr.b" | "clr.w" | "clr.l" | "dbra" | "dbf" | "bsr" | "bra" | "rte"
                    | "dc.b" | "dc.w" | "dc.l" | "ds.b" | "ds.w" | "ds.l"
            ) {
                scores[idx(Arch::M68k)] += 9;
            }

            // PDP-11 instructions.
            if matches!(tok, "movb" | "cmpb" | "bic" | "bis" | "sob" | "emt" | "clrb" | "tstb") {
                scores[idx(Arch::Pdp11)] += 10;
            }

            // MIPS instructions.
            if matches!(tok, "addiu" | "addu" | "subu" | "mfhi" | "mflo" | "multu" | "divu" | "sltu" | "sltiu" | "lhu" | "lbu") {
                scores[idx(Arch::Mips)] += 7;
            }
        }

        // DOS interrupts strongly suggest x86-16 (unless 32/64-bit regs dominate).
        if lower.contains("int 21h") || lower.contains("int 0x21") || lower.contains("int 10h") || lower.contains("int 0x10") || lower.contains("int 16h") {
            scores[idx(Arch::X86_16)] += 15;
        }
        if lower.contains("int 0x80") || lower.contains("int 80h") || lower.contains("int $0x80") {
            scores[idx(Arch::X86_32)] += 12;
        }
    }

    // If 64-bit x86 registers were used, x86-64 beats x86-32 and x86-16 even if eax/ax also appear.
    if saw_x86_64_reg {
        scores[idx(Arch::X86_64)] += scores[idx(Arch::X86_32)] / 2 + scores[idx(Arch::X86_16)] / 2;
    } else if saw_x86_32_reg && !saw_x86_16_reg {
        scores[idx(Arch::X86_32)] += 4;
    }

    let mut best = Arch::X86_64;
    let mut best_score = 0;
    for a in all {
        let s = scores[idx(a)];
        if s > best_score {
            best_score = s;
            best = a;
        }
    }

    let syntax = if best.is_x86() {
        if att_score > intel_score {
            Syntax::Att
        } else {
            Syntax::Intel
        }
    } else {
        Syntax::Generic
    };

    DetectedArch { arch: best, syntax }
}

fn has_directive(lower: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| lower == *p || lower.starts_with(&format!("{p} ")) || lower.starts_with(&format!("{p}\t")) || lower.contains(&format!("[{p}]")))
}

fn is_x86_64_only_reg(r: &str) -> bool {
    matches!(
        r,
        "rax" | "rbx" | "rcx" | "rdx" | "rsi" | "rdi" | "rbp" | "rsp" | "rip"
            | "r8" | "r9" | "r10" | "r11" | "r12" | "r13" | "r14" | "r15"
            | "r8d" | "r9d" | "r10d" | "r11d" | "r12d" | "r13d" | "r14d" | "r15d"
            | "r8w" | "r9w" | "r10w" | "r11w" | "r12w" | "r13w" | "r14w" | "r15w"
            | "r8b" | "r9b" | "r10b" | "r11b" | "r12b" | "r13b" | "r14b" | "r15b"
            | "sil" | "dil" | "bpl" | "spl"
    )
}

fn is_x86_32_reg(r: &str) -> bool {
    matches!(r, "eax" | "ebx" | "ecx" | "edx" | "esi" | "edi" | "ebp" | "esp" | "eip")
}

fn is_x86_16_reg(r: &str) -> bool {
    matches!(r, "ax" | "bx" | "cx" | "dx" | "si" | "di" | "bp" | "sp" | "cs" | "ds" | "es" | "ss" | "al" | "ah" | "bl" | "bh" | "cl" | "ch" | "dl" | "dh")
}

fn is_arm64_reg(r: &str) -> bool {
    if matches!(r, "xzr" | "wzr") {
        return true;
    }
    if let Some(n) = r.strip_prefix('x').or_else(|| r.strip_prefix('w')) {
        if let Ok(v) = n.parse::<u8>() {
            return v <= 30;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// File-level symbol indexing (labels, variables, constants, macros, externs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymKind {
    Label,
    Function,
    Variable,
    Constant,
    Macro,
    Extern,
}

impl SymKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Label => "Label",
            Self::Function => "Function",
            Self::Variable => "Variable",
            Self::Constant => "Constant",
            Self::Macro => "Macro",
            Self::Extern => "Extern",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SymInfo {
    pub name: String,
    pub kind: SymKind,
    /// 1-based line number of definition.
    pub line: usize,
    pub section: Option<String>,
    pub visibility: Option<&'static str>,
    pub detail: Option<String>,
    pub doc: Option<String>,
    pub preview: Vec<String>,
    pub refs: usize,
}

#[derive(Debug, Default)]
struct FileIndex {
    /// Keyed by symbol name (exact match preferred, lowercase fallback).
    syms: HashMap<String, SymInfo>,
    lower_map: HashMap<String, String>,
}

impl FileIndex {
    fn get(&self, name: &str) -> Option<&SymInfo> {
        self.syms
            .get(name)
            .or_else(|| self.lower_map.get(&name.to_ascii_lowercase()).and_then(|k| self.syms.get(k)))
    }

    fn insert(&mut self, info: SymInfo) {
        let lower = info.name.to_ascii_lowercase();
        let name = info.name.clone();
        // Don't let a bare `extern`/`global` overwrite a concrete definition.
        if let Some(existing) = self.syms.get(&name) {
            if info.kind == SymKind::Extern && existing.kind != SymKind::Extern {
                return;
            }
        }
        self.lower_map.entry(lower).or_insert_with(|| name.clone());
        self.syms.insert(name, info);
    }
}

const DATA_DIRECTIVES: &[&str] = &[
    "db", "dw", "dd", "dq", "dt", "do", "dy", "dz",
    "resb", "resw", "resd", "resq", "rest",
    ".byte", ".2byte", ".4byte", ".8byte", ".word", ".hword", ".short", ".int", ".long", ".quad",
    ".float", ".double", ".ascii", ".asciz", ".string", ".space", ".skip", ".zero", ".fill",
    "dc.b", "dc.w", "dc.l", "ds.b", "ds.w", "ds.l", "dcb.b", "dcb.w", "dcb.l",
    "fcb", "fdb", "fcc", "rmb", "defb", "defw", "defm", "defs", "byte", "word", "dword", "qword",
];

fn index_file(source: &str, arch: Arch) -> FileIndex {
    let lines: Vec<&str> = source.lines().collect();
    let mut idx = FileIndex::default();
    let mut section: Option<String> = None;
    let mut globals: HashMap<String, &'static str> = HashMap::new();
    let mut func_types: HashMap<String, bool> = HashMap::new();

    // Pass 1: collect section, visibility (.global/.globl/global/extern), and definitions.
    for (li, raw) in lines.iter().enumerate() {
        let (code_part, inline_comment) = split_comment(raw, arch);
        let code = code_part.trim();
        if code.is_empty() {
            continue;
        }
        let lower = code.to_ascii_lowercase();

        // Track current section.
        if let Some(sec) = parse_section_name(code, &lower) {
            section = Some(sec);
            continue;
        }

        // Visibility / type directives.
        if let Some(rest) = strip_word_ci(code, ".global")
            .or_else(|| strip_word_ci(code, ".globl"))
            .or_else(|| strip_word_ci(code, "global"))
            .or_else(|| strip_word_ci(code, "public"))
        {
            for sym in rest.split(',').map(str::trim).filter(|s| is_ident(s)) {
                globals.insert(sym.to_string(), "global");
            }
            continue;
        }
        if let Some(rest) = strip_word_ci(code, ".extern")
            .or_else(|| strip_word_ci(code, "extern"))
            .or_else(|| strip_word_ci(code, "extrn"))
        {
            for sym in rest.split(',').map(|s| s.split(':').next().unwrap_or("").trim()).filter(|s| is_ident(s)) {
                idx.insert(SymInfo {
                    name: sym.to_string(),
                    kind: SymKind::Extern,
                    line: li + 1,
                    section: section.clone(),
                    visibility: Some("extern"),
                    detail: Some("External symbol".to_string()),
                    doc: collect_doc(&lines, li, inline_comment, arch),
                    preview: vec![code.to_string()],
                    refs: 0,
                });
            }
            continue;
        }
        if let Some(rest) = strip_word_ci(code, ".type") {
            let mut parts = rest.split(',').map(str::trim);
            if let (Some(sym), Some(ty)) = (parts.next(), parts.next()) {
                if ty.contains("function") {
                    func_types.insert(sym.to_string(), true);
                }
            }
            continue;
        }

        // Macros: `%macro name args`, `.macro name args`, `name macro args`
        if let Some(rest) = strip_word_ci(code, "%macro").or_else(|| strip_word_ci(code, ".macro")) {
            let mut parts = rest.splitn(2, |c: char| c.is_whitespace() || c == ',');
            if let Some(name) = parts.next().map(str::trim).filter(|s| is_ident(s)) {
                let params = parts.next().map(str::trim).filter(|s| !s.is_empty());
                idx.insert(SymInfo {
                    name: name.to_string(),
                    kind: SymKind::Macro,
                    line: li + 1,
                    section: section.clone(),
                    visibility: None,
                    detail: params.map(|p| format!("params: `{p}`")),
                    doc: collect_doc(&lines, li, inline_comment, arch),
                    preview: preview_lines(&lines, li, 4),
                    refs: 0,
                });
            }
            continue;
        }

        // Preprocessor / NASM defines: `%define NAME val`, `%assign NAME val`, `#define NAME val`
        if let Some(rest) = strip_word_ci(code, "%define")
            .or_else(|| strip_word_ci(code, "%assign"))
            .or_else(|| strip_word_ci(code, "#define"))
        {
            let mut parts = rest.splitn(2, char::is_whitespace);
            if let Some(name) = parts.next().map(str::trim).filter(|s| !s.is_empty()) {
                let clean_name = name.split('(').next().unwrap_or(name);
                if is_ident(clean_name) {
                    let val = parts.next().map(str::trim).unwrap_or("");
                    idx.insert(SymInfo {
                        name: clean_name.to_string(),
                        kind: SymKind::Constant,
                        line: li + 1,
                        section: section.clone(),
                        visibility: None,
                        detail: Some(format_value_detail(val)),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: vec![code.to_string()],
                        refs: 0,
                    });
                }
            }
            continue;
        }

        // GAS equates: `.equ NAME, VAL` / `.set NAME, VAL` / `.equiv NAME, VAL`
        if let Some(rest) = strip_word_ci(code, ".equ")
            .or_else(|| strip_word_ci(code, ".set"))
            .or_else(|| strip_word_ci(code, ".equiv"))
        {
            if let Some((name, val)) = rest.split_once(',') {
                let name = name.trim();
                let val = val.trim();
                if is_ident(name) {
                    idx.insert(SymInfo {
                        name: name.to_string(),
                        kind: SymKind::Constant,
                        line: li + 1,
                        section: section.clone(),
                        visibility: None,
                        detail: Some(format_value_detail(val)),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: vec![code.to_string()],
                        refs: 0,
                    });
                }
            }
            continue;
        }

        // GAS `.comm NAME, SIZE` / `.lcomm NAME, SIZE`
        if let Some(rest) = strip_word_ci(code, ".comm").or_else(|| strip_word_ci(code, ".lcomm")) {
            let mut parts = rest.split(',').map(str::trim);
            if let (Some(name), Some(size)) = (parts.next(), parts.next()) {
                if is_ident(name) {
                    idx.insert(SymInfo {
                        name: name.to_string(),
                        kind: SymKind::Variable,
                        line: li + 1,
                        section: Some(".bss".to_string()),
                        visibility: None,
                        detail: Some(format!("uninitialized buffer ({size} bytes)")),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: vec![code.to_string()],
                        refs: 0,
                    });
                }
            }
            continue;
        }

        // Label definition with colon: `foo:` or `.loop:` (possibly followed by data/instruction).
        if let Some((label_raw, after_colon)) = split_label_def(code) {
            let after = after_colon.trim();
            // Check if this label defines data on the same line or the very next non-empty line.
            let data_line = if is_data_directive_line(after) {
                Some(after)
            } else if after.is_empty() {
                next_code_line(&lines, li + 1, arch).filter(|l| is_data_directive_line(l))
            } else {
                None
            };

            let is_data_sec = section.as_deref().is_some_and(|s| {
                let sl = s.to_ascii_lowercase();
                sl.contains("data") || sl.contains("bss") || sl.contains("rodata") || sl.contains("const")
            });

            let (kind, detail) = if let Some(dl) = data_line {
                (SymKind::Variable, Some(describe_data_decl(dl)))
            } else if is_data_sec {
                (SymKind::Variable, None)
            } else if func_types.contains_key(label_raw) || globals.contains_key(label_raw) {
                (SymKind::Function, None)
            } else {
                (SymKind::Label, None)
            };

            idx.insert(SymInfo {
                name: label_raw.to_string(),
                kind,
                line: li + 1,
                section: section.clone(),
                visibility: globals.get(label_raw).copied(),
                detail,
                doc: collect_doc(&lines, li, inline_comment, arch),
                preview: preview_lines(&lines, li, 4),
                refs: 0,
            });
            continue;
        }

        // Colonless definitions:
        // - `NAME = VALUE`
        // - `NAME equ VALUE`
        // - `NAME db/dw/dd/dq/resb ...`
        // - `NAME proc`
        // - `NAME macro ...`
        if let Some((lhs, rhs)) = code.split_once('=') {
            let name = lhs.trim();
            let val = rhs.trim();
            if is_ident(name) && !val.starts_with('=') {
                idx.insert(SymInfo {
                    name: name.to_string(),
                    kind: SymKind::Constant,
                    line: li + 1,
                    section: section.clone(),
                    visibility: None,
                    detail: Some(format_value_detail(val)),
                    doc: collect_doc(&lines, li, inline_comment, arch),
                    preview: vec![code.to_string()],
                    refs: 0,
                });
                continue;
            }
        }

        let mut tokens = code.splitn(3, char::is_whitespace);
        if let (Some(first), Some(second)) = (tokens.next(), tokens.next()) {
            let rest = tokens.next().unwrap_or("").trim();
            let sec_l = second.to_ascii_lowercase();
            if is_ident(first) {
                if sec_l == "equ" {
                    idx.insert(SymInfo {
                        name: first.to_string(),
                        kind: SymKind::Constant,
                        line: li + 1,
                        section: section.clone(),
                        visibility: None,
                        detail: Some(format_value_detail(rest)),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: vec![code.to_string()],
                        refs: 0,
                    });
                } else if sec_l == "proc" {
                    idx.insert(SymInfo {
                        name: first.to_string(),
                        kind: SymKind::Function,
                        line: li + 1,
                        section: section.clone(),
                        visibility: globals.get(first).copied(),
                        detail: (!rest.is_empty()).then(|| rest.to_string()),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: preview_lines(&lines, li, 4),
                        refs: 0,
                    });
                } else if sec_l == "macro" {
                    idx.insert(SymInfo {
                        name: first.to_string(),
                        kind: SymKind::Macro,
                        line: li + 1,
                        section: section.clone(),
                        visibility: None,
                        detail: (!rest.is_empty()).then(|| format!("params: `{rest}`")),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: preview_lines(&lines, li, 4),
                        refs: 0,
                    });
                } else if DATA_DIRECTIVES.contains(&sec_l.as_str()) {
                    let decl = if rest.is_empty() { second.to_string() } else { format!("{second} {rest}") };
                    idx.insert(SymInfo {
                        name: first.to_string(),
                        kind: SymKind::Variable,
                        line: li + 1,
                        section: section.clone(),
                        visibility: globals.get(first).copied(),
                        detail: Some(describe_data_decl(&decl)),
                        doc: collect_doc(&lines, li, inline_comment, arch),
                        preview: vec![code.to_string()],
                        refs: 0,
                    });
                }
            }
        }
    }

    // Apply `.global`/`.type` that appeared after the label definition.
    for (name, vis) in globals {
        if let Some(sym) = idx.syms.get_mut(&name) {
            sym.visibility = Some(vis);
            if sym.kind == SymKind::Label {
                sym.kind = SymKind::Function;
            }
        }
    }
    for (name, _) in func_types {
        if let Some(sym) = idx.syms.get_mut(&name) {
            if sym.kind == SymKind::Label {
                sym.kind = SymKind::Function;
            }
        }
    }

    // Pass 2: count references to indexed symbols.
    if !idx.syms.is_empty() {
        for (li, raw) in lines.iter().enumerate() {
            let (code, _) = split_comment(raw, arch);
            for tok in code.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '.' | '@' | '$')) {
                if tok.is_empty() {
                    continue;
                }
                if let Some(sym) = idx.syms.get_mut(tok) {
                    if sym.line != li + 1 {
                        sym.refs += 1;
                    }
                }
            }
        }
    }

    idx
}

fn parse_section_name(code: &str, lower: &str) -> Option<String> {
    if let Some(rest) = strip_word_ci(code, "section").or_else(|| strip_word_ci(code, ".section")) {
        return rest.split(|c: char| c.is_whitespace() || c == ',').next().map(|s| s.trim_matches('"').to_string());
    }
    if let Some(rest) = strip_word_ci(code, "segment") {
        return rest.split_whitespace().next().map(str::to_string);
    }
    for s in [".text", ".data", ".bss", ".rodata", ".code", ".data?", ".const"] {
        if lower == s || lower.starts_with(&format!("{s} ")) || lower.starts_with(&format!("{s}\t")) {
            return Some(s.to_string());
        }
    }
    None
}

fn split_label_def(code: &str) -> Option<(&str, &str)> {
    // Label must be at the start of the code (no spaces before `:`).
    let colon = code.find(':')?;
    let name = &code[..colon];
    if !name.is_empty() && !name.contains(char::is_whitespace) && is_ident(name) {
        Some((name, &code[colon + 1..]))
    } else {
        None
    }
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return false };
    if !(first.is_ascii_alphabetic() || matches!(first, '_' | '.' | '@' | '$')) {
        return false;
    }
    // Pure numeric like `.1` or `$10` is not an identifier (except local `.L1`).
    if (first == '$' || first == '@') && chars.clone().all(|c| c.is_ascii_hexdigit()) && s.len() > 1 {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '@' | '$'))
}

fn strip_word_ci<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    if s.len() < kw.len() {
        return None;
    }
    if !s.is_char_boundary(kw.len()) || !s[..kw.len()].eq_ignore_ascii_case(kw) {
        return None;
    }
    let rest = &s[kw.len()..];
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn is_data_directive_line(s: &str) -> bool {
    let first = s.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    DATA_DIRECTIVES.contains(&first.as_str())
}

fn next_code_line<'a>(lines: &[&'a str], start: usize, arch: Arch) -> Option<&'a str> {
    for raw in lines.iter().skip(start).take(3) {
        let (code, _) = split_comment(raw, arch);
        let t = code.trim();
        if !t.is_empty() {
            return Some(t);
        }
    }
    None
}

fn describe_data_decl(decl: &str) -> String {
    let mut parts = decl.splitn(2, char::is_whitespace);
    let dir = parts.next().unwrap_or("");
    let val = parts.next().unwrap_or("").trim();
    let kind = match dir.to_ascii_lowercase().as_str() {
        "db" | ".byte" | "dc.b" | "fcb" | "defb" | "byte" => "byte(s) (8-bit)",
        "dw" | ".word" | ".2byte" | ".hword" | ".short" | "dc.w" | "fdb" | "defw" | "word" => "word(s) (16-bit)",
        "dd" | ".long" | ".4byte" | ".int" | "dc.l" | "dword" => "dword(s) (32-bit)",
        "dq" | ".quad" | ".8byte" | "qword" => "qword(s) (64-bit)",
        "dt" => "tbyte (80-bit)",
        "resb" | ".space" | ".skip" | ".zero" | "ds.b" | "rmb" | "defs" => "reserved bytes",
        "resw" | "ds.w" => "reserved 16-bit words",
        "resd" | "ds.l" => "reserved 32-bit dwords",
        "resq" => "reserved 64-bit qwords",
        ".ascii" | "fcc" | "defm" => "ASCII string",
        ".asciz" | ".string" => "NUL-terminated string",
        ".float" => "32-bit float",
        ".double" => "64-bit double",
        _ => "data",
    };
    if val.is_empty() {
        format!("`{dir}` — {kind}")
    } else {
        let short = if val.len() > 60 { format!("{}…", &val[..57]) } else { val.to_string() };
        format!("`{dir}` ({kind}) = `{short}`")
    }
}

fn format_value_detail(val: &str) -> String {
    if let Some(n) = parse_asm_number(val) {
        format!("`{val}` (dec `{n}`, hex `0x{n:X}`)")
    } else if val.is_empty() {
        "constant".to_string()
    } else {
        format!("`{val}`")
    }
}

fn collect_doc(lines: &[&str], li: usize, inline_comment: Option<&str>, arch: Arch) -> Option<String> {
    let mut above = Vec::new();
    let mut cur = li;
    while cur > 0 && above.len() < 3 {
        cur -= 1;
        let t = lines[cur].trim();
        if let Some(c) = strip_comment_prefix(t, arch) {
            if !c.is_empty() {
                above.push(c.to_string());
                continue;
            }
        }
        break;
    }
    above.reverse();
    if let Some(ic) = inline_comment.map(str::trim).filter(|s| !s.is_empty()) {
        above.push(ic.to_string());
    }
    if above.is_empty() {
        None
    } else {
        Some(above.join(" "))
    }
}

fn preview_lines(lines: &[&str], start: usize, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for l in lines.iter().skip(start).take(max) {
        let trimmed = l.trim_end();
        if !trimmed.is_empty() || !out.is_empty() {
            out.push(trimmed.to_string());
        }
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out
}

fn strip_comment_prefix(t: &str, arch: Arch) -> Option<&str> {
    for pre in [";;", ";", "//", "@"] {
        if pre == "@" && !matches!(arch, Arch::Arm32 | Arch::Arm64) {
            continue;
        }
        if let Some(rest) = t.strip_prefix(pre) {
            return Some(rest.trim());
        }
    }
    if let Some(rest) = t.strip_prefix('#') {
        // `#` starts a comment line in GAS/RISC-V/MIPS/x86 AT&T, not `#define`.
        if !rest.starts_with("define") && !rest.starts_with("include") && !rest.starts_with("if") && !rest.starts_with("endif") {
            return Some(rest.trim());
        }
    }
    None
}

/// Loose comment stripper used during architecture detection (before arch is known).
fn strip_comment_loose(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_str: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_str = Some(b);
            i += 1;
            continue;
        }
        if b == b';' || (b == b'/' && bytes.get(i + 1) == Some(&b'/')) {
            return &line[..i];
        }
        i += 1;
    }
    line
}

/// Split a line into `(code, Option<comment>)`, respecting strings and arch-specific comment chars.
fn split_comment(line: &str, arch: Arch) -> (&str, Option<&str>) {
    let bytes = line.as_bytes();
    let mut in_str: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            // Z80 `af'` shadow register is not a string literal.
            if b == b'\'' && i >= 2 && line[i - 2..i].eq_ignore_ascii_case("af") {
                i += 1;
                continue;
            }
            in_str = Some(b);
            i += 1;
            continue;
        }
        if b == b';' {
            return (&line[..i], Some(line[i + 1..].trim()));
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return (&line[..i], Some(line[i + 2..].trim()));
        }
        if b == b'@' && matches!(arch, Arch::Arm32 | Arch::Arm64) {
            return (&line[..i], Some(line[i + 1..].trim()));
        }
        // `#` is a comment in RISC-V, MIPS, GAS x86, but an immediate prefix in ARM/6502/m68k.
        if b == b'#' && !matches!(arch, Arch::Arm32 | Arch::Arm64 | Arch::Mos6502 | Arch::M68k) {
            let trimmed_start = line[..i].trim().is_empty();
            if !(trimmed_start && (line[i..].starts_with("#define") || line[i..].starts_with("#include") || line[i..].starts_with("#if") || line[i..].starts_with("#endif"))) {
                return (&line[..i], Some(line[i + 1..].trim()));
            }
        }
        i += 1;
    }
    (line, None)
}

// ---------------------------------------------------------------------------
// Hover entry point
// ---------------------------------------------------------------------------

/// Compute a Markdown hover tooltip for the given 0-based `line` and `byte_col`.
pub fn hover(source: &str, line_idx: usize, byte_col: usize, path: Option<&Path>) -> Option<AsmHover> {
    let line = source.lines().nth(line_idx)?;
    if byte_col >= line.len() {
        return None;
    }
    let detected = detect_arch(source, path);
    let (code_part, _) = split_comment(line, detected.arch);
    // Hovering inside a comment: show nothing.
    if byte_col >= code_part.len() {
        return None;
    }

    let (tok, start, end) = token_at(code_part, byte_col, detected.arch)?;
    if tok.is_empty() {
        return None;
    }

    let index = index_file(source, detected.arch);
    let role = classify_position(code_part, start, end, detected.arch);

    let md = match role {
        TokenRole::LabelDef => {
            let name = tok.trim_end_matches(':');
            index.get(name).map(|s| format_symbol(s, detected, path))
        }
        TokenRole::MnemonicOrDirective => {
            // 1. Known directive
            lookup_directive(tok)
                .map(|d| format_directive(tok, d, detected))
                // 2. Macro defined in file
                .or_else(|| {
                    index.get(tok).filter(|s| s.kind == SymKind::Macro).map(|s| format_symbol(s, detected, path))
                })
                // 3. Instruction opcode (with current-line operand context)
                .or_else(|| {
                    lookup_opcode(detected, tok).map(|op| {
                        let operands = extract_operands(code_part, end);
                        format_opcode(&op, detected, &operands, &index)
                    })
                })
                // 4. Symbol fallback (e.g. colonless variable/equate on first token)
                .or_else(|| index.get(tok).map(|s| format_symbol(s, detected, path)))
        }
        TokenRole::Operand => {
            // 1. Register (exact for arch)
            lookup_register(detected.arch, tok)
                .map(|r| format_register(&r, detected))
                // 2. File symbol (label, variable, constant, macro, extern)
                .or_else(|| index.get(tok).map(|s| format_symbol(s, detected, path)))
                // 3. Numeric literal
                .or_else(|| format_number_literal(tok, detected))
                // 4. Size/operand qualifier (byte, word, dword, qword, ptr, rel, offset, ...)
                .or_else(|| lookup_qualifier(tok).map(|q| format_qualifier(tok, q, detected)))
                // 5. Fallback: directive or opcode (e.g. after `rep` or `lock` prefix)
                .or_else(|| lookup_directive(tok).map(|d| format_directive(tok, d, detected)))
                .or_else(|| {
                    lookup_opcode(detected, tok).map(|op| {
                        let operands = extract_operands(code_part, end);
                        format_opcode(&op, detected, &operands, &index)
                    })
                })
        }
    }?;

    Some(AsmHover {
        markdown: md,
        detected,
        byte_range: (start, end),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenRole {
    LabelDef,
    MnemonicOrDirective,
    Operand,
}

fn token_at(code: &str, byte_col: usize, arch: Arch) -> Option<(&str, usize, usize)> {
    let bytes = code.as_bytes();
    if byte_col >= bytes.len() {
        return None;
    }
    let is_tok = |b: u8| -> bool {
        b.is_ascii_alphanumeric()
            || matches!(b, b'_' | b'.' | b'%' | b'$' | b'@' | b'#' | b'\'')
    };
    if !is_tok(bytes[byte_col]) {
        return None;
    }
    let mut start = byte_col;
    while start > 0 && is_tok(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = byte_col;
    while end < bytes.len() && is_tok(bytes[end]) {
        end += 1;
    }
    let mut tok = &code[start..end];
    // Strip trailing `'` unless it's Z80 `af'`.
    if tok.ends_with('\'') && !(arch == Arch::Z80 && tok.eq_ignore_ascii_case("af'")) {
        tok = tok.trim_end_matches('\'');
        end = start + tok.len();
    }
    // Strip leading `'` (char literal) — leave to number/none.
    if tok.starts_with('\'') {
        return None;
    }
    Some((tok, start, end))
}

fn classify_position(code: &str, start: usize, end: usize, _arch: Arch) -> TokenRole {
    let before = code[..start].trim();
    let after = &code[end..];
    // Label definition: `name:` at start of line.
    if before.is_empty() && after.starts_with(':') {
        return TokenRole::LabelDef;
    }
    // First token on the line (no label before it).
    if before.is_empty() {
        // Check for colonless `NAME equ ...`, `NAME = ...`, `NAME db ...`, `NAME proc`, `NAME macro`.
        let next_word = after.trim_start().split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        if after.trim_start().starts_with('=')
            || matches!(next_word.as_str(), "equ" | "proc" | "macro")
            || DATA_DIRECTIVES.contains(&next_word.as_str())
        {
            return TokenRole::LabelDef;
        }
        return TokenRole::MnemonicOrDirective;
    }
    // Right after a label on the same line: `loop: mov eax, 1`
    if let Some(stripped) = before.strip_suffix(':') {
        if !stripped.contains(char::is_whitespace) {
            return TokenRole::MnemonicOrDirective;
        }
    }
    // Right after an x86 instruction prefix (`rep`, `repe`, `repz`, `repne`, `repnz`, `lock`).
    let prev_word = before.split_whitespace().last().unwrap_or("").to_ascii_lowercase();
    if matches!(prev_word.as_str(), "rep" | "repe" | "repz" | "repne" | "repnz" | "lock") {
        return TokenRole::MnemonicOrDirective;
    }
    TokenRole::Operand
}

fn extract_operands(code: &str, mnemonic_end: usize) -> Vec<String> {
    let rest = code[mnemonic_end..].trim();
    if rest.is_empty() {
        return Vec::new();
    }
    let mut ops = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    for ch in rest.chars() {
        if let Some(q) = in_str {
            cur.push(ch);
            if ch == q {
                in_str = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_str = Some(ch);
                cur.push(ch);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                let t = cur.trim();
                if !t.is_empty() {
                    ops.push(t.to_string());
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        ops.push(t.to_string());
    }
    ops
}

// ---------------------------------------------------------------------------
// Dispatch to per-architecture tables
// ---------------------------------------------------------------------------

pub fn lookup_register(arch: Arch, tok: &str) -> Option<RegDoc> {
    match arch {
        Arch::X86_64 | Arch::X86_32 | Arch::X86_16 => x86::lookup_register(arch, tok),
        Arch::Arm64 => arm::lookup_arm64_register(tok),
        Arch::Arm32 => arm::lookup_arm32_register(tok),
        Arch::RiscV => riscv::lookup_register(tok),
        Arch::LoongArch => riscv::lookup_loongarch_register(tok),
        Arch::Mips => retro::lookup_mips_register(tok),
        Arch::PowerPc => retro::lookup_ppc_register(tok),
        Arch::Sparc => retro::lookup_sparc_register(tok),
        Arch::Avr => retro::lookup_avr_register(tok),
        Arch::Mos6502 => retro::lookup_6502_register(tok),
        Arch::Z80 => retro::lookup_z80_register(tok),
        Arch::I8080 => retro::lookup_8080_register(tok),
        Arch::M6809 => retro::lookup_6809_register(tok),
        Arch::M68k => retro::lookup_m68k_register(tok),
        Arch::Pdp11 => retro::lookup_pdp11_register(tok),
    }
}

pub fn lookup_opcode(detected: DetectedArch, tok: &str) -> Option<OpDoc> {
    match detected.arch {
        Arch::X86_64 | Arch::X86_32 | Arch::X86_16 => x86::lookup_opcode(detected, tok),
        Arch::Arm64 => arm::lookup_arm64_opcode(tok),
        Arch::Arm32 => arm::lookup_arm32_opcode(tok),
        Arch::RiscV => riscv::lookup_opcode(tok),
        Arch::LoongArch => riscv::lookup_loongarch_opcode(tok),
        Arch::Mips => retro::lookup_mips_opcode(tok),
        Arch::PowerPc => retro::lookup_ppc_opcode(tok),
        Arch::Sparc => retro::lookup_sparc_opcode(tok),
        Arch::Avr => retro::lookup_avr_opcode(tok),
        Arch::Mos6502 => retro::lookup_6502_opcode(tok),
        Arch::Z80 => retro::lookup_z80_opcode(tok),
        Arch::I8080 => retro::lookup_8080_opcode(tok),
        Arch::M6809 => retro::lookup_6809_opcode(tok),
        Arch::M68k => retro::lookup_m68k_opcode(tok),
        Arch::Pdp11 => retro::lookup_pdp11_opcode(tok),
    }
}

// ---------------------------------------------------------------------------
// Markdown formatters
// ---------------------------------------------------------------------------

fn format_register(r: &RegDoc, detected: DetectedArch) -> String {
    let mut out = format!("### register `{}`  \n*{} · {} · {}*", r.name, detected.label(), r.kind, r.size);
    out.push_str("\n\n---\n\n");
    out.push_str(&r.role);
    if let Some(a) = &r.aliases {
        out.push_str(&format!("\n\n**Aliases:** {a}"));
    }
    if let Some(abi) = &r.abi {
        out.push_str(&format!("\n\n**ABI:** {abi}"));
    }
    out
}

fn format_opcode(op: &OpDoc, detected: DetectedArch, operands: &[String], index: &FileIndex) -> String {
    let mut out = format!("### `{}` — {}  \n*{}*", op.mnemonic, op.summary, detected.label());
    out.push_str(&format!("\n\n```asm\n{}\n```", op.params));
    if let Some(sem) = &op.operation {
        out.push_str(&format!("\n\n**Operation:** `{sem}`"));
    }
    if let Some(flags) = &op.flags {
        out.push_str(&format!("\n\n**Flags:** {flags}"));
    }
    if let Some(notes) = &op.notes {
        out.push_str(&format!("\n\n{notes}"));
    }
    // Special x86 interrupt hint when hovering `int 21h`, `int 10h`, `int 0x80`, etc.
    if detected.arch.is_x86() && op.mnemonic.eq_ignore_ascii_case("int") {
        if let Some(first) = operands.first() {
            if let Some(hint) = x86::interrupt_hint(first) {
                out.push_str(&format!("\n\n**Interrupt `{first}`:** {hint}"));
            }
        }
    }
    // Context-aware breakdown of the current line's operands.
    if !operands.is_empty() {
        let mut items = Vec::new();
        for o in operands.iter().take(4) {
            if let Some(desc) = describe_operand(o, detected.arch, index) {
                items.push(format!("- `{o}` — {desc}"));
            }
        }
        if !items.is_empty() {
            out.push_str("\n\n**Operands here:**\n");
            out.push_str(&items.join("\n"));
        }
    }
    out
}

fn describe_operand(op: &str, arch: Arch, index: &FileIndex) -> Option<String> {
    let clean = op.trim();
    if let Some(r) = lookup_register(arch, clean) {
        return Some(format!("{} ({})", r.kind, r.size));
    }
    if let Some(s) = index.get(clean) {
        let mut desc = format!("{} (line {})", s.kind.label().to_ascii_lowercase(), s.line);
        if let Some(d) = &s.detail {
            desc.push_str(&format!(", {d}"));
        }
        return Some(desc);
    }
    if let Some(n) = parse_asm_number(clean) {
        return Some(format!("immediate `{n}` (`0x{n:X}`)"));
    }
    if clean.starts_with('[') || clean.contains('(') {
        return Some("memory operand".to_string());
    }
    None
}

fn format_symbol(s: &SymInfo, detected: DetectedArch, path: Option<&Path>) -> String {
    let mut meta = vec![detected.label()];
    if let Some(vis) = s.visibility {
        meta.push(vis.to_string());
    }
    if let Some(sec) = &s.section {
        meta.push(sec.clone());
    }
    let loc = match path {
        Some(p) => format!("[line {}](file://{}#L{})", s.line, p.display(), s.line),
        None => format!("line {}", s.line),
    };
    meta.push(loc);
    if s.refs > 0 {
        meta.push(format!("{} ref{}", s.refs, if s.refs == 1 { "" } else { "s" }));
    }

    let mut out = format!("### {} `{}`  \n*{}*", s.kind.label().to_ascii_lowercase(), s.name, meta.join(" · "));
    if let Some(d) = &s.detail {
        out.push_str(&format!("\n\n{d}"));
    }
    if let Some(doc) = &s.doc {
        out.push_str(&format!("\n\n{doc}"));
    }
    if !s.preview.is_empty() {
        out.push_str(&format!("\n\n```asm\n{}\n```", s.preview.join("\n")));
    }
    out
}

fn format_directive(tok: &str, desc: &str, detected: DetectedArch) -> String {
    format!("### directive `{tok}`  \n*{}*\n\n---\n\n{desc}", detected.label())
}

fn format_qualifier(tok: &str, desc: &str, detected: DetectedArch) -> String {
    format!("### qualifier `{tok}`  \n*{}*\n\n---\n\n{desc}", detected.label())
}

fn format_number_literal(tok: &str, detected: DetectedArch) -> Option<String> {
    let n = parse_asm_number(tok)?;
    // Only show tooltip for non-trivial or non-decimal literals (or >= 10), so single digits like `0`/`1` don't spam unless prefixed.
    let prefixed = tok.starts_with("0x") || tok.starts_with("0X") || tok.starts_with('$') || tok.starts_with('#')
        || tok.starts_with("0b") || tok.starts_with("0B") || tok.ends_with('h') || tok.ends_with('H')
        || tok.ends_with('b') || tok.ends_with('B');
    if !prefixed && n < 10 {
        return None;
    }
    let mut out = format!(
        "### literal `{tok}`  \n*{}*\n\n---\n\n- **Dec:** `{n}`\n- **Hex:** `0x{n:X}`\n- **Bin:** `0b{n:b}`",
        detected.label()
    );
    if (0x20..=0x7E).contains(&n) {
        let ch = n as u8 as char;
        out.push_str(&format!("\n- **ASCII:** `'{ch}'`"));
    }
    Some(out)
}

/// Parse common assembly integer formats: `0xFF`, `0FFh`, `$FF`, `#$FF`, `#42`, `0b1010`, `1010b`, `%1010`, decimal.
pub fn parse_asm_number(raw: &str) -> Option<u64> {
    let s = raw.trim().trim_start_matches('#');
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('$') {
        if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            return u64::from_str_radix(hex, 16).ok();
        }
        if let Some(bin) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            return u64::from_str_radix(bin, 2).ok();
        }
        return u64::from_str_radix(rest, 16).ok();
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16).ok();
    }
    if let Some(bin) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")).or_else(|| s.strip_prefix('%')) {
        return u64::from_str_radix(bin, 2).ok();
    }
    if let Some(hex) = s.strip_suffix('h').or_else(|| s.strip_suffix('H')) {
        if hex.starts_with(|c: char| c.is_ascii_digit()) {
            return u64::from_str_radix(hex, 16).ok();
        }
    }
    if let Some(bin) = s.strip_suffix('b').or_else(|| s.strip_suffix('B')) {
        if bin.len() >= 2 && bin.chars().all(|c| c == '0' || c == '1') {
            return u64::from_str_radix(bin, 2).ok();
        }
    }
    if s.chars().all(|c| c.is_ascii_digit()) {
        return s.parse::<u64>().ok();
    }
    None
}

// ---------------------------------------------------------------------------
// Directives & operand qualifiers
// ---------------------------------------------------------------------------

fn lookup_directive(tok: &str) -> Option<&'static str> {
    match tok.to_ascii_lowercase().as_str() {
        ".text" | ".code" => Some("Switch to the executable code section."),
        ".data" => Some("Switch to the initialized read-write data section."),
        ".rodata" | ".const" => Some("Switch to the read-only constant data section."),
        ".bss" | ".data?" => Some("Switch to the zero-initialized (uninitialized) data section."),
        "section" | ".section" | "segment" => Some("Select or declare an output section/segment (e.g. `.text`, `.data`, `.bss`, `.rodata`)."),
        "global" | ".global" | ".globl" | "public" => Some("Export symbol(s) so the linker can resolve them from other object files."),
        "extern" | ".extern" | "extrn" => Some("Declare symbol(s) defined in another object file or library."),
        "org" | ".org" => Some("Set the location counter (origin address) for subsequent code or data."),
        "bits" | "use16" | "use32" | "use64" | ".code16" | ".code32" | ".code64" => Some("Select 16-bit, 32-bit, or 64-bit x86 instruction encoding mode."),
        "default" => Some("Set NASM default addressing mode (e.g. `default rel` for RIP-relative addressing)."),
        ".intel_syntax" => Some("Switch GAS to Intel operand syntax (`dest, src`); `noprefix` omits `%` on registers."),
        ".att_syntax" => Some("Switch GAS to AT&T operand syntax (`src, dest`, `%reg`, `$imm`)."),
        "db" | ".byte" | "dc.b" | "defb" | "fcb" => Some("Emit one or more 8-bit bytes (or ASCII string bytes)."),
        "dw" | ".word" | ".2byte" | ".hword" | ".short" | "dc.w" | "defw" | "fdb" => Some("Emit one or more 16-bit words."),
        "dd" | ".long" | ".4byte" | ".int" | "dc.l" => Some("Emit one or more 32-bit doublewords."),
        "dq" | ".quad" | ".8byte" => Some("Emit one or more 64-bit quadwords."),
        "dt" => Some("Emit 80-bit (10-byte) extended-precision data."),
        "resb" | ".space" | ".skip" | ".zero" | "ds.b" | "rmb" | "defs" => Some("Reserve uninitialized bytes in `.bss` (or emit zero bytes)."),
        "resw" | "ds.w" => Some("Reserve uninitialized 16-bit words."),
        "resd" | "ds.l" => Some("Reserve uninitialized 32-bit doublewords."),
        "resq" => Some("Reserve uninitialized 64-bit quadwords."),
        ".ascii" | "fcc" | "defm" => Some("Emit raw ASCII string bytes without a trailing NUL byte."),
        ".asciz" | ".string" => Some("Emit a NUL-terminated (`0x00`) ASCII string."),
        "equ" | ".equ" | ".set" | ".equiv" => Some("Define an assembly-time constant symbol."),
        "%define" | "%assign" | "#define" => Some("Define a preprocessor macro or constant."),
        "%include" | ".include" | "include" => Some("Include another assembly source or header file."),
        "%macro" | ".macro" | "macro" => Some("Begin a multi-line macro definition."),
        "%endmacro" | ".endm" | "endm" => Some("End a macro definition."),
        "align" | ".align" | ".balign" => Some("Pad the location counter to a byte alignment boundary."),
        ".p2align" => Some("Pad the location counter to a `2^N`-byte alignment boundary."),
        "times" => Some("Repeat the following instruction or data declaration N times."),
        "proc" => Some("Begin a procedure block (MASM/TASM)."),
        "endp" => Some("End a procedure block (MASM/TASM)."),
        ".type" => Some("Set an ELF symbol's type (`@function` or `@object`)."),
        ".size" => Some("Set an ELF symbol's byte size for debugging and linking."),
        ".thumb" => Some("Assemble subsequent ARM instructions in 16/32-bit Thumb mode."),
        ".arm" => Some("Assemble subsequent ARM instructions in 32-bit ARM mode."),
        _ => None,
    }
}

fn lookup_qualifier(tok: &str) -> Option<&'static str> {
    match tok.to_ascii_lowercase().as_str() {
        "byte" => Some("8-bit (1-byte) memory operand size qualifier."),
        "word" => Some("16-bit (2-byte) memory operand size qualifier."),
        "dword" => Some("32-bit (4-byte) memory operand size qualifier."),
        "qword" => Some("64-bit (8-byte) memory operand size qualifier."),
        "oword" | "xmmword" => Some("128-bit (16-byte) SIMD memory operand size qualifier."),
        "ymmword" => Some("256-bit (32-byte) AVX memory operand size qualifier."),
        "zmmword" => Some("512-bit (64-byte) AVX-512 memory operand size qualifier."),
        "ptr" => Some("Memory pointer qualifier (MASM/Intel syntax, e.g. `dword ptr [eax]`)."),
        "rel" => Some("RIP-relative memory addressing (x86-64 NASM, e.g. `[rel label]`)."),
        "abs" => Some("Absolute memory addressing (overrides `default rel`)."),
        "offset" => Some("Address (offset) of a symbol rather than its memory contents (MASM/TASM)."),
        "short" => Some("Short relative jump (-128..+127 bytes, 2-byte encoding)."),
        "near" => Some("Intra-segment jump or call (same code segment `CS`)."),
        "far" => Some("Inter-segment jump or call (loads both `CS` and `IP`/`EIP`)."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_x86_64_intel_and_att() {
        let intel = "section .text\nglobal _start\n_start:\n    mov rax, 60\n    xor rdi, rdi\n    syscall\n";
        let d = detect_arch(intel, Some(Path::new("exit.asm")));
        assert_eq!(d.arch, Arch::X86_64);
        assert_eq!(d.syntax, Syntax::Intel);

        let att = ".text\n.globl main\nmain:\n    pushq %rbp\n    movq %rsp, %rbp\n    movl $42, %eax\n    popq %rbp\n    retq\n";
        let d = detect_arch(att, Some(Path::new("main.s")));
        assert_eq!(d.arch, Arch::X86_64);
        assert_eq!(d.syntax, Syntax::Att);
    }

    #[test]
    fn detects_x86_16_dos() {
        let dos = "org 0x100\nmov ah, 09h\nmov dx, msg\nint 21h\nmov ax, 4C00h\nint 21h\nmsg db 'Hello$', 0\n";
        let d = detect_arch(dos, Some(Path::new("hello.asm")));
        assert_eq!(d.arch, Arch::X86_16);
        assert_eq!(d.syntax, Syntax::Intel);
    }

    #[test]
    fn detects_arm64_and_arm32() {
        let arm64 = ".global _start\n_start:\n    stp x29, x30, [sp, #-16]!\n    mov x0, #0\n    mov x8, #93\n    svc #0\n";
        assert_eq!(detect_arch(arm64, None).arch, Arch::Arm64);

        let arm32 = ".syntax unified\n.arm\nmain:\n    stmfd sp!, {r4, lr}\n    mov r0, #1\n    bx lr\n";
        assert_eq!(detect_arch(arm32, None).arch, Arch::Arm32);
    }

    #[test]
    fn detects_riscv_6502_z80_m68k_mips() {
        let rv = ".text\nmain:\n    addi sp, sp, -16\n    sd ra, 8(sp)\n    li a0, 42\n    ecall\n";
        assert_eq!(detect_arch(rv, None).arch, Arch::RiscV);

        let nes = "reset:\n    sei\n    cld\n    lda #$00\n    sta $2000\n    jsr init\n    rts\n";
        assert_eq!(detect_arch(nes, None).arch, Arch::Mos6502);

        let z80 = "start:\n    ld hl, msg\n    ld bc, 12\n    ldir\n    djnz start\n    ret\n";
        assert_eq!(detect_arch(z80, None).arch, Arch::Z80);

        let m68k = "start:\n    move.l #10, d0\n    lea table, a0\n    dbra d0, start\n    rts\n";
        assert_eq!(detect_arch(m68k, None).arch, Arch::M68k);

        let mips = ".text\nmain:\n    addiu $sp, $sp, -16\n    sw $ra, 12($sp)\n    li $v0, 10\n    syscall\n";
        assert_eq!(detect_arch(mips, None).arch, Arch::Mips);
    }

    #[test]
    fn hover_provides_register_opcode_label_variable_and_literal_info() {
        let src = "\
section .data
; Greeting message
msg db 'Hello', 0
BUFSIZE equ 64

section .text
global _start
; Entry point
_start:
    mov rax, 1
    mov rsi, msg
    mov rdx, BUFSIZE
    jmp done
done:
    syscall
";
        let path = Path::new("/tmp/test.asm");
        // Hover `mov` on line 9 (`    mov rax, 1`)
        let h_op = hover(src, 9, 5, Some(path)).expect("mov opcode hover");
        assert!(h_op.markdown.contains("mov"), "{}", h_op.markdown);
        assert!(h_op.markdown.contains("x86-64 (Intel)"), "{}", h_op.markdown);
        assert!(h_op.markdown.contains("Operands here"), "{}", h_op.markdown);

        // Hover `rax` on line 9
        let h_reg = hover(src, 9, 9, Some(path)).expect("rax reg hover");
        assert!(h_reg.markdown.contains("rax"), "{}", h_reg.markdown);
        assert!(h_reg.markdown.contains("64-bit"), "{}", h_reg.markdown);

        // Hover `msg` on line 10 (`    mov rsi, msg`)
        let h_var = hover(src, 10, 14, Some(path)).expect("msg var hover");
        assert!(h_var.markdown.contains("variable `msg`"), "{}", h_var.markdown);
        assert!(h_var.markdown.contains("Greeting message"), "{}", h_var.markdown);
        assert!(h_var.markdown.contains("#L3"), "{}", h_var.markdown);

        // Hover `BUFSIZE` on line 11
        let h_const = hover(src, 11, 14, Some(path)).expect("BUFSIZE const hover");
        assert!(h_const.markdown.contains("constant `BUFSIZE`"), "{}", h_const.markdown);
        assert!(h_const.markdown.contains("0x40"), "{}", h_const.markdown);

        // Hover `done` on line 12 (`    jmp done`)
        let h_lbl = hover(src, 12, 9, Some(path)).expect("done label hover");
        assert!(h_lbl.markdown.contains("label `done`"), "{}", h_lbl.markdown);
        assert!(h_lbl.markdown.contains("#L14"), "{}", h_lbl.markdown);

        // Hover inside comment on line 1 (`; Greeting message`) -> None
        assert!(hover(src, 1, 4, Some(path)).is_none());
    }

    #[test]
    fn detects_additional_retro_and_modern_archs() {
        let ppc = "start:\n    stwu r1, -16(r1)\n    mflr r0\n    lwz r3, 0(r4)\n    blr\n";
        assert_eq!(detect_arch(ppc, None).arch, Arch::PowerPc);

        let sparc = "main:\n    save %sp, -96, %sp\n    sethi %hi(msg), %o0\n    ret\n    restore\n";
        assert_eq!(detect_arch(sparc, None).arch, Arch::Sparc);

        let avr = "reset:\n    ldi r16, 0xFF\n    out DDRB, r16\n    sbi PORTB, 5\n    rjmp reset\n";
        assert_eq!(detect_arch(avr, None).arch, Arch::Avr);

        let i8080 = "start:\n    lxi h, msg\n    mvi a, 0x41\n    dad b\n    pchl\n";
        assert_eq!(detect_arch(i8080, None).arch, Arch::I8080);

        let m6809 = "start:\n    ldaa #$10\n    leax 4,y\n    pshs a,b,x\n    puls a,b,x\n    rts\n";
        assert_eq!(detect_arch(m6809, None).arch, Arch::M6809);

        let pdp = "start:\n    movb r0, r1\n    bic #017, r2\n    sob r3, start\n    emt 0\n";
        assert_eq!(detect_arch(pdp, None).arch, Arch::Pdp11);

        let loong = "main:\n    addi.d $sp, $sp, -16\n    st.d $ra, $sp, 8\n    pcalau12i $a0, 0\n    jirl $zero, $ra, 0\n";
        assert_eq!(detect_arch(loong, None).arch, Arch::LoongArch);
    }

    #[test]
    fn handles_att_suffixes_dos_interrupts_arm_cond_m68k_sizes_and_literals() {
        let att = "main:\n    movq %rsp, %rbp\n    movl $0x41, %eax\n    retq\n";
        let h_movq = hover(att, 1, 5, None).expect("movq hover");
        assert!(h_movq.markdown.contains("x86-64 (AT&T)"), "{}", h_movq.markdown);
        assert!(h_movq.markdown.contains("64-bit quadword"), "{}", h_movq.markdown);
        let h_lit = hover(att, 2, 11, None).expect("$0x41 literal hover");
        assert!(h_lit.markdown.contains("65") && h_lit.markdown.contains("'A'"), "{}", h_lit.markdown);

        let dos = "org 0x100\n    mov ah, 09h\n    int 21h\n";
        let h_int = hover(dos, 2, 5, None).expect("int 21h hover");
        assert!(h_int.markdown.contains("MS-DOS API"), "{}", h_int.markdown);

        let arm32 = ".syntax unified\n.arm\n    addseq r0, r1, r2\n";
        let h_arm = hover(arm32, 2, 5, None).expect("addseq hover");
        assert!(h_arm.markdown.contains("equal (Z=1)") && h_arm.markdown.contains("Suffix `s`"), "{}", h_arm.markdown);

        let m68k = "    move.l d0, a0\n";
        let h_68k = hover(m68k, 0, 5, None).expect("move.l hover");
        assert!(h_68k.markdown.contains("32-bit longword"), "{}", h_68k.markdown);
    }
}
