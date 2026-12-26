// SPDX-License-Identifier: Apache-2.0
use openbridge_isa::{translate_array_into, translate_into, Error, Isa, MAX_INPUT, MAX_OUTPUT};

const SUM_X: &[u8] = &[
    0x48, 0x89, 0xd0, 0x48, 0x85, 0xf6, 0x74, 15, 0x48, 0x8b, 0x0f, 0x48, 1, 0xc8, 0x48, 0x83,
    0xc7, 8, 0x48, 0xff, 0xce, 0x75, 0xf1, 0xc3,
];
const LOAD: u32 = 0xf940_0000;
const ADD: u32 = 0x8b00_0063; // add x3,x3,xM

fn arm(body: &[u32]) -> Vec<u8> {
    let n = body.len() as u32;
    let guard = 0xb400_0001 | ((n + 4) << 5);
    let back = 0x5400_0001 | (((0x80000 - n - 2) & 0x7ffff) << 5);
    [0xaa02_03e3, guard]
        .into_iter()
        .chain(body.iter().copied())
        .chain([0x9100_2000, 0xf100_0421, back, 0xaa03_03e0, 0xd65f_03c0])
        .flat_map(u32::to_le_bytes)
        .collect()
}

fn translate(source: Isa, code: &[u8]) -> Vec<u8> {
    let mut out = [0xa5; MAX_OUTPUT];
    let size = translate_array_into(source, code, &mut out).unwrap();
    assert!(out[size..].iter().all(|&b| b == 0xa5));
    out[..size].to_vec()
}

fn reject(source: Isa, code: &[u8]) -> Error {
    let mut out = [0x55; MAX_OUTPUT];
    let error = translate_array_into(source, code, &mut out).unwrap_err();
    assert!(out.iter().all(|&b| b == 0x55));
    error
}

#[test]
fn abi_is_explicit_and_validation_is_atomic() {
    let sum = arm(&[LOAD | 4, ADD | (4 << 16)]);
    for (isa, bytes, expected) in [(Isa::X64, SUM_X, &sum[..]), (Isa::Arm64, &sum[..], SUM_X)] {
        let mut out = [0x55; MAX_OUTPUT];
        assert!(translate_into(isa, bytes, &mut out).is_err());
        for cut in 0..bytes.len() {
            reject(isa, &bytes[..cut]);
        }
        let needed = expected.len();
        assert_eq!(
            translate_array_into(isa, bytes, &mut out[..needed - 1]),
            Err(Error::OutputTooSmall { needed })
        );
        assert_eq!(out, [0x55; MAX_OUTPUT]);
        assert_eq!(translate(isa, bytes), expected);
    }
    reject(Isa::X64, &[0x48, 0x89, 0xf8, 0xc3]);
    reject(Isa::Arm64, &0xd65f_03c0u32.to_le_bytes());
    assert_eq!(
        reject(Isa::Arm64, &[0; MAX_INPUT + 1]),
        Error::InputTooLarge
    );
}

#[test]
fn rejects_wrong_stride_counter_targets_and_pointer_access() {
    for (index, bad) in [
        (5, 0xff),
        (7, 14),
        (10, 0x0e),
        (10, 0x17),
        (10, 0x37),
        (10, 0x3f),
        (13, 0xcf),
        (17, 16),
        (20, 0xc6),
        (22, 0xf0),
        (22, 0xf2),
    ] {
        let mut wrong = SUM_X.to_vec();
        wrong[index] = bad;
        reject(Isa::X64, &wrong);
    }
    let sum = arm(&[LOAD | 4, ADD | (4 << 16)]);
    for (index, bad) in [
        (1, 0xb400_00a1u32),
        (2, 0xf940_0404),
        (2, LOAD),
        (2, LOAD | 1),
        (2, LOAD | 2),
        (2, LOAD | 18),
        (3, 0xf900_0000),
        (3, 0x1400_0000),
        (4, 0x9100_4000),
        (5, 0xf100_0821),
        (6, 0x54ff_ffa1),
        (7, 0xaa04_03e0),
    ] {
        let mut wrong = sum.clone();
        wrong[index * 4..index * 4 + 4].copy_from_slice(&bad.to_le_bytes());
        reject(Isa::Arm64, &wrong);
    }
    // An early post-increment cannot be followed by access to the next element.
    for load in [0xf840_8408u32, 0xf940_0008] {
        let code: Vec<u8> = [
            0xb400_00c1,
            load,
            0xf100_0421,
            0x8b02_0102,
            0xf900_0002,
            0x54ff_ff81,
            0xaa02_03e0,
            0xd65f_03c0,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        reject(Isa::Arm64, &code);
    }
}

#[test]
fn per_iteration_liveness_and_register_pressure() {
    assert_eq!(
        reject(Isa::Arm64, &arm(&[LOAD | 4, ADD | (9 << 16)])),
        Error::UninitializedRegister { offset: 12 }
    );
    let mut uninitialized = SUM_X.to_vec();
    uninitialized[10] = 7; // load RAX instead of RCX
    assert_eq!(
        reject(Isa::X64, &uninitialized),
        Error::UninitializedRegister { offset: 11 }
    );
    let mut disjoint = Vec::new();
    for r in 4..=17 {
        disjoint.extend([LOAD | r, ADD | (r << 16)]);
    }
    let bytes = translate(Isa::Arm64, &arm(&disjoint));
    let normalized = translate(Isa::X64, &bytes);
    assert_eq!(translate(Isa::Arm64, &normalized), bytes);
    let together: Vec<u32> = (9..15)
        .map(|r| LOAD | r)
        .chain((9..15).map(|r| ADD | (r << 16)))
        .collect();
    assert_eq!(reject(Isa::Arm64, &arm(&together)), Error::RegisterPressure);
}

#[test]
fn maximum_input_and_near_branches() {
    let mut ops = vec![LOAD | 4];
    ops.resize(MAX_INPUT / 4 - 7, ADD | (4 << 16));
    let longest = arm(&ops);
    assert_eq!(longest.len(), MAX_INPUT);
    let x = translate(Isa::Arm64, &longest);
    assert_eq!(translate(Isa::X64, &x), longest);
    // Every supported indexed ADD expands to a separate load and arithmetic op.
    let mut indexed = vec![0x48, 0x89, 0xd0, 0x48, 0x85, 0xf6, 0x0f, 0x84];
    let count = 1017;
    let span: i32 = count * 4 + 12;
    indexed.extend((span + 2).to_le_bytes());
    indexed.extend([0x31, 0xc9]);
    indexed.extend([0x48, 3, 4, 0xcf].repeat(count as usize));
    indexed.extend([0x48, 0xff, 0xc1, 0x48, 0x39, 0xce, 0x0f, 0x85]);
    indexed.extend((-span).to_le_bytes());
    indexed.push(0xc3);
    assert_eq!(translate(Isa::X64, &indexed).len(), count as usize * 8 + 28);
}
