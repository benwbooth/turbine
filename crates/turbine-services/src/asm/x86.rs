//! x86-16 (8086/DOS), x86-32 (IA-32), and x86-64 (AMD64) registers, opcodes,
//! AT&T suffix handling, and common DOS/BIOS/Linux interrupt hints.

use super::{Arch, DetectedArch, OpDoc, RegDoc, Syntax};

pub fn lookup_register(arch: Arch, raw: &str) -> Option<RegDoc> {
    let clean = raw.trim().trim_start_matches('%');
    let l = clean.to_ascii_lowercase();

    // 64-bit / 32-bit / 16-bit / 8-bit general-purpose registers
    let reg = match l.as_str() {
        "rax" => ("rax", "General-purpose (Accumulator)", "64-bit", "Primary accumulator for arithmetic, multiplication/division, and function return values.", Some("eax (32-bit), ax (16-bit), ah/al (8-bit)"), Some("Return value (SysV & Win64); Linux syscall number; caller-saved")),
        "eax" => ("eax", "General-purpose (Accumulator)", "32-bit", "Lower 32 bits of rax. Writing eax zero-extends into rax on x86-64.", Some("rax (64-bit), ax (16-bit), ah/al (8-bit)"), Some("Return value; Linux int 0x80 syscall number; caller-saved")),
        "ax" => ("ax", "General-purpose (Accumulator)", "16-bit", "16-bit accumulator used by arithmetic, I/O (`in`/`out`), string ops, and DOS/BIOS calls.", Some("eax (32-bit), ah (high byte), al (low byte)"), Some("Return value (16-bit); DOS `int 21h` function in `ah`")),
        "ah" => ("ah", "General-purpose (Accumulator high byte)", "8-bit", "Upper 8 bits (bits 8..15) of `ax`.", Some("al (low byte), ax (16-bit)"), Some("DOS `int 21h` / BIOS `int 10h` service number")),
        "al" => ("al", "General-purpose (Accumulator low byte)", "8-bit", "Lower 8 bits (bits 0..7) of `ax`. Used by byte I/O and string instructions.", Some("ah (high byte), ax (16-bit)"), Some("8-bit return value; `stosb`/`lodsb`/`scasb` operand")),

        "rbx" => ("rbx", "General-purpose (Base)", "64-bit", "Base pointer for data addressing and general storage.", Some("ebx (32-bit), bx (16-bit), bh/bl (8-bit)"), Some("Callee-saved (SysV & Win64)")),
        "ebx" => ("ebx", "General-purpose (Base)", "32-bit", "Lower 32 bits of rbx; base address register.", Some("rbx (64-bit), bx (16-bit), bh/bl (8-bit)"), Some("Callee-saved (cdecl/stdcall); Linux int 0x80 arg 1")),
        "bx" => ("bx", "General-purpose (Base)", "16-bit", "16-bit base register; the only GP register usable as a memory base in 8086 (`[bx+si]`).", Some("ebx (32-bit), bh/bl (8-bit)"), Some("Callee-saved in 16-bit C; BIOS page/handle parameter")),
        "bh" => ("bh", "General-purpose (Base high byte)", "8-bit", "Upper 8 bits of `bx`.", Some("bl (low byte), bx (16-bit)"), None),
        "bl" => ("bl", "General-purpose (Base low byte)", "8-bit", "Lower 8 bits of `bx`.", Some("bh (high byte), bx (16-bit)"), None),

        "rcx" => ("rcx", "General-purpose (Counter)", "64-bit", "Loop, shift, and string repetition counter.", Some("ecx (32-bit), cx (16-bit), ch/cl (8-bit)"), Some("SysV: 4th arg; Win64: 1st arg; syscall clobbers rcx; caller-saved")),
        "ecx" => ("ecx", "General-purpose (Counter)", "32-bit", "Loop and `rep` string counter; shift count in `cl`.", Some("rcx (64-bit), cx (16-bit), ch/cl (8-bit)"), Some("Caller-saved; fastcall 1st arg / `this`; Linux int 0x80 arg 2")),
        "cx" => ("cx", "General-purpose (Counter)", "16-bit", "16-bit counter for `loop`, `jcxz`, `rep` string instructions, and shifts (`cl`).", Some("ecx (32-bit), ch/cl (8-bit)"), Some("Caller-saved")),
        "ch" => ("ch", "General-purpose (Counter high byte)", "8-bit", "Upper 8 bits of `cx`.", Some("cl (low byte), cx (16-bit)"), None),
        "cl" => ("cl", "General-purpose (Counter low byte)", "8-bit", "Lower 8 bits of `cx`; variable shift/rotate count register.", Some("ch (high byte), cx (16-bit)"), None),

        "rdx" => ("rdx", "General-purpose (Data)", "64-bit", "Data register; upper 64 bits of 128-bit `mul`/`div`.", Some("edx (32-bit), dx (16-bit), dh/dl (8-bit)"), Some("SysV: 3rd arg / 2nd return; Win64: 2nd arg; caller-saved")),
        "edx" => ("edx", "General-purpose (Data)", "32-bit", "Data register; upper 32 bits of 64-bit `mul`/`div` and `cdq`.", Some("rdx (64-bit), dx (16-bit), dh/dl (8-bit)"), Some("Caller-saved; high half of 64-bit return; Linux int 0x80 arg 3")),
        "dx" => ("dx", "General-purpose (Data / I/O Port)", "16-bit", "Data register; I/O port address for `in`/`out`; upper half of 32-bit `mul`/`div`.", Some("edx (32-bit), dh/dl (8-bit)"), Some("DOS `int 21h` pointer/data parameter")),
        "dh" => ("dh", "General-purpose (Data high byte)", "8-bit", "Upper 8 bits of `dx`.", Some("dl (low byte), dx (16-bit)"), None),
        "dl" => ("dl", "General-purpose (Data low byte)", "8-bit", "Lower 8 bits of `dx`.", Some("dh (high byte), dx (16-bit)"), Some("DOS `int 21h` char parameter; BIOS drive number")),

        "rsi" => ("rsi", "General-purpose (Source Index)", "64-bit", "Source pointer for string operations (`movs`, `lods`, `cmps`).", Some("esi (32-bit), si (16-bit), sil (8-bit)"), Some("SysV: 2nd arg (caller-saved); Win64: callee-saved")),
        "esi" => ("esi", "General-purpose (Source Index)", "32-bit", "32-bit source index for string instructions.", Some("rsi (64-bit), si (16-bit), sil (8-bit)"), Some("Callee-saved (cdecl/stdcall); Linux int 0x80 arg 4")),
        "si" => ("si", "General-purpose (Source Index)", "16-bit", "16-bit source index (`ds:si`) for string ops and indexed addressing.", Some("esi (32-bit), sil (8-bit)"), Some("Callee-saved in 16-bit C")),
        "sil" => ("sil", "General-purpose (Source Index low byte)", "8-bit", "Lower 8 bits of `rsi` (x86-64 only).", Some("si (16-bit), esi (32-bit), rsi (64-bit)"), None),

        "rdi" => ("rdi", "General-purpose (Destination Index)", "64-bit", "Destination pointer for string operations (`movs`, `stos`, `scas`).", Some("edi (32-bit), di (16-bit), dil (8-bit)"), Some("SysV: 1st arg (caller-saved); Win64: callee-saved")),
        "edi" => ("edi", "General-purpose (Destination Index)", "32-bit", "32-bit destination index for string instructions.", Some("rdi (64-bit), di (16-bit), dil (8-bit)"), Some("Callee-saved (cdecl/stdcall); Linux int 0x80 arg 5")),
        "di" => ("di", "General-purpose (Destination Index)", "16-bit", "16-bit destination index (`es:di`) for string ops and indexed addressing.", Some("edi (32-bit), dil (8-bit)"), Some("Callee-saved in 16-bit C")),
        "dil" => ("dil", "General-purpose (Destination Index low byte)", "8-bit", "Lower 8 bits of `rdi` (x86-64 only).", Some("di (16-bit), edi (32-bit), rdi (64-bit)"), None),

        "rbp" => ("rbp", "Base / Frame Pointer", "64-bit", "Stack frame base pointer for accessing local variables and saved frames.", Some("ebp (32-bit), bp (16-bit), bpl (8-bit)"), Some("Callee-saved (SysV & Win64)")),
        "ebp" => ("ebp", "Base / Frame Pointer", "32-bit", "32-bit stack frame base pointer (`ss:ebp`).", Some("rbp (64-bit), bp (16-bit), bpl (8-bit)"), Some("Callee-saved; Linux int 0x80 arg 6")),
        "bp" => ("bp", "Base / Frame Pointer", "16-bit", "16-bit stack frame base pointer (defaults to `ss:` segment).", Some("ebp (32-bit), bpl (8-bit)"), Some("Callee-saved")),
        "bpl" => ("bpl", "Base Pointer low byte", "8-bit", "Lower 8 bits of `rbp` (x86-64 only).", Some("bp (16-bit), ebp (32-bit), rbp (64-bit)"), None),

        "rsp" => ("rsp", "Stack Pointer", "64-bit", "Points to the top of the call stack (grows downward). Must be 16-byte aligned before `call`.", Some("esp (32-bit), sp (16-bit), spl (8-bit)"), Some("Stack pointer (callee-preserved)")),
        "esp" => ("esp", "Stack Pointer", "32-bit", "32-bit top-of-stack pointer (`ss:esp`), modified by `push`/`pop`/`call`/`ret`.", Some("rsp (64-bit), sp (16-bit), spl (8-bit)"), Some("Stack pointer")),
        "sp" => ("sp", "Stack Pointer", "16-bit", "16-bit top-of-stack pointer (`ss:sp`), grows downward.", Some("esp (32-bit), spl (8-bit)"), Some("Stack pointer")),
        "spl" => ("spl", "Stack Pointer low byte", "8-bit", "Lower 8 bits of `rsp` (x86-64 only).", Some("sp (16-bit), esp (32-bit), rsp (64-bit)"), None),

        "rip" => ("rip", "Instruction Pointer", "64-bit", "Address of the next instruction. Usable in RIP-relative addressing (`[rel sym]`).", Some("eip (32-bit), ip (16-bit)"), None),
        "eip" => ("eip", "Instruction Pointer", "32-bit", "32-bit address of the next instruction to execute.", Some("rip (64-bit), ip (16-bit)"), None),
        "ip" => ("ip", "Instruction Pointer", "16-bit", "16-bit offset of the next instruction within `cs:`.", Some("eip (32-bit)"), None),

        // Segment registers
        "cs" => ("cs", "Segment Register (Code)", "16-bit", "Code segment selector/base for instruction fetch (`cs:ip`).", None, Some("Real mode: physical addr = `cs * 16 + ip`")),
        "ds" => ("ds", "Segment Register (Data)", "16-bit", "Default data segment for most memory accesses.", None, Some("Real mode: physical addr = `ds * 16 + offset`")),
        "es" => ("es", "Segment Register (Extra)", "16-bit", "Extra data segment; destination segment for string ops (`es:di`).", None, None),
        "ss" => ("ss", "Segment Register (Stack)", "16-bit", "Stack segment for `sp`/`bp` and `push`/`pop`/`call`/`ret`.", None, None),
        "fs" => ("fs", "Segment Register (FS)", "16-bit", "General extra segment; thread-local storage (TLS) on Linux x86-64 & Win32 TEB.", None, None),
        "gs" => ("gs", "Segment Register (GS)", "16-bit", "General extra segment; TLS on Win64 & macOS; kernel per-CPU data on Linux.", None, None),

        // Flags
        "flags" | "eflags" | "rflags" => (
            match l.as_str() { "rflags" => "rflags", "eflags" => "eflags", _ => "flags" },
            "Flags Register",
            match l.as_str() { "rflags" => "64-bit", "eflags" => "32-bit", _ => "16-bit" },
            "Condition & control flags: CF (carry), PF (parity), AF (adjust), ZF (zero), SF (sign), TF (trap), IF (interrupt), DF (direction), OF (overflow).",
            None,
            None,
        ),

        _ => return lookup_extended_x86_reg(arch, &l),
    };

    Some(RegDoc {
        name: reg.0.to_string(),
        kind: reg.1.to_string(),
        size: reg.2.to_string(),
        role: reg.3.to_string(),
        aliases: reg.4.map(str::to_string),
        abi: reg.5.map(str::to_string),
    })
}

