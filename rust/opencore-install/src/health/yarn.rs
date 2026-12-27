//! Class labels only. Mapping archives are data, never part of the JVM classpath.
use super::{read_json, repair};
use opencore_download::{DownloadProgress, DownloadRequest, Downloader};
use opencore_instance::InstanceMetadata;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::time::Duration;
use zip::ZipArchive;

const INDEX_LIMIT: usize = 4 << 20;
const TINY_LIMIT: u64 = 32 << 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    game_version: String,
    version: String,
    build: u32,
}

fn supported(game: &str) -> bool {
    (1..=64).contains(&game.len())
        && game.starts_with(|c: char| c.is_ascii_digit())
        && !game.contains("..")
        && game
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn select(meta: &[u8], game: &str) -> Option<String> {
    serde_json::from_slice::<Vec<Build>>(meta)
        .ok()?
        .into_iter()
        .filter(|v| v.game_version == game && v.version == format!("{game}+build.{}", v.build))
        .max_by_key(|v| v.build)
        .map(|v| v.version)
}

fn valid_class(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 384
        && name.split('/').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_$".contains(&b))
        })
}

// Tiny v2 contains potentially millions of fields, descriptors and comments.
// Retain only top-level class records, and determine the column order from the header.
fn parse_tiny(
    input: impl Read,
    namespace: &str,
    rows: &mut BTreeMap<String, String>,
) -> Option<()> {
    let mut source = BufReader::new(input.take(TINY_LIMIT + 1));
    let mut line = Vec::new();
    let mut total = 0;
    let mut columns = None;
    let mut size = 0;
    loop {
        line.clear();
        let count = (&mut source)
            .take(256 * 1024)
            .read_until(b'\n', &mut line)
            .ok()?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if count == 256 * 1024 || total > TINY_LIMIT {
            return None;
        }
        if columns.is_some() && !line.starts_with(b"c\t") {
            continue;
        }
        let text = std::str::from_utf8(&line)
            .ok()?
            .trim_end_matches(['\r', '\n']);
        let fields: Vec<_> = text.split('\t').collect();
        if let Some((from, to)) = columns {
            let (a, b): (&str, &str) = (*fields.get(from)?, *fields.get(to)?);
            // Quilt leaves some anonymous class labels empty.
            if b.is_empty() && valid_class(a) {
                continue;
            }
            if !valid_class(a) || !valid_class(b) {
                return None;
            }
            size += a.len() + b.len() + 2;
            let key = a.replace('/', ".");
            let value = b.replace('/', ".");
            if size > INDEX_LIMIT || rows.len() >= 65536 {
                return None;
            }
            if namespace == "hashed" && rows.get(&key) == Some(&value) {
                continue;
            }
            if rows.insert(key, value).is_some() {
                return None;
            }
        } else {
            if !text.starts_with("tiny\t2\t") {
                return None;
            }
            let index = |name| fields[3..].iter().position(|s| *s == name).map(|i| i + 1);
            columns = Some((index(namespace)?, index("named")?));
        }
    }
    Some(())
}

fn encode(rows: BTreeMap<String, String>) -> Option<Vec<u8>> {
    let size: usize = rows.iter().map(|(k, v)| k.len() + v.len() + 2).sum();
    if rows.is_empty() || size > INDEX_LIMIT {
        return None;
    }
    let mut result = Vec::with_capacity(size);
    for (id, label) in rows {
        result.extend(id.as_bytes());
        result.push(b'\t');
        result.extend(label.as_bytes());
        result.push(b'\n');
    }
    Some(result)
}

fn parse_archive(path: &Path, namespace: &str, rows: &mut BTreeMap<String, String>) -> Option<()> {
    let mut jar = ZipArchive::new(File::open(path).ok()?).ok()?;
    let entry = jar.by_name("mappings/mappings.tiny").ok()?;
    if entry.size() > TINY_LIMIT {
        return None;
    }
    parse_tiny(entry, namespace, rows)
}

async fn fetch(
    client: &Downloader,
    path: &Path,
    url: String,
    max: u64,
    sha: Option<String>,
) -> Option<()> {
    let mut request = DownloadRequest::new(path, [url]);
    if let Some(digest) = sha {
        if !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        request = match digest.len() {
            40 => request.with_sha1(digest),
            64 => request.with_sha256(digest),
            _ => return None,
        };
    }
    client
        .download_limited(request, max, &DownloadProgress::default())
        .await
        .ok()?;
    Some(())
}

