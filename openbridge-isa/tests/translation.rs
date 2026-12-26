// SPDX-License-Identifier: Apache-2.0
use openbridge_isa::{translate_into, Error, Isa, MAX_INPUT, MAX_OUTPUT};

const ENTRY: &[u8] = &[0x48, 0x89, 0xf8];
const RET: &[u8] = &[0xc0, 0x03, 0x5f, 0xd6];

fn check_pair(x64: &[u8], arm64: &[u8]) {
    for (source, input, expected) in [(Isa::X64, x64, arm64), (Isa::Arm64, arm64, x64)] {
        let mut out = [0xa5; MAX_OUTPUT];
        let needed = expected.len();
        assert_eq!(
            translate_into(source, input, &mut out[..needed - 1]),
            Err(Error::OutputTooSmall { needed })
        );
        assert!(out.iter().all(|b| *b == 0xa5));
        assert_eq!(
            translate_into(source, input, &mut out[..needed]),
            Ok(needed)
        );
        assert_eq!(&out[..needed], expected);
        assert!(out[needed..].iter().all(|b| *b == 0xa5));
    }
}

#[test]
fn abi_and_binary_operations() {
    check_pair(&[ENTRY, &[0xc3]].concat(), RET);
    let mut x64 = ENTRY.to_vec();
    let mut arm64 = Vec::new();
    for (bytes, word) in [
        (&[0x48, 0x01, 0xf0][..], 0x8b01_0000_u32),
        (&[0x48, 0x29, 0xf0], 0xcb01_0000),
        (&[0x48, 0x31, 0xf0], 0xca01_0000),
        (&[0x48, 0x0f, 0xaf, 0xc6], 0x9b01_7c00),
        (&[0x48, 0x21, 0xf0], 0x8a01_0000),
        (&[0x48, 0x09, 0xf0], 0xaa01_0000),
    ] {
        x64.extend_from_slice(bytes);
        arm64.extend(word.to_le_bytes());
    }
    x64.push(0xc3);
    arm64.extend(RET);
    check_pair(&x64, &arm64);
}

#[test]
fn rotations_and_short_encoding() {
    for n in 0_u8..64 {
        let word = (0x93c0_0000 | (u32::from(n) << 10)).to_le_bytes();
        let arm = [&word[..], RET].concat();
        let long = [ENTRY, &[0x48, 0xc1, 0xc8, n, 0xc3]].concat();
        if n == 1 {
            let mut out = [0; 8];
            assert_eq!(translate_into(Isa::X64, &long, &mut out), Ok(8));
            assert_eq!(out.as_slice(), arm);
            check_pair(&[ENTRY, &[0x48, 0xd1, 0xc8, 0xc3]].concat(), &arm);
        } else {
            check_pair(&long, &arm);
        }
    }
}

#[test]
fn malformed_and_unsupported_never_write() {
    let mut output = [0x55; 32];
    for (isa, bytes, error) in [
        (Isa::X64, vec![], Error::Unsupported { offset: 0 }),
        (Isa::X64, ENTRY.to_vec(), Error::MissingReturn),
        (
            Isa::X64,
            [ENTRY, &[0x48, 0x01, 0xf0, 0xc3, 0xc3]].concat(),
            Error::Unsupported { offset: 6 },
        ),
        (
            Isa::X64,
            [ENTRY, &[0x48, 0xc1, 0xc8, 64, 0xc3]].concat(),
            Error::Unsupported { offset: 3 },
        ),
        (
            Isa::X64,
            [ENTRY, &[0x48, 0x0f]].concat(),
            Error::Unsupported { offset: 3 },
        ),
        (Isa::Arm64, vec![0, 0, 1, 0x8b], Error::MissingReturn),
        (
            Isa::Arm64,
            vec![0, 0, 1, 0x8b, 0xc0],
            Error::Unsupported { offset: 4 },
        ),
        (
            Isa::Arm64,
            [RET, RET].concat(),
            Error::Unsupported { offset: 0 },
        ),
        (
            Isa::Arm64,
            [&[1, 0, 1, 0x8b], RET].concat(),
            Error::Unsupported { offset: 0 },
        ),
        (Isa::Arm64, vec![0; MAX_INPUT + 1], Error::InputTooLarge),
    ] {
        assert_eq!(translate_into(isa, &bytes, &mut output), Err(error));
        assert_eq!(output, [0x55; 32]);
    }
}

#[test]
fn max_size_expansion_is_bounded() {
    let mut x64 = ENTRY.to_vec();
    x64.extend([0x48, 0x01, 0xf0].repeat((MAX_INPUT - 4) / 3));
    x64.push(0xc3);
    assert_eq!(x64.len(), MAX_INPUT);
    let mut output = [0; MAX_OUTPUT];
    let expected = 4 * ((MAX_INPUT - 4) / 3 + 1);
    assert_eq!(translate_into(Isa::X64, &x64, &mut output), Ok(expected));
    assert_eq!(&output[expected - 4..expected], RET);
    let mut arm64 = [0x00, 0x7c, 0x01, 0x9b].repeat((MAX_INPUT - 4) / 4);
    arm64.extend(RET);
    assert_eq!(
        translate_into(Isa::Arm64, &arm64, &mut output),
        Ok(MAX_INPUT)
    );
}
