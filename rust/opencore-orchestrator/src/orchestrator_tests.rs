use super::*;
use opencore_download::Downloader;
use opencore_extract::ExtractOptions;
use opencore_instance::InstanceMetadata;
use opencore_launch::{AccountInfo, RendererMetadata};
use opencore_loaders::LoaderDistribution;
use opencore_loaders::ResolvedProcessor;
use opencore_mojang::PlatformTarget;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[path = "health_tests.rs"]
mod health_tests;

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("opencore-orch-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        make_tree_writable(&self.0);
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_tree_writable(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                make_tree_writable(&entry.path());
            }
        }
    } else {
        make_writable(path);
    }
}

#[cfg(unix)]
fn make_writable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
}

#[cfg(not(unix))]
#[allow(clippy::permissions_set_readonly_false)]
fn make_writable(path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_readonly(false);
        let _ = fs::set_permissions(path, perms);
    }
}

type Routes = Arc<Mutex<Vec<(String, Vec<u8>)>>>;
type Hits = Arc<Mutex<Vec<String>>>;

struct MockServer {
    addr: std::net::SocketAddr,
    routes: Routes,
    hits: Hits,
    task: tokio::task::JoinHandle<()>,
}

impl MockServer {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let routes: Routes = Arc::new(Mutex::new(Vec::new()));
        let server_routes = Arc::clone(&routes);
        let hits: Hits = Arc::new(Mutex::new(Vec::new()));
        let server_hits = Arc::clone(&hits);
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let routes = Arc::clone(&server_routes);
                let hits = Arc::clone(&server_hits);
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 1024];
                    while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
                        match socket.read(&mut tmp).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&tmp[..n]),
                        }
                    }
                    let text = String::from_utf8_lossy(&buf);
                    let path = text
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    hits.lock().unwrap().push(path.to_string());
                    let body = routes
                        .lock()
                        .unwrap()
                        .iter()
                        .find(|(route, _)| route == path)
                        .map(|(_, body)| body.clone());
                    let response = match body {
                        Some(body) => {
                            let mut head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            )
                            .into_bytes();
                            head.extend_from_slice(&body);
                            head
                        }
                        None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                    };
                    let _ = socket.write_all(&response).await;
                    let _ = socket.flush().await;
                });
            }
        });
        Self {
            addr,
            routes,
            hits,
            task,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    fn request_count(&self, path: &str) -> usize {
        self.hits
            .lock()
            .unwrap()
            .iter()
            .filter(|requested| requested.as_str() == path)
            .count()
    }

    fn add_route(&self, path: &str, body: impl Into<Vec<u8>>) {
        let body = body.into();
        let mut routes = self.routes.lock().unwrap();
        routes.retain(|(route, _)| route != path);
        routes.push((path.to_string(), body));
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn sha1_hex(data: &[u8]) -> String {
    use sha1::{Digest as _, Sha1};
    let mut hasher = Sha1::new();
    hasher.update(data);
    hex_lower(&hasher.finalize())
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_lower(&hasher.finalize())
}

fn build_version_fixture(server: &MockServer) -> (String, String) {
    let asset_bytes = b"asset-bytes".to_vec();
    let asset_hash = sha1_hex(&asset_bytes);
    let asset_path = format!("/{}/{}", &asset_hash[..2], asset_hash);
    let asset_index_json = format!(
        r#"{{"objects":{{"icons/a.png":{{"hash":"{asset_hash}","size":{}}}}}}}"#,
        asset_bytes.len()
    );
    let client_bytes = b"client-jar-bytes".to_vec();
    let asm_bytes = b"asm-jar-bytes".to_vec();
    let client_url = server.url("/client.jar");
    let asm_url = server.url("/libraries/asm.jar");
    let asset_index_url = server.url("/asset-index.json");
    let version_url = server.url("/1.20.1.json");
    let version_json = format!(
        r#"{{
          "id":"1.20.1","type":"release","mainClass":"net.minecraft.client.main.Main","assets":"5",
          "assetIndex":{{"id":"5","sha1":"{index_sha1}","size":{index_size},"totalSize":{index_size},"url":"{asset_index_url}"}},
          "downloads":{{"client":{{"sha1":"{client_sha1}","size":{client_size},"url":"{client_url}"}}}},
          "libraries":[{{"name":"org.ow2.asm:asm:9.3","downloads":{{"artifact":{{"path":"org/ow2/asm/asm/9.3/asm-9.3.jar","sha1":"{asm_sha1}","size":{asm_size},"url":"{asm_url}"}}}}}}],
          "arguments":{{
            "jvm":["-Djava.library.path=${{natives_directory}}","-cp","${{classpath}}"],
            "game":["--username","${{auth_player_name}}","--version","${{version_name}}","--gameDir","${{game_directory}}","--assetsDir","${{assets_root}}","--assetIndex","${{assets_index_name}}","--uuid","${{auth_uuid}}","--accessToken","${{auth_access_token}}","--userType","${{user_type}}","--versionType","${{version_type}}"]
          }},
          "javaVersion":{{"component":"java-runtime-gamma","majorVersion":17}}
        }}"#,
        index_sha1 = sha1_hex(asset_index_json.as_bytes()),
        index_size = asset_index_json.len(),
        client_sha1 = sha1_hex(&client_bytes),
        client_size = client_bytes.len(),
        asm_sha1 = sha1_hex(&asm_bytes),
        asm_size = asm_bytes.len(),
    );
    let manifest_json = format!(
        r#"{{"latest":{{"release":"1.20.1","snapshot":"23w31a"}},"versions":[{{"id":"1.20.1","type":"release","url":"{version_url}"}}]}}"#
    );
    server.add_route("/asset-index.json", asset_index_json.clone());
    server.add_route("/1.20.1.json", version_json.clone());
    server.add_route("/manifest.json", manifest_json);
    server.add_route("/client.jar", client_bytes);
    server.add_route("/libraries/asm.jar", asm_bytes);
    server.add_route(&asset_path, asset_bytes);
    (version_json, asset_index_json)
}

fn prepare_request(root: &Path) -> LaunchPrepareRequest {
    LaunchPrepareRequest {
        root: root.to_string_lossy().into_owned(),
        version_id: "1.20.1".to_string(),
        account: AccountInfo::offline("Steve", "uuid-1"),
        native_library_dir: "/data/app/lib/arm64".to_string(),
        java_binary: Some("/data/runtime/jre-21/bin/java".to_string()),
        renderer: None,
        allow_renderer_fallback: true,
        runtime_root: None,
        extra_jvm_args: vec!["-Xss1m".to_string()],
        extra_game_args: vec![],
        extra_env: BTreeMap::new(),
        memory_mb: Some(1024),
        resolution: None,
        renderer_metadata: None,
        platform_abi: None,
        android_api: None,
        game_directory: None,
    }
}

fn remote_install_request(
    root: &Path,
    server: &MockServer,
    loader: Option<&str>,
) -> RemoteInstallRequest {
    RemoteInstallRequest {
        root: root.to_string_lossy().into_owned(),
        mc_version: "1.20.1".to_string(),
        loader: loader.map(str::to_string),
        loader_version: None,
        manifest_url: server.url("/manifest.json"),
        fabric_meta_url: server.url("/fabric/{mc_version}"),
        asset_base_url: server.url(""),
        forge_promotions_url: server.url("/forge/promotions_slim.json"),
        neoforge_versions_url: server.url("/neoforge/versions.json"),
        forge_installer_url: None,
        java_binary: None,
    }
}

#[tokio::test]
async fn android_balanced_memory_follows_game_directory_and_preserves_other_launches() {
    let server = MockServer::start().await;
    build_version_fixture(&server);
    let dir = TestDir::new();
    let downloader = Downloader::with_default_config().unwrap();
    let install = remote_install_request(&dir.0, &server, None);
    resolve_and_install(&install, &downloader).await.unwrap();

    let mut request = prepare_request(&dir.0);
    request.platform_abi = Some("x86_64".into());
    request.extra_jvm_args.push("-XX:+UseG1GC".into());
    request.memory_mb = None;
    let original = prepare_launch(&request).unwrap();
    let android = |value: &serde_json::Value| prepare_android_launch(&value.to_string()).unwrap();
    let mut json = serde_json::to_value(&request).unwrap();
    assert_eq!(android(&json), original);
    json["balancedMemory"] = serde_json::json!({
        "totalMb": 8192, "availableMb": 5100, "thresholdMb": 256, "low": false, "processors": 6
    });
    let game = dir.0.join("alternate");
    let mods = game.join("mods");
    fs::create_dir_all(mods.join("nested.jar")).unwrap();
    for n in 0..149 {
        fs::write(mods.join(format!("{n}.jar")), []).unwrap();
    }
    fs::write(mods.join("disabled.jar.disabled"), []).unwrap();
    fs::write(mods.join(".hidden.jar"), []).unwrap();
    json["gameDirectory"] = serde_json::json!(&game);
    assert!(android(&json).jvm_args.contains(&"-Xmx2048m".into()));
    fs::write(mods.join("last.JAR"), []).unwrap();
    assert!(android(&json).jvm_args.contains(&"-Xmx3072m".into()));
    json["balancedMemory"]["availableMb"] = 1200.into();
    let compact = android(&json);
    for arg in [
        "-Xmx1024m",
        "-XX:InitialHeapSize=128m",
        "-XX:MaxNewSize=48m",
    ] {
        assert!(compact.jvm_args.iter().any(|s| s == arg));
    }
    json["platformAbi"] = "arm64-v8a".into();
    let arm = android(&json);
    json["balancedMemory"] = serde_json::Value::Null;
    assert_eq!(arm, android(&json));
}