fn lookup_extended_x86_reg(_arch: Arch, l: &str) -> Option<RegDoc> {
    // r8..r15 and their d/w/b sub-registers
    if let Some(rest) = l.strip_prefix('r') {
        let (num_str, suffix) = if let Some(n) = rest.strip_suffix('d') {
            (n, Some('d'))
        } else if let Some(n) = rest.strip_suffix('w') {
            (n, Some('w'))
        } else if let Some(n) = rest.strip_suffix('b') {
            (n, Some('b'))
        } else {
            (rest, None)
        };
        if let Ok(n) = num_str.parse::<u8>() {
            if (8..=15).contains(&n) {
                let (size, desc) = match suffix {
                    None => ("64-bit", format!("Extended x86-64 general-purpose register `r{n}`.")),
                    Some('d') => ("32-bit", format!("Lower 32 bits of `r{n}` (writes zero-extend to 64 bits).")),
                    Some('w') => ("16-bit", format!("Lower 16 bits of `r{n}`.")),
                    Some('b') => ("8-bit", format!("Lower 8 bits of `r{n}`.")),
                    _ => unreachable!(),
                };
                let abi = match n {
                    8 => "SysV: 5th arg; Win64: 3rd arg; caller-saved",
                    9 => "SysV: 6th arg; Win64: 4th arg; caller-saved",
                    10 => "Caller-saved; Linux syscall 4th arg",
                    11 => "Caller-saved; clobbered by `syscall` (saves RFLAGS)",
                    _ => "Callee-saved (SysV & Win64)",
                };
                return Some(RegDoc {
                    name: l.to_string(),
                    kind: "Extended General-purpose".to_string(),
                    size: size.to_string(),
                    role: desc,
                    aliases: Some(format!("r{n} (64), r{n}d (32), r{n}w (16), r{n}b (8)")),
                    abi: Some(abi.to_string()),
                });
            }
        }
    }

    // SIMD: xmm0..xmm31, ymm0..ymm31, zmm0..zmm31, mm0..mm7, st0..st7
    for (prefix, kind, size) in [
        ("xmm", "SSE/AVX Vector Register", "128-bit"),
        ("ymm", "AVX/AVX2 Vector Register", "256-bit"),
        ("zmm", "AVX-512 Vector Register", "512-bit"),
        ("mm", "MMX Register", "64-bit"),
        ("st", "x87 FPU Stack Register", "80-bit"),
        ("cr", "Control Register", "32/64-bit"),
        ("dr", "Debug Register", "32/64-bit"),
    ] {
        if let Some(num) = l.strip_prefix(prefix) {
            if let Ok(n) = num.parse::<u8>() {
                let max = match prefix {
                    "xmm" | "ymm" | "zmm" => 31,
                    "mm" | "st" | "dr" => 7,
                    _ => 8,
                };
                if n <= max {
                    let abi = if prefix == "xmm" && n <= 7 {
                        Some("SysV: FP/SIMD arg & return (xmm0..xmm1); Win64: xmm0..xmm3 args; caller-saved".to_string())
                    } else if prefix == "xmm" {
                        Some("SysV: caller-saved; Win64: xmm6..xmm15 callee-saved".to_string())
                    } else {
                        None
                    };
                    return Some(RegDoc {
                        name: l.to_string(),
                        kind: kind.to_string(),
                        size: size.to_string(),
                        role: format!("{kind} #{n}."),
                        aliases: if matches!(prefix, "xmm" | "ymm" | "zmm") {
                            Some(format!("xmm{n} (128), ymm{n} (256), zmm{n} (512)"))
                        } else {
                            None
                        },
                        abi,
                    });
                }
            }
        }
    }

    None
}

