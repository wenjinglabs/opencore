use super::*;
use health::inspect;
use serde_json::{json, Value};

#[path = "receipt_tests.rs"]
mod receipt_tests;

const ID: &str = "1.20.1";
const CLIENT: &str = ".minecraft/versions/1.20.1/1.20.1.jar";
const ASM: &str = ".minecraft/libraries/org/ow2/asm/asm/9.3/asm-9.3.jar";
const RECEIPT: &str = "opencore/repair/1.20.1.json";

fn write_file(file: &Path, data: impl AsRef<[u8]>) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    if file.is_file() {
        make_writable(file);
    }
    fs::write(file, data).unwrap();
}

fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in files {
        out.start_file(*name, SimpleFileOptions::default()).unwrap();
        out.write_all(data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

async fn installed() -> (TestDir, Downloader, MockServer) {
    let dir = TestDir::new();
    let server = MockServer::start().await;
    build_version_fixture(&server);
    let client = Downloader::with_default_config().unwrap();
    let request = remote_install_request(&dir.0, &server, None);
    resolve_and_install(&request, &client).await.unwrap();
    (dir, client, server)
}

fn java(root: &Path) {
    let home = root.join("runtime/extracted/jre-17");
    write_file(&home.join("bin/java"), b" java");
    write_file(&home.join("lib/server/libjvm.so"), b"vm");
}

#[tokio::test]
async fn only_verified_install_files_are_replaced_and_repair_is_idempotent() {
    let (dir, client, server) = installed().await;
    let root = &dir.0;
    java(root);
    let instance = root.join("instances/1.20.1");
    let donor = root.join("instances/copy");
    fs::rename(&instance, &donor).unwrap();
    resolve_and_install(&remote_install_request(root, &server, None), &client)
        .await
        .unwrap();
    let record = fs::read_to_string(root.join(RECEIPT)).unwrap();
    assert!(!record.contains("http://"));
    assert_eq!(
        serde_json::from_str::<Value>(&record).unwrap()["files"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let user_paths = [
        "saves/world/level.dat",
        "config/config.toml",
        "options.txt",
        "mods/my.jar.disabled",
    ];
    for path in user_paths {
        write_file(&instance.join(".minecraft").join(path), b"my file");
    }
    let client_path = instance.join(CLIENT);
    let asm = instance.join(ASM);
    let corrupt = b"CLIENT-jar-bytes"; // same length
    write_file(&client_path, corrupt);
    make_writable(&asm);
    fs::remove_file(&asm).unwrap();
    let observed = inspect(root, ID, None, &[], None).await;
    assert!(
        observed
            .iter()
            .any(|i| i.code == "FILE_MISSING" && i.detail.contains(ASM)),
        "{observed:?}"
    );
    assert!(observed
        .iter()
        .any(|i| i.code == "FILE_CORRUPT" && i.detail.contains(CLIENT)));
    assert!(!asm.exists());
    assert_eq!(fs::read(&client_path).unwrap(), corrupt);
    write_file(&donor.join(CLIENT), b"client-jar-BYTES");
    let before = server.request_count("/client.jar");
    let attempted = inspect(root, ID, None, &[], Some(&client)).await;
    assert!(attempted.iter().any(|i| i.code == "FILE_CORRUPT"));
    assert_eq!(fs::read(&client_path).unwrap(), corrupt);
    assert_eq!(fs::read(&asm).unwrap(), b"asm-jar-bytes");
    assert_eq!(server.request_count("/client.jar"), before);
    write_file(&donor.join(CLIENT), b"client-jar-bytes");
    let fixed = inspect(root, ID, None, &[], Some(&client)).await;
    assert_eq!(fixed.len(), 1, "{fixed:?}");
    assert_eq!(fixed[0].code, "FILE_REPAIRED");
    assert_eq!(fs::read(&client_path).unwrap(), b"client-jar-bytes");
    assert!(inspect(root, ID, None, &[], Some(&client)).await.is_empty());
    for path in user_paths {
        assert_eq!(
            fs::read(instance.join(".minecraft").join(path)).unwrap(),
            b"my file"
        );
    }
}

#[tokio::test]
async fn unsafe_receipts_and_stale_profiles_never_authorize_a_replacement() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    java(root);
    let instance = root.join("instances/1.20.1");
    let record = fs::read_to_string(root.join(RECEIPT)).unwrap();
    let save = instance.join(".minecraft/saves/my.jar");
    write_file(&save, b"original");
    for path in [
        ".minecraft/saves/my.jar",
        ".minecraft/libraries/../saves/my.jar",
        "../external.jar",
        ".minecraft/mods/my.jar",
    ] {
        write_file(&root.join(RECEIPT), record.replace(CLIENT, path));
        let result = inspect(root, ID, None, &[], Some(&client)).await;
        assert!(result.iter().any(|i| i.code == "RECEIPT_INVALID"));
        assert_eq!(fs::read(&save).unwrap(), b"original");
    }
    write_file(&root.join(RECEIPT), record);
    let profile = instance.join("launch-profile.json");
    write_file(
        &profile,
        format!("{}\n", fs::read_to_string(&profile).unwrap()),
    );
    assert!(inspect(root, ID, None, &[], Some(&client))
        .await
        .iter()
        .any(|i| i.code == "RECEIPT_INVALID"));
    fs::remove_file(root.join(RECEIPT)).unwrap();
    make_writable(&instance.join(ASM));
    fs::remove_file(instance.join(ASM)).unwrap();
    let result = inspect(root, ID, None, &[], Some(&client)).await;
    assert!(result
        .iter()
        .any(|i| i.code == "CLASSPATH_MISSING" && i.detail.contains(ASM)));
    assert!(!root.join(RECEIPT).exists());
    assert_eq!(
        inspect(root, "../bad", None, &[], None).await[0].code,
        "INVALID_INSTANCE"
    );
    fs::remove_file(instance.join("instance.json")).unwrap();
    assert_eq!(
        inspect(root, ID, None, &[], Some(&client)).await[0].code,
        "INSTANCE_MISSING"
    );
}

#[tokio::test]
async fn fabric_findings_include_dependencies_aliases_nested_jars_and_custom_directories() {
    let (dir, _client, _server) = installed().await;
    let root = &dir.0;
    java(root);
    let meta = root.join("instances/1.20.1/instance.json");
    let mut info: Value = serde_json::from_slice(&fs::read(&meta).unwrap()).unwrap();
    info["loader"] = json!("fabric");
    info["loaderVersion"] = json!("0.16.14");
    write_file(&meta, info.to_string());
    let custom = root.join("game");
    let mods = custom.join("mods");
    let nested = jar(&[(
        "fabric.mod.json",
        br#"{"id":"nested","provides":["alias"],"version":"2.0"}"#,
    )]);
    let main = jar(&[
        ("fabric.mod.json",br#"{"id":"sky","version":"1.2","depends":{"alias":"*","nested":">=2","minecraft":"1.19.*","java":">=17","fabricloader":">=0.16","water":"1.0"},"breaks":{"rain":"<3"},"jars":[{"file":"lib/child.jar"}]}"#),
        ("lib/child.jar",&nested),
    ]);
    write_file(&mods.join("sky.jar"), &main);
    write_file(&mods.join("sky.jar.disabled"), &main);
    let rain = jar(&[("fabric.mod.json", br#"{"id":"rain","version":"2.0"}"#)]);
    for name in ["a.jar", "b.jar"] {
        write_file(&mods.join(name), &rain);
    }
    write_file(&mods.join("forge.jar"), jar(&[("META-INF/mods.toml", b"")]));
    assert!(inspect(root, ID, None, &[], None).await.is_empty());
    let result = inspect(root, ID, Some(&custom), &[], None).await;
    assert_eq!(result.len(), 5, "{result:?}");
    assert!(result.iter().all(|i| i.level == "WARNING"));
    for (code, detail) in [
        ("DUPLICATE_MOD", "a.jar, b.jar"),
        ("MOD_CONFLICT", "rain"),
        ("LOADER_MISMATCH", "forge.jar"),
        ("MOD_DEPENDENCY_MISSING", "water"),
        ("MOD_VERSION_MISMATCH", "minecraft"),
    ] {
        assert!(
            result
                .iter()
                .any(|i| i.code == code && i.detail.contains(detail)),
            "{result:?}"
        );
    }
    assert_eq!(fs::read(mods.join("sky.jar")).unwrap(), main);
}

#[tokio::test]
async fn runtime_repair_is_opt_in_and_verifies_the_pack() {
    let (dir, client, server) = installed().await;
    let root = &dir.0;
    let archive = jar(&[("bin/java", b"java"), ("lib/server/libjvm.so", b"jvm")]);
    let manifest = json!({"packs":[{"id":"jre-17","version":"17","files":[{
        "path":"jre.zip","size":archive.len(),"sha256":sha256_hex(&archive),"urls":[server.url("/jre.zip")]
    }]}]});
    server.add_route("/jre.zip", archive);
    write_file(&root.join("runtime/packs.json"), manifest.to_string());
    let result = inspect(root, ID, None, &[], None).await;
    assert_eq!(result[0].code, "JAVA_MISSING");
    assert_eq!(server.request_count("/jre.zip"), 0);
    let result = inspect(root, ID, None, &[], Some(&client)).await;
    assert_eq!(result[0].code, "JAVA_REPAIRED", "{result:?}");
    assert!(inspect(root, ID, None, &[], Some(&client)).await.is_empty());
    assert_eq!(server.request_count("/jre.zip"), 1);
}

#[test]
fn previous_crash_uses_bounded_current_evidence_and_does_not_replay_old_reports() {
    let dir = TestDir::new();
    let root = &dir.0;
    let home = root.join("instances/1.20.1");
    write_file(&home.join("instance.json"), b"{}");
    let game = home.join(".minecraft");
    let latest = game.join("logs/latest.log");
    let crash = game.join("crash-reports/crash-01.txt");
    write_file(&crash, b"java.lang.UnsupportedClassVersionError: test");
    assert_eq!(
        health::diagnose_last(root, ID, None).unwrap().code,
        "JAVA_VERSION"
    );
    fs::OpenOptions::new()
        .write(true)
        .open(&crash)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000))
        .unwrap();
    write_file(
        &latest,
        format!(
            "NoClassDefFoundError: early{} normal exit",
            "x".repeat(70_000)
        ),
    );
    assert_eq!(health::diagnose_last(root, ID, None), None);
    write_file(
        &latest,
        format!(
            "{} java.lang.OutOfMemoryError: Java heap space",
            "x".repeat(70_000)
        ),
    );
    assert_eq!(
        health::diagnose_last(root, ID, None).unwrap().code,
        "JAVA_HEAP"
    );
    let custom = root.join("custom");
    write_file(
        &custom.join("hs_err_pid1.log"),
        b"Native memory allocation (mmap) failed",
    );
    assert_eq!(
        health::diagnose_last(root, ID, Some(&custom)).unwrap().code,
        "NATIVE_MEMORY"
    );
    assert_eq!(health::diagnose_last(root, "..", Some(&custom)), None);
    assert_eq!(
        health::diagnose_last(root, ID, Some(Path::new("relative"))),
        None
    );
}

#[tokio::test]
async fn a_modpack_override_wins_over_the_base_library_receipt() {
    let (dir, client, server) = installed().await;
    let root = &dir.0;
    java(root);
    let instance = root.join("instances/1.20.1");
    for name in [CLIENT, ASM] {
        make_writable(&instance.join(name));
        fs::remove_file(instance.join(name)).unwrap();
    }
    let replacement = jar(&[("test.class", b"intentionally different")]);
    server.add_route("/custom.jar", replacement.clone());
    let index = json!({
        "formatVersion":1,"game":"minecraft","versionId":ID,"name":"Override",
        "dependencies":{"minecraft":ID,"fabric-loader":"0.16.14"},
        "files":[{"path":ASM.trim_start_matches(".minecraft/"),"hashes":{"sha1":sha1_hex(&replacement)},
            "env":{"client":"required"},"downloads":[server.url("/custom.jar")],"fileSize":replacement.len()}]
    });
    let archive = root.join("test.mrpack");
    write_file(
        &archive,
        jar(&[
            ("modrinth.index.json", index.to_string().as_bytes()),
            ("client-overrides/versions/1.20.1/1.20.1.jar", &replacement),
        ]),
    );
    install_mrpack(&archive, root, &client, &ExtractOptions::default())
        .await
        .unwrap();
    let record = fs::read_to_string(root.join(RECEIPT)).unwrap();
    assert!(!record.contains(CLIENT) && !record.contains(ASM));
    let result = inspect(root, ID, None, &[], Some(&client)).await;
    assert!(result.is_empty(), "{result:?}");
    for name in [CLIENT, ASM] {
        assert_eq!(fs::read(instance.join(name)).unwrap(), replacement);
    }
}

#[tokio::test]
async fn many_optional_warnings_never_hide_a_late_required_file_or_block_a_complete_repair() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    java(root);
    let mut record: Value = serde_json::from_slice(&fs::read(root.join(RECEIPT)).unwrap()).unwrap();
    let files = record["files"].as_array_mut().unwrap();
    let donor = root.join("instances/copy");
    write_file(&donor.join("instance.json"), "{}");
    for i in 0..74 {
        let payload = format!("asset-{i}");
        let hash = sha1_hex(payload.as_bytes());
        let key = format!(".minecraft/assets/objects/{}/{hash}", &hash[..2]);
        write_file(&donor.join(&key), &payload);
        files.push(json!({"path":key,"size":payload.len(),"sha1":hash,"url":""}));
    }
    let key = ".minecraft/libraries/test/late.jar";
    let data = b"late";
    files.push(json!({"path":key,"size":data.len(),"sha1":sha1_hex(data),"url":""}));
    write_file(&root.join(RECEIPT), record.to_string());
    let result = inspect(root, ID, None, &[], None).await;
    assert_eq!(result[0].level, "ERROR");
    assert!(result[0].detail.contains(key));
    write_file(&donor.join(key), data);
    let result = inspect(root, ID, None, &[], Some(&client)).await;
    assert!(result.iter().all(|i| i.level == "REPAIRED"), "{result:?}");
    assert!(result
        .iter()
        .any(|i| i.code == "FILE_SUMMARY" && i.detail.contains("75")));
    assert!(inspect(root, ID, None, &[], None).await.is_empty());
}

#[tokio::test]
async fn preflight_and_launch_agree_on_legacy_and_newer_java_fallbacks() {
    let (dir, _, _) = installed().await;
    let root = &dir.0;
    let profile = root.join("instances/1.20.1/launch-profile.json");
    let mut data: Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
    data["javaMajor"] = json!(21);
    write_file(&profile, data.to_string());
    let mut record: Value = serde_json::from_slice(&fs::read(root.join(RECEIPT)).unwrap()).unwrap();
    record["profile"] = json!(sha1_hex(&fs::read(&profile).unwrap()));
    write_file(&root.join(RECEIPT), record.to_string());
    let legacy = root.join("runtime/jre-21/lib/server/libjvm.so");
    write_file(&legacy, b"jvm");
    assert!(inspect(root, ID, None, &[], None).await.is_empty());
    fs::remove_file(legacy).unwrap();
    java(root);
    assert_eq!(
        inspect(root, ID, None, &[], None).await[0].code,
        "JAVA_TOO_OLD"
    );
    let home = root.join("runtime/extracted/jre-25");
    write_file(&home.join("bin/java"), b"java");
    write_file(&home.join("lib/server/libjvm.so"), b"jvm");
    assert!(inspect(root, ID, None, &[], None).await.is_empty());
    let mut request = prepare_request(root);
    request.java_binary = None;
    assert_eq!(
        Path::new(&prepare_launch(&request).unwrap().java_binary),
        home.join("bin/java")
    );
}

fn fabric_instance(root: &Path) -> PathBuf {
    java(root);
    let home = root.join("instances").join(ID);
    let path = home.join("instance.json");
    let mut instance: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    instance["loader"] = json!("fabric");
    instance["loaderVersion"] = json!("0.16.14");
    write_file(&path, instance.to_string());
    home.join(".minecraft/mods")
}

#[tokio::test]
async fn warmup_reuses_unchanged_graph_and_detects_same_length_edits_and_removals() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    let mods = fabric_instance(root);
    let a = jar(&[(
        "fabric.mod.json",
        br#"{"id":"left","version":"1","depends":{"right":"1"}}"#,
    )]);
    let b = jar(&[("fabric.mod.json", br#"{"id":"right","version":"1"}"#)]);
    let changed = jar(&[("fabric.mod.json", br#"{"id":"right","version":"2"}"#)]);
    assert_eq!(b.len(), changed.len());
    write_file(&mods.join("a.jar"), &a);
    write_file(&mods.join("b.jar"), &b);
    let index = root.join("opencore/startup/1.20.1.json");
    assert!(inspect(root, ID, None, &[], None).await.is_empty());
    assert!(!index.exists());
    let cold = health::prewarm(root, ID).await;
    assert!(cold.published);
    assert_eq!(cold.mods_opened, 2);
    let mut stats = health::StartupStats::default();
    let findings = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(
        (stats.mods_opened, stats.mods_reused, stats.graph_reused),
        (0, 2, true)
    );
    let before = fs::metadata(mods.join("b.jar"))
        .unwrap()
        .modified()
        .unwrap();
    write_file(&mods.join("b.jar"), &changed);
    File::options()
        .write(true)
        .open(mods.join("b.jar"))
        .unwrap()
        .set_modified(before)
        .unwrap();
    let problems = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert_eq!(problems[0].code, "MOD_VERSION_MISMATCH");
    assert_eq!(
        (stats.mods_opened, stats.mods_reused, stats.graph_reused),
        (1, 1, false)
    );
    assert_eq!(
        health::inspect_launch(root, ID, None, &[], &client, &mut stats).await,
        problems
    );
    assert_eq!(
        (stats.mods_opened, stats.mods_reused, stats.graph_reused),
        (0, 2, false)
    );
    fs::remove_file(mods.join("b.jar")).unwrap();
    let problems = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert_eq!(problems[0].code, "MOD_DEPENDENCY_MISSING");
    assert!(!stats.graph_reused);
    write_file(&mods.join("b.jar"), b);
    assert!(
        health::inspect_launch(root, ID, None, &[], &client, &mut stats)
            .await
            .is_empty()
    );
    assert_eq!((stats.mods_opened, stats.mods_reused), (1, 1));
    write_file(&index, b"truncated");
    assert_eq!(health::prewarm(root, ID).await.mods_opened, 2);
    assert!(health::prewarm(root, ID).await.graph_reused);
}

#[tokio::test]
async fn warmup_resolves_cached_and_partial_fresh_nested_metadata_together() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    let mods = fabric_instance(root);
    let cached = jar(&[("fabric.mod.json", br#"{"id":"shared","version":"1"}"#)]);
    write_file(
        &mods.join("a.jar"),
        jar(&[
            (
                "fabric.mod.json",
                br#"{"id":"base","version":"1","jars":[{"file":"shared.jar"}]}"#,
            ),
            ("shared.jar", &cached),
        ]),
    );
    write_file(
        &mods.join("b.jar"),
        jar(&[(
            "fabric.mod.json",
            br#"{"id":"consumer","version":"1","depends":{"shared":"1","late":"1"}}"#,
        )]),
    );
    let late = jar(&[("fabric.mod.json", br#"{"id":"late","version":"1"}"#)]);
    write_file(
        &mods.join("c.jar"),
        jar(&[
            (
                "fabric.mod.json",
                br#"{"id":"provider","version":"1","jars":[{"file":"late.jar"}]}"#,
            ),
            ("late.jar", &late),
        ]),
    );
    assert_eq!(health::prewarm(root, ID).await.mods_opened, 3);
    assert!(health::prewarm(root, ID).await.graph_reused);
    let changed = jar(&[("fabric.mod.json", br#"{"id":"late","version":"2"}"#)]);
    write_file(
        &mods.join("c.jar"),
        jar(&[
            ("fabric.mod.json", br#"{"id":"provider","version":"1","jars":[{"file":"late.jar"},{"file":"missing.jar"}]}"#),
            ("late.jar", &changed),
        ]),
    );
    for _ in 0..2 {
        let mut stats = health::StartupStats::default();
        let findings = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
        assert_eq!(
            (stats.mods_opened, stats.mods_reused, stats.graph_reused),
            (1, 2, false)
        );
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(findings.iter().any(|i| i.code == "MOD_SCAN_PARTIAL"));
        assert!(findings
            .iter()
            .any(|i| i.code == "MOD_VERSION_MISMATCH" && i.detail.contains("late")));
    }
}

#[cfg(unix)]
#[tokio::test]
async fn warmup_keeps_distinct_non_utf8_mods_in_path_order() {
    use std::os::unix::ffi::OsStringExt;
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    let mods = fabric_instance(root);
    write_file(
        &mods.join("0.jar"),
        jar(&[("fabric.mod.json", br#"{"id":"base","version":"1"}"#)]),
    );
    for (byte, requirement) in [(0x80, "missing_first"), (0x81, "missing_second")] {
        let name = std::ffi::OsString::from_vec(vec![b'a', byte, b'.', b'j', b'a', b'r']);
        let info = json!({"id":"dup","version":"1","depends":{(requirement):"*"}});
        write_file(
            &mods.join(name),
            jar(&[("fabric.mod.json", info.to_string().as_bytes())]),
        );
    }
    assert_eq!(health::prewarm(root, ID).await.mods_opened, 3);
    let expected = inspect(root, ID, None, &[], None).await;
    assert_eq!(expected.len(), 3, "{expected:?}");
    assert_eq!(expected[0].code, "DUPLICATE_MOD");
    assert!(expected[1].detail.contains("missing_first"));
    assert!(expected[2].detail.contains("missing_second"));
    let mut stats = health::StartupStats::default();
    let observed = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert_eq!(observed, expected);
    assert_eq!(
        (stats.mods_opened, stats.mods_reused, stats.graph_reused),
        (2, 1, false)
    );
}

/// Repeat with the same build profile and host for a before/after comparison:
/// cargo test --locked --offline --release -p opencore-orchestrator warm_mod_graph_benchmark -- --ignored --nocapture --test-threads=1
#[tokio::test]
#[ignore = "timing benchmark; synthetic mod pack, no external network or game"]
async fn warm_mod_graph_benchmark() {
    use std::time::Instant;
    const MODS: usize = 192;
    const REPS: usize = 40;
    let (dir, _client, server) = installed().await;
    let root = &dir.0;
    let mods = fabric_instance(root);
    // The install fixture uses dummy bytes; replace its classpath with genuine
    // ZIPs and matching receipts to measure the normal warm graph fast path,
    // not repeated ZIP failures or index publication.
    let home = root.join("instances").join(ID);
    let archive = jar(&[("fixture", b"valid ZIP")]);
    let mut receipt: Value =
        serde_json::from_slice(&fs::read(root.join(RECEIPT)).unwrap()).unwrap();
    for path in [CLIENT, ASM] {
        write_file(&home.join(path), &archive);
        let entry = receipt["files"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e["path"] == path)
            .unwrap();
        entry["sha1"] = json!(sha1_hex(&archive));
        entry["size"] = json!(archive.len());
    }
    write_file(&root.join(RECEIPT), receipt.to_string());
    for i in 0..MODS {
        let mut depends = serde_json::Map::new();
        depends.insert("minecraft".to_string(), json!("1.20.*"));
        depends.insert("java".to_string(), json!(">=17"));
        depends.insert("fabricloader".to_string(), json!([">=0.16", "0.15.x"]));
        for offset in [1, 7, 13, 29] {
            depends.insert(
                format!("mod_{}", (i + offset) % MODS),
                json!([">=1.0 <2", "3.0"]),
            );
        }
        let mut info = json!({
            "id": format!("mod_{i}"),
            "version": "1.2.3",
            "environment": "client",
            "provides": [format!("alias_{i}"), format!("legacy_alias_{i}")],
            "breaks": {(format!("old_extension_{i}")): "<1.0"},
            "conflicts": {(format!("external_conflict_{i}")): [">=2.0", "1.5"]},
        });
        let archive = if i % 4 == 0 {
            info["jars"] = json!([{"file":"lib/nested.jar"}]);
            depends.insert(format!("nested_{i}"), json!("*"));
            let nested = json!({
                "id": format!("nested_{i}"),
                "version": "1.0.0",
                "provides": [format!("nested_alias_{i}")],
                "depends": {"minecraft":"1.20.*","java":">=17","fabricloader":">=0.16"},
                "breaks": {(format!("nested_old_{i}")): ["<1.0", ">5"]},
            });
            let nested = jar(&[("fabric.mod.json", nested.to_string().as_bytes())]);
            info["depends"] = Value::Object(depends);
            jar(&[
                ("fabric.mod.json", info.to_string().as_bytes()),
                ("lib/nested.jar", &nested),
            ])
        } else {
            info["depends"] = Value::Object(depends);
            jar(&[("fabric.mod.json", info.to_string().as_bytes())])
        };
        write_file(&mods.join(format!("mod_{i:03}.jar")), archive);
    }
    let cold = health::prewarm(root, ID).await;
    assert_eq!(
        (cold.mods_opened, cold.mods_reused, cold.published),
        (MODS, 0, true)
    );
    let index = root.join("opencore/startup/1.20.1.json");
    let expected = fs::read(&index).unwrap();
    drop(server); // the timed warm path operates entirely on local files
    for _ in 0..3 {
        let warmed = health::prewarm(root, ID).await;
        assert_eq!(
            (
                warmed.mods_opened,
                warmed.mods_reused,
                warmed.graph_reused,
                warmed.published
            ),
            (0, MODS, true, false)
        );
    }
    let mut durations = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let started = Instant::now();
        let warmed = health::prewarm(root, ID).await;
        durations.push(started.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(
            (
                warmed.mods_opened,
                warmed.mods_reused,
                warmed.graph_reused,
                warmed.published
            ),
            (0, MODS, true, false)
        );
    }
    assert_eq!(fs::read(&index).unwrap(), expected);
    durations.sort_by(|a, b| a.total_cmp(b));
    let median = (durations[REPS / 2 - 1] + durations[REPS / 2]) / 2.0;
    println!(
        "WARM_MOD_GRAPH mods={MODS} nested={} reps={REPS} cache_bytes={} median_ms={median:.3} p90_ms={:.3} min_ms={:.3} max_ms={:.3}",
        MODS / 4, expected.len(), durations[REPS*9/10-1], durations[0], durations[REPS-1],
    );
}

#[tokio::test]
async fn warmup_checks_profile_and_java_and_never_grants_repair_or_reuses_custom_mods() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    let mods = fabric_instance(root);
    let m = jar(&[(
        "fabric.mod.json",
        br#"{"id":"main","version":"1","depends":{"fabricloader":"0.16.14","java":"17"}}"#,
    )]);
    write_file(&mods.join("a.jar"), m);
    assert!(health::prewarm(root, ID).await.published);
    let mut stats = health::StartupStats::default();
    let other = root.join("custom");
    write_file(&other.join("mods/a.jar"), b"bad");
    let issues = health::inspect_launch(root, ID, Some(&other), &[], &client, &mut stats).await;
    assert_eq!(issues[0].code, "MOD_ARCHIVE_INVALID");
    assert_eq!(stats, health::StartupStats::default());
    assert!(health::prewarm(root, ID).await.graph_reused);
    let file = root.join("instances/1.20.1/instance.json");
    let new = fs::read_to_string(&file)
        .unwrap()
        .replace("0.16.14", "0.16.15");
    write_file(&file, new);
    let issues = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert!(!stats.graph_reused);
    assert_eq!(issues[0].code, "MOD_VERSION_MISMATCH");
    let jar = root.join("instances/1.20.1").join(CLIENT);
    write_file(&jar, b"CLIENT-jar-bytes");
    health::prewarm(root, ID).await;
    assert_eq!(fs::read(&jar).unwrap(), b"CLIENT-jar-bytes");
    assert!(inspect(root, ID, None, &[], None)
        .await
        .iter()
        .any(|i| i.code == "FILE_CORRUPT"));
    assert_eq!(
        health::prewarm(root, "../bad").await,
        health::StartupStats::default()
    );
}

#[tokio::test]
async fn warmup_caches_zip_checks_but_rejects_corrupt_replacement_and_incomplete_nested_mods() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    let mods = fabric_instance(root);
    let home = root.join("instances/1.20.1");
    fs::remove_file(root.join(RECEIPT)).unwrap();
    let archive = jar(&[("ok", b"yes")]);
    for path in [CLIENT, ASM] {
        write_file(&home.join(path), &archive);
    }
    let nested = jar(&[("fabric.mod.json", br#"{"id":"base","version":"1"}"#)]);
    let good = jar(&[
        (
            "fabric.mod.json",
            br#"{"id":"main","version":"1","depends":{"base":"1"},"jars":[{"file":"base.jar"}]}"#,
        ),
        ("base.jar", &nested),
    ]);
    write_file(&mods.join("a.jar"), good);
    let a = health::prewarm(root, ID).await;
    assert!(a.jars_checked >= 2);
    let b = health::prewarm(root, ID).await;
    assert_eq!(b.jars_reused, a.jars_checked);
    assert!(b.graph_reused);
    write_file(&home.join(ASM), vec![0; archive.len()]);
    write_file(
        &mods.join("b.jar"),
        jar(&[(
            "fabric.mod.json",
            br#"{"id":"extra","jars":[{"file":"absent.jar"}]}"#,
        )]),
    );
    for _ in 0..2 {
        let mut stats = health::StartupStats::default();
        let problems = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
        assert!(problems.iter().any(|i| i.code == "CLASSPATH_CORRUPT"));
        assert!(problems.iter().any(|i| i.code == "MOD_SCAN_PARTIAL"));
        assert_eq!(
            (stats.mods_reused, stats.mods_opened, stats.graph_reused),
            (1, 1, false)
        );
    }
}

#[tokio::test]
async fn warming_primes_only_installed_runtime_blobs_and_does_not_fetch_or_extract() {
    let (dir, client, server) = installed().await;
    let root = &dir.0;
    let archive = jar(&[("bin/java", b"java"), ("lib/server/libjvm.so", b"jvm")]);
    let hash = sha256_hex(&archive);
    let manifest = json!({"packs":[{"id":"jre-17","version":"17","files":[{
        "path":"jre.zip","size":archive.len(),"sha256":hash,"urls":[server.url("/jre.zip")]
    }]}]});
    server.add_route("/jre.zip", archive);
    write_file(&root.join("runtime/packs.json"), manifest.to_string());
    let stamp = root.join("runtime/verify-cache").join(&hash);
    let binary = root.join("runtime/extracted/jre-17/bin/java");
    assert_eq!(health::prewarm(root, ID).await.runtime_verified, 0);
    assert!(!stamp.exists() && !binary.exists());
    assert_eq!(server.request_count("/jre.zip"), 0);
    inspect(root, ID, None, &[], Some(&client)).await;
    assert!(binary.is_file());
    if stamp.exists() {
        fs::remove_file(&stamp).unwrap();
    }
    assert_eq!(health::prewarm(root, ID).await.runtime_verified, 1);
    assert!(stamp.is_file());
    let blob = root.join("runtime/blobs").join(hash);
    write_file(&blob, b"broken");
    assert_eq!(health::prewarm(root, ID).await.runtime_verified, 0);
    assert_eq!(fs::read(&blob).unwrap(), b"broken");
    assert_eq!(server.request_count("/jre.zip"), 1);
}

#[tokio::test]
async fn warmup_does_not_apply_forge_mod_compatibility_to_a_vanilla_instance() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    java(root);
    let home = root.join("instances/1.20.1");
    let path = home.join("instance.json");
    let mut instance: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    instance["loader"] = json!("forge");
    write_file(&path, instance.to_string());
    write_file(
        &home.join(".minecraft/mods/forge.jar"),
        jar(&[("META-INF/mods.toml", b"modLoader = 'javafml'")]),
    );
    assert_eq!(health::prewarm(root, ID).await.mods_opened, 1);
    assert!(health::prewarm(root, ID).await.graph_reused);
    instance["loader"] = Value::Null;
    write_file(&path, instance.to_string());
    let mut stats = health::StartupStats::default();
    let problems = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert!(problems.iter().any(|i| i.code == "LOADER_MISMATCH"));
    assert!(!stats.graph_reused);
}

#[tokio::test]
async fn warmup_keeps_verified_classpath_hints_across_launch_without_skipping_hashes() {
    let (dir, client, _server) = installed().await;
    let root = &dir.0;
    java(root);
    let home = root.join("instances/1.20.1");
    fs::create_dir_all(home.join(".minecraft/mods")).unwrap();
    let archive = jar(&[("client", b"one")]);
    let mut receipt: Value =
        serde_json::from_slice(&fs::read(root.join(RECEIPT)).unwrap()).unwrap();
    for path in [CLIENT, ASM] {
        write_file(&home.join(path), &archive);
        let entry = receipt["files"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e["path"] == path)
            .unwrap();
        entry["sha1"] = json!(sha1_hex(&archive));
        entry["size"] = json!(archive.len());
    }
    write_file(&root.join(RECEIPT), receipt.to_string());
    assert_eq!(health::prewarm(root, ID).await.jars_checked, 2);
    let mut stats = health::StartupStats::default();
    let issues = health::inspect_launch(root, ID, None, &[], &client, &mut stats).await;
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(health::prewarm(root, ID).await.jars_reused, 2);
    write_file(&home.join(CLIENT), jar(&[("client", b"two")]));
    // A valid ZIP with a new identity can be warmed but still fails its receipt.
    health::prewarm(root, ID).await;
    let issues = inspect(root, ID, None, &[], None).await;
    assert!(
        issues.iter().any(|i| i.code == "FILE_CORRUPT"),
        "{issues:?}"
    );
}
