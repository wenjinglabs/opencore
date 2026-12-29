// SPDX-License-Identifier: Apache-2.0
use super::*;

const PC: u64 = 0x400000;
const DATA: u64 = PC + 0x1000;
const TEXT_HEADER: usize = 64;
const DATA_HEADER: usize = TEXT_HEADER + 56;

// One executable segment and an initially zero-filled data segment.
// No cross-compiler or program fixtures are needed for cargo test.
fn image(isa: Isa, code: &[u8]) -> Vec<u8> {
    let mut f = vec![0; 4096];
    f[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    f[16] = 2;
    f[18] = if isa == Isa::X64 { 62 } else { 183 };
    f[20] = 1;
    f[24..32].copy_from_slice(&PC.to_le_bytes());
    f[32] = TEXT_HEADER as u8;
    f[52] = 64;
    f[54] = 56;
    f[56] = 2;
    for (offset, flags, address, size) in [
        (TEXT_HEADER, 5, PC, code.len() as u64),
        (DATA_HEADER, 6, DATA, 4096),
    ] {
        let p = &mut f[offset..offset + 56];
        p[0] = 1;
        p[4] = flags;
        p[8..16].copy_from_slice(&4096u64.to_le_bytes());
        p[16..24].copy_from_slice(&address.to_le_bytes());
        if flags == 5 {
            p[32..40].copy_from_slice(&size.to_le_bytes());
        }
        p[40..48].copy_from_slice(&size.to_le_bytes());
        p[48..56].copy_from_slice(&4096u64.to_le_bytes());
    }
    f.extend_from_slice(code);
    f
}

fn load_bytes(bytes: &[u8], args: &[OsString]) -> Result<(Isa, Cpu, Memory), String> {
    elf::load(io::Cursor::new(bytes), args)
}

fn status(isa: Isa, code: &[u8], budget: u64) -> Result<u8, String> {
    let mut io = Io {
        input: &mut io::empty(),
        output: &mut io::sink(),
        error: &mut io::sink(),
    };
    run_image(
        load_bytes(&image(isa, code), &["sample".into()])?,
        &mut io,
        budget,
        false,
        jit::Mode::Off,
    )
}

#[test]
fn enters_at_elf_entry_and_propagates_status() {
    // mov eax,60 / mov edi,298 / syscall and mov x0,42 / mov x8,93 / svc 0.
    let x64 = [0xb8, 60, 0, 0, 0, 0xbf, 42, 1, 0, 0, 0x0f, 5];
    let arm64 = [0x40, 5, 0x80, 0xd2, 0xa8, 0x0b, 0x80, 0xd2, 1, 0, 0, 0xd4];
    for (isa, code) in [(Isa::X64, x64), (Isa::Arm64, arm64)] {
        assert_eq!(status(isa, &code, 3), Ok(42));
        assert!(status(isa, &code, 2).unwrap_err().contains("limit 2"));
    }
}

#[test]
fn bounded_loops_and_precise_faults() {
    for (isa, code) in [
        (Isa::X64, &[0xeb, 0xfe][..]),
        (Isa::Arm64, &[0, 0, 0, 0x14][..]),
    ] {
        let err = status(isa, code, 123).unwrap_err();
        assert!(err.contains("limit 123 reached at 0x400000"));
    }
    let syscall = [0xb8, 0xff, 0, 0, 0, 0x0f, 5];
    let err = status(Isa::X64, &syscall, 10).unwrap_err();
    assert!(err.contains("at 0x400005") && err.contains("syscall 255"));
    // A failed speculative decode must not mask an earlier load fault.
    let err = status(Isa::X64, &[0x48, 0x8b, 0x00, 0x0f], 10).unwrap_err();
    assert!(err.contains("at 0x400000") && err.contains("access at 0x0"));
    assert!(status(Isa::X64, &[0x90, 0x0f], 5)
        .unwrap_err()
        .contains("at 0x400001"));
}

#[test]
fn process_stack_layout_and_argument_limits() {
    let args = ["test".into(), "".into(), "你好".into()];
    for (isa, slot) in [(Isa::X64, 4), (Isa::Arm64, 31)] {
        let f = image(isa, &[0; 4]);
        let (_, cpu, mem) = load_bytes(&f, &args).unwrap();
        let sp = cpu.regs[slot];
        let word = |i: u64| mem.load(sp + i * 8, 8).unwrap();
        assert_eq!(sp % 16, 0);
        assert_eq!(word(0), 3);
        for (i, arg) in args.iter().enumerate() {
            let ptr = word(i as u64 + 1);
            assert_eq!(mem.read(ptr, arg.len()).unwrap(), arg.as_encoded_bytes());
            assert_eq!(mem.load(ptr + arg.len() as u64, 1).unwrap(), 0);
        }
        assert_eq!(
            (4..12).map(word).collect::<Vec<_>>(),
            [0, 0, 6, 4096, 9, PC, 0, 0]
        );
        assert!(mem.fetch(sp, 1).is_err());
        assert!(load_bytes(&f, &["bad\0arg".into()]).is_err());
        assert!(load_bytes(&f, &vec![OsString::new(); 4097]).is_err());
        assert!(load_bytes(&f, &[OsString::from("x".repeat(1 << 19))]).is_err());
    }
}

#[test]
fn enforces_permissions_and_region_bounds() {
    let (_, _, mut mem) = load_bytes(&image(Isa::X64, &[0x90]), &[]).unwrap();
    assert_eq!(mem.mapped, (1 << 20) + 4096 + 1);
    assert_eq!(mem.fetch(PC, 15).unwrap(), [0x90]);
    assert!(mem.store(PC, 1, 42).is_err());
    assert!(mem.fetch(DATA, 1).is_err());
    assert_eq!(mem.load(DATA, 8).unwrap(), 0);
    mem.store(DATA + 4094, 2, 0x1234).unwrap();
    assert_eq!(mem.read(DATA + 4094, 2).unwrap(), [0x34, 0x12]);
    assert!(mem.store(DATA + 4095, 2, 0).is_err());
    assert!(mem.read(u64::MAX, 8).is_err());
    assert!(mem.read(DATA, usize::MAX).is_err());
}

#[test]
fn rejects_invalid_images_before_execution() {
    let valid = image(Isa::Arm64, &[0; 4]);
    for end in [0, 63, 64, DATA_HEADER + 55, 4095, 4099] {
        assert!(load_bytes(&valid[..end], &[]).is_err());
    }
    for (offset, byte) in [
        (4, 1),
        (5, 2),
        (16, 3),
        (18, 0),
        (24, 1),
        (26, 0),
        (32, 0),
        (54, 48),
        (56, 65),
        (TEXT_HEADER + 4, 7),
        (TEXT_HEADER + 4, 4),
        (TEXT_HEADER + 32, 5),
        (TEXT_HEADER + 48, 3),
        (DATA_HEADER, 2),
        (DATA_HEADER, 3),
        (DATA_HEADER, 7),
        (DATA_HEADER + 17, 0), // overlap with text
        (DATA_HEADER + 43, 5), // 80 MiB
    ] {
        let mut bad = valid.clone();
        bad[offset] = byte;
        assert!(
            load_bytes(&bad, &[]).is_err(),
            "offset {offset}, byte {byte}"
        );
    }
    let mut bad = valid;
    bad[DATA_HEADER..DATA_HEADER + 4].copy_from_slice(&0x6474_e551u32.to_le_bytes());
    bad[DATA_HEADER + 4] = 7;
    assert!(load_bytes(&bad, &[]).is_err());
}

#[test]
fn binary_io_short_transfers_and_errno() {
    let mut mem = Memory::for_test(DATA, 65536);
    let mut output = vec![];
    let mut error = vec![];
    let mut streams = Io {
        input: &mut &b"abc\0"[..],
        output: &mut output,
        error: &mut error,
    };
    let mut cpu = Cpu::default();
    let mut call = |nr, fd, buf, len| {
        cpu.regs[8] = nr;
        cpu.regs[..3].copy_from_slice(&[fd, buf, len]);
        assert_eq!(streams.syscall(Isa::Arm64, &mut cpu, &mut mem), Ok(None));
        cpu.regs[0] as i64
    };
    assert_eq!(call(63, 0, DATA, u64::MAX), 4);
    assert_eq!(call(64, 1, DATA, 4), 4);
    assert_eq!(call(64, 2, DATA + 1, 2), 2);
    assert_eq!(call(64, 3, DATA, 1), -9);
    assert_eq!(call(63, 1, DATA, 1), -9);
    assert_eq!(call(63, 0, 0, 1), -14);
    assert_eq!(call(64, 1, u64::MAX, 1), -14);
    assert_eq!(call(64, 1, u64::MAX, 0), 0);
    assert_eq!(output, b"abc\0");
    assert_eq!(error, b"bc");
}

#[test]
fn loads_only_headers_and_file_backed_segments() {
    struct Source {
        inner: io::Cursor<Vec<u8>>,
        bytes_read: usize,
    }
    impl io::Seek for Source {
        fn seek(&mut self, pos: io::SeekFrom) -> io::Result<u64> {
            self.inner.seek(pos)
        }
    }
    impl Read for Source {
        fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
            let n = self.inner.read(dest)?;
            self.bytes_read += n;
            Ok(n)
        }
    }

    let mut f = image(Isa::X64, &[0x90]);
    f[DATA_HEADER + 8..DATA_HEADER + 16].copy_from_slice(&8192u64.to_le_bytes());
    f[DATA_HEADER + 32] = 3;
    f.resize(8192, 0);
    f.extend_from_slice(b"abc");
    f.resize(1 << 20, 0xff);
    let mut source = Source {
        inner: io::Cursor::new(f),
        bytes_read: 0,
    };
    let (_, _, mut mem) = elf::load(&mut source, &[]).unwrap();
    assert_eq!(source.bytes_read, 64 + 2 * 56 + 1 + 3);
    assert_eq!(mem.read(DATA, 4).unwrap(), b"abc\0");
    assert_eq!(mem.read(PC, 1).unwrap(), &[0x90]);
    assert!(mem.store(PC, 1, 0).is_err()); // a cached read cannot grant writes
    assert_eq!(mem.load(DATA + 4095, 1).unwrap(), 0);
    assert!(mem.load(DATA + 4095, 2).is_err());
    assert!(mem.fetch(DATA, 1).is_err());
    assert!(mem.read(u64::MAX, 1).is_err());
}