pub fn lookup_opcode(detected: DetectedArch, raw: &str) -> Option<OpDoc> {
    let l = raw.to_ascii_lowercase();
    let is_att = detected.syntax == Syntax::Att;

    if let Some(op) = lookup_x86_op(&l, is_att, None) {
        return Some(op);
    }
    // AT&T size suffixes: b (8-bit), w (16-bit), l (32-bit), q (64-bit).
    if l.len() >= 3 {
        let last = l.as_bytes()[l.len() - 1];
        let base = &l[..l.len() - 1];
        let suffix_note = match last {
            b'b' => Some("Suffix `b`: 8-bit byte operand."),
            b'w' => Some("Suffix `w`: 16-bit word operand."),
            b'l' => Some("Suffix `l`: 32-bit long (doubleword) operand."),
            b'q' => Some("Suffix `q`: 64-bit quadword operand."),
            _ => None,
        };
        if let Some(note) = suffix_note {
            if let Some(mut op) = lookup_x86_op(base, is_att, Some(note)) {
                op.mnemonic = l;
                return Some(op);
            }
        }
    }
    None
}

fn lookup_x86_op(m: &str, att: bool, extra_note: Option<&str>) -> Option<OpDoc> {
    // (summary, intel_params, att_params, operation, flags, notes)
    let entry: (&str, &str, &str, Option<&str>, Option<&str>, Option<&str>) = match m {
        "mov" => ("Copy data", "mov dest, src", "mov src, dest", Some("dest ← src"), Some("None"), None),
        "movzx" | "movzbl" | "movzwl" | "movzbq" | "movzwq" => ("Move with zero-extension", "movzx dest, src", "movz{b|w}{w|l|q} src, dest", Some("dest ← ZeroExtend(src)"), Some("None"), None),
        "movsx" | "movsxd" | "movsbl" | "movswl" | "movsbq" | "movswq" | "movslq" => ("Move with sign-extension", "movsx dest, src", "movs{b|w|l}{w|l|q} src, dest", Some("dest ← SignExtend(src)"), Some("None"), None),
        "lea" => ("Load effective address", "lea dest, [addr]", "lea addr, dest", Some("dest ← &addr (no memory read)"), Some("None"), Some("Frequently used for fast pointer arithmetic and `a + b*scale + disp`.")),
        "xchg" => ("Exchange values", "xchg op1, op2", "xchg op1, op2", Some("op1 ↔ op2"), Some("None"), Some("Implicitly atomic (`lock`) when either operand is memory.")),
        "cmpxchg" => ("Compare and exchange", "cmpxchg dest, src", "cmpxchg src, dest", Some("if acc == dest { ZF=1; dest ← src } else { ZF=0; acc ← dest }"), Some("ZF, CF, PF, AF, SF, OF"), None),
        "bswap" => ("Byte swap (endian reverse)", "bswap reg", "bswap reg", Some("Reverses byte order of 32/64-bit register"), Some("None"), None),
        "cbw" => ("Sign-extend AL into AX", "cbw", "cbtw", Some("ax ← SignExtend(al)"), Some("None"), None),
        "cwde" => ("Sign-extend AX into EAX", "cwde", "cwtl", Some("eax ← SignExtend(ax)"), Some("None"), None),
        "cdqe" => ("Sign-extend EAX into RAX", "cdqe", "cltq", Some("rax ← SignExtend(eax)"), Some("None"), None),
        "cwd" => ("Sign-extend AX into DX:AX", "cwd", "cwtd", Some("dx:ax ← SignExtend(ax)"), Some("None"), Some("Prepares dividend for 16-bit `idiv`.")),
        "cdq" => ("Sign-extend EAX into EDX:EAX", "cdq", "cltd", Some("edx:eax ← SignExtend(eax)"), Some("None"), Some("Prepares dividend for 32-bit `idiv`.")),
        "cqo" => ("Sign-extend RAX into RDX:RAX", "cqo", "cqto", Some("rdx:rax ← SignExtend(rax)"), Some("None"), Some("Prepares dividend for 64-bit `idiv`.")),

        "push" => ("Push value onto stack", "push src", "push src", Some("sp ← sp - size; [sp] ← src"), Some("None"), None),
        "pop" => ("Pop value from stack", "pop dest", "pop dest", Some("dest ← [sp]; sp ← sp + size"), Some("None"), None),
        "pusha" | "pushad" => ("Push all general registers", "pusha / pushad", "pusha / pushal", Some("Pushes ax, cx, dx, bx, sp, bp, si, di (32-bit/16-bit only)"), Some("None"), None),
        "popa" | "popad" => ("Pop all general registers", "popa / popad", "popa / popal", Some("Pops di, si, bp, (skip sp), bx, dx, cx, ax"), Some("None"), None),
        "pushf" | "pushfd" | "pushfq" => ("Push FLAGS onto stack", "pushf / pushfd / pushfq", "pushf / pushfl / pushfq", Some("Pushes FLAGS/EFLAGS/RFLAGS"), Some("None"), None),
        "popf" | "popfd" | "popfq" => ("Pop FLAGS from stack", "popf / popfd / popfq", "popf / popfl / popfq", Some("Loads FLAGS/EFLAGS/RFLAGS from stack"), Some("All flags"), None),
        "enter" => ("Create stack frame", "enter bytes, nesting", "enter bytes, nesting", Some("push bp; bp ← sp; sp ← sp - bytes"), Some("None"), None),
        "leave" => ("Tear down stack frame", "leave", "leave", Some("sp ← bp; pop bp"), Some("None"), None),

        "add" => ("Integer addition", "add dest, src", "add src, dest", Some("dest ← dest + src"), Some("OF, SF, ZF, AF, PF, CF"), None),
        "adc" => ("Add with carry", "adc dest, src", "adc src, dest", Some("dest ← dest + src + CF"), Some("OF, SF, ZF, AF, PF, CF"), None),
        "sub" => ("Integer subtraction", "sub dest, src", "sub src, dest", Some("dest ← dest - src"), Some("OF, SF, ZF, AF, PF, CF"), None),
        "sbb" => ("Subtract with borrow", "sbb dest, src", "sbb src, dest", Some("dest ← dest - (src + CF)"), Some("OF, SF, ZF, AF, PF, CF"), None),
        "inc" => ("Increment by 1", "inc dest", "inc dest", Some("dest ← dest + 1"), Some("OF, SF, ZF, AF, PF (CF unchanged)"), None),
        "dec" => ("Decrement by 1", "dec dest", "dec dest", Some("dest ← dest - 1"), Some("OF, SF, ZF, AF, PF (CF unchanged)"), None),
        "neg" => ("Two's complement negate", "neg dest", "neg dest", Some("dest ← -dest"), Some("CF (0 if 0 else 1), OF, SF, ZF, AF, PF"), None),
        "mul" => ("Unsigned multiply", "mul src", "mul src", Some("dx:ax ← ax * src (or edx:eax, rdx:rax)"), Some("CF, OF set if upper half != 0"), None),
        "imul" => ("Signed multiply", "imul dest [, src1 [, imm]]", "imul [imm,] src, dest", Some("dest ← src1 * src2"), Some("CF, OF set on signed overflow"), None),
        "div" => ("Unsigned divide", "div divisor", "div divisor", Some("ax/eax/rax ← quotient; dx/edx/rdx ← remainder"), Some("Undefined"), Some("Dividend is `dx:ax`, `edx:eax`, or `rdx:rax`. Clear upper reg first.")),
        "idiv" => ("Signed divide", "idiv divisor", "idiv divisor", Some("ax/eax/rax ← quotient; dx/edx/rdx ← remainder"), Some("Undefined"), Some("Sign-extend dividend first with `cwd`/`cdq`/`cqo`.")),
        "cmp" => ("Compare (subtract without storing)", "cmp op1, op2", "cmp op2, op1", Some("flags ← op1 - op2"), Some("OF, SF, ZF, AF, PF, CF"), Some("In AT&T syntax, operand order is reversed (`cmp $5, %eax` tests `eax - 5`).")),
        "test" => ("Bitwise test (AND without storing)", "test op1, op2", "test op2, op1", Some("flags ← op1 & op2"), Some("SF, ZF, PF (OF=0, CF=0)"), Some("`test reg, reg` is the idiom to check if `reg == 0` or negative.")),

        "and" => ("Bitwise AND", "and dest, src", "and src, dest", Some("dest ← dest & src"), Some("SF, ZF, PF (OF=0, CF=0)"), None),
        "or" => ("Bitwise OR", "or dest, src", "or src, dest", Some("dest ← dest | src"), Some("SF, ZF, PF (OF=0, CF=0)"), None),
        "xor" => ("Bitwise XOR", "xor dest, src", "xor src, dest", Some("dest ← dest ^ src"), Some("SF, ZF, PF (OF=0, CF=0)"), Some("`xor reg, reg` is the standard idiom to zero a register.")),
        "not" => ("Bitwise NOT (one's complement)", "not dest", "not dest", Some("dest ← ~dest"), Some("None"), None),
        "shl" | "sal" => ("Shift logical/arithmetic left", "shl dest, count", "shl count, dest", Some("dest ← dest << count"), Some("CF (last bit shifted out), SF, ZF, PF, OF"), None),
        "shr" => ("Shift logical right (unsigned)", "shr dest, count", "shr count, dest", Some("dest ← dest >>> count (zero-fill)"), Some("CF, SF, ZF, PF, OF"), None),
        "sar" => ("Shift arithmetic right (signed)", "sar dest, count", "sar count, dest", Some("dest ← dest >> count (sign-preserving)"), Some("CF, SF, ZF, PF, OF"), None),
        "rol" => ("Rotate left", "rol dest, count", "rol count, dest", Some("Rotates bits left; MSB wraps to LSB and CF"), Some("CF, OF"), None),
        "ror" => ("Rotate right", "ror dest, count", "ror count, dest", Some("Rotates bits right; LSB wraps to MSB and CF"), Some("CF, OF"), None),
        "rcl" => ("Rotate left through carry", "rcl dest, count", "rcl count, dest", Some("Rotates bits left through CF"), Some("CF, OF"), None),
        "rcr" => ("Rotate right through carry", "rcr dest, count", "rcr count, dest", Some("Rotates bits right through CF"), Some("CF, OF"), None),
        "bt" => ("Bit test", "bt base, bit_offset", "bt bit_offset, base", Some("CF ← bit(base, bit_offset)"), Some("CF"), None),
        "bts" => ("Bit test and set", "bts base, bit_offset", "bts bit_offset, base", Some("CF ← bit; bit ← 1"), Some("CF"), None),
        "btr" => ("Bit test and reset", "btr base, bit_offset", "btr bit_offset, base", Some("CF ← bit; bit ← 0"), Some("CF"), None),
        "btc" => ("Bit test and complement", "btc base, bit_offset", "btc bit_offset, base", Some("CF ← bit; bit ← !bit"), Some("CF"), None),
        "bsf" => ("Bit scan forward", "bsf dest, src", "bsf src, dest", Some("dest ← index of lowest set bit"), Some("ZF=1 if src == 0"), None),
        "bsr" => ("Bit scan reverse", "bsr dest, src", "bsr src, dest", Some("dest ← index of highest set bit"), Some("ZF=1 if src == 0"), None),
        "popcnt" => ("Population count", "popcnt dest, src", "popcnt src, dest", Some("dest ← number of 1-bits in src"), Some("ZF=1 if src == 0"), None),

        "jmp" => ("Unconditional jump", "jmp target", "jmp target", Some("ip ← target"), Some("None"), None),
        "call" => ("Call procedure", "call target", "call target", Some("push return_addr; ip ← target"), Some("None"), None),
        "ret" | "retn" => ("Return from procedure", "ret [imm16]", "ret [imm16]", Some("pop ip [; sp ← sp + imm16]"), Some("None"), None),
        "retf" => ("Far return (pops IP and CS)", "retf [imm16]", "lret [imm16]", Some("pop ip; pop cs"), Some("None"), None),
        "iret" | "iretd" | "iretq" => ("Return from interrupt", "iret / iretd / iretq", "iret / iretl / iretq", Some("Pops IP, CS, and FLAGS (and SS:SP in 64-bit/ring switch)"), Some("All flags restored"), None),

        "je" | "jz" => ("Jump if equal / zero", "je target", "je target", Some("if ZF == 1: ip ← target"), Some("Reads ZF"), None),
        "jne" | "jnz" => ("Jump if not equal / not zero", "jne target", "jne target", Some("if ZF == 0: ip ← target"), Some("Reads ZF"), None),
        "jg" | "jnle" => ("Jump if greater (signed)", "jg target", "jg target", Some("if ZF == 0 && SF == OF: ip ← target"), Some("Reads ZF, SF, OF"), None),
        "jge" | "jnl" => ("Jump if greater or equal (signed)", "jge target", "jge target", Some("if SF == OF: ip ← target"), Some("Reads SF, OF"), None),
        "jl" | "jnge" => ("Jump if less (signed)", "jl target", "jl target", Some("if SF != OF: ip ← target"), Some("Reads SF, OF"), None),
        "jle" | "jng" => ("Jump if less or equal (signed)", "jle target", "jle target", Some("if ZF == 1 || SF != OF: ip ← target"), Some("Reads ZF, SF, OF"), None),
        "ja" | "jnbe" => ("Jump if above (unsigned >)", "ja target", "ja target", Some("if CF == 0 && ZF == 0: ip ← target"), Some("Reads CF, ZF"), None),
        "jae" | "jnb" | "jnc" => ("Jump if above or equal (unsigned >= / no carry)", "jae target", "jae target", Some("if CF == 0: ip ← target"), Some("Reads CF"), None),
        "jb" | "jnae" | "jc" => ("Jump if below (unsigned < / carry)", "jb target", "jb target", Some("if CF == 1: ip ← target"), Some("Reads CF"), None),
        "jbe" | "jna" => ("Jump if below or equal (unsigned <=)", "jbe target", "jbe target", Some("if CF == 1 || ZF == 1: ip ← target"), Some("Reads CF, ZF"), None),
        "js" => ("Jump if sign (negative)", "js target", "js target", Some("if SF == 1: ip ← target"), Some("Reads SF"), None),
        "jns" => ("Jump if not sign (non-negative)", "jns target", "jns target", Some("if SF == 0: ip ← target"), Some("Reads SF"), None),
        "jo" => ("Jump if overflow", "jo target", "jo target", Some("if OF == 1: ip ← target"), Some("Reads OF"), None),
        "jno" => ("Jump if not overflow", "jno target", "jno target", Some("if OF == 0: ip ← target"), Some("Reads OF"), None),
        "jp" | "jpe" => ("Jump if parity even", "jp target", "jp target", Some("if PF == 1: ip ← target"), Some("Reads PF"), None),
        "jnp" | "jpo" => ("Jump if parity odd", "jnp target", "jnp target", Some("if PF == 0: ip ← target"), Some("Reads PF"), None),
        "jcxz" | "jecxz" | "jrcxz" => ("Jump if counter register is zero", "jcxz / jecxz / jrcxz target", "jcxz / jecxz / jrcxz target", Some("if cx/ecx/rcx == 0: ip ← target"), Some("None"), None),
        "loop" => ("Decrement CX/ECX/RCX and jump if non-zero", "loop target", "loop target", Some("cx ← cx - 1; if cx != 0: ip ← target"), Some("None"), None),
        "loope" | "loopz" => ("Loop while equal / zero", "loope target", "loope target", Some("cx ← cx - 1; if cx != 0 && ZF == 1: ip ← target"), Some("Reads ZF"), None),
        "loopne" | "loopnz" => ("Loop while not equal / non-zero", "loopne target", "loopne target", Some("cx ← cx - 1; if cx != 0 && ZF == 0: ip ← target"), Some("Reads ZF"), None),

        "movsb" | "movsw" | "movsq" => ("Move string element", "movsb / movsw / movsq", "movsb / movsw / movsq", Some("[es:di] ← [ds:si]; si ±= size; di ±= size"), Some("None"), Some("Use `rep movs*` to copy `cx`/`ecx`/`rcx` elements.")),
        "movsd" => ("Move string dword (0-op) or scalar double (SSE2, 2-op)", "movsd | movsd xmm1, xmm2/m64", "movsl | movsd xmm2/m64, xmm1", Some("[es:di] ← [ds:si] (string) OR xmm1[63:0] ← src (SSE2)"), Some("None"), None),
        "stosb" | "stosw" | "stosd" | "stosq" => ("Store AL/AX/EAX/RAX to string", "stosb / stosw / stosd / stosq", "stosb / stosw / stosl / stosq", Some("[es:di] ← acc; di ±= size"), Some("None"), Some("Use `rep stos*` to memset `cx`/`ecx`/`rcx` elements.")),
        "lodsb" | "lodsw" | "lodsd" | "lodsq" => ("Load string element into AL/AX/EAX/RAX", "lodsb / lodsw / lodsd / lodsq", "lodsb / lodsw / lodsl / lodsq", Some("acc ← [ds:si]; si ±= size"), Some("None"), None),
        "scasb" | "scasw" | "scasd" | "scasq" => ("Scan string (compare with AL/AX/EAX/RAX)", "scasb / scasw / scasd / scasq", "scasb / scasw / scasl / scasq", Some("flags ← acc - [es:di]; di ±= size"), Some("OF, SF, ZF, AF, PF, CF"), None),
        "cmpsb" | "cmpsw" | "cmpsd" | "cmpsq" => ("Compare string elements", "cmpsb / cmpsw / cmpsd / cmpsq", "cmpsb / cmpsw / cmpsl / cmpsq", Some("flags ← [ds:si] - [es:di]; si ±= size; di ±= size"), Some("OF, SF, ZF, AF, PF, CF"), None),
        "rep" => ("Repeat string operation while CX/ECX/RCX != 0", "rep <string_op>", "rep <string_op>", Some("while cx != 0 { op; cx -= 1 }"), Some("None"), None),
        "repe" | "repz" => ("Repeat while equal (ZF=1) and CX != 0", "repe <string_op>", "repe <string_op>", Some("while cx != 0 && ZF == 1 { op; cx -= 1 }"), Some("Reads ZF"), None),
        "repne" | "repnz" => ("Repeat while not equal (ZF=0) and CX != 0", "repne <string_op>", "repne <string_op>", Some("while cx != 0 && ZF == 0 { op; cx -= 1 }"), Some("Reads ZF"), None),

        "clc" => ("Clear carry flag", "clc", "clc", Some("CF ← 0"), Some("CF=0"), None),
        "stc" => ("Set carry flag", "stc", "stc", Some("CF ← 1"), Some("CF=1"), None),
        "cmc" => ("Complement carry flag", "cmc", "cmc", Some("CF ← !CF"), Some("CF"), None),
        "cld" => ("Clear direction flag (string ops increment)", "cld", "cld", Some("DF ← 0"), Some("DF=0"), None),
        "std" => ("Set direction flag (string ops decrement)", "std", "std", Some("DF ← 1"), Some("DF=1"), None),
        "cli" => ("Clear interrupt flag (disable maskable IRQs)", "cli", "cli", Some("IF ← 0"), Some("IF=0"), None),
        "sti" => ("Set interrupt flag (enable maskable IRQs)", "sti", "sti", Some("IF ← 1"), Some("IF=1"), None),

        "int" => ("Software interrupt", "int imm8", "int $imm8", Some("Invokes interrupt vector `imm8` via IVT/IDT"), Some("Modified by handler"), None),
        "syscall" => ("Fast system call (x86-64)", "syscall", "syscall", Some("rcx ← rip; r11 ← rflags; enters kernel"), Some("Clobbers rcx, r11; return in rax"), Some("Linux x86-64: syscall # in `rax`; args in `rdi, rsi, rdx, r10, r8, r9`.")),
        "hlt" => ("Halt CPU until next interrupt", "hlt", "hlt", Some("Halts instruction execution"), Some("None"), None),
        "nop" => ("No operation", "nop", "nop", Some("Does nothing (advances IP)"), Some("None"), None),
        "ud2" => ("Undefined instruction (raises #UD)", "ud2", "ud2", Some("Triggers Invalid Opcode exception"), Some("None"), None),
        "cpuid" => ("CPU identification", "cpuid", "cpuid", Some("eax/ebx/ecx/edx ← CPU feature info for leaf `eax`"), Some("None"), None),
        "rdtsc" => ("Read time-stamp counter", "rdtsc", "rdtsc", Some("edx:eax ← 64-bit cycle counter"), Some("None"), None),
        "in" => ("Read from I/O port", "in al/ax/eax, imm8/dx", "in imm8/%dx, %al/%ax/%eax", Some("acc ← Port[port]"), Some("None"), None),
        "out" => ("Write to I/O port", "out imm8/dx, al/ax/eax", "out %al/%ax/%eax, imm8/%dx", Some("Port[port] ← acc"), Some("None"), None),
        "lock" => ("Atomic bus/cache-line lock prefix", "lock <mem_op>", "lock <mem_op>", Some("Makes following read-modify-write memory instruction atomic"), Some("None"), None),

        // Common SSE/AVX scalar & vector ops
        "movss" => ("Move scalar single-precision float (SSE)", "movss dest, src", "movss src, dest", Some("Copies 32-bit IEEE 754 float"), Some("None"), None),
        "movaps" | "movups" | "movapd" | "movupd" | "movdqa" | "movdqu" => ("Move 128-bit SIMD vector", "mov{a|u}{ps|pd|dq*} dest, src", "mov{a|u}{ps|pd|dq*} src, dest", Some("Copies 128-bit vector (`a` = 16-byte aligned, `u` = unaligned)"), Some("None"), None),
        "addss" | "addsd" | "addps" | "addpd" => ("SIMD floating-point add", "add{ss|sd|ps|pd} dest, src", "add{ss|sd|ps|pd} src, dest", Some("dest ← dest + src"), Some("MXCSR"), None),
        "subss" | "subsd" | "subps" | "subpd" => ("SIMD floating-point subtract", "sub{ss|sd|ps|pd} dest, src", "sub{ss|sd|ps|pd} src, dest", Some("dest ← dest - src"), Some("MXCSR"), None),
        "mulss" | "mulsd" | "mulps" | "mulpd" => ("SIMD floating-point multiply", "mul{ss|sd|ps|pd} dest, src", "mul{ss|sd|ps|pd} src, dest", Some("dest ← dest * src"), Some("MXCSR"), None),
        "divss" | "divsd" | "divps" | "divpd" => ("SIMD floating-point divide", "div{ss|sd|ps|pd} dest, src", "div{ss|sd|ps|pd} src, dest", Some("dest ← dest / src"), Some("MXCSR"), None),
        "ucomiss" | "ucomisd" => ("Unordered scalar float/double compare", "ucomiss/ucomisd op1, op2", "ucomiss/ucomisd op2, op1", Some("Sets ZF, PF, CF from op1 vs op2"), Some("ZF, PF, CF (OF=AF=SF=0)"), None),
        "xorps" | "xorpd" | "pxor" => ("Bitwise XOR of SIMD vectors", "pxor/xorps/xorpd dest, src", "pxor/xorps/xorpd src, dest", Some("dest ← dest ^ src"), Some("None"), Some("`pxor xmm0, xmm0` zeroes an XMM register.")),
        "cvtsi2sd" | "cvtsi2ss" | "cvtsd2si" | "cvttsd2si" => ("Convert between integer and float/double", "cvt* dest, src", "cvt* src, dest", Some("Converts integer ↔ IEEE 754 float/double"), Some("MXCSR"), None),

        _ => {
            // Conditional moves (`cmov*`) and conditional byte sets (`set*`)
            if let Some(cc) = m.strip_prefix("cmov") {
                if let Some(cond) = x86_cc(cc) {
                    return Some(OpDoc {
                        mnemonic: m.to_string(),
                        summary: format!("Conditional move if {cond}"),
                        params: if att { format!("{m} src, dest") } else { format!("{m} dest, src") },
                        operation: Some(format!("if ({cond}): dest ← src")),
                        flags: Some("Reads condition flags; modifies none".to_string()),
                        notes: extra_note.map(str::to_string),
                    });
                }
            }
            if let Some(cc) = m.strip_prefix("set") {
                if let Some(cond) = x86_cc(cc) {
                    return Some(OpDoc {
                        mnemonic: m.to_string(),
                        summary: format!("Set byte to 1 if {cond}, else 0"),
                        params: format!("{m} dest8"),
                        operation: Some(format!("dest8 ← ({cond}) ? 1 : 0")),
                        flags: Some("Reads condition flags; modifies none".to_string()),
                        notes: extra_note.map(str::to_string),
                    });
                }
            }
            return None;
        }
    };

    let notes = match (entry.5, extra_note) {
        (Some(a), Some(b)) => Some(format!("{a}\n\n{b}")),
        (Some(a), None) => Some(a.to_string()),
        (None, Some(b)) => Some(b.to_string()),
        (None, None) => None,
    };

    Some(OpDoc {
        mnemonic: m.to_string(),
        summary: entry.0.to_string(),
        params: if att { entry.2 } else { entry.1 }.to_string(),
        operation: entry.3.map(str::to_string),
        flags: entry.4.map(str::to_string),
        notes,
    })
}