#[tokio::test]
async fn installs_vanilla_from_manifest_and_prepares_launch() {
    let server = MockServer::start().await;
    build_version_fixture(&server);
    let dir = TestDir::new();
    let downloader = Downloader::with_default_config().unwrap();
    let request = remote_install_request(&dir.0, &server, None);
    let report = resolve_and_install(&request, &downloader).await.unwrap();
    assert_eq!(report.id, "1.20.1");
    assert_eq!(report.files, 4);

    let instance_dir = dir.0.join("instances/1.20.1");
    assert!(instance_dir
        .join(".minecraft/versions/1.20.1/1.20.1.jar")
        .exists());
    assert!(instance_dir
        .join(".minecraft/libraries/org/ow2/asm/asm/9.3/asm-9.3.jar")
        .exists());
    let metadata: InstanceMetadata =
        serde_json::from_str(&fs::read_to_string(instance_dir.join("instance.json")).unwrap())
            .unwrap();
    assert_eq!(metadata.mc_version, "1.20.1");
    assert!(metadata.loader.is_none());

    let plan = prepare_launch(&prepare_request(&dir.0)).unwrap();
    let custom = dir.0.join("alternate");
    let mut json = serde_json::to_value(prepare_request(&dir.0)).unwrap();
    json["gameDirectory"] = serde_json::json!(custom);
    let alternate = prepare_launch(&serde_json::from_value(json).unwrap()).unwrap();
    assert_eq!(Path::new(&alternate.game_directory), custom);
    assert!(custom.is_dir());
    assert!(alternate.game_args.contains(&alternate.game_directory));
    let assets = alternate
        .game_args
        .windows(2)
        .find(|pair| pair[0] == "--assetsDir")
        .unwrap();
    assert_eq!(
        Path::new(&assets[1]),
        instance_dir.join(".minecraft/assets")
    );
    assert_eq!(plan.main_class, "net.minecraft.client.main.Main");
    assert_eq!(plan.classpath.len(), 2);
    assert!(plan.classpath[0].ends_with("1.20.1.jar"));
    assert!(plan.jvm_args.iter().any(|arg| arg == "-Xmx1024m"));
    assert!(plan
        .jvm_args
        .iter()
        .any(|arg| arg == "-Djna.library.path=/data/app/lib/arm64"));
    assert!(plan.game_args.contains(&"Steve".to_string()));
    assert!(plan.game_args.contains(&"5".to_string()));
    assert!(plan.env["LD_LIBRARY_PATH"].contains("/data/app/lib/arm64"));
}

#[tokio::test]
async fn installs_fabric_with_meta_and_selects_knot_client() {
    let server = MockServer::start().await;
    let (version_json, asset_index_json) = build_version_fixture(&server);
    let loader_bytes = b"fabric-loader-bytes".to_vec();
    let loader_sha1 = sha1_hex(&loader_bytes);
    let loader_size = loader_bytes.len();
    let meta_json = format!(
        r#"[{{"loader":{{"version":"0.16.10","stable":true}},"intermediary":{{"version":"1.20.1"}},"launcherMeta":{{"mainClass":{{"client":"net.fabricmc.loader.impl.launch.knot.KnotClient"}},"libraries":{{"common":[{{"name":"net.fabricmc:fabric-loader:0.16.10","url":"{base}/maven","sha1":"{loader_sha1}","size":{loader_size}}}],"client":[]}}}}}}]"#,
        base = server.url("")
    );
    server.add_route("/fabric/1.20.1", meta_json);
    server.add_route(
        "/maven/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar",
        loader_bytes,
    );
    let _ = (version_json, asset_index_json);

    let dir = TestDir::new();
    let downloader = Downloader::with_default_config().unwrap();
    let request = remote_install_request(&dir.0, &server, Some("fabric"));
    let report = resolve_and_install(&request, &downloader).await.unwrap();
    assert_eq!(report.id, "fabric-loader-0.16.10-1.20.1");
    let instance_dir = dir.0.join("instances").join(&report.id);
    let metadata: InstanceMetadata =
        serde_json::from_str(&fs::read_to_string(instance_dir.join("instance.json")).unwrap())
            .unwrap();
    assert_eq!(metadata.loader.as_deref(), Some("fabric"));
    assert_eq!(metadata.loader_version.as_deref(), Some("0.16.10"));
    assert!(instance_dir
        .join(".minecraft/libraries/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar")
        .exists());

    let mut prepare = prepare_request(&dir.0);
    prepare.version_id = report.id.clone();
    let plan = prepare_launch(&prepare).unwrap();
    assert_eq!(
        plan.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert!(plan
        .classpath
        .iter()
        .any(|entry| entry.ends_with("fabric-loader-0.16.10.jar")));
    assert_eq!(plan.classpath.len(), 3);
}

#[test]
fn fabric_plan_dedupes_maven_library_versions() {
    let version_json = r#"{
      "id":"1.21.8","type":"release","mainClass":"net.minecraft.client.main.Main","assets":"19",
      "downloads":{"client":{"sha1":"0000000000000000000000000000000000000000","size":1,"url":"https://example.invalid/client.jar"}},
      "libraries":[{"name":"org.ow2.asm:asm:9.6","downloads":{"artifact":{"path":"org/ow2/asm/asm/9.6/asm-9.6.jar","sha1":"0000000000000000000000000000000000000000","size":1,"url":"https://example.invalid/asm-9.6.jar"}}}],
      "arguments":{"jvm":[],"game":[]},
      "javaVersion":{"majorVersion":21}
    }"#;
    let meta_json = r#"[{
      "loader":{"version":"0.20.1","stable":true},"intermediary":{"version":"1.21.8"},
      "launcherMeta":{"mainClass":{"client":"net.fabricmc.loader.impl.launch.knot.KnotClient"},
        "libraries":{"common":[{"name":"org.ow2.asm:asm:9.10.1","url":"https://maven.fabricmc.net/","sha1":"0000000000000000000000000000000000000000","size":1}],"client":[]}}
    }]"#;
    let plan = build_fabric_install_plan(
        "1.21.8",
        Some("0.20.1"),
        meta_json,
        version_json,
        r#"{"objects":{}}"#,
        &PlatformTarget::android_arm64(),
        "https://resources.download.minecraft.net",
    )
    .unwrap();
    assert!(plan
        .launch_profile
        .classpath
        .iter()
        .any(|entry| entry.ends_with("asm-9.10.1.jar")));
    assert!(!plan
        .launch_profile
        .classpath
        .iter()
        .any(|entry| entry.ends_with("asm-9.6.jar")));
    assert!(plan
        .files
        .iter()
        .any(|file| file.path.ends_with("asm-9.10.1.jar")));
    assert!(!plan
        .files
        .iter()
        .any(|file| file.path.ends_with("asm-9.6.jar")));
}

#[tokio::test]
async fn installs_mrpack_files_and_overrides() {
    let server = MockServer::start().await;
    let mod_bytes = b"mod-jar-bytes".to_vec();
    server.add_route("/mods/example.jar", mod_bytes.clone());
    let index_json = format!(
        r#"{{
          "formatVersion":1,"game":"minecraft","versionId":"pack-1.0","name":"Example Pack",
          "files":[{{"path":"mods/example.jar","hashes":{{"sha1":"{sha1}"}},"env":{{"client":"required"}},"downloads":["{url}"],"fileSize":{size}}}],
          "dependencies":{{"minecraft":"1.20.1","fabric-loader":"0.16.10"}}
        }}"#,
        sha1 = sha1_hex(&mod_bytes),
        url = server.url("/mods/example.jar"),
        size = mod_bytes.len()
    );
    let dir = TestDir::new();
    let archive = dir.0.join("pack.mrpack");
    let file = File::create(&archive).unwrap();
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer.start_file("modrinth.index.json", options).unwrap();
    writer.write_all(index_json.as_bytes()).unwrap();
    writer
        .start_file("overrides/config/test.cfg", options)
        .unwrap();
    writer.write_all(b"enabled=true").unwrap();
    writer.finish().unwrap();

    let downloader = Downloader::with_default_config().unwrap();
    let report = install_mrpack(&archive, &dir.0, &downloader, &ExtractOptions::default())
        .await
        .unwrap();
    assert_eq!(report.id, "pack-1.0");
    assert_eq!(report.files, 2);
    let second = install_mrpack(&archive, &dir.0, &downloader, &ExtractOptions::default())
        .await
        .unwrap();
    // Existing sha1/sha512/size-valid mod files are skipped on reinstall.
    assert_eq!(second.files, 1);
    let instance_dir = dir.0.join("instances/pack-1.0");
    assert_eq!(
        fs::read(instance_dir.join(".minecraft/mods/example.jar")).unwrap(),
        mod_bytes
    );
    assert_eq!(
        fs::read(instance_dir.join(".minecraft/config/test.cfg")).unwrap(),
        b"enabled=true"
    );
    let metadata: InstanceMetadata =
        serde_json::from_str(&fs::read_to_string(instance_dir.join("instance.json")).unwrap())
            .unwrap();
    assert_eq!(metadata.mc_version, "1.20.1");
    assert_eq!(metadata.loader.as_deref(), Some("fabric"));
    assert_eq!(metadata.loader_version.as_deref(), Some("0.16.10"));
}