#[test]
fn partial_blocks_report_the_faulting_pc_and_exact_count() {
    // NOP, load through a null pointer, NOP, syscall. The final two
    // instructions are decoded but must never execute or consume budget.
    let x64 = [0x90, 0x48, 0x8b, 0x00, 0x90, 0x0f, 0x05];
    let arm64 = [0xd503201fu32, 0xf9400002, 0xd503201f, 0xd4000001]
        .map(u32::to_le_bytes)
        .concat();
    for (isa, code, address) in [
        (Isa::X64, &x64[..], "0x400001"),
        (Isa::Arm64, &arm64[..], "0x400004"),
    ] {
        for (budget, done, reason) in [(1, 1, "instruction limit"), (4, 2, "access at 0x0")] {
            let mut stderr = vec![];
            let mut streams = Io {
                input: &mut io::empty(),
                output: &mut io::sink(),
                error: &mut stderr,
            };
            let state = load_bytes(&image(isa, code), &[]).unwrap();
            let err = run_image(state, &mut streams, budget, true, jit::Mode::Off).unwrap_err();
            assert!(err.contains(reason) && err.contains(address), "{err}");
            let line = String::from_utf8(stderr).unwrap();
            assert!(line.contains(&format!(" instructions={done} ")), "{line}");
            assert!(line.contains(" syscalls=0 "));
        }
    }
}