async fn tiny_archive(
    client: &Downloader,
    dir: &Path,
    url: String,
    namespace: &str,
    rows: &mut BTreeMap<String, String>,
) -> Option<()> {
    let checksum = dir.join(format!("{namespace}.digest"));
    fetch(client, &checksum, format!("{url}.sha256"), 256, None).await?;
    let sha = fs::read_to_string(checksum)
        .ok()?
        .trim()
        .to_ascii_lowercase();
    if sha.len() != 64 {
        return None;
    }
    let archive = dir.join(format!("{namespace}.jar"));
    fetch(client, &archive, url, 8 << 20, Some(sha)).await?;
    parse_archive(&archive, namespace, rows)
}

async fn tiny(client: &Downloader, dir: &Path, game: &str, quilt: bool) -> Option<Vec<u8>> {
    let meta = dir.join("builds.json");
    let endpoint = if quilt {
        "https://meta.quiltmc.org/v3/versions/quilt-mappings"
    } else {
        "https://meta.fabricmc.net/v2/versions/yarn"
    };
    fetch(client, &meta, format!("{endpoint}/{game}"), 512 << 10, None).await?;
    let version = select(&fs::read(meta).ok()?, game)?;
    let mut rows = BTreeMap::new();
    if quilt {
        let base = format!("https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-mappings/{version}/quilt-mappings-{version}");
        tiny_archive(
            client,
            dir,
            format!("{base}-intermediary-v2.jar"),
            "intermediary",
            &mut rows,
        )
        .await?;
        tiny_archive(client, dir, format!("{base}-v2.jar"), "hashed", &mut rows).await?;
    } else {
        let url =
            format!("https://maven.fabricmc.net/net/fabricmc/yarn/{version}/yarn-{version}-v2.jar");
        tiny_archive(client, dir, url, "intermediary", &mut rows).await?;
    }
    let mut body = format!("{game}\t{version}\n").into_bytes();
    body.extend(encode(rows)?);
    Some(body)
}

// Mojang client mappings are ProGuard text, named -> runtime. Ignore all members.
fn proguard(input: impl Read) -> Option<Vec<u8>> {
    let mut rows = BTreeMap::new();
    let mut size = 0;
    for line in BufReader::new(input).lines() {
        let line = line.ok()?;
        if line.starts_with(['#', ' ', '\t']) || line.is_empty() {
            continue;
        }
        let (named, raw) = line.strip_suffix(':')?.split_once(" -> ")?;
        if named.ends_with(".package-info") {
            continue;
        }
        size += named.len() + raw.len() + 2;
        if !valid_class(&raw.replace('.', "/"))
            || !valid_class(&named.replace('.', "/"))
            || size > INDEX_LIMIT
            || rows.len() >= 65536
            || rows.insert(raw.to_owned(), named.to_owned()).is_some()
        {
            return None;
        }
    }
    encode(rows)
}

async fn official(client: &Downloader, dir: &Path, game: &str) -> Option<Vec<u8>> {
    use serde_json::Value;
    let manifest = dir.join("manifest.json");
    fetch(
        client,
        &manifest,
        crate::default_manifest_url(),
        4 << 20,
        None,
    )
    .await?;
    let data: Value = read_json(&manifest, 4 << 20)?;
    let item = data["versions"]
        .as_array()?
        .iter()
        .find(|item| item["id"] == game)?;
    let version = dir.join("version.json");
    let url = item["url"].as_str()?;
    if !url.starts_with("https://piston-meta.mojang.com/") {
        return None;
    }
    fetch(
        client,
        &version,
        url.to_owned(),
        2 << 20,
        Some(item["sha1"].as_str()?.to_owned()),
    )
    .await?;
    let data: Value = read_json(&version, 2 << 20)?;
    if data["id"] != game {
        return None;
    }
    let mapping = &data["downloads"]["client_mappings"];
    let url = mapping["url"].as_str()?;
    if !url.starts_with("https://piston-data.mojang.com/") {
        return None;
    }
    let file = dir.join("client.txt");
    let hash = mapping["sha1"].as_str()?;
    fetch(
        client,
        &file,
        url.to_owned(),
        TINY_LIMIT,
        Some(hash.to_owned()),
    )
    .await?;
    let mut body = format!("{game}\tmojang-{hash}\n").into_bytes();
    body.extend(proguard(File::open(file).ok()?)?);
    Some(body)
}

fn cached(root: &Path, key: &str, game: &str) -> Option<Vec<u8>> {
    if repair::regular(root, key).ok()?.len() > (INDEX_LIMIT + 256) as u64 {
        return None;
    }
    let prefix = if key.starts_with("opencore/mappings/mojang-") {
        format!("{game}\tmojang-")
    } else {
        format!("{game}\t{game}+build.")
    };
    let mut bytes = fs::read(root.join(key)).ok()?;
    let len = bytes.len().checked_sub(32)?;
    if Sha256::digest(&bytes[..len])[..] != bytes[len..] || !bytes.starts_with(prefix.as_bytes()) {
        return None;
    }
    bytes.truncate(len);
    Some(bytes)
}

