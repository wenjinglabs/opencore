use opencore_mod_config::{Action, Error, Kind, Selection, Store, Templates, Values};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const FILE: &str = "door.json5";
const DEFAULTS:&str="{\r\n // Wait before closing.\r\n // min: 0, max: 10000\r\n duration: 2500,\r\n 'iron': true, // leave this comment\r\n 'message': 'hello',\r\n}\r\n";

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "opencore-settings-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let f = Self(root);
        for id in ["author", "player"] {
            fs::create_dir_all(f.game(id)).unwrap();
            fs::write(
                f.game(id).parent().unwrap().join("instance.json"),
                json!({
                    "id":id,"mcVersion":"1.21.8","loader":"fabric","loaderVersion":"0.16.14"
                })
                .to_string(),
            )
            .unwrap();
        }
        f
    }
    fn game(&self, id: &str) -> PathBuf {
        self.0.join("instances").join(id).join(".minecraft")
    }
    fn store(&self, id: &str) -> Store {
        Store::open(&self.0, id, None, Templates::new()).unwrap()
    }
    fn put(&self, id: &str, name: &str, body: &str) -> PathBuf {
        let file = self.game(id).join("config").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, body).unwrap();
        file
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn values(data: Value) -> Values {
    serde_json::from_value(data).unwrap()
}
fn allowed() -> Selection {
    Selection::from([(FILE.into(), vec!["/duration".into(), "/iron".into()])])
}

#[test]
fn json5_preserves_comments_bom_whitespace_and_detects_external_edits() {
    let f = Fixture::new();
    let orig = format!("\u{feff}{DEFAULTS}");
    let path = f.put("player", FILE, &orig);
    let store = f.store("player");
    let doc = store.read(FILE).unwrap();
    assert_eq!(doc.fields.len(), 2);
    let time = &doc.fields[0];
    assert_eq!(time.key, "/duration");
    assert_eq!(time.kind, Kind::Integer);
    assert_eq!(time.min, Some(0.0));
    assert_eq!(time.max, Some(10000.));
    assert_eq!(time.description, "Wait before closing.");
    let changes = values(json!({"/duration": 4500,"/iron":false}));
    let edited = store.update(FILE, &doc.revision, &changes).unwrap();
    assert_ne!(doc.revision, edited.revision);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        orig.replace("2500", "4500").replace("true", "false")
    );
    fs::write(&path, &orig).unwrap();
    assert!(matches!(
        store.update(FILE, &edited.revision, &changes),
        Err(Error::Changed)
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), orig);
}

#[test]
fn invalid_fields_types_and_ranges_leave_the_entire_file_untouched() {
    let f = Fixture::new();
    let path = f.put("player", FILE, DEFAULTS);
    let store = f.store("player");
    let rev = store.read(FILE).unwrap().revision;
    for v in [
        json!(-1),
        json!(10001),
        json!(2.2),
        json!(true),
        json!("7"),
        json!([]),
        Value::Null,
    ] {
        assert!(matches!(
            store.update(FILE, &rev, &values(json!({"/duration":v,"/iron":false}))),
            Err(Error::Value)
        ));
    }
    for key in ["/message", "/missing", "duration", "/iron/value"] {
        assert!(matches!(
            store.update(FILE, &rev, &values(json!({key:true}))),
            Err(Error::Field)
        ));
    }
    assert_eq!(fs::read_to_string(path).unwrap(), DEFAULTS);
    for v in [0, 10000] {
        store
            .update(
                FILE,
                &store.read(FILE).unwrap().revision,
                &values(json!({"/duration":v})),
            )
            .unwrap();
    }
}

#[test]
fn nested_json_pointers_omit_private_fields_arrays_and_unrestricted_text() {
    let f = Fixture::new();
    let name = "example/nested.json";
    let source = r#"{"a/b":{"~x":1.5,"token":123,"enabled":false},"server":"private","list":[{"a":true}],"secret":false}"#;
    let path = f.put("player", name, source);
    let store = f.store("player");
    let doc = store.read(name).unwrap();
    assert_eq!(doc.fields.len(), 2);
    assert!(!serde_json::to_string(&doc).unwrap().contains("private"));
    store
        .update(name, &doc.revision, &values(json!({"/a~1b/~0x":3.5})))
        .unwrap();
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        source.replace("1.5", "3.5")
    );
}

