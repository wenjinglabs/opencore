//! Authored synthetic install-plan tests. No downloader, filesystem or network.
//! Stage as a new integration test in isolated exact A/C Cargo source trees.
//! The candidate production leaf and existing tests are not changed.

use opencore_mojang::{
    AssetIndex, AssetObject, ManifestError, MojangInstallPlan, MojangVersionJson,
    PlannedFile, PlatformTarget,
};

const LIB_BASE: &str = "https://library.invalid/";
const ASSET_BASE: &str = "https://asset.invalid///";

fn version() -> MojangVersionJson {
    MojangVersionJson::parse(r#"{
        "id":"1.20.1",
        "mainClass":"example.synthetic.Main",
        "downloads":{"client":{
            "url":"https://metadata.invalid/client.jar",
            "sha1":"1111111111111111111111111111111111111111","size":101
        }},
        "libraries":[{"name":"example:fixture:1","downloads":{"artifact":{
            "path":"example/fixture/1/fixture-1.jar",
            "url":"https://library.invalid/fixture-1.jar",
            "sha1":"2222222222222222222222222222222222222222","size":202
        }}}],
        "assetIndex":{
            "id":"synthetic-index","url":"https://metadata.invalid/index.json",
            "sha1":"3333333333333333333333333333333333333333","size":303
        },
        "arguments":{"jvm":["-Dsynthetic=1"],"game":["--synthetic"]}
    }"#).unwrap()
}

fn plan(v: &MojangVersionJson, index: Option<&AssetIndex>) -> Result<MojangInstallPlan, ManifestError> {
    v.plan_install(index, &PlatformTarget::android_arm64(), LIB_BASE, ASSET_BASE)
}

fn planned(path: &str, url: &str, hash: &str, size: u64) -> PlannedFile {
    PlannedFile {
        path: path.to_owned(),
        url: url.to_owned(),
        sha1: Some(hash.to_owned()),
        size: Some(size),
    }
}

fn expected_base() -> MojangInstallPlan {
    MojangInstallPlan {
        version_id: "1.20.1".into(),
        main_class: "example.synthetic.Main".into(),
        files: vec![
            planned(
                "versions/1.20.1/1.20.1.jar", "https://metadata.invalid/client.jar",
                "1111111111111111111111111111111111111111", 101),
            planned(
                "libraries/example/fixture/1/fixture-1.jar", "https://library.invalid/fixture-1.jar",
                "2222222222222222222222222222222222222222", 202),
            planned(
                "assets/indexes/synthetic-index.json", "https://metadata.invalid/index.json",
                "3333333333333333333333333333333333333333", 303),
        ],
        jvm_args: vec!["-Dsynthetic=1".into()],
        game_args: vec!["--synthetic".into()],
    }
}

fn expected_asset(prefix: &str, hash: &str, size: u64) -> PlannedFile {
    planned(
        &format!("assets/objects/{prefix}/{hash}"),
        &format!("https://asset.invalid/{prefix}/{hash}"),
        hash,
        size,
    )
}

/// Preserve authored object order and duplicate names in the serialized
/// fixture, unlike constructing a serde_json::Value map first.
fn index_json(entries: &[(&str, &str, u64)]) -> String {
    let entries = entries.iter().map(|(name, hash, size)| {
        format!("{}:{{\"hash\":{},\"size\":{}}}",
            serde_json::to_string(name).unwrap(),
            serde_json::to_string(hash).unwrap(),
            size)
    }).collect::<Vec<_>>().join(",");
    format!("{{\"objects\":{{{entries}}}}}")
}

fn parse_index(json: &str) -> AssetIndex {
    // The existing schema-only decoder continues to accept any String hash.
    AssetIndex::validate_bytes(json.as_bytes()).unwrap();
    AssetIndex::parse(json).unwrap()
}

fn one(hash: &str, size: u64) -> AssetIndex {
    let mut index = AssetIndex::default();
    index.objects.insert("合成/对象".into(), AssetObject { hash: hash.into(), size });
    index
}

fn assert_invalid(result: Result<MojangInstallPlan, ManifestError>) {
    match result {
        Err(ManifestError::Invalid(message)) => assert_eq!(message, "invalid asset SHA-1"),
        Err(other) => panic!("wrong typed plan error: {other}"),
        Ok(plan) => panic!("invalid digest unexpectedly accepted; plan file count {}", plan.files.len()),
    }
}