#[tokio::test]
async fn installs_mrpack_with_base_game_loader_and_mods() {
    let server = MockServer::start().await;
    build_version_fixture(&server);
    let loader_bytes = b"fabric-loader-bytes".to_vec();
    let loader_sha1 = sha1_hex(&loader_bytes);
    let loader_size = loader_bytes.len();
    let meta_json = format!(
        r#"[{{"loader":{{"version":"0.16.10","stable":true}},"intermediary":{{"version":"1.20.1"}},"launcherMeta":{{"mainClass":{{"client":"net.fabricmc.loader.impl.launch.knot.KnotClient"}},"libraries":{{"common":[{{"name":"net.fabricmc:fabric-loader:0.16.10","url":"{base}/maven","sha1":"{loader_sha1}","size":{loader_size}}}],"client":[]}}}}}}]"#,
        base = server.url("")
    );
    server.add_route("/fabric/1.20.1", meta_json);
    server.add_route(
        "/maven/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar",
        loader_bytes.clone(),
    );
    let mod_bytes = b"mod-jar-bytes".to_vec();
    server.add_route("/mods/example.jar", mod_bytes.clone());
    let index_json = format!(
        r#"{{
          "formatVersion":1,"game":"minecraft","versionId":"pack-1.0","name":"Example Pack",
          "files":[{{"path":"mods/example.jar","hashes":{{"sha1":"{sha1}"}},"env":{{"client":"required"}},"downloads":["{url}"],"fileSize":{size}}}],
          "dependencies":{{"minecraft":"1.20.1","fabric-loader":"0.16.10"}}
        }}"#,
        sha1 = sha1_hex(&mod_bytes),
        url = server.url("/mods/example.jar"),
        size = mod_bytes.len()
    );
    let dir = TestDir::new();
    let archive = dir.0.join("pack.mrpack");
    let file = File::create(&archive).unwrap();
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer.start_file("modrinth.index.json", options).unwrap();
    writer.write_all(index_json.as_bytes()).unwrap();
    writer
        .start_file("overrides/config/test.cfg", options)
        .unwrap();
    writer.write_all(b"enabled=true").unwrap();
    writer.finish().unwrap();

    let downloader = Downloader::with_default_config().unwrap();
    let template = remote_install_request(&dir.0, &server, Some("fabric"));
    let scanner = opencore_instance::InstanceScanner::new(&dir.0);
    server.add_route("/mods/example.jar", b"wrong".to_vec());
    let failure = resolve_and_install_mrpack_prepare_with_template(
        &archive,
        &dir.0,
        &downloader,
        template.clone(),
    )
    .await
    .unwrap_err();
    assert!(matches!(failure, OrchestratorError::Download(_)));
    assert!(scanner.scan().unwrap().is_empty());
    let saves = dir.0.join("instances/pack-1.0/.minecraft/saves");
    fs::create_dir_all(&saves).unwrap();
    fs::write(saves.join("world"), b"keep").unwrap();
    server.add_route("/mods/example.jar", mod_bytes.clone());
    let prepared =
        resolve_and_install_mrpack_prepare_with_template(&archive, &dir.0, &downloader, template)
            .await
            .unwrap();
    assert_eq!(scanner.scan().unwrap().len(), 1);
    assert_eq!(fs::read(saves.join("world")).unwrap(), b"keep");
    assert_eq!(prepared.version_id, "pack-1.0");
    assert!(prepared.pending_processors.is_empty());
    let instance_dir = dir.0.join("instances/pack-1.0");
    assert_eq!(
        fs::read(instance_dir.join(".minecraft/mods/example.jar")).unwrap(),
        mod_bytes
    );
    assert_eq!(
        fs::read(instance_dir.join(".minecraft/config/test.cfg")).unwrap(),
        b"enabled=true"
    );
    assert!(instance_dir
        .join(".minecraft/libraries/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar")
        .is_file());
    let profile: LaunchProfileFile = serde_json::from_str(
        &fs::read_to_string(instance_dir.join("launch-profile.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        profile.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    let metadata: InstanceMetadata =
        serde_json::from_str(&fs::read_to_string(instance_dir.join("instance.json")).unwrap())
            .unwrap();
    assert_eq!(metadata.id, "pack-1.0");
    assert_eq!(metadata.name, "Example Pack");
    assert_eq!(metadata.mc_version, "1.20.1");
    assert_eq!(metadata.loader.as_deref(), Some("fabric"));
    assert_eq!(metadata.loader_version.as_deref(), Some("0.16.10"));

    let mut launch = prepare_request(&dir.0);
    launch.version_id = "pack-1.0".to_string();
    let plan = prepare_launch(&launch).unwrap();
    assert_eq!(
        plan.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert!(plan
        .classpath
        .iter()
        .any(|entry| entry.ends_with("fabric-loader-0.16.10.jar")));

    let original = fs::read(&archive).unwrap();
    let other = TestDir::new();
    let template = remote_install_request(&other.0, &server, Some("fabric"));
    for invalid in ["", " ", ".", "..", "../escape", "a/b", "a:b", r"a\b"] {
        let result = resolve_and_install_mrpack_prepare_with_options(
            &archive,
            &other.0,
            &downloader,
            Some(template.clone()),
            Some(invalid),
        )
        .await;
        assert!(matches!(result, Err(OrchestratorError::Invalid(_))));
    }
    assert!(!other.0.join("instances").exists());
    let named = resolve_and_install_mrpack_prepare_with_options(
        &archive,
        &other.0,
        &downloader,
        Some(template),
        Some("mr-distinct"),
    )
    .await
    .unwrap();
    assert_eq!(named.version_id, "mr-distinct");
    let named_dir = other.0.join("instances/mr-distinct");
    let named_info: InstanceMetadata =
        serde_json::from_slice(&fs::read(named_dir.join("instance.json")).unwrap()).unwrap();
    assert_eq!(named_info.id, "mr-distinct");
    assert_eq!(named_info.name, metadata.name);
    assert_eq!(
        fs::read(named_dir.join(".minecraft/config/test.cfg")).unwrap(),
        b"enabled=true"
    );
    assert_eq!(
        fs::read(named_dir.join(".minecraft/mods/example.jar")).unwrap(),
        mod_bytes
    );
    let mut named_launch = prepare_request(&other.0);
    named_launch.version_id = named.version_id;
    assert_eq!(
        prepare_launch(&named_launch).unwrap().main_class,
        plan.main_class
    );
    assert_eq!(fs::read(&archive).unwrap(), original);
    assert!(!other.0.join("instances/pack-1.0").exists());

    // A failed repair must not leave an old commit record pointing to a broken pack.
    let jar = instance_dir.join(".minecraft/mods/example.jar");
    make_writable(&jar);
    fs::remove_file(jar).unwrap();
    server.add_route("/mods/example.jar", b"short".to_vec());
    let template = remote_install_request(&dir.0, &server, Some("fabric"));
    assert!(resolve_and_install_mrpack_prepare_with_template(
        &archive,
        &dir.0,
        &downloader,
        template
    )
    .await
    .is_err());
    assert!(scanner.scan().unwrap().is_empty());
    assert_eq!(fs::read(saves.join("world")).unwrap(), b"keep");
}

#[test]
fn builds_forge_plan_with_profile_and_processor_libraries() {
    // Pure fixture data with absolute URLs (no network is touched here).
    let asset_index_json = r#"{"objects":{}}"#;
    let base_version_json = r#"{
      "id":"1.20.1","mainClass":"net.minecraft.client.main.Main","assets":"5",
      "assetIndex":{"id":"5","url":"https://example.invalid/index.json"},
      "downloads":{"client":{"sha1":"aa","size":10,"url":"https://example.invalid/client.jar"}},
      "libraries":[{"name":"org.ow2.asm:asm:9.3","downloads":{"artifact":{"path":"org/ow2/asm/asm/9.3/asm-9.3.jar","sha1":"bb","size":10,"url":"https://libraries.minecraft.net/asm-9.3.jar"}}}],
      "arguments":{"jvm":["-Djava.library.path=${natives_directory}"],"game":["--username","${auth_player_name}"]}
    }"#;
    let forge_version_json = r#"{
      "id":"1.20.1-forge-47.3.0","inheritsFrom":"1.20.1",
      "mainClass":"cpw.mods.bootstraplauncher.BootstrapLauncher",
      "arguments":{"jvm":["-Dforge.launch=1"],"game":[]},
      "libraries":[{"name":"net.minecraftforge:fmlloader:1.20.1-47.3.0","downloads":{"artifact":{"path":"net/minecraftforge/fmlloader/1.20.1-47.3.0/fmlloader-1.20.1-47.3.0.jar","sha1":"cc","size":10,"url":"https://maven.minecraftforge.net/fmlloader.jar"}}}]
    }"#;
    let install_profile_json = r#"{
      "spec":1,"version":"47.3.0","minecraft":"1.20.1","json":"/version.json",
      "libraries":[{"name":"net.minecraftforge:installertools:1.3.2","downloads":{"artifact":{"path":"net/minecraftforge/installertools/1.3.2/installertools-1.3.2.jar","sha1":"dd","size":10,"url":"https://maven.minecraftforge.net/installertools.jar"}}}],
      "processors":[{"jar":"net.minecraftforge:jarsplitter:1.1.4","classpath":[],"args":[]}]
    }"#;
    let plan = build_forge_install_plan(
        base_version_json,
        forge_version_json,
        install_profile_json,
        asset_index_json,
        &PlatformTarget::android_arm64(),
        LoaderDistribution::MinecraftForge,
        "https://resources.download.minecraft.net",
    )
    .unwrap();
    assert_eq!(plan.id, "1.20.1-forge-47.3.0");
    assert_eq!(plan.loader.as_deref(), Some("forge"));
    assert_eq!(
        plan.launch_profile.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    let paths: Vec<&str> = plan.files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&".minecraft/libraries/org/ow2/asm/asm/9.3/asm-9.3.jar"));
    assert!(paths.contains(
        &".minecraft/libraries/net/minecraftforge/fmlloader/1.20.1-47.3.0/fmlloader-1.20.1-47.3.0.jar"
    ));
    assert!(paths.contains(
        &".minecraft/libraries/net/minecraftforge/installertools/1.3.2/installertools-1.3.2.jar"
    ));
    assert!(paths.contains(
        &".minecraft/libraries/net/minecraftforge/jarsplitter/1.1.4/jarsplitter-1.1.4.jar"
    ));
    assert!(plan
        .launch_profile
        .jvm_args
        .contains(&"-Dforge.launch=1".to_string()));

    let old = build_forge_install_plan(
        base_version_json,
        forge_version_json,
        &install_profile_json.replace("\"minecraft\":\"1.20.1\"", "\"minecraft\":\"1.19.4\""),
        asset_index_json,
        &PlatformTarget::android_arm64(),
        LoaderDistribution::MinecraftForge,
        "https://resources.download.minecraft.net",
    );
    assert!(old.is_err());
}

