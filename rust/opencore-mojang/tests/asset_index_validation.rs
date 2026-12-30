//! Differential schema acceptance, independent of the discard visitor.
use opencore_mojang::AssetIndex;

fn parity(bytes: &[u8]) -> bool {
    let parsed = serde_json::from_slice::<AssetIndex>(bytes).is_ok();
    let validated = AssetIndex::validate_bytes(bytes).is_ok();
    assert_eq!(
        validated,
        parsed,
        "input: {:?}",
        String::from_utf8_lossy(bytes)
    );
    parsed
}

#[test]
fn asset_index_validator_matches_derived_schema() {
    // Keep deliberately permissive historic schema behavior: empty/default,
    // serde struct sequence form, arbitrary hash strings and unknown fields.
    let accepted = [
        r#"{}"#,
        r#"[]"#,
        r#"[{}]"#,
        r#"{"objects":{}}"#,
        r#"{"virtual":true,"objects":{"a":{"hash":"not-a-sha1","size":0}}}"#,
        r#"{"objects":{"a":{"hash":"\u0061","size":18446744073709551615}}}"#,
        r#"{"objects":{"unicode/\u4e2d\ud83d\ude00":{"hash":"x","size":43,"future":[null,{"deep":[]} ]}}}"#,
        r#"{"objects":{"a":["x",1]}}"#,
        r#"[{"a":{"hash":"x","size":1}}]"#,
        r#"{"objects":{"a":{"hash":"first","size":1},"a":{"hash":"second","size":2}}}"#,
        r#"{"objects":{"a":{"size":1,"hash":"x"},"\u0061":{"hash":"second","size":2}}}"#,
        r#"{"unknown":null,"unknown":[1,2],"objects":{} }"#,
        r#"{"objects":{}}        "#,
    ];
    for text in accepted {
        assert!(parity(text.as_bytes()), "{text}");
    }
    let rejected = [
        "",
        "null",
        "true",
        "42",
        "\"",
        "[] []",
        "[{},{}]",
        r#"{"objects":null}"#,
        r#"{"objects":[]}"#,
        r#"{"objects":"value"}"#,
        r#"{"objects":42}"#,
        r#"{"objects":{},"objects":{}}"#,
        r#"{"objects":{},"\u006fbjects":{}}"#,
        r#"{"objects":{"a":{"hash":"first","hash":"second","size":1}}}"#,
        r#"{"objects":{"a":{"hash":"first","size":1,"size":2}}}"#,
        r#"{"objects":{"a":{"size":1}}}"#,
        r#"{"objects":{"a":{"hash":"x"}}}"#,
        r#"{"objects":{"a":{"hash":3,"size":1}}}"#,
        r#"{"objects":{"a":{"hash":null,"size":1}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":null}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":"1"}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":-1}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":1.0}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":1e0}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":18446744073709551616}}}"#,
        r#"{"objects":{"a":null}}"#,
        r#"{"objects":{"a":[]}}"#,
        r#"{"objects":{"a":["x"]}}"#,
        r#"{"objects":{"a":["x",1,2]}}"#,
        r#"{"objects":{"a":{"hash":"x","size":1},"a":{"size":2}}}"#,
        r#"{"objects":{"a":{"size":2},"a":{"hash":"x","size":1}}}"#,
        r#"{"objects":{"\ud800":{"hash":"x","size":1}}}"#,
        r#"{"objects":{"a":{"hash":"\udc00","size":1}}}"#,
        r#"{"objects":{"a":{"hash":"x","size":1},}}"#,
        r#"{"objects":{"a":{"hash":"x","size":1}}} trailing"#,
    ];
    for text in rejected {
        assert!(!parity(text.as_bytes()), "{text}");
    }
}

#[test]
fn asset_index_validator_matches_invalid_utf8_and_nested_ignored_values() {
    // Unknown fields are deliberately not made stricter than serde's old
    // IgnoredAny path. Compare acceptance, not a guessed UTF-8 policy.
    for text in [
        b"{\"objects\":{\"\xff\":{\"hash\":\"a\",\"size\":1}}}".as_slice(),
        b"{\"objects\":{\"a\":{\"hash\":\"\xff\",\"size\":1}}}".as_slice(),
        b"{\"\xff\":3}".as_slice(),
        b"{\"ignored\":\"\xff\"}".as_slice(),
        b"{\"objects\":{\"a\":{\"hash\":\"a\",\"size\":1,\"ignored\":\"\xff\"}}}".as_slice(),
        b"{\"ignored\":{\"\xff\":false}}".as_slice(),
    ] {
        parity(text);
    }
    for depth in [1, 64, 127, 128, 129, 512] {
        let nested = format!(
            "{{\"objects\":{{\"a\":{{\"hash\":\"x\",\"size\":1,\"ignored\":{}0{}}}}}}}",
            "[".repeat(depth),
            "]".repeat(depth)
        );
        assert!(nested.is_ascii());
        parity(nested.as_bytes());
        parity(&nested.as_bytes()[..nested.len() - 1]);
        let known = format!(
            "{{\"objects\":{}0{}}}",
            "[".repeat(depth),
            "]".repeat(depth)
        );
        assert!(!parity(known.as_bytes()));
    }
}

#[test]
fn asset_index_validator_matches_deterministic_mutations() {
    // Every truncation and several byte replacements of a representative
    // map with escaped keys, duplicate object keys and nested ignored fields.
    let original = br#"{"legacy":false,"objects":{"textures/\u4e2d":{"hash":"abc","size":123,"ignored":{"nested":[true,0]}},"textures/\u4e2d":["def",42],"x":{"hash":"","size":0}}}"#;
    assert!(parity(original));
    for end in 0..original.len() {
        parity(&original[..end]);
    }
    let mut changed = original.to_vec();
    for (i, byte) in original.iter().copied().enumerate() {
        for replacement in [0, b' ', b'"', b'\\', b'{', b']', b'0', 0xff] {
            changed[i] = replacement;
            parity(&changed);
        }
        changed[i] = byte;
    }
}