#[test]
fn common_full_valid_case_order_duplicate_digest_and_unicode_names() {
    let v = version();
    let lower = "ab".repeat(20);
    let upper = "CD".repeat(20);
    let mixed = "aB".repeat(20);
    let upper_second = "EF".repeat(20);
    let entries = [
        ("纹理/甲", upper_second.as_str(), u64::MAX),
        ("z/尾", mixed.as_str(), 7),
        ("b/alias", lower.as_str(), 3),
        ("Ω", upper.as_str(), 11),
        ("a/甲", lower.as_str(), 3),
    ];
    let raw = index_json(&entries);
    let idx = parse_index(&raw);
    let names: Vec<_> = idx.objects.keys().map(String::as_str).collect();
    assert_eq!(names, vec!["a/甲", "b/alias", "z/尾", "Ω", "纹理/甲"]);
    let mut expected = expected_base();
    // In particular, duplicate hashes retain duplicate planned files, and
    // names are sorted rather than hashes. Preserve case, size, URL prefix,
    // and unchanged non-asset plan fields exactly.
    expected.files.extend([
        expected_asset("ab", &lower, 3),
        expected_asset("ab", &lower, 3),
        expected_asset("aB", &mixed, 7),
        expected_asset("CD", &upper, 11),
        expected_asset("EF", &upper_second, u64::MAX),
    ]);
    assert_eq!(plan(&v, Some(&idx)).unwrap(), expected);
    let mut reversed = entries;
    reversed.reverse();
    assert_eq!(plan(&v, Some(&parse_index(&index_json(&reversed)))).unwrap(), expected);
}

#[test]
fn common_duplicate_object_name_last_value_wins_in_existing_schema() {
    let v = version();
    let valid = "AB".repeat(20);
    // The overwritten String is malformed as a digest but valid under the
    // existing JSON schema. This is deliberately *not* a schema change.
    let idx = parse_index(&index_json(&[
        ("same/名称", "中", 99),
        ("same/名称", &valid, 17),
    ]));
    assert_eq!(idx.objects.len(), 1);
    assert_eq!(idx.objects["same/名称"].hash, valid);
    assert_eq!(idx.objects["same/名称"].size, 17);
    let mut expected = expected_base();
    expected.files.push(expected_asset("AB", &valid, 17));
    assert_eq!(plan(&v, Some(&idx)).unwrap(), expected);
}

#[test]
fn common_none_empty_and_schema_unchanged() {
    let v = version();
    let expected = expected_base();
    assert_eq!(plan(&v, None).unwrap(), expected);
    assert_eq!(plan(&v, Some(&AssetIndex::default())).unwrap(), expected);
    for raw in ["{}", r#"{"objects":{}}"#] {
        assert_eq!(plan(&v, Some(&parse_index(raw))).unwrap(), expected);
    }

    // Hash syntax is a *planning* gate, not a parser/streaming validation
    // change. Both schema paths still accept malformed digest Strings.
    for hash in ["", "中", "ab", "ab/../bad", "\0", "\n"] {
        let raw = index_json(&[("字符串/对象", hash, 0)]);
        let idx = parse_index(&raw);
        assert_eq!(idx.objects["字符串/对象"].hash, hash);
    }
    for malformed in [
        r#"{"objects":{"x":{"hash":42,"size":0}}}"#,
        r#"{"objects":{"x":{"hash":"a","size":-1}}}"#,
        r#"{"objects":{"x":{"size":0}}}"#,
        r#"{"objects":{"x":{"hash":"a","hash":"b","size":0}}}"#,
        r#"{"objects":null}"#,
        r#"{"objects":{},"objects":{}}"#,
    ] {
        assert!(matches!(AssetIndex::parse(malformed), Err(ManifestError::Json(_))));
        assert!(matches!(AssetIndex::validate_bytes(malformed.as_bytes()), Err(ManifestError::Json(_))));
    }
    // Actual invalid UTF-8 cannot inhabit a Rust String or &str. The byte
    // entrypoint's prior JSON refusal remains; the planning test below uses
    // valid UTF-8 Strings containing characters outside the ASCII hex set.
    let invalid_utf8 = b"{\"objects\":{\"x\":{\"hash\":\"\xff\",\"size\":1}}}";
    assert!(std::str::from_utf8(invalid_utf8).is_err());
    assert!(matches!(AssetIndex::validate_bytes(invalid_utf8), Err(ManifestError::Json(_))));

    // The pre-existing version gate still wins before asset planning.
    let mut unsupported = version();
    unsupported.id = "1.19.4".into();
    assert!(matches!(
        plan(&unsupported, Some(&one("中", 1))),
        Err(ManifestError::UnsupportedMinecraftVersion(id)) if id == "1.19.4"
    ));
}

