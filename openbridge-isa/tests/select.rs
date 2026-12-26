// SPDX-License-Identifier: Apache-2.0
use openbridge_isa::{translate_into, Isa, MAX_OUTPUT};

fn words(a: u32, b: u32) -> Vec<u8> {
    [a, b, 0xd65f_03c0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}

fn translate(isa: Isa, code: &[u8]) -> Vec<u8> {
    let mut out = [0; MAX_OUTPUT];
    let n = translate_into(isa, code, &mut out).unwrap();
    out[..n].to_vec()
}

#[test]
fn select_and_filter_accept_swapped_inputs_with_inverted_condition() {
    for (x64, arm) in [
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
        for (prefix, normal, swapped) in [
            (&[0x48, 0x89, 0xf0][..], 0x9a81_0000, 0x9a80_0020),
            (&[0x31, 0xc0][..], 0x9a9f_0000, 0x9a80_03e0),
        ] {
            let x = [
                prefix,
                &[0x48, 0x39, 0xf7, 0x48, 0x0f, 0x40 | x64, 0xc7, 0xc3],
            ]
            .concat();
            let a = words(0xeb01_001f, normal | (arm << 12));
            let b = words(0xeb01_001f, swapped | ((arm ^ 1) << 12));
            assert_eq!(translate(Isa::Arm64, &a), x);
            assert_eq!(translate(Isa::Arm64, &b), x);
            let output = translate(Isa::X64, &x);
            assert!(output == a || output == b);
        }
    }
}

#[test]
fn selection_can_feed_a_forward_branch() {
    // Magnitude, then add y only for nonzero magnitudes.
    let x = [
        0x48, 0x89, 0xf8, 0x48, 0xf7, 0xd8, 0x48, 0x0f, 0x48, 0xc7, 0x48, 0x85, 0xc0, 0x74, 3,
        0x48, 1, 0xf0, 0xc3,
    ];
    let a: Vec<u8> = [
        0xf100_001fu32,
        0xda80_5400,
        0xb400_0040,
        0x8b01_0000,
        0xd65f_03c0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    assert_eq!(translate(Isa::X64, &x), a);
    assert_eq!(translate(Isa::Arm64, &a), x);
}

#[test]
fn fail_closed_on_unsupported_registers_or_flags() {
    let mut out = [0xa5; 32];
    for (isa, bytes) in [
        (
            Isa::X64,
            vec![
                0x48, 0x89, 0xf0, 0x48, 0x39, 0xf7, 0x48, 0x0f, 0x40, 0xc7, 0xc3,
            ],
        ),
        (
            Isa::X64,
            vec![
                0x48, 0x89, 0xf0, 0x48, 0x39, 0xf7, 0x48, 0x0f, 0x42, 0xc6, 0xc3,
            ],
        ),
        (Isa::Arm64, words(0xeb01_001f, 0x9a81_e000)),
        (Isa::Arm64, words(0xeb01_001f, 0x9a81_3001)),
        (Isa::Arm64, words(0xf100_001f, 0xda80_4400)),
    ] {
        assert!(translate_into(isa, &bytes, &mut out).is_err());
        assert_eq!(out, [0xa5; 32]);
    }
}