#[tokio::test]
async fn ensures_runtime_pack_from_manifest_file() {
    let server = MockServer::start().await;
    let payload = b"jvm-bytes".to_vec();
    let hash = sha256_hex(&payload);
    server.add_route("/jvm.bin", payload.clone());
    let dir = TestDir::new();
    let manifest_path = dir.0.join("packs.json");
    let manifest = format!(
        r#"{{"packs":[{{"id":"jre-21","version":"21","files":[{{"path":"lib/server/libjvm.so","sha256":"{hash}","size":{size},"urls":["{url}"]}}]}}]}}"#,
        size = payload.len(),
        url = server.url("/jvm.bin")
    );
    fs::write(&manifest_path, manifest).unwrap();
    let runtime_root = dir.0.join("runtime");
    let downloader = Downloader::with_default_config().unwrap();
    let report = ensure_runtime_pack(&runtime_root, &manifest_path, "jre-21", &downloader)
        .await
        .unwrap();
    assert_eq!(report.downloaded, 1);
    assert_eq!(report.bytes_downloaded, payload.len() as u64);
    let blob = runtime_root.join("blobs").join(&hash);
    assert_eq!(fs::read(&blob).unwrap(), payload);
    let err = ensure_runtime_pack(&runtime_root, &manifest_path, "jre-8", &downloader)
        .await
        .unwrap_err();
    assert!(matches!(err, OrchestratorError::Invalid(_)));
}

#[test]
fn prepare_launch_rejects_missing_instance() {
    let dir = TestDir::new();
    let err = prepare_launch(&prepare_request(&dir.0)).unwrap_err();
    assert!(matches!(err, OrchestratorError::Invalid(_)));
}

#[tokio::test]
async fn ensures_and_extracts_flat_runtime_manifest_from_remote_source() {
    let server = MockServer::start().await;
    // Build a minimal ZIP archive representing `lwjgl/3.3.3` (no .zip extension).
    let mut lwjgl_zip = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut lwjgl_zip);
        let mut writer = zip::ZipWriter::new(cursor);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("lwjgl.jar", opts).unwrap();
        std::io::Write::write_all(&mut writer, b"android-lwjgl-jar").unwrap();
        writer
            .start_file("natives/arm64-v8a/liblwjgl.so", opts)
            .unwrap();
        std::io::Write::write_all(&mut writer, b"elf-lwjgl").unwrap();
        writer.finish().unwrap();
    }
    let lwjgl_sha = sha256_hex(&lwjgl_zip);
    let gl4es_bytes = b"elf-gl4es".to_vec();
    let gl4es_sha = sha256_hex(&gl4es_bytes);

    let flat_manifest = format!(
        r#"{{
          "lwjgl/3.3.3": {{"path":"lwjgl/3.3.3","size":{},"sha256":"{lwjgl_sha}"}},
          "gl4es/libgl4es_114.so": {{"path":"blobs/{gl4es_sha}","size":{},"sha256":"{gl4es_sha}"}}
        }}"#,
        lwjgl_zip.len(),
        gl4es_bytes.len()
    );
    server.add_route("/runtime/manifest.json", flat_manifest);
    server.add_route("/runtime/lwjgl/3.3.3", lwjgl_zip);
    server.add_route(&format!("/runtime/blobs/{gl4es_sha}"), gl4es_bytes.clone());

    let dir = TestDir::new();
    let runtime_root = dir.0.join("runtime");
    let downloader = Downloader::with_default_config().unwrap();
    let sources = vec![server.url("/runtime/manifest.json")];

    let lwjgl =
        ensure_runtime_pack_from_sources(&runtime_root, "lwjgl-3.3", &sources, None, &downloader)
            .await
            .unwrap();
    assert_eq!(lwjgl.report.downloaded, 1);
    assert!(lwjgl.extracted_dir.join("lwjgl.jar").is_file());
    assert!(lwjgl
        .extracted_dir
        .join("natives/arm64-v8a/liblwjgl.so")
        .is_file());

    let jar = lwjgl.extracted_dir.join("lwjgl.jar");
    make_writable(&jar);
    fs::remove_file(&jar).unwrap();
    // Repair the extracted tree from the local CAS, without fetching the archive.
    let lwjgl_again =
        ensure_runtime_pack_from_sources(&runtime_root, "lwjgl-3.3", &sources, None, &downloader)
            .await
            .unwrap();
    assert!(jar.is_file());
    assert_eq!(lwjgl_again.report.downloaded, 0);
    assert_eq!(lwjgl_again.report.reused, 1);

    let gl4es = ensure_runtime_pack_from_sources(
        &runtime_root,
        "renderer-gl4es",
        &sources,
        None,
        &downloader,
    )
    .await
    .unwrap();
    assert_eq!(
        fs::read(gl4es.extracted_dir.join("libgl4es_114.so")).unwrap(),
        gl4es_bytes
    );
}

#[tokio::test]
async fn runtime_manifest_cache_skips_network_when_fresh_and_refreshes_when_stale() {
    let server = MockServer::start().await;
    let manifest_path = "/runtime/manifest.json";
    let payload_v1 = b"jna-v1".to_vec();
    let hash_v1 = sha256_hex(&payload_v1);
    server.add_route(
        manifest_path,
        format!(
            r#"{{"jna/5.13.0/libjnidispatch.so":{{"path":"blobs/{hash_v1}","size":{},"sha256":"{hash_v1}"}}}}"#,
            payload_v1.len()
        ),
    );
    server.add_route(&format!("/runtime/blobs/{hash_v1}"), payload_v1.clone());

    let dir = TestDir::new();
    let runtime_root = dir.0.join("runtime");
    let downloader = Downloader::with_default_config().unwrap();
    let sources = vec![server.url(manifest_path)];

    let first = ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
        .await
        .unwrap();
    assert_eq!(first.report.downloaded, 1);
    assert_eq!(server.request_count(manifest_path), 1);

    let switched = vec![server.url("/other/manifest.json")];
    assert!(
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &switched, None, &downloader)
            .await
            .is_err()
    );
    let path = first.extracted_dir.join("5.13.0/libjnidispatch.so");
    make_writable(&path);
    fs::remove_file(&path).unwrap();

    // A warm launch reuses the fresh manifest cache and never hits the network.
    let second =
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
            .await
            .unwrap();
    assert_eq!(second.report.downloaded, 0);
    assert_eq!(fs::read(&path).unwrap(), payload_v1);
    assert_eq!(server.request_count(manifest_path), 1);

    // Expire the cache; the next call refreshes the manifest and updates the pack.
    let cache_json = runtime_root.join("manifest-cache.json");
    let cache_file = fs::OpenOptions::new()
        .write(true)
        .open(&cache_json)
        .unwrap();
    cache_file
        .set_times(
            fs::FileTimes::new()
                .set_modified(SystemTime::now() - Duration::from_secs(48 * 60 * 60)),
        )
        .unwrap();
    drop(cache_file);

    let payload_v2 = b"jna-v2".to_vec();
    let hash_v2 = sha256_hex(&payload_v2);
    server.add_route(
        manifest_path,
        format!(
            r#"{{"jna/5.13.0/libjnidispatch.so":{{"path":"blobs/{hash_v2}","size":{},"sha256":"{hash_v2}"}}}}"#,
            payload_v2.len()
        ),
    );
    server.add_route(&format!("/runtime/blobs/{hash_v2}"), payload_v2.clone());

    let third = ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
        .await
        .unwrap();
    assert_eq!(third.report.downloaded, 1);
    assert_eq!(server.request_count(manifest_path), 2);
    assert_eq!(
        fs::read(runtime_root.join("extracted/jna/5.13.0/libjnidispatch.so")).unwrap(),
        payload_v2
    );

    // The refreshed manifest cache is now fresh again and stays offline.
    let fourth =
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
            .await
            .unwrap();
    assert_eq!(fourth.report.downloaded, 0);
    assert_eq!(server.request_count(manifest_path), 2);
}