#[test]
fn forge_toml_preserves_types_trivia_and_only_accepts_declared_enums() {
    let f = Fixture::new();
    let name = "forge/client.toml";
    let source="[client]\n# Range: 0.5 ~ 3.0\nscale = 1.5 # original\n# Allowed Values: FAST, FANCY\nmode = \"FAST\"\nflags = [true, false]\n";
    let path = f.put("player", name, source);
    let store = f.store("player");
    let doc = store.read(name).unwrap();
    assert_eq!(doc.fields.len(), 2);
    assert_eq!(doc.fields[0].choices, vec!["FAST", "FANCY"]);
    assert_eq!(doc.fields[1].min, Some(0.5));
    for bad in [
        json!({"/client/scale":4}),
        json!({"/client/mode":"invalid"}),
        json!({"/client/mode":true}),
    ] {
        assert!(matches!(
            store.update(name, &doc.revision, &values(bad)),
            Err(Error::Value)
        ));
    }
    store
        .update(
            name,
            &doc.revision,
            &values(json!({"/client/scale":2,"/client/mode":"FANCY"})),
        )
        .unwrap();
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        source
            .replace("1.5", "2.0")
            .replace("\"FAST\"", "\"FANCY\"")
    );
}

#[test]
fn simple_properties_keep_comments_continuations_and_unknown_strings() {
    let f = Fixture::new();
    let name = "a.properties";
    let body="# enabled?\r\ngame.enabled : true   \r\nlist=a\\\r\ncount=90\r\nopaque=word\r\nnumber=3\r\n";
    let path = f.put("player", name, body);
    let store = f.store("player");
    let doc = store.read(name).unwrap();
    assert_eq!(doc.fields.len(), 2);
    store
        .update(
            name,
            &doc.revision,
            &values(json!({"/game.enabled":false,"/number":7})),
        )
        .unwrap();
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        body.replace("true", "false")
            .replace("number=3", "number=7")
    );
}

#[test]
fn malformed_inputs_duplicate_keys_and_oversized_files_do_not_get_rewritten() {
    let f = Fixture::new();
    let store = f.store("player");
    for bad in [
        "[]",
        "{}ignored",
        "{key: true, 'key': false}",
        "{a:1, /*",
        "{x:'open}",
        "{a: 1,,}",
        "{x:☃}",
        "{x:true/}",
    ] {
        let path = f.put("player", FILE, bad);
        assert!(store.read(FILE).is_err(), "{bad}");
        assert_eq!(fs::read_to_string(path).unwrap(), bad);
    }
    f.put("player", "strict.json", "{broken:1}");
    assert!(matches!(store.read("strict.json"), Err(Error::Format)));
    f.put("player", FILE, &" ".repeat(1024 * 1024 + 1));
    assert!(matches!(store.read(FILE), Err(Error::Limit)));
    f.put(
        "player",
        FILE,
        &format!("{}0{}", "{x:".repeat(64), "}".repeat(64)),
    );
    assert!(matches!(store.read(FILE), Err(Error::Limit)));
}