fn loop_run(isa: Isa, code: &[u8], limit: u64, mode: jit::Mode) -> (Result<u8, String>, Stats) {
    let (_, cpu, mut mem) = load_bytes(&image(isa, code), &["test".into()]).unwrap();
    let mut streams = Io {
        input: &mut io::empty(),
        output: &mut io::sink(),
        error: &mut io::sink(),
    };
    let mut stats = Stats {
        mode,
        ..Stats::default()
    };
    let result = match isa {
        Isa::X64 => execute::<x64::Inst>(cpu, &mut mem, &mut streams, limit, &mut stats),
        Isa::Arm64 => execute::<arm64::Inst>(cpu, &mut mem, &mut streams, limit, &mut stats),
    };
    (result, stats)
}

fn compare_modes(isa: Isa, code: &[u8], limit: u64) -> (Result<u8, String>, Stats) {
    let (expected, baseline) = loop_run(isa, code, limit, jit::Mode::Off);
    let (result, stats) = loop_run(isa, code, limit, jit::Mode::Jit);
    assert_eq!(result, expected);
    assert_eq!(
        (stats.steps, stats.hits, stats.misses, stats.syscalls),
        (
            baseline.steps,
            baseline.hits,
            baseline.misses,
            baseline.syscalls
        )
    );
    (result, stats)
}