fn x86_cc(cc: &str) -> Option<&'static str> {
    Some(match cc {
        "e" | "z" => "equal / zero (ZF=1)",
        "ne" | "nz" => "not equal / non-zero (ZF=0)",
        "g" | "nle" => "signed greater (ZF=0 && SF=OF)",
        "ge" | "nl" => "signed greater or equal (SF=OF)",
        "l" | "nge" => "signed less (SF!=OF)",
        "le" | "ng" => "signed less or equal (ZF=1 || SF!=OF)",
        "a" | "nbe" => "unsigned above (CF=0 && ZF=0)",
        "ae" | "nb" | "nc" => "unsigned above or equal (CF=0)",
        "b" | "nae" | "c" => "unsigned below / carry (CF=1)",
        "be" | "na" => "unsigned below or equal (CF=1 || ZF=1)",
        "s" => "sign / negative (SF=1)",
        "ns" => "not sign / non-negative (SF=0)",
        "o" => "overflow (OF=1)",
        "no" => "no overflow (OF=0)",
        "p" | "pe" => "parity even (PF=1)",
        "np" | "po" => "parity odd (PF=0)",
        _ => return None,
    })
}

/// Well-known DOS, BIOS, and Linux software interrupt vectors.
pub fn interrupt_hint(operand: &str) -> Option<&'static str> {
    let n = super::parse_asm_number(operand.trim().trim_start_matches('$'))?;
    Some(match n {
        0x03 => "Debugger breakpoint trap (`int3`).",
        0x10 => "BIOS Video Services (mode in `AH`: `00h` set video mode, `0Eh` teletype output, `02h` set cursor).",
        0x13 => "BIOS Disk Services (`AH=02h` read sectors, `03h` write sectors, `42h` LBA extended read).",
        0x15 => "BIOS System Services (`EAX=E820h` memory map, `AH=86h` wait).",
        0x16 => "BIOS Keyboard Services (`AH=00h` wait for key, `01h` check keystroke).",
        0x1A => "BIOS Time/RTC & PCI Services (`AH=00h` read system timer ticks).",
        0x20 => "MS-DOS Terminate Program (legacy `.COM` exit).",
        0x21 => "MS-DOS API (`AH=09h` print `$`-string, `02h` putchar, `3Dh` open, `3Fh` read, `40h` write, `4Ch` exit with code in `AL`).",
        0x33 => "DOS Mouse Driver (`AX=0000h` reset, `0001h` show cursor, `0003h` get position & buttons).",
        0x80 => "Linux i386 System Call (syscall # in `EAX`; args in `EBX, ECX, EDX, ESI, EDI, EBP`).",
        _ => return None,
    })
}