#[test]
fn publishing_then_syncing_keeps_individual_player_overrides() {
    let f = Fixture::new();
    f.put("author", FILE, DEFAULTS);
    let author = f.store("author");
    let player = Store::open(
        &f.0,
        "player",
        None,
        Templates::from([(FILE.to_owned(), DEFAULTS.to_owned())]),
    )
    .unwrap();
    let target = f.game("player").join("config").join(FILE);
    let approved = allowed();
    let first = author.export_preset("pack", 1, &approved).unwrap();
    assert!(!first.contains("hello") && !first.contains("Wait before closing"));
    assert!(player.read(FILE).unwrap().from_template);
    let preview = player
        .preview_preset("pack", &first, &approved, false)
        .unwrap();
    assert!(preview.iter().all(|c| c.action == Action::Set));
    assert!(
        !target.exists()
            && !f
                .game("player")
                .parent()
                .unwrap()
                .join(".opencore-config")
                .exists()
    );
    player
        .apply_preset("pack", &first, &approved, false)
        .unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), DEFAULTS);
    let edit = player.read(FILE).unwrap();
    assert!(!edit.from_template);
    player
        .update(FILE, &edit.revision, &values(json!({"/duration":5200})))
        .unwrap();
    author
        .update(
            FILE,
            &author.read(FILE).unwrap().revision,
            &values(json!({"/duration":3800,"/iron":false})),
        )
        .unwrap();
    let second = author.export_preset("pack", 2, &approved).unwrap();
    let preview = player
        .preview_preset("pack", &second, &approved, false)
        .unwrap();
    assert_eq!(preview[0].action, Action::KeepLocal);
    assert_eq!(preview[0].current, json!(5200));
    assert_eq!(preview[0].incoming, json!(3800));
    assert_eq!(preview[1].action, Action::Set);
    assert!(fs::read_to_string(&target).unwrap().contains("true"));
    let changes = player
        .apply_preset("pack", &second, &approved, false)
        .unwrap();
    assert_eq!(changes[0].action, Action::KeepLocal);
    assert_eq!(changes[1].action, Action::Set);
    let expected = DEFAULTS.replace("2500", "5200").replace("true", "false");
    assert_eq!(fs::read_to_string(&target).unwrap(), expected);
    // Retries remain idempotent. Local opt-in is the only way to replace customized settings.
    let replay = player
        .apply_preset("pack", &second, &approved, false)
        .unwrap();
    assert_eq!(replay[0].action, Action::KeepLocal);
    assert_eq!(replay[1].action, Action::Unchanged);
    assert!(matches!(
        player.apply_preset("pack", &first, &approved, true),
        Err(Error::Revision)
    ));
    let conflicting = second.replace("3800", "1000");
    assert!(matches!(
        player.apply_preset("pack", &conflicting, &approved, true),
        Err(Error::Revision)
    ));
    assert_eq!(fs::read_to_string(&target).unwrap(), expected);
    player
        .apply_preset("pack", &second, &approved, true)
        .unwrap();
    assert_eq!(
        fs::read_to_string(target).unwrap(),
        expected.replace("5200", "3800")
    );
}

#[test]
fn first_sync_keeps_existing_values_and_preview_never_creates_files() {
    let f = Fixture::new();
    let author = f.store("author");
    f.put("author", FILE, DEFAULTS);
    let selected = allowed();
    let preset = author.export_preset("pack", 1, &selected).unwrap();
    let player = f.store("player");
    assert!(matches!(
        player.preview_preset("pack", &preset, &selected, false),
        Err(Error::Missing)
    ));
    assert!(!f.game("player").join("config").exists());
    let customized = DEFAULTS.replace("2500", "5000");
    let file = f.put("player", FILE, &customized);
    let changes = player
        .apply_preset("pack", &preset, &selected, false)
        .unwrap();
    assert_eq!(changes[0].action, Action::KeepLocal);
    assert_eq!(fs::read_to_string(file).unwrap(), customized);
}

#[test]
fn receiver_pins_the_target_selection_format_and_loader() {
    let f = Fixture::new();
    f.put("author", FILE, DEFAULTS);
    let target = f.put("player", FILE, DEFAULTS);
    let author = f.store("author");
    let player = f.store("player");
    let first = author.export_preset("pack", 1, &allowed()).unwrap();
    let partial = Selection::from([(FILE.to_string(), vec!["/duration".into()])]);
    assert!(matches!(
        player.apply_preset("pack", &first, &partial, true),
        Err(Error::Denied)
    ));
    assert!(matches!(
        player.apply_preset("other", &first, &allowed(), true),
        Err(Error::Target)
    ));
    for (key, bad) in [
        ("format", json!(2)),
        ("packId", json!("fake")),
        ("minecraft", json!("1.20.1")),
        ("loader", json!("forge")),
        ("loaderVersion", json!("0.1")),
        ("replaceLocal", json!(true)),
        ("revision", json!(0)),
        ("templates", json!({FILE:"fake"})),
    ] {
        let mut forged: Value = serde_json::from_str(&first).unwrap();
        forged[key] = bad;
        assert!(
            player
                .apply_preset("pack", &forged.to_string(), &allowed(), true)
                .is_err(),
            "{key}"
        );
    }
    for invalid in [
        "../options.txt",
        "../../saves/a.json",
        "nested/../a.json",
        "mods/a.jar",
        "/config.json",
        "bad\\file.json",
        ".secret.json",
        "x:bad.json",
    ] {
        let mut forged: Value = serde_json::from_str(&first).unwrap();
        forged["entries"][0]["file"] = json!(invalid);
        assert!(player
            .apply_preset("pack", &forged.to_string(), &allowed(), true)
            .is_err());
        assert!(player.read(invalid).is_err());
    }
    let mut duplicate: Value = serde_json::from_str(&first).unwrap();
    duplicate["entries"][1] = duplicate["entries"][0].clone();
    assert!(matches!(
        player.apply_preset("pack", &duplicate.to_string(), &allowed(), true),
        Err(Error::Preset)
    ));
    assert_eq!(fs::read_to_string(target).unwrap(), DEFAULTS);
    assert!(Store::open(&f.0, "../player", None, Templates::new()).is_err());
}