#[test]
fn counted_loops_keep_flags_and_exact_budget() {
    // CMP sets carry, DEC must preserve it through the entire loop. SETB
    // observes it after the loop. This also exercises a loop without input.
    let x64 = [
        0xb9, 200, 0, 0, 0, 0x83, 0xf8, 1, 0x48, 0xff, 0xc9, 0x75, 0xfb, 0x40, 0x0f, 0x92, 0xc7,
        0xb8, 60, 0, 0, 0, 0x0f, 5,
    ];
    // Sum 200..1. SUBS and B.NE form the countdown.
    let arm64 = [
        0xd2801903u32,
        0x8b030000,
        0xf1000463,
        0x54ffffc1,
        0xd2800ba8,
        0xd4000001,
    ]
    .map(u32::to_le_bytes)
    .concat();
    for (isa, code, exit) in [
        (Isa::X64, &x64[..], 1),
        (Isa::Arm64, &arm64[..], 20100u16 as u8),
    ] {
        let (result, stats) = compare_modes(isa, code, 1_000);
        assert_eq!(result, Ok(exit));
        // Environments without executable mappings fall back safely.
        assert_eq!(stats.jit_loops + stats.declined, 1);
        if stats.jit_loops != 0 {
            assert!(stats.native_steps > 300);
        }
        for budget in [
            1,
            31,
            32,
            33,
            34,
            35,
            48,
            49,
            115,
            116,
            117,
            stats.steps - 1,
            stats.steps,
        ] {
            let _ = compare_modes(isa, code, budget);
        }
    }
}

#[test]
fn invalid_bulk_range_still_faults_on_the_first_bad_byte() {
    // Start 100 bytes before the end of DATA with a 200-byte countdown.
    let mut code = vec![0xbe];
    code.extend(((DATA + 4096 - 100) as u32).to_le_bytes());
    code.extend([
        0xb9, 200, 0, 0, 0, 0x0f, 0xb6, 0x06, 0x48, 0xff, 0xc6, 0x48, 0xff, 0xc9, 0x75, 0xf5,
    ]);
    let (result, stats) = compare_modes(Isa::X64, &code, 1_000);
    assert!(result
        .unwrap_err()
        .contains("at 0x40000a: unmapped or disallowed access at 0x402000"));
    assert_eq!(stats.steps, 403);
    assert_eq!(stats.native_steps, 0);
    // A smaller budget authorizes a valid prefix only.
    assert!(compare_modes(Isa::X64, &code, 202)
        .0
        .unwrap_err()
        .contains("limit 202"));
}

#[test]
fn data_mappings_reuse_holes_without_overwriting_live_pages() {
    let (_, _, mut mem) = load_bytes(&image(Isa::X64, &[0x90]), &[]).unwrap();
    let initial = mem.mapped;
    let base = mem.anonymous(3 * 4096, 3);
    let next = mem.anonymous(1, 3);
    assert_eq!(next, base + 3 * 4096);
    mem.store(next, 8, 0x4567).unwrap();
    assert_eq!(mem.change_mapping(base, 3 * 4096, None), 0);
    assert_eq!(mem.anonymous(4096, 3), base);
    let large = mem.anonymous(3 * 4096, 3);
    assert_eq!(large, next + 4096);
    assert_eq!(mem.load(next, 8), Ok(0x4567));
    assert_eq!(mem.mapped, initial + 5 * 4096);
    assert_eq!(mem.change_mapping(large, 4096, Some(0)), 0);
    assert!(mem.read(large, 1).is_err());
    assert!(mem.writable(large + 4096, 8192).is_ok());
    assert_eq!(mem.change_mapping(large, 4096, Some(1)), 0);
    assert_eq!(mem.load(large, 1), Ok(0));
    assert!(mem.store(large, 1, 1).is_err());
    assert!(mem.fetch(large, 1).is_err());
    assert_ne!(mem.change_mapping(large, 4096, Some(7)), 0);
    assert_ne!(mem.change_mapping(PC, 4096, Some(3)), 0);
    assert_ne!(mem.change_mapping(DATA, 4096, None), 0);
    assert_ne!(mem.change_mapping(base + 1, 1, None), 0);
    assert!((mem.anonymous(u64::MAX, 3) as i64) < 0);
    assert!((mem.anonymous(4096, 5) as i64) < 0);
    assert!((mem.anonymous(64 << 20, 3) as i64) < 0);
    assert_eq!(mem.fetch(PC, 1).unwrap(), [0x90]);
}

