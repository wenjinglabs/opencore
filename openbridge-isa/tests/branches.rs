// SPDX-License-Identifier: Apache-2.0
use openbridge_isa::{translate_into, Isa, MAX_INPUT, MAX_OUTPUT};

const CMP: u32 = 0xeb01_001f;
const ADD: u32 = 0x8b01_0000;
const MUL: u32 = 0x9b01_7c00;
const RET: u32 = 0xd65f_03c0;

fn x64(body: &[u8]) -> Vec<u8> {
    [&[0x48, 0x89, 0xf8], body, &[0xc3]].concat()
}

fn arm64(body: &[u32]) -> Vec<u8> {
    body.iter()
        .copied()
        .chain([RET])
        .flat_map(u32::to_le_bytes)
        .collect()
}

fn reject(isa: Isa, input: &[u8], capacity: usize) {
    let mut out = [0xa5; MAX_OUTPUT];
    assert!(
        translate_into(isa, input, &mut out[..capacity]).is_err(),
        "{isa:?} {input:02x?}"
    );
    assert!(out.iter().all(|&byte| byte == 0xa5));
}

fn check(isa: Isa, input: &[u8], expected: &[u8]) {
    let needed = expected.len();
    assert!(needed <= MAX_OUTPUT);
    reject(isa, input, needed - 1);
    let mut out = [0xa5; MAX_OUTPUT];
    assert_eq!(translate_into(isa, input, &mut out[..needed]), Ok(needed));
    assert_eq!(&out[..needed], expected);
    assert!(out[needed..].iter().all(|&byte| byte == 0xa5));
}

fn pair(x: &[u8], arm: &[u8]) {
    check(Isa::X64, x, arm);
    check(Isa::Arm64, arm, x);
}

#[test]
fn compare_conditions_in_both_x64_widths() {
    // EQ, NE, LO, HS, LS, HI, LT, GE, LE, GT. Each taken branch skips ADD.
    for (cc, cond) in [
        (4, 0),
        (5, 1),
        (2, 3),
        (3, 2),
        (6, 9),
        (7, 8),
        (12, 11),
        (13, 10),
        (14, 13),
        (15, 12),
    ] {
        let arm = arm64(&[CMP, 0x5400_0040 | cond, ADD]);
        let short = x64(&[0x48, 0x39, 0xf0, 0x70 | cc, 3, 0x48, 1, 0xf0]);
        let near = x64(&[0x48, 0x39, 0xf0, 0x0f, 0x80 | cc, 3, 0, 0, 0, 0x48, 1, 0xf0]);
        pair(&short, &arm);
        check(Isa::X64, &near, &arm);
    }
}

#[test]
fn jump_width_depends_on_translated_distance() {
    // Both spans occupy 32 Arm instructions. ADD saves one byte vs IMUL on x64.
    for (last, tail, distance) in [
        (ADD, &[0x48, 1, 0xf0][..], 127),
        (MUL, &[0x48, 0x0f, 0xaf, 0xc6], 128),
    ] {
        for (word, prefix, short, near) in [
            (0x1400_0021, &[][..], 0xeb, &[0xe9][..]),
            (0xb400_0420, &[0x48, 0x85, 0xc0], 0x74, &[0x0f, 0x84]),
            (0xb500_0420, &[0x48, 0x85, 0xc0], 0x75, &[0x0f, 0x85]),
        ] {
            let mut words = vec![word];
            words.extend([MUL; 31]);
            words.push(last);
            let mut body = prefix.to_vec();
            if distance == 127 {
                body.extend([short, distance]);
            } else {
                body.extend(near);
                body.extend([distance, 0, 0, 0]);
            }
            body.extend([0x48, 0x0f, 0xaf, 0xc6].repeat(31));
            body.extend(tail);
            pair(&x64(&body), &arm64(&words));
        }
    }
}