fn publish(root: &Path, key: &str, dir: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let path = dir.join("index");
    let mut f = File::create(&path)?;
    f.write_all(data)?;
    f.write_all(&Sha256::digest(data))?;
    drop(f);
    fs::rename(path, root.join(key))
}

fn reply(status: &str, body: &[u8]) -> Vec<u8> {
    [status.as_bytes(), b"\t", body].concat()
}

/// Returns a status header and sorted class pairs. A failed refresh keeps the last verified table.
pub async fn resolve(root: &Path, id: &str, client: Option<&Downloader>, refresh: bool) -> Vec<u8> {
    let meta_path = format!("instances/{id}/instance.json");
    if crate::validate_instance_id(id).is_err() || repair::regular(root, &meta_path).is_err() {
        return b"UNSUPPORTED".to_vec();
    }
    let Some(meta) = read_json::<InstanceMetadata>(&root.join(meta_path), 1 << 20)
        .filter(|m| m.id == id && supported(&m.mc_version))
    else {
        return b"UNSUPPORTED".to_vec();
    };
    let game = meta.mc_version;
    let loader = meta.loader.as_deref().unwrap_or("vanilla");
    let provider = match loader {
        "forge" | "neoforge" => "runtime",
        "fabric" => "yarn",
        "quilt" => "quilt",
        "vanilla" => "mojang",
        _ => return b"UNSUPPORTED".to_vec(),
    };
    // Forge-family production classes already use official names on the supported versions.
    if provider == "runtime" || opencore_java::mc_version_at_least(&game, "26.1") {
        return format!("RUNTIME\t{game}\t{loader}").into_bytes();
    }
    let key = format!("opencore/mappings/{provider}-{game}.v1");
    let reply = |status: &str, body: &[u8]| {
        let mut result = reply(status, body);
        if loader != "fabric" {
            let end = result
                .iter()
                .position(|b| *b == b'\n')
                .unwrap_or(result.len());
            result.splice(end..end, format!("\t{loader}").bytes());
        }
        result
    };
    let prior = cached(root, &key, &game);
    if !refresh {
        if let Some(body) = &prior {
            return reply("CACHED", body);
        }
    }
    let Some(client) = client else {
        return reply("MISSING", game.as_bytes());
    };
    let update = async {
        repair::parent(root, &key, true).ok()?;
        let stage = repair::Stage::new(root.join(&key).parent()?).ok()?;
        let bytes = if provider == "mojang" {
            official(client, &stage.0, &game).await?
        } else {
            tiny(client, &stage.0, &game, provider == "quilt").await?
        };
        let status = if publish(root, &key, &stage.0, &bytes).is_ok() {
            "DOWNLOADED"
        } else {
            "MEMORY_ONLY"
        };
        Some(reply(status, &bytes))
    };
    match tokio::time::timeout(Duration::from_secs(25), update).await {
        Ok(Some(result)) => result,
        _ => match prior {
            Some(bytes) => reply("STALE", &bytes),
            None => reply("UNAVAILABLE", game.as_bytes()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse_tiny(input: impl Read) -> Option<Vec<u8>> {
        let mut rows = BTreeMap::new();
        super::parse_tiny(input, "intermediary", &mut rows)?;
        encode(rows)
    }

    fn temp() -> repair::Stage {
        let dir = repair::Stage::new(&std::env::temp_dir()).unwrap();
        let instance = dir.0.join("instances/test");
        fs::create_dir_all(&instance).unwrap();
        fs::write(
            instance.join("instance.json"),
            r#"{"id":"test","mcVersion":"1.21.8","loader":"fabric"}"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn only_exact_game_and_safe_coordinates() {
        for value in ["../1", "1.21/../x", "1:23", "1+build.5", "", "1?foo"] {
            assert!(!supported(value));
        }
        let meta = br#"[
            {"gameVersion":"1.21.7","version":"1.21.7+build.77","build":77},
            {"gameVersion":"1.21.8","version":"1.21.8+build.1","build":1},
            {"gameVersion":"1.21.8","version":"../../other","build":45},
            {"gameVersion":"1.21.8","version":"1.21.8+build.4","build":4}]"#;
        assert_eq!(select(meta, "1.21.8").as_deref(), Some("1.21.8+build.4"));
        assert_eq!(select(meta, "1.21.80"), None);
    }

    #[test]
    fn tiny_only_keeps_classes_and_orders_by_intermediary() {
        let data=b"tiny\t2\t0\tofficial\tnamed\tintermediary\r\nc\tx\ta/Z$Inner\tc/y$1\r\n\tm\t()V\tone\tother\tid\nc\ty\tb/B\tc/a\n";
        assert_eq!(
            parse_tiny(&data[..]).unwrap(),
            b"c.a\tb.B\nc.y$1\ta.Z$Inner\n"
        );
        assert!(parse_tiny(&b"tiny\t2\t0\tintermediary\tofficial\nc\ta\tb\n"[..]).is_none());
        assert!(parse_tiny(&b"tiny\t2\t0\tintermediary\tnamed\nc\ta\tb\nc\ta\tc\n"[..]).is_none());
    }

    #[tokio::test]
    async fn offline_cache_checks_game_and_digest() {
        let t = temp();
        let key = "opencore/mappings/yarn-1.21.8.v1";
        repair::parent(&t.0, key, true).unwrap();
        let stage = repair::Stage::new(&t.0).unwrap();
        let sample = b"1.21.8\t1.21.8+build.1\nx.A\ty.Name\n";
        assert_eq!(resolve(&t.0, "test", None, false).await, b"MISSING\t1.21.8");
        publish(&t.0, key, &stage.0, sample).unwrap();
        assert_eq!(
            resolve(&t.0, "test", None, false).await,
            reply("CACHED", sample)
        );
        assert_eq!(cached(&t.0, key, "1.21.7"), None);
        fs::write(t.0.join(key), b"damaged").unwrap();
        assert_eq!(resolve(&t.0, "test", None, false).await, b"MISSING\t1.21.8");
        assert_eq!(resolve(&t.0, "../test", None, false).await, b"UNSUPPORTED");
    }

    #[tokio::test]
    #[ignore = "contacts Fabric Meta and Maven"]
    async fn live_yarn() {
        let t = temp();
        let client = Downloader::with_default_config()
            .unwrap()
            .for_resources()
            .unwrap();
        let table = resolve(&t.0, "test", Some(&client), false).await;
        let text = std::str::from_utf8(&table).unwrap();
        println!(
            "{} lines={} bytes={}",
            text.lines().next().unwrap(),
            text.lines().count(),
            table.len()
        );
        assert!(text.starts_with("DOWNLOADED\t1.21.8\t"));
        assert!(text.contains("\nnet.minecraft.class_310\tnet.minecraft.client.MinecraftClient\n"));
        let second = resolve(&t.0, "test", None, false).await;
        assert_eq!(&second[b"CACHED".len()..], &table[b"DOWNLOADED".len()..]);
    }

    #[test]
    fn official_only_inverts_class_lines() {
        let raw = b"# header\nnet.minecraft.Main -> ab:\n    int x -> a\nfoo.Bar$Inner -> a$a:\n";
        assert_eq!(
            proguard(&raw[..]).unwrap(),
            b"a$a\tfoo.Bar$Inner\nab\tnet.minecraft.Main\n"
        );
        assert!(proguard(&b"evil -> ../bad:\n"[..]).is_none());
    }

    fn instance(dir: &Path, loader: &str) {
        fs::write(
            dir.join("instances/test/instance.json"),
            format!(r#"{{"id":"test","mcVersion":"1.20.1","loader":"{loader}"}}"#),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn runtime_needs_no_network() {
        let t = temp();
        for loader in ["forge", "neoforge"] {
            instance(&t.0, loader);
            assert_eq!(
                resolve(&t.0, "test", None, false).await,
                format!("RUNTIME\t1.20.1\t{loader}").as_bytes()
            );
        }
        instance(&t.0, "unknown");
        assert_eq!(resolve(&t.0, "test", None, false).await, b"UNSUPPORTED");
    }

    #[tokio::test]
    #[ignore = "contacts Mojang and Quilt"]
    async fn live_other_mappings() {
        let t = temp();
        let client = Downloader::with_default_config()
            .unwrap()
            .for_resources()
            .unwrap();
        for loader in ["quilt", "vanilla"] {
            instance(&t.0, loader);
            let result = resolve(&t.0, "test", Some(&client), false).await;
            let text = std::str::from_utf8(&result).unwrap();
            println!(
                "{} lines={}",
                text.lines().next().unwrap(),
                text.lines().count()
            );
            assert!(text.starts_with("DOWNLOADED"));
            if loader == "quilt" {
                assert!(text
                    .contains("\nnet.minecraft.class_310\tnet.minecraft.client.MinecraftClient\n"));
                assert!(text.contains(
                    "\nnet.minecraft.unmapped.C_ayfeobid\tnet.minecraft.client.MinecraftClient\n"
                ));
            } else {
                assert!(text.contains("\nenn\tnet.minecraft.client.Minecraft\n"));
            }
            let second = resolve(&t.0, "test", None, false).await;
            assert_eq!(&second[b"CACHED".len()..], &result[b"DOWNLOADED".len()..]);
        }
    }
}