#[test]
fn loop_buffers_require_full_ranges_and_separate_readable_tables() {
    let (_, _, mut mem) = load_bytes(&image(Isa::Arm64, &[0; 4]), &[]).unwrap();
    let table = mem.anonymous(4096, 1);
    assert!(mem.loop_bytes(DATA, 4096, true, None).is_some());
    assert!(mem.loop_bytes(DATA, 4097, true, None).is_none());
    assert!(mem.loop_bytes(PC, 1, true, None).is_none());
    assert!(mem.loop_bytes(DATA, 1, false, Some(DATA)).is_none());
    assert!(mem.loop_bytes(DATA, 1, false, Some(table + 1)).is_none());
    assert!(mem.loop_bytes(DATA, 1, false, Some(table + 2056)).is_none());
    assert!(mem.loop_bytes(DATA, 1, true, Some(table)).is_none());
    let (src, lookup) = mem.loop_bytes(DATA, 1, false, Some(table)).unwrap();
    assert_eq!((src.len(), lookup.len()), (1, 2048));
    assert_eq!(mem.change_mapping(table, 4096, Some(0)), 0);
    assert!(mem.loop_bytes(DATA, 1, false, Some(table)).is_none());
}

#[test]
fn vector_io_validates_entries_before_transfer_and_closes_guest_fds() {
    let mut mem = Memory::for_test(DATA, 4096);
    let mut output = Vec::new();
    let mut input = &b"abc"[..];
    let mut io = Io {
        input: &mut input,
        output: &mut output,
        error: &mut io::sink(),
    };
    let mut cpu = Cpu::default();
    let mut call = |mem: &mut Memory, nr, fd, count| {
        cpu.regs[8] = nr;
        cpu.regs[..3].copy_from_slice(&[fd, DATA, count]);
        assert_eq!(io.syscall(Isa::Arm64, &mut cpu, mem), Ok(None));
        cpu.regs[0] as i64
    };
    for (i, word) in [DATA + 64, 2, DATA + 4095, 4].into_iter().enumerate() {
        mem.store(DATA + 8 * i as u64, 8, word).unwrap();
    }
    assert_eq!(call(&mut mem, 65, 0, 2), -14);
    assert_eq!(call(&mut mem, 65, 0, 1025), -22);
    mem.store(DATA + 16, 8, DATA + 128).unwrap();
    assert_eq!(call(&mut mem, 65, 0, 2), 3);
    assert_eq!(mem.read(DATA + 64, 2).unwrap(), b"ab");
    assert_eq!(mem.read(DATA + 128, 2).unwrap(), b"c\0");
    mem.store(DATA + 24, 8, 1).unwrap();
    assert_eq!(call(&mut mem, 66, 1, 2), 3);
    assert_eq!(call(&mut mem, 57, 1, 0), 0);
    assert_eq!(call(&mut mem, 66, 1, 2), -9);
    assert_eq!(call(&mut mem, 57, 1, 0), -9);
    assert_eq!(output, b"abc");
}