#[test]
fn candidate_exhaustive_ascii_substitutions_all_40_positions() {
    let v = version();
    let mut accepted = 0usize;
    let mut refused = 0usize;
    for pos in 0..40 {
        for byte in 0u8..=127 {
            let mut hash = [b'a'; 40];
            hash[pos] = byte;
            let hash = String::from_utf8(hash.to_vec()).unwrap();
            let idx = one(&hash, 123);
            let observed = plan(&v, Some(&idx));
            // Explicit independent inclusive ASCII interval oracle. Do not
            // invoke the candidate's byte predicate as the test oracle.
            let valid = matches!(byte, b'0'..=b'9' | b'A'..=b'F' | b'a'..=b'f');
            if valid {
                let prefix: String = hash.chars().take(2).collect();
                let mut expected = expected_base();
                expected.files.push(expected_asset(&prefix, &hash, 123));
                assert_eq!(observed.unwrap(), expected, "ASCII hex at pos {pos}, byte {byte}");
                accepted += 1;
            } else {
                assert_invalid(observed);
                refused += 1;
            }
        }
    }
    assert_eq!((accepted, refused), (880, 4240));
}

#[test]
fn candidate_utf8_length_path_control_and_nonhex_refusal() {
    let v = version();
    // Includes the original [..2] UTF-8-boundary panic (中), an ASCII
    // prefix followed by a multi-byte scalar, and exact 40-byte strings
    // containing non-ASCII (not merely length-invalid Unicode).
    let bad = vec![
        String::new(), "a".into(), "ab".into(), "a".repeat(39),
        "a".repeat(41), "b".repeat(80), "中".into(), "a中".into(),
        "é".into(), "😀".into(), "Ａ".into(),
        format!("中{}", "a".repeat(37)),
        format!("a中{}", "a".repeat(36)),
        format!("{}中", "a".repeat(37)),
        format!("é{}", "a".repeat(38)),
        format!("😀{}", "a".repeat(36)),
        format!("../{}", "a".repeat(37)),
        format!("/{}", "a".repeat(39)),
        format!("\\{}", "a".repeat(39)),
        format!("ab/{}", "a".repeat(37)),
        format!("ab\\{}", "a".repeat(37)),
        format!("ab%{}", "a".repeat(37)),
        format!("{} ", "a".repeat(39)),
        format!("\0{}", "a".repeat(39)),
        format!("{}g", "a".repeat(39)),
        format!("\u{7f}{}", "a".repeat(39)),
        format!("\u{85}{}", "a".repeat(38)),
    ];
    assert_eq!(bad.len(), 27);
    for hash in &bad {
        // Both data entry forms, including escaping of controls and Unicode
        // in authored JSON rather than actual paths or network operations.
        assert_invalid(plan(&v, Some(&one(hash, 0))));
        let idx = parse_index(&index_json(&[("utf8/名称", hash, 0)]));
        assert_invalid(plan(&v, Some(&idx)));
    }
}

#[test]
fn candidate_invalid_first_middle_last_and_final_duplicate_no_plan() {
    let v = version();
    let valid = "EF".repeat(20);
    for bad_name in ["a", "m", "z"] {
        let mut entries = vec![("a", valid.as_str(), 1), ("m", valid.as_str(), 2), ("z", valid.as_str(), 3)];
        entries.iter_mut().find(|row| row.0 == bad_name).unwrap().1 = "中";
        let idx = parse_index(&index_json(&entries));
        // No partial install plan is returned even if earlier valid files
        // had been constructed in the private local Vec.
        assert_invalid(plan(&v, Some(&idx)));
    }
    let idx = parse_index(&index_json(&[
        ("same/名称", &valid, 17),
        ("same/名称", "ab", 99),
    ]));
    assert_eq!(idx.objects.len(), 1);
    assert_eq!(idx.objects["same/名称"].hash, "ab");
    assert_eq!(idx.objects["same/名称"].size, 99);
    assert_invalid(plan(&v, Some(&idx)));
}