fn jna_runtime_manifest(payload: &[u8]) -> String {
    let hash = sha256_hex(payload);
    format!(
        r#"{{"jna/5.13.0/libjnidispatch.so":{{"path":"blobs/{hash}","size":{},"sha256":"{hash}"}}}}"#,
        payload.len()
    )
}

fn serve_jna_runtime(server: &MockServer, payload: &[u8]) {
    server.add_route("/runtime/manifest.json", jna_runtime_manifest(payload));
    server.add_route(
        &format!("/runtime/blobs/{}", sha256_hex(payload)),
        payload.to_vec(),
    );
}

#[tokio::test]
async fn runtime_manifest_cache_respects_mirror_order_and_offline_scope() {
    let a = MockServer::start().await;
    let b = MockServer::start().await;
    let manifest = "/runtime/manifest.json";
    serve_jna_runtime(&a, b"jna-from-a");
    serve_jna_runtime(&b, b"jna-from-b");

    let dir = TestDir::new();
    let runtime_root = dir.0.join("runtime");
    let downloader = Downloader::with_default_config().unwrap();
    let ab = vec![a.url(manifest), b.url(manifest)];
    let ba = vec![b.url(manifest), a.url(manifest)];

    let first = ensure_runtime_pack_from_sources(&runtime_root, "jna", &ab, None, &downloader)
        .await
        .unwrap();
    let native = first.extracted_dir.join("5.13.0/libjnidispatch.so");
    assert_eq!(fs::read(&native).unwrap(), b"jna-from-a");
    assert_eq!(a.request_count(manifest), 1);
    assert_eq!(b.request_count(manifest), 0);

    // The old winning source is still in the candidate list, but its priority
    // changed. The warm cache must not suppress the newly preferred mirror.
    let second = ensure_runtime_pack_from_sources(&runtime_root, "jna", &ba, None, &downloader)
        .await
        .unwrap();
    assert_eq!(fs::read(&native).unwrap(), b"jna-from-b");
    assert_eq!(second.report.downloaded, 1);
    assert_eq!(a.request_count(manifest), 1);
    assert_eq!(b.request_count(manifest), 1);

    // Unchanged priority can still use a fresh cache and existing CAS files.
    let warm = ensure_runtime_pack_from_sources(&runtime_root, "jna", &ba, None, &downloader)
        .await
        .unwrap();
    assert_eq!(warm.report.downloaded, 0);
    assert_eq!(fs::read(&native).unwrap(), b"jna-from-b");
    assert_eq!(a.request_count(manifest), 1);
    assert_eq!(b.request_count(manifest), 1);

    // A stale record can be reused when the network sources fail, but only for
    // the exact same order. Mock malformed manifests avoid real network use.
    let cache = runtime_root.join("manifest-cache.json");
    fs::OpenOptions::new()
        .write(true)
        .open(&cache)
        .unwrap()
        .set_times(
            fs::FileTimes::new()
                .set_modified(SystemTime::now() - Duration::from_secs(48 * 60 * 60)),
        )
        .unwrap();
    a.add_route(manifest, "not a catalog".as_bytes().to_vec());
    b.add_route(manifest, "not a catalog".as_bytes().to_vec());
    let offline = ensure_runtime_pack_from_sources(&runtime_root, "jna", &ba, None, &downloader)
        .await
        .unwrap();
    assert_eq!(offline.report.downloaded, 0);
    assert_eq!(fs::read(&native).unwrap(), b"jna-from-b");
    assert_eq!(a.request_count(manifest), 2);
    assert_eq!(b.request_count(manifest), 2);

    assert!(
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &ab, None, &downloader)
            .await
            .is_err()
    );
    assert_eq!(a.request_count(manifest), 3);
    assert_eq!(b.request_count(manifest), 3);
    // Rejecting an incompatible catalog must not destroy an installed pack.
    assert_eq!(fs::read(&native).unwrap(), b"jna-from-b");
}

#[tokio::test]
async fn runtime_manifest_cache_rejects_legacy_and_torn_records() {
    let server = MockServer::start().await;
    let manifest = "/runtime/manifest.json";
    let source = server.url(manifest);
    let sources = vec![source.clone()];
    let dir = TestDir::new();
    let runtime_root = dir.0.join("runtime");
    fs::create_dir_all(&runtime_root).unwrap();

    // A legacy three-file cache cannot establish the complete mirror order.
    // Even a seemingly valid, fresh set must be refreshed once.
    let legacy = b"old-jna";
    serve_jna_runtime(&server, legacy);
    fs::write(
        runtime_root.join("manifest-cache.json"),
        jna_runtime_manifest(legacy),
    )
    .unwrap();
    fs::write(runtime_root.join("manifest-cache.url"), &source).unwrap();
    fs::write(
        runtime_root.join("manifest-cache.base"),
        server.url("/runtime/"),
    )
    .unwrap();
    serve_jna_runtime(&server, b"new-jna");

    let downloader = Downloader::with_default_config().unwrap();
    let fresh = ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
        .await
        .unwrap();
    let native = fresh.extracted_dir.join("5.13.0/libjnidispatch.so");
    assert_eq!(fs::read(&native).unwrap(), b"new-jna");
    assert_eq!(server.request_count(manifest), 1);

    // A complete cache record with a mismatched selected URL cannot supply a
    // base for its relative blob paths. Refuse it even if the CAS is warm.
    let cache_path = runtime_root.join("manifest-cache.json");
    let record = fs::read(&cache_path).unwrap();
    let mut wrong: serde_json::Value = serde_json::from_slice(&record).unwrap();
    wrong["url"] = serde_json::Value::String(server.url("/wrong/manifest.json"));
    fs::write(&cache_path, serde_json::to_vec(&wrong).unwrap()).unwrap();
    server.add_route(manifest, b"invalid catalog".to_vec());
    assert!(
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
            .await
            .is_err()
    );

    // A truncated record is also rejected; legacy sidecars cannot rescue it.
    fs::write(&cache_path, b"{\"version\":1,\"candidates\":[").unwrap();
    assert!(
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
            .await
            .is_err()
    );
    assert_eq!(server.request_count(manifest), 3);
    assert_eq!(fs::read(&native).unwrap(), b"new-jna");

    // Next valid response repairs the record; CAS data can remain intact.
    serve_jna_runtime(&server, b"new-jna");
    let repaired =
        ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
            .await
            .unwrap();
    assert_eq!(repaired.report.downloaded, 0);
    assert_eq!(server.request_count(manifest), 4);
    let warm = ensure_runtime_pack_from_sources(&runtime_root, "jna", &sources, None, &downloader)
        .await
        .unwrap();
    assert_eq!(warm.report.downloaded, 0);
    assert_eq!(server.request_count(manifest), 4);
}

#[tokio::test]
async fn batch_runtime_pack_prefetch_loads_manifest_once_and_isolates_errors() {
    let server = MockServer::start().await;
    let manifest_path = "/runtime/manifest.json";
    let jna_payload = b"jna-batch".to_vec();
    let jna_hash = sha256_hex(&jna_payload);
    let gl4es_payload = b"gl4es-batch".to_vec();
    let gl4es_hash = sha256_hex(&gl4es_payload);
    server.add_route(
        manifest_path,
        format!(
            r#"{{
              "jna/5.13.0/libjnidispatch.so":{{"path":"blobs/{jna_hash}","size":{},"sha256":"{jna_hash}"}},
              "gl4es/libgl4es_114.so":{{"path":"blobs/{gl4es_hash}","size":{},"sha256":"{gl4es_hash}"}}
            }}"#,
            jna_payload.len(),
            gl4es_payload.len()
        ),
    );
    server.add_route(&format!("/runtime/blobs/{jna_hash}"), jna_payload.clone());
    server.add_route(
        &format!("/runtime/blobs/{gl4es_hash}"),
        gl4es_payload.clone(),
    );

    let dir = TestDir::new();
    let runtime_root = dir.0.join("runtime");
    let downloader = Downloader::with_default_config().unwrap();
    let sources = vec![server.url(manifest_path)];
    let keys = vec![
        "jna".to_string(),
        "renderer-gl4es".to_string(),
        "jre-8".to_string(),
    ];
    let results =
        ensure_runtime_packs_from_sources(&runtime_root, &keys, &sources, None, &downloader)
            .await
            .unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].as_ref().unwrap().report.downloaded, 1);
    assert!(results[0]
        .as_ref()
        .unwrap()
        .extracted_dir
        .join("5.13.0/libjnidispatch.so")
        .is_file());
    assert_eq!(results[1].as_ref().unwrap().report.downloaded, 1);
    assert_eq!(
        fs::read(
            results[1]
                .as_ref()
                .unwrap()
                .extracted_dir
                .join("libgl4es_114.so")
        )
        .unwrap(),
        gl4es_payload
    );
    assert!(results[2]
        .as_ref()
        .unwrap_err()
        .contains("unknown runtime pack"));
    assert_eq!(server.request_count(manifest_path), 1);
}