#[test]
fn outer_jump_accounts_for_inner_jump_width() {
    // JE skips TEST/JNZ and 30 multiplies. JNZ also skips the trailing adds.
    for (adds, jumps, cbnz) in [
        (
            1,
            &[0x74, 125, 0x48, 0x85, 0xc0, 0x75, 123][..],
            0xb500_0400,
        ),
        (
            3,
            &[
                0x0f, 0x84, 129, 0, 0, 0, 0x48, 0x85, 0xc0, 0x0f, 0x85, 129, 0, 0, 0,
            ],
            0xb500_0440,
        ),
    ] {
        let mut words = vec![CMP, 0x5400_0400, cbnz];
        words.extend([MUL; 30]);
        words.extend(vec![ADD; adds]);
        let mut body = vec![0x48, 0x39, 0xf0];
        body.extend(jumps);
        body.extend([0x48, 0x0f, 0xaf, 0xc6].repeat(30));
        body.extend([0x48, 1, 0xf0].repeat(adds));
        pair(&x64(&body), &arm64(&words));
    }
}

#[test]
fn next_op_and_return_are_valid_targets_but_truncations_fail() {
    let x = x64(&[0xeb, 0, 0x48, 0x39, 0xf0, 0x74, 0]);
    let arm = arm64(&[0x1400_0001, CMP, 0x5400_0020]);
    pair(&x, &arm);
    let long = x64(&[0xe9, 0, 0, 0, 0, 0x48, 0x39, 0xf0, 0x0f, 0x84, 0, 0, 0, 0]);
    check(Isa::X64, &long, &arm);
    for (isa, code) in [(Isa::X64, x), (Isa::X64, long), (Isa::Arm64, arm)] {
        for cut in 0..code.len() {
            reject(isa, &code[..cut], MAX_OUTPUT);
        }
    }
}

#[test]
fn invalid_targets_and_unsupported_pairs_never_write() {
    for body in [
        &[0xeb, 0xfe][..],                              // self
        &[0x48, 1, 0xf0, 0xe9, 0xf8, 0xff, 0xff, 0xff], // back to ADD
        &[0xeb, 1],                                     // past return
        &[0xe9, 0xff, 0xff, 0xff, 0x7f],
        &[0xeb, 1, 0x48, 1, 0xf0],             // inside ADD
        &[0xeb, 3, 0x48, 0x39, 0xf0, 0x74, 0], // inside CMP/JE
        &[0xeb, 3, 0x48, 0x85, 0xc0, 0x75, 0], // inside TEST/JNZ
        &[0x48, 0x39, 0xf0, 0x74, 0xfb],
        &[0x48, 0x85, 0xc0, 0x75, 1],
        &[0x74, 0],
        &[0x48, 0x39, 0xf0, 0x70, 0],
        &[0x48, 0x85, 0xc0, 0x72, 0],
        &[0x48, 0x39, 0xf0, 0x48, 1, 0xf0, 0x74, 0],
    ] {
        reject(Isa::X64, &x64(body), MAX_OUTPUT);
    }
    for body in [
        &[0x1400_0000][..],               // self
        &[ADD, 0x17ff_ffff],              // back to ADD
        &[0x1400_0002],                   // past return
        &[0x1400_0002, CMP, 0x5400_0020], // inside CMP/B.EQ
        &[CMP, 0x54ff_ffe0],
        &[0xb500_0040],
        &[0xb400_0021], // wrong register
        &[0x3400_0020], // W0
        &[0x5400_0020],
        &[CMP, 0x5400_002e], // AL
        &[CMP, ADD, 0x5400_0020],
    ] {
        reject(Isa::Arm64, &arm64(body), MAX_OUTPUT);
    }
}

#[test]
fn full_input_of_zero_branches_fits_output_bound() {
    // Every CBZ targets the final RET. Only the last 26 can use rel8.
    let count = MAX_INPUT / 4 - 1;
    let words: Vec<_> = (1..=count as u32)
        .rev()
        .map(|n| 0xb400_0000 | (n << 5))
        .collect();
    let mut body = Vec::new();
    for left in (0..count).rev() {
        body.extend([0x48, 0x85, 0xc0]);
        if left < 26 {
            body.extend([0x74, (left * 5) as u8]);
        } else {
            body.extend([0x0f, 0x84]);
            body.extend(((left * 9 - 26 * 4) as u32).to_le_bytes());
        }
    }
    check(Isa::Arm64, &arm64(&words), &x64(&body));
}
