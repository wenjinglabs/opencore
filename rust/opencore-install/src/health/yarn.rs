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
fn parse_tiny(input: impl Read) -> Option<Vec<u8>> {
    let mut source = BufReader::new(input.take(TINY_LIMIT + 1));
    let mut line = Vec::new();
    let mut total = 0;
    let mut columns = None;
    let mut rows = BTreeMap::new();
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
            if !valid_class(a) || !valid_class(b) {
                return None;
            }
            size += a.len() + b.len() + 2;
            if size > INDEX_LIMIT
                || rows.len() >= 65536
                || rows
                    .insert(a.replace('/', "."), b.replace('/', "."))
                    .is_some()
            {
                return None;
            }
        } else {
            if !text.starts_with("tiny\t2\t") {
                return None;
            }
            let index = |name| fields[3..].iter().position(|s| *s == name).map(|i| i + 1);
            columns = Some((index("intermediary")?, index("named")?));
        }
    }
    if rows.is_empty() {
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

fn parse_archive(path: &Path) -> Option<Vec<u8>> {
    let mut jar = ZipArchive::new(File::open(path).ok()?).ok()?;
    let entry = jar.by_name("mappings/mappings.tiny").ok()?;
    if entry.size() > TINY_LIMIT {
        return None;
    }
    parse_tiny(entry)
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
        request = request.with_sha256(digest);
    }
    client
        .download_limited(request, max, &DownloadProgress::default())
        .await
        .ok()?;
    Some(())
}

async fn download(client: &Downloader, dir: &Path, game: &str) -> Option<Vec<u8>> {
    let meta = dir.join("builds.json");
    fetch(
        client,
        &meta,
        format!("https://meta.fabricmc.net/v2/versions/yarn/{game}"),
        512 << 10,
        None,
    )
    .await?;
    let version = select(&fs::read(meta).ok()?, game)?;
    let url =
        format!("https://maven.fabricmc.net/net/fabricmc/yarn/{version}/yarn-{version}-v2.jar");
    let checksum = dir.join("digest");
    fetch(client, &checksum, format!("{url}.sha256"), 256, None).await?;
    let sha = fs::read_to_string(checksum)
        .ok()?
        .trim()
        .to_ascii_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let archive = dir.join("yarn.jar");
    fetch(client, &archive, url, 8 << 20, Some(sha)).await?;
    let mut body = format!("{game}\t{version}\n").into_bytes();
    body.extend(parse_archive(&archive)?);
    Some(body)
}

fn cached(root: &Path, key: &str, game: &str) -> Option<Vec<u8>> {
    if repair::regular(root, key).ok()?.len() > (INDEX_LIMIT + 256) as u64 {
        return None;
    }
    let mut bytes = fs::read(root.join(key)).ok()?;
    let len = bytes.len().checked_sub(32)?;
    if Sha256::digest(&bytes[..len])[..] != bytes[len..]
        || !bytes.starts_with(format!("{game}\t{game}+build.").as_bytes())
    {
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
    let Some(meta) = read_json::<InstanceMetadata>(&root.join(meta_path), 1 << 20).filter(|m| {
        m.id == id && m.loader.as_deref() == Some("fabric") && supported(&m.mc_version)
    }) else {
        return b"UNSUPPORTED".to_vec();
    };
    let game = meta.mc_version;
    let key = format!("opencore/mappings/yarn-{game}.v1");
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
        let bytes = download(client, &stage.0, &game).await?;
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
}