#[test]
fn prepare_launch_replaces_desktop_lwjgl_and_injects_renderer_overlay() {
    let dir = TestDir::new();
    let instance_dir = dir.0.join("instances/1.20.1-fabric");
    fs::create_dir_all(instance_dir.join(".minecraft")).unwrap();
    fs::create_dir_all(instance_dir.join("natives")).unwrap();
    let meta = InstanceMetadata {
        id: "1.20.1-fabric".to_string(),
        name: "1.20.1-fabric".to_string(),
        mc_version: "1.20.1".to_string(),
        loader: Some("fabric".to_string()),
        loader_version: Some("0.16.10".to_string()),
    };
    fs::write(
        instance_dir.join("instance.json"),
        serde_json::to_string_pretty(&meta).unwrap(),
    )
    .unwrap();
    let profile = LaunchProfileFile {
        main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
        jvm_args: vec![
            "-Djava.library.path=${natives_directory}".to_string(),
            "-cp".to_string(),
            "${classpath}".to_string(),
        ],
        game_args: vec!["--username".to_string(), "${auth_player_name}".to_string()],
        assets_index_name: "5".to_string(),
        classpath: vec![
            ".minecraft/libraries/org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar".to_string(),
            ".minecraft/libraries/org/lwjgl/lwjgl-glfw/3.3.1/lwjgl-glfw-3.3.1.jar".to_string(),
            ".minecraft/libraries/org/ow2/asm/asm/9.7/asm-9.7.jar".to_string(),
            ".minecraft/libraries/net/java/dev/jna/jna-platform/5.14.0/jna-platform-5.14.0.jar"
                .to_string(),
            ".minecraft/libraries/net/java/dev/jna/jna/5.14.0/jna-5.14.0.jar".to_string(),
            ".minecraft/versions/1.20.1/1.20.1.jar".to_string(),
        ],
        java_major: Some(17),
    };
    fs::write(
        instance_dir.join("launch-profile.json"),
        serde_json::to_string_pretty(&profile).unwrap(),
    )
    .unwrap();

    // Populate extracted Android runtime packs.
    let extracted = dir.0.join("runtime/extracted");
    fs::create_dir_all(extracted.join("jre-17/bin")).unwrap();
    fs::create_dir_all(extracted.join("jre-17/lib/server")).unwrap();
    fs::write(extracted.join("jre-17/bin/java"), b"elf").unwrap();
    fs::create_dir_all(extracted.join("lwjgl-3.3/natives/arm64-v8a")).unwrap();
    fs::write(extracted.join("lwjgl-3.3/lwjgl.jar"), b"jar").unwrap();
    fs::write(
        extracted.join("lwjgl-3.3/lwjgl-3.3.3-merged-modules.jar"),
        b"jar",
    )
    .unwrap();
    fs::write(extracted.join("lwjgl-3.3/lwjgl-lwjglx.jar"), b"jar").unwrap();
    fs::create_dir_all(extracted.join("renderer-gl4es")).unwrap();
    fs::write(extracted.join("renderer-gl4es/libgl4es_114.so"), b"so").unwrap();
    fs::create_dir_all(extracted.join("openal")).unwrap();
    fs::create_dir_all(extracted.join("jna/5.14.0")).unwrap();
    fs::write(extracted.join("jna/5.14.0/libjnidispatch.so"), b"jna-5.14").unwrap();
    fs::create_dir_all(extracted.join("jna/5.13.0")).unwrap();
    fs::write(extracted.join("jna/5.13.0/libjnidispatch.so"), b"jna-5.13").unwrap();

    let request = LaunchPrepareRequest {
        root: dir.0.to_string_lossy().into_owned(),
        version_id: "1.20.1-fabric".to_string(),
        account: AccountInfo::offline("Steve", "uuid-1"),
        native_library_dir: "/data/app/lib/arm64".to_string(),
        java_binary: None,
        renderer: Some("gl4es".to_string()),
        allow_renderer_fallback: true,
        runtime_root: None,
        extra_jvm_args: vec![],
        extra_game_args: vec![],
        extra_env: BTreeMap::new(),
        memory_mb: Some(1536),
        resolution: Some((1280, 720)),
        renderer_metadata: None,
        platform_abi: None,
        android_api: None,
        game_directory: None,
    };
    let mut strict = request.clone();
    strict.allow_renderer_fallback = false;
    assert!(prepare_launch(&strict).is_ok());
    let plan = prepare_launch(&request).unwrap();
    assert!(Path::new(&plan.java_binary).ends_with(Path::new("jre-17").join("bin").join("java")));
    // Desktop LWJGL jars replaced by Android LWJGL jars.
    assert!(!plan.classpath.iter().any(|p| p.contains("lwjgl-3.3.1")));
    assert!(!plan
        .classpath
        .iter()
        .any(|p| p.contains("lwjgl-glfw-3.3.1")));
    assert!(plan
        .classpath
        .iter()
        .any(|p| p.ends_with("lwjgl-3.3.3-merged-modules.jar")));
    assert!(plan.classpath.iter().any(|p| p.ends_with("lwjgl.jar")));
    assert!(!plan
        .classpath
        .iter()
        .any(|p| p.ends_with("lwjgl-lwjglx.jar")));
    assert!(plan.classpath.iter().any(|p| p.ends_with("asm-9.7.jar")));
    assert!(plan.classpath.iter().any(|p| p.ends_with("1.20.1.jar")));
    // Native library paths + renderer env vars wired.
    assert_eq!(
        plan.env.get("LIBGL_NAME").map(String::as_str),
        Some("libgl4es_114.so")
    );
    assert_eq!(plan.env.get("LIBGL_ES").map(String::as_str), Some("3"));
    assert_eq!(plan.env.get("LIBGL_GL").map(String::as_str), Some("31"));
    assert_eq!(
        plan.env.get("LIBGL_USE_MC_COLOR").map(String::as_str),
        Some("1")
    );
    assert!(plan.ld_library_path.contains("renderer-gl4es"));
    assert!(plan.ld_library_path.contains("openal"));
    assert!(
        plan.ld_library_path.contains("natives/arm64-v8a")
            || plan.ld_library_path.contains("natives\\arm64-v8a")
    );
    assert!(plan
        .jvm_args
        .iter()
        .any(|a| a.starts_with("-Dorg.lwjgl.librarypath=") && a.contains("renderer-gl4es")));
    assert!(plan
        .jvm_args
        .iter()
        .any(|a| a == "-Dorg.lwjgl.opengl.libname=libgl4es_114.so"));
    assert!(plan.jvm_args.iter().any(|a| {
        let normalized = a.replace('\\', "/");
        normalized.starts_with("-Djna.library.path=")
            && normalized.contains("/data/app/lib/arm64")
            && normalized.contains("jna/5.14.0")
    }));
    assert!(!plan.jvm_args.iter().any(|a| {
        let normalized = a.replace('\\', "/");
        normalized.contains("jna/5.13.0") || normalized.contains("jna/platform-")
    }));
    assert!(plan
        .jvm_args
        .iter()
        .any(|arg| arg.starts_with("-Djava.io.tmpdir=")));

    // Missing requested renderer falls back to the extracted gl4es pack.
    let mut fallback_request = request.clone();
    fallback_request.renderer = Some("angle".to_string());
    let fallback_plan = prepare_launch(&fallback_request).unwrap();
    assert_eq!(
        fallback_plan
            .env
            .get("OPENCORE_RENDERER")
            .map(String::as_str),
        Some("gl4es")
    );
    assert_eq!(
        fallback_plan.env.get("LIBGL_NAME").map(String::as_str),
        Some("libgl4es_114.so")
    );
    // Strict mode must fail before JNI starts a JVM with no renderer.
    fallback_request.allow_renderer_fallback = false;
    assert!(
        matches!(prepare_launch(&fallback_request), Err(OrchestratorError::Invalid(reason)) if reason.contains("angle"))
    );
}