#[test]
fn store_loop_stops_at_the_exact_faulting_instruction() {
    // mov esi,DATA+4096-100 / mov ecx,200 / movzx eax,[rsi] /
    // mov [rsi],al / inc rsi / dec rcx / jne loop
    let mut code = vec![0xbe];
    code.extend(((DATA + 4096 - 100) as u32).to_le_bytes());
    code.extend([
        0xb9, 200, 0, 0, 0, 0x0f, 0xb6, 0x06, 0x88, 0x06, 0x48, 0xff, 0xc6, 0x48, 0xff, 0xc9, 0x75,
        0xf3,
    ]);
    let (result, stats) = compare_modes(Isa::X64, &code, 2000);
    assert!(result
        .unwrap_err()
        .contains("at 0x40000a: unmapped or disallowed access at 0x402000"));
    assert_eq!(stats.steps, 503);
    for limit in 92..105 {
        let _ = compare_modes(Isa::X64, &code, limit);
    }
    // A successful read cannot authorize a write to a read-only mapping.
    let mut f = image(Isa::X64, &code);
    f[DATA_HEADER + 4] = 4;
    let (_, mut cpu, mut mem) = load_bytes(&f, &[]).unwrap();
    cpu.pc = PC + 10;
    cpu.regs[6] = DATA;
    cpu.regs[1] = 200;
    let mut block = Block::<x64::Inst>::default();
    block.fill(cpu.pc, &mem).unwrap();
    let mut stats = Stats {
        mode: jit::Mode::Jit,
        ..Stats::default()
    };
    let mut site = jit::Site::default();
    for _ in 0..16 {
        site.run(&block.steps, &mut cpu, &mut mem, 2000, &mut stats);
    }
    assert_eq!(stats.native_steps, 0);
    assert_eq!(stats.jit_loops + stats.declined, 1);
    assert_eq!(cpu.regs[6], DATA);
}

#[test]
fn signed_division_arm_width_and_limits() {
    for (word, min, mask) in [
        (0x1ac20c20u32, 1u64 << 31, u32::MAX as u64),
        (0x9ac20c20, 1u64 << 63, u64::MAX),
    ] {
        // sdiv w0,w1,w2 / sdiv x0,x1,x2
        let bytes = word.to_le_bytes();
        let (_, mut cpu, mut mem) = load_bytes(&image(Isa::Arm64, &bytes), &[]).unwrap();
        let inst = arm64::decode(PC, &bytes).unwrap().0;
        for (a, b, expected) in [
            ((-17i64) as u64, 5, (-3i64) as u64),
            (17, (-5i64) as u64, (-3i64) as u64),
            (17, 0, 0),
            (min, u64::MAX, min),
        ] {
            cpu.regs[1] = a;
            cpu.regs[2] = b;
            cpu.flags = 0xa;
            inst.execute(&mut cpu, &mut mem).unwrap();
            assert_eq!(cpu.regs[0], expected & mask);
            assert_eq!(cpu.flags, 0xa);
        }
    }
}

#[test]
fn x64_signed_division_widths_and_fault_atomicity() {
    for (bits, idiv, extend) in [
        (8, &[0xf6, 0xfb][..], &[][..]),
        (16, &[0x66, 0xf7, 0xfb], &[0x66, 0x99]),
        (32, &[0xf7, 0xfb], &[0x99]),
        (64, &[0x48, 0xf7, 0xfb], &[0x48, 0x99]),
    ] {
        let (_, mut cpu, mut mem) = load_bytes(&image(Isa::X64, idiv), &[]).unwrap();
        let divide = x64::decode(PC, idiv).unwrap().0; // idiv bl/bx/ebx/rbx
        let original_dx = 0x1234_5678_0000_0000;
        cpu.regs[0] = (-17i64) as u64;
        cpu.regs[2] = original_dx;
        cpu.regs[3] = 5;
        if !extend.is_empty() {
            let extend = x64::decode(PC, extend).unwrap().0;
            extend.execute(&mut cpu, &mut mem).unwrap();
        }
        divide.execute(&mut cpu, &mut mem).unwrap();
        let (ax, dx) = match bits {
            8 => (0xffff_ffff_ffff_fefd, original_dx),
            16 => ((-3i64) as u64, original_dx | 0xfffe),
            32 => (0xffff_fffd, 0xffff_fffe),
            _ => ((-3i64) as u64, (-2i64) as u64),
        };
        assert_eq!((cpu.regs[0], cpu.regs[2]), (ax, dx));

        // Dividing the negative signed minimum by -1 overflows.
        cpu.regs[0] = (i64::MIN >> (64 - bits)) as u64;
        cpu.regs[2] = u64::MAX;
        for (divisor, fault) in [(0, "division by zero"), (u64::MAX, "division overflow")] {
            cpu.regs[3] = divisor;
            let before = cpu.regs;
            assert_eq!(divide.execute(&mut cpu, &mut mem).unwrap_err(), fault);
            assert_eq!(cpu.regs, before);
        }
    }
}