#[test]
fn batch_rejects_everything_if_a_later_file_is_invalid_then_retries() {
    let f = Fixture::new();
    let a = f.store("author");
    let p = f.store("player");
    let second = "nested/options.json";
    f.put("author", FILE, &DEFAULTS.replace("2500", "4200"));
    f.put("author", second, r#"{"enabled":true}"#);
    let first = f.put("player", FILE, DEFAULTS);
    let last = f.put("player", second, r#"{"enabled":false}"#);
    let mut selection = allowed();
    selection.insert(second.into(), vec!["/enabled".into()]);
    let json = a.export_preset("test", 1, &selection).unwrap();
    let invalid = json.replace("\"value\":true}]}", "\"value\":42}]}");
    assert_ne!(invalid, json);
    assert!(matches!(
        p.apply_preset("test", &invalid, &selection, true),
        Err(Error::Value)
    ));
    assert_eq!(fs::read_to_string(&first).unwrap(), DEFAULTS);
    assert_eq!(fs::read_to_string(&last).unwrap(), r#"{"enabled":false}"#);
    let updated = p.apply_preset("test", &json, &selection, true).unwrap();
    assert_eq!(
        updated.iter().filter(|c| c.action == Action::Set).count(),
        2
    );
    assert!(fs::read_to_string(first).unwrap().contains("4200"));
    assert_eq!(fs::read_to_string(last).unwrap(), r#"{"enabled":true}"#);
}

#[test]
fn real_config_wins_over_template_and_custom_game_folder_is_isolated() {
    let f = Fixture::new();
    let custom = f.0.join("external");
    fs::create_dir(&custom).unwrap();
    let existing = f.put("player", FILE, DEFAULTS);
    f.put("player", "nested/file.json", "{}");
    f.put("player", "private.txt", "hello");
    assert_eq!(
        f.store("player").list_files().unwrap(),
        [FILE, "nested/file.json"]
    );
    let store = Store::open(
        &f.0,
        "player",
        Some(&custom),
        Templates::from([(FILE.into(), DEFAULTS.into())]),
    )
    .unwrap();
    let doc = store.read(FILE).unwrap();
    assert!(doc.from_template);
    store
        .update(FILE, &doc.revision, &values(json!({"/duration":700})))
        .unwrap();
    let current = store.read(FILE).unwrap();
    assert!(!current.from_template);
    assert_eq!(current.fields[0].value, json!(700));
    assert_eq!(fs::read_to_string(existing).unwrap(), DEFAULTS);
    assert!(matches!(
        store.update(FILE, &doc.revision, &values(json!({"/iron":false}))),
        Err(Error::Changed)
    ));
}

#[cfg(unix)]
#[test]
fn symlinked_files_and_directories_cannot_redirect_edits() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let other = f.put("author", FILE, DEFAULTS);
    let config = f.game("player").join("config");
    fs::create_dir(&config).unwrap();
    symlink(&other, config.join(FILE)).unwrap();
    symlink(other.parent().unwrap(), config.join("outside")).unwrap();
    let store = f.store("player");
    assert!(store.list_files().unwrap().is_empty());
    for path in [FILE, "outside/door.json5"] {
        assert!(matches!(
            store.update(path, "fake", &values(json!({"/duration":1}))),
            Err(Error::Path)
        ));
    }
    assert_eq!(fs::read_to_string(other).unwrap(), DEFAULTS);
}