#[test]
fn renderer_matrix_selects_requested_pack_and_falls_back() {
    let dir = TestDir::new();
    let root = dir.0.join("runtime");
    let extracted = root.join("extracted");
    fs::create_dir_all(extracted.join("renderer-gl4es")).unwrap();
    fs::write(extracted.join("renderer-gl4es/libgl4es_114.so"), b"so").unwrap();
    fs::create_dir_all(extracted.join("renderer-mobileglues")).unwrap();
    fs::write(
        extracted.join("renderer-mobileglues/libmobileglues.so"),
        b"so",
    )
    .unwrap();
    fs::create_dir_all(extracted.join("renderer-angle")).unwrap();
    fs::write(extracted.join("renderer-angle/libGLESv2_angle.so"), b"so").unwrap();
    // An empty pack directory (no `.so` files) must not be considered usable.
    fs::create_dir_all(extracted.join("renderer-zink")).unwrap();
    let java = dir.0.join("missing/bin/java");

    let requested =
        discover_android_runtime_overlay(&root, &java, Some("gl4es"), true, None, false).unwrap();
    assert_eq!(requested.renderer.as_deref(), Some("gl4es"));
    assert!(requested
        .native_dirs
        .iter()
        .any(|p| p.ends_with("renderer-gl4es")));

    let auto = discover_android_runtime_overlay(&root, &java, None, false, None, false).unwrap();
    assert_eq!(auto.renderer.as_deref(), Some("mobileglues"));

    // Missing requested pack falls back through the matrix by priority.
    let fallback =
        discover_android_runtime_overlay(&root, &java, Some("turnip"), true, None, false).unwrap();
    assert_eq!(fallback.renderer.as_deref(), Some("mobileglues"));
    assert!(fallback
        .native_dirs
        .iter()
        .any(|p| p.ends_with("renderer-mobileglues")));

    // Empty directory is skipped in favor of the next usable pack.
    let empty_pack =
        discover_android_runtime_overlay(&root, &java, Some("zink"), true, None, false).unwrap();
    assert_eq!(empty_pack.renderer.as_deref(), Some("mobileglues"));

    // Explicit requested pack wins when usable, even with fallback enabled.
    let angle =
        discover_android_runtime_overlay(&root, &java, Some("angle"), true, None, false).unwrap();
    assert_eq!(angle.renderer.as_deref(), Some("angle"));

    // Fallback disabled: no substitution when the requested pack is missing.
    assert!(
        discover_android_runtime_overlay(&root, &java, Some("turnip"), false, None, false)
            .is_none()
    );
    assert!(
        discover_android_runtime_overlay(&root, &java, Some("zink"), false, None, false).is_none()
    );
    let strict_angle =
        discover_android_runtime_overlay(&root, &java, Some("angle"), false, None, false).unwrap();
    assert_eq!(strict_angle.renderer.as_deref(), Some("angle"));

    // Custom renderer ids resolve from `<id>` or `renderer-<id>` before fallback.
    fs::create_dir_all(extracted.join("renderer-custom")).unwrap();
    fs::write(extracted.join("renderer-custom/libcustom.so"), b"so").unwrap();
    let custom =
        discover_android_runtime_overlay(&root, &java, Some("custom"), true, None, false).unwrap();
    assert_eq!(custom.renderer.as_deref(), Some("custom"));
    assert!(custom
        .native_dirs
        .iter()
        .any(|p| p.ends_with("renderer-custom")));
    let missing_custom =
        discover_android_runtime_overlay(&root, &java, Some("unknown"), true, None, false).unwrap();
    assert_eq!(missing_custom.renderer.as_deref(), Some("mobileglues"));
}

#[test]
fn renderer_matrix_selects_jna_version_directory() {
    let dir = TestDir::new();
    let root = dir.0.join("runtime");
    let extracted = root.join("extracted");
    fs::create_dir_all(extracted.join("jna/5.13.0")).unwrap();
    fs::write(extracted.join("jna/5.13.0/libjnidispatch.so"), b"jna-5.13").unwrap();
    fs::create_dir_all(extracted.join("jna/5.14.0")).unwrap();
    fs::write(extracted.join("jna/5.14.0/libjnidispatch.so"), b"jna-5.14").unwrap();
    let java = dir.0.join("missing/bin/java");
    let overlay =
        discover_android_runtime_overlay(&root, &java, None, true, Some("5.14.0"), false).unwrap();
    assert!(overlay
        .native_dirs
        .iter()
        .any(|path| path.ends_with("jna/5.14.0") || path.ends_with("jna\\5.14.0")));
    assert!(!overlay
        .native_dirs
        .iter()
        .any(|path| path.ends_with("jna/5.13.0") || path.ends_with("jna\\5.13.0")));
    let fallback_old =
        discover_android_runtime_overlay(&root, &java, None, true, Some("5.12.1"), false).unwrap();
    assert!(fallback_old
        .native_dirs
        .iter()
        .any(|path| path.ends_with("jna/5.13.0") || path.ends_with("jna\\5.13.0")));
    let auto = discover_android_runtime_overlay(&root, &java, None, true, None, false).unwrap();
    assert!(auto
        .native_dirs
        .iter()
        .any(|path| path.ends_with("jna/5.14.0") || path.ends_with("jna\\5.14.0")));
}

#[test]
fn lwjgl_overlay_prefers_matching_runtime_line_and_java_major() {
    assert_eq!(default_java_major("1.20.1"), Some(17));
    assert_eq!(default_java_major("1.20.5"), Some(21));
    assert_eq!(default_java_major("1.21.11"), Some(21));
    assert_eq!(default_java_major("26.1"), Some(25));
    assert_eq!(default_java_major("26.4.1"), Some(25));
    assert!(mc_version_at_least("26.1", "26.1"));
    assert!(!mc_version_at_least("1.21.8", "26.1"));
    assert!(mc_version_at_least("26.4.1", "26.1"));

    let dir = TestDir::new();
    let root = dir.0.join("runtime");
    let extracted = root.join("extracted");
    for key in ["lwjgl-3.3", "lwjgl-3.4"] {
        fs::create_dir_all(extracted.join(key).join("natives/arm64-v8a")).unwrap();
        fs::write(extracted.join(key).join("marker.jar"), b"jar").unwrap();
    }
    let java = dir.0.join("missing/bin/java");
    let old = discover_android_runtime_overlay(&root, &java, None, false, None, false).unwrap();
    assert!(old.lwjgl_jars.iter().any(|p| p.contains("lwjgl-3.3")));
    assert!(!old.lwjgl_jars.iter().any(|p| p.contains("lwjgl-3.4")));
    let new = discover_android_runtime_overlay(&root, &java, None, false, None, true).unwrap();
    assert!(new.lwjgl_jars.iter().any(|p| p.contains("lwjgl-3.4")));
    assert!(!new.lwjgl_jars.iter().any(|p| p.contains("lwjgl-3.3")));

    fs::create_dir_all(extracted.join("lwjgl-3.4.3/natives/arm64-v8a")).unwrap();
    fs::write(extracted.join("lwjgl-3.4.3/lwjgl-sdl.jar"), b"jar").unwrap();
    let newest = discover_android_runtime_overlay_with_options(
        &root,
        &java,
        None,
        false,
        None,
        &AndroidOverlayOptions {
            prefer_lwjgl_34: true,
            prefer_lwjgl_343: true,
            ..AndroidOverlayOptions::default()
        },
    )
    .unwrap();
    assert!(newest
        .lwjgl_jars
        .iter()
        .any(|p| p.ends_with("lwjgl-sdl.jar")));
    assert!(!newest.lwjgl_jars.iter().any(|p| p.ends_with("marker.jar")));
}

#[test]
fn custom_renderer_metadata_controls_env_library_and_compatibility() {
    let dir = TestDir::new();
    let root = dir.0.join("runtime");
    let extracted = root.join("extracted");
    let custom_dir = extracted.join("renderer-mygles");
    fs::create_dir_all(&custom_dir).unwrap();
    fs::write(custom_dir.join("libmygles.so"), b"so").unwrap();
    let metadata = serde_json::json!({
        "library": "libmygles.so",
        "env": {"MYGLES_MODE": "fast"},
        "abis": ["arm64-v8a"],
        "minApi": 31,
        "minLwjgl": "3.3",
        "maxLwjgl": "3.4"
    });
    fs::write(
        custom_dir.join("renderer-metadata.json"),
        metadata.to_string(),
    )
    .unwrap();
    let java = dir.0.join("missing/bin/java");
    let options = AndroidOverlayOptions {
        prefer_lwjgl_34: true,
        prefer_lwjgl_343: false,
        platform_abi: Some("arm64-v8a".to_string()),
        android_api: Some(34),
        host_renderer_metadata: None,
    };
    let overlay = discover_android_runtime_overlay_with_options(
        &root,
        &java,
        Some("mygles"),
        false,
        None,
        &options,
    )
    .unwrap();
    assert_eq!(overlay.renderer.as_deref(), Some("mygles"));
    assert_eq!(overlay.renderer_lib.as_deref(), Some("libmygles.so"));
    assert_eq!(
        overlay.renderer_env.get("MYGLES_MODE").map(String::as_str),
        Some("fast")
    );

    let bad_abi = AndroidOverlayOptions {
        platform_abi: Some("x86_64".to_string()),
        ..options.clone()
    };
    assert!(discover_android_runtime_overlay_with_options(
        &root,
        &java,
        Some("mygles"),
        false,
        None,
        &bad_abi,
    )
    .is_none());

    let low_api = AndroidOverlayOptions {
        android_api: Some(29),
        ..options.clone()
    };
    assert!(discover_android_runtime_overlay_with_options(
        &root,
        &java,
        Some("mygles"),
        false,
        None,
        &low_api,
    )
    .is_none());

    // Incompatible requested renderer falls back through the built-in matrix.
    fs::create_dir_all(extracted.join("renderer-mobileglues")).unwrap();
    fs::write(
        extracted.join("renderer-mobileglues/libmobileglues.so"),
        b"so",
    )
    .unwrap();
    let fallback = discover_android_runtime_overlay_with_options(
        &root,
        &java,
        Some("mygles"),
        true,
        None,
        &low_api,
    )
    .unwrap();
    assert_eq!(fallback.renderer.as_deref(), Some("mobileglues"));

    let host_override = AndroidOverlayOptions {
        host_renderer_metadata: Some(RendererMetadata {
            library: Some("libhost.so".to_string()),
            env: std::collections::BTreeMap::from([("HOST_FLAG".to_string(), "1".to_string())]),
            ..RendererMetadata::default()
        }),
        ..options
    };
    let overridden = discover_android_runtime_overlay_with_options(
        &root,
        &java,
        Some("mygles"),
        false,
        None,
        &host_override,
    )
    .unwrap();
    assert_eq!(overridden.renderer_lib.as_deref(), Some("libhost.so"));
    assert_eq!(
        overridden.renderer_env.get("HOST_FLAG").map(String::as_str),
        Some("1")
    );
}

#[tokio::test]
async fn installs_forge_installer_jar_and_executes_client_processors() {
    struct MockProcessorRunner {
        seen_main_classes: std::sync::Mutex<Vec<String>>,
        seen_args: std::sync::Mutex<Vec<Vec<String>>>,
        output_payload: Vec<u8>,
    }

    impl ProcessorRunner for MockProcessorRunner {
        fn run(&self, processor: &ResolvedProcessor) -> Result<(), OrchestratorError> {
            self.seen_main_classes
                .lock()
                .unwrap()
                .push(processor.main_class.clone());
            self.seen_args.lock().unwrap().push(processor.args.clone());
            for out_path in processor.outputs.keys() {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(out_path, &self.output_payload)?;
            }
            Ok(())
        }
    }

    let server = MockServer::start().await;
    build_version_fixture(&server);

    // Build mock processor jar with META-INF/MANIFEST.MF Main-Class.
    let mut proc_jar_bytes = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut proc_jar_bytes);
        let mut writer = zip::ZipWriter::new(cursor);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("META-INF/MANIFEST.MF", opts).unwrap();
        std::io::Write::write_all(
            &mut writer,
            b"Manifest-Version: 1.0\r\nMain-Class: net.minecraftforge.installertools.ConsoleTool\r\n",
        )
        .unwrap();
        writer.finish().unwrap();
    }
    let proc_sha1 = sha1_hex(&proc_jar_bytes);
    let fml_bytes = b"fmlloader-jar".to_vec();
    let fml_sha1 = sha1_hex(&fml_bytes);
    let patched_bytes = b"patched-srg-client-jar".to_vec();
    let patched_sha1 = sha1_hex(&patched_bytes);

    server.add_route("/forge/fmlloader.jar", fml_bytes.clone());
    server.add_route("/forge/installertools.jar", proc_jar_bytes.clone());

    let forge_version_json = format!(
        r#"{{
          "id":"1.20.1-forge-47.3.0",
          "inheritsFrom":"1.20.1",
          "mainClass":"cpw.mods.bootstraplauncher.BootstrapLauncher",
          "javaVersion":{{"majorVersion":17}},
          "arguments":{{"jvm":["-Dforge.test=1"],"game":["--fml.forgeVersion","47.3.0"]}},
          "libraries":[{{"name":"net.minecraftforge:fmlloader:1.20.1-47.3.0","downloads":{{"artifact":{{"path":"net/minecraftforge/fmlloader/1.20.1-47.3.0/fmlloader-1.20.1-47.3.0.jar","sha1":"{fml_sha1}","size":{},"url":"{}"}}}}}}]
        }}"#,
        fml_bytes.len(),
        server.url("/forge/fmlloader.jar")
    );
    let install_profile_json = format!(
        r#"{{
          "spec":1,
          "profile":"forge",
          "version":"1.20.1-forge-47.3.0",
          "minecraft":"1.20.1",
          "json":"/version.json",
          "libraries":[{{"name":"net.minecraftforge:installertools:1.3.2","downloads":{{"artifact":{{"path":"net/minecraftforge/installertools/1.3.2/installertools-1.3.2.jar","sha1":"{proc_sha1}","size":{},"url":"{}"}}}}}}],
          "data":{{
            "PATCHED":{{"client":"[net.minecraft:client:1.20.1-20230612.114412:srg]","server":""}},
            "PATCHED_SHA":{{"client":"'{patched_sha1}'","server":""}},
            "BINPATCH":{{"client":"/data/client.lzma","server":""}}
          }},
          "processors":[
            {{
              "sides":["client"],
              "jar":"net.minecraftforge:installertools:1.3.2",
              "classpath":[],
              "args":["--task","PATCH","--input","{{MINECRAFT_JAR}}","--patch","{{BINPATCH}}","--output","{{PATCHED}}"],
              "outputs":{{"{{PATCHED}}":"{{PATCHED_SHA}}"}}
            }},
            {{
              "sides":["server"],
              "jar":"net.minecraftforge:installertools:1.3.2",
              "classpath":[],
              "args":["--server-only"]
            }}
          ]
        }}"#,
        proc_jar_bytes.len(),
        server.url("/forge/installertools.jar")
    );

    let mut installer_bytes = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut installer_bytes);
        let mut writer = zip::ZipWriter::new(cursor);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("install_profile.json", opts).unwrap();
        std::io::Write::write_all(&mut writer, install_profile_json.as_bytes()).unwrap();
        writer.start_file("version.json", opts).unwrap();
        std::io::Write::write_all(&mut writer, forge_version_json.as_bytes()).unwrap();
        writer.start_file("data/client.lzma", opts).unwrap();
        std::io::Write::write_all(&mut writer, b"lzma-patch-data").unwrap();
        writer.finish().unwrap();
    }
    server.add_route("/forge/installer.jar", installer_bytes);

    let dir = TestDir::new();
    let downloader = Downloader::with_default_config().unwrap();
    let mut request = remote_install_request(&dir.0, &server, Some("forge"));
    request.forge_installer_url = Some(server.url("/forge/installer.jar"));

    let prepared = resolve_and_install_prepare(&request, &downloader)
        .await
        .unwrap();
    assert!(!prepared.pending_processors.is_empty());
    assert!(!Path::new(&prepared.instance_dir)
        .join("instance.json")
        .exists());
    let mut prepared = prepared;
    assert!(
        ensure_android_processor_java(&mut prepared, &dir.0, &[], &downloader)
            .await
            .is_err()
    );
    let mut jre_zip = Vec::new();
    {
        let mut writer = ZipWriter::new(std::io::Cursor::new(&mut jre_zip));
        writer
            .start_file("lib/server/libjvm.so", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"jvm").unwrap();
        writer.finish().unwrap();
    }
    server.add_route("/runtime/packs.json", serde_json::json!({"packs":[{"id":"jre-17","files":[{
        "path":"jre.zip","sha256":sha256_hex(&jre_zip),"size":jre_zip.len(),"urls":[server.url("/runtime/jre.zip")]
    }]}]}).to_string());
    server.add_route("/runtime/jre.zip", jre_zip);
    ensure_android_processor_java(
        &mut prepared,
        &dir.0,
        &[server.url("/runtime/packs.json")],
        &downloader,
    )
    .await
    .unwrap();
    let home = dir.0.join("runtime/extracted/jre-17");
    assert_eq!(Path::new(&prepared.java_binary), home.join("bin/java"));
    assert_eq!(fs::read(home.join("lib/server/libjvm.so")).unwrap(), b"jvm");
    let runner = MockProcessorRunner {
        seen_main_classes: std::sync::Mutex::new(Vec::new()),
        seen_args: std::sync::Mutex::new(Vec::new()),
        output_payload: patched_bytes.clone(),
    };
    let report = resolve_and_install_with_runner(&request, &downloader, &runner)
        .await
        .unwrap();
    assert_eq!(report.id, "1.20.1-forge-47.3.0");
    assert_eq!(
        *runner.seen_main_classes.lock().unwrap(),
        vec!["net.minecraftforge.installertools.ConsoleTool".to_string()]
    );
    let args = runner.seen_args.lock().unwrap()[0].clone();
    assert!(args.iter().any(|a| a.ends_with("1.20.1.jar")));
    assert!(args.iter().any(|a| a.ends_with("client.lzma")));
    assert!(args
        .iter()
        .any(|a| a.ends_with("client-1.20.1-20230612.114412-srg.jar")));
    let patched_path = dir
        .0
        .join("instances")
        .join(&report.id)
        .join(".minecraft/libraries/net/minecraft/client/1.20.1-20230612.114412/client-1.20.1-20230612.114412-srg.jar");
    assert_eq!(fs::read(&patched_path).unwrap(), patched_bytes);
    // Processor tools and vanilla obfuscated client jar must NOT pollute Forge runtime classpath.
    let profile: LaunchProfileFile = serde_json::from_str(
        &fs::read_to_string(
            dir.0
                .join("instances")
                .join(&report.id)
                .join("launch-profile.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(!profile
        .classpath
        .iter()
        .any(|c| c.contains("installertools") || c.ends_with("versions/1.20.1/1.20.1.jar")));
    assert!(profile.classpath.iter().any(|c| c.contains("fmlloader")));
    let instance_dir = dir.0.join("instances").join(&report.id);
    assert!(instance_dir.join("instance.json").is_file());
    assert!(!instance_dir.join(".installer").exists());
}
