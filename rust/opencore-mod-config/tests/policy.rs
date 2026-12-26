use opencore_mod_config::{Action, Error, Kind, Selection, Store, Templates, Values};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const FILE: &str = "plugin.toml";
const BASE:&str="[chat]\n# Allowed Values: LOCAL, REMOTE\nprovider=\"LOCAL\"\nmodel=\"old\"\nendpoint=\"https://old.example/v1\"\napiKey=\"\"\nnotes=\"\" # preserve\nprivate=\"local\"\non=true\n";
const NEXT: &str = "https://new.example/v1";
fn policy() -> Value {
    json!({"version":1,"text":[
        {"file":FILE,"key":"/chat/notes","maxBytes":128,"multiline":true,"shared":true},
        {"file":FILE,"key":"/chat/private","maxBytes":12}
    ], "providers":[{"id":"chat","file":FILE,"providerKey":"/chat/provider","modelKey":"/chat/model","endpointKey":"/chat/endpoint","credentialKey":"/chat/apiKey","shared":true,
        "profiles":[
          {"id":"one","provider":"LOCAL","model":"old","endpoint":"https://old.example/v1"},
          {"id":"two","provider":"REMOTE","model":"new/v2","endpoint":NEXT},
          {"id":"user","provider":"LOCAL","model":"other","endpoint":"https://old.example/v1"}
        ]}]})
}
struct Lab(PathBuf);
impl Lab {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "oc-mod-policy-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let lab = Self(root);
        for id in ["author", "player"] {
            let f = lab.0.join("instances").join(id);
            fs::create_dir_all(f.join(".minecraft/config")).unwrap();
            fs::write(
                f.join("instance.json"),
                json!({"id":id,"mcVersion":"1.20.1","loader":"forge","loaderVersion":"47.3.19"})
                    .to_string(),
            )
            .unwrap();
            fs::write(lab.file(id), BASE).unwrap();
        }
        lab
    }
    fn file(&self, id: &str) -> PathBuf {
        self.0
            .join("instances")
            .join(id)
            .join(".minecraft/config")
            .join(FILE)
    }
    fn base(&self, id: &str) -> Store {
        Store::open(&self.0, id, None, Templates::new()).unwrap()
    }
    fn open(&self, id: &str) -> Store {
        self.base(id).with_policy(&policy().to_string()).unwrap()
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn values(v: Value) -> Values {
    serde_json::from_value(v).unwrap()
}
fn allow(keys: &[&str]) -> Selection {
    Selection::from([(FILE.into(), keys.iter().map(|k| k.to_string()).collect())])
}
fn full() -> Selection {
    allow(&[
        "/chat/provider",
        "/chat/endpoint",
        "/chat/model",
        "/chat/notes",
    ])
}
fn choose(s: &Store, id: &str) {
    s.select_provider(FILE, &s.read(FILE).unwrap().revision, "chat", id)
        .unwrap();
}
fn edit(s: &Store, v: Value) -> Result<(), Error> {
    s.update(FILE, &s.read(FILE)?.revision, &values(v))
        .map(|_| ())
}

#[test]
fn text_is_opt_in_round_trips_and_preserves_surrounding_toml() {
    let lab = Lab::new();
    let q = lab.base("author");
    assert!(matches!(
        edit(&q, json!({"/chat/notes":"hidden"})),
        Err(Error::Field)
    ));
    let s = lab.open("author");
    let original = s.read(FILE).unwrap();
    assert!(original
        .fields
        .iter()
        .any(|f| f.kind == Kind::Text && f.key == "/chat/notes"));
    let prompt = "Hello \"Ada\" \\ 🍂\n[chat]\napiKey = \"a literal in a prompt\"";
    let new_doc = s
        .update(
            FILE,
            &original.revision,
            &values(json!({"/chat/notes":prompt})),
        )
        .unwrap();
    assert!(new_doc
        .fields
        .iter()
        .any(|f| f.key == "/chat/notes" && f.value == prompt));
    assert!(!new_doc.fields.iter().any(|f| f.key == "/chat/apiKey"));
    assert!(matches!(
        s.update(
            FILE,
            &original.revision,
            &values(json!({"/chat/notes":"stale"}))
        ),
        Err(Error::Changed)
    ));
    let path = lab.file("author");
    let current = fs::read_to_string(&path).unwrap();
    assert!(current.contains(" # preserve\n") && current.contains("apiKey=\"\"\n"));
    for bad in [
        json!("\u{0}"),
        json!("树".repeat(43)),
        json!(false),
        json!("forbidden\r"),
    ] {
        assert!(matches!(
            edit(&s, json!({"/chat/notes":bad})),
            Err(Error::Value)
        ));
    }
    assert_eq!(fs::read_to_string(path).unwrap(), current);
}

#[test]
fn local_text_and_provider_permissions_are_checked_on_both_sides() {
    let lab = Lab::new();
    let author = lab.open("author");
    let selection = allow(&["/chat/private"]);
    edit(&author, json!({"/chat/private":"updated"})).unwrap();
    assert!(matches!(
        edit(&author, json!({"/chat/private":"two\nlines"})),
        Err(Error::Value)
    ));
    assert!(matches!(
        author.export_preset("p", 1, &selection),
        Err(Error::Denied)
    ));
    let mut public = policy();
    public["text"][1]["shared"] = json!(true);
    let sender = lab.base("author").with_policy(&public.to_string()).unwrap();
    let wire = sender.export_preset("p", 1, &selection).unwrap();
    let player = lab.open("player");
    assert!(matches!(
        player.apply_preset("p", &wire, &selection, true),
        Err(Error::Denied)
    ));
    let mut private = policy();
    private["providers"][0]["shared"] = json!(false);
    let locked = lab
        .base("player")
        .with_policy(&private.to_string())
        .unwrap();
    let wire = author.export_preset("p", 1, &full()).unwrap();
    assert!(matches!(
        locked.preview_preset("p", &wire, &full(), true),
        Err(Error::Denied)
    ));
    assert!(matches!(
        locked.export_preset("p", 1, &full()),
        Err(Error::Denied)
    ));
    assert_eq!(fs::read_to_string(lab.file("player")).unwrap(), BASE);
}

#[test]
fn policy_cannot_authorize_credential_paths_or_remote_authority() {
    let lab = Lab::new();
    for key in [
        "/chat/apiKey",
        "/other/groqKey",
        "/llm/access_token",
        "/auth/secret",
        "/chat/apiUrl",
        "/custom/promptFile",
        "/chat/endpoint",
        "/session/headers",
    ] {
        let mut c = policy();
        c["text"][0]["key"] = json!(key);
        assert!(matches!(
            lab.base("player").with_policy(&c.to_string()),
            Err(Error::Policy)
        ));
    }
    for endpoint in [
        "http://untrusted.example",
        "https://u:p@test.example",
        "https://test.example/?k=q",
        "https://test.example/x#route",
        "https://test.example/../bad",
        "invalid",
    ] {
        let mut c = policy();
        c["providers"][0]["profiles"][0]["endpoint"] = json!(endpoint);
        assert!(matches!(
            lab.base("player").with_policy(&c.to_string()),
            Err(Error::Policy)
        ));
    }
    for invalid in [
        json!({"version":2}),
        json!({"version":1,"allowLocalSecrets":true}),
        json!({"version":1,"text":[{"file":"bad.properties","key":"/ok","maxBytes":2}]}),
    ] {
        assert!(matches!(
            lab.base("author").with_policy(&invalid.to_string()),
            Err(Error::Policy)
        ));
    }
}

#[test]
fn provider_switch_is_atomic_local_and_binds_the_key_to_the_profile() {
    let lab = Lab::new();
    let author = lab.open("author");
    let player = lab.open("player");
    let first = author.active_provider("chat").unwrap().unwrap();
    assert_eq!(first.id, "one");
    assert_eq!(first.scope.len(), 64);
    let alice = author
        .active_provider_for("chat", "alice")
        .unwrap()
        .unwrap();
    let bob = author.active_provider_for("chat", "bob").unwrap().unwrap();
    assert_ne!(alice.scope, bob.scope);
    assert!(matches!(
        author.active_provider_for("chat", ""),
        Err(Error::Provider)
    ));
    assert_ne!(
        first.scope,
        player.active_provider("chat").unwrap().unwrap().scope
    );
    assert!(matches!(
        edit(&author, json!({"/chat/model":"new/v2"})),
        Err(Error::Provider)
    ));
    let mixed = json!({"/chat/model":"new/v2","/chat/provider":"LOCAL","/chat/endpoint":NEXT});
    assert!(matches!(edit(&author, mixed), Err(Error::Provider)));
    assert!(matches!(
        author.export_preset("p", 1, &allow(&["/chat/provider"])),
        Err(Error::Provider)
    ));
    assert_eq!(fs::read_to_string(lab.file("author")).unwrap(), BASE);
    let original = author.read(FILE).unwrap();
    choose(&author, "two");
    assert!(matches!(
        author.select_provider(FILE, &original.revision, "chat", "one"),
        Err(Error::Changed)
    ));
    let next = author.active_provider("chat").unwrap().unwrap();
    assert_ne!(first.scope, next.scope);
    assert_eq!(
        (
            next.id.as_str(),
            next.provider.as_str(),
            next.endpoint.as_str(),
            next.model.as_str()
        ),
        ("two", "REMOTE", NEXT, "new/v2")
    );
    choose(&author, "one");
    assert_eq!(
        lab.open("author")
            .active_provider("chat")
            .unwrap()
            .unwrap()
            .scope,
        first.scope
    );
    let mut other = policy();
    other["providers"][0]["profiles"][0]["endpoint"] = json!("https://replacement.example/v1");
    let alt = lab.base("author").with_policy(&other.to_string()).unwrap();
    fs::write(
        lab.file("author"),
        BASE.replace("old.example", "replacement.example"),
    )
    .unwrap();
    assert_ne!(
        alt.active_provider("chat").unwrap().unwrap().scope,
        first.scope
    );
}

#[test]
fn remote_updates_preserve_personal_profile_as_a_unit_and_reject_mixed_values() {
    let lab = Lab::new();
    let author = lab.open("author");
    let p = lab.open("player");
    let v1 = author.export_preset("p", 1, &full()).unwrap();
    p.apply_preset("p", &v1, &full(), false).unwrap();
    choose(&author, "two");
    choose(&p, "user");
    edit(&author, json!({"/chat/notes":"published"})).unwrap();
    let wire = author.export_preset("p", 2, &full()).unwrap();
    assert!(!wire.contains("scope") && !wire.contains("apiKey") && !wire.contains("profiles"));
    let invalid = wire.replace("new/v2", "other");
    assert!(matches!(
        p.apply_preset("p", &invalid, &full(), true),
        Err(Error::Provider)
    ));
    let mut partial: Value = serde_json::from_str(&wire).unwrap();
    partial["entries"].as_array_mut().unwrap().remove(0);
    assert!(matches!(
        p.apply_preset("p", &partial.to_string(), &full(), true),
        Err(Error::Provider)
    ));
    let plan = p.preview_preset("p", &wire, &full(), false).unwrap();
    assert_eq!(
        plan.iter()
            .filter(|c| c.action == Action::KeepLocal)
            .count(),
        3
    );
    assert_eq!(p.active_provider("chat").unwrap().unwrap().id, "user");
    p.apply_preset("p", &wire, &full(), false).unwrap();
    assert_eq!(p.active_provider("chat").unwrap().unwrap().id, "user");
    assert!(fs::read_to_string(lab.file("player"))
        .unwrap()
        .contains("notes=\"published\""));
    p.apply_preset("p", &wire, &full(), true).unwrap();
    assert_eq!(p.active_provider("chat").unwrap().unwrap().id, "two");
    assert_eq!(
        fs::read(lab.file("author")).unwrap(),
        fs::read(lab.file("player")).unwrap()
    );
}

#[test]
fn legacy_inline_keys_are_never_rerouted_or_serialized() {
    let lab = Lab::new();
    let author = lab.open("author");
    let p = lab.open("player");
    let raw = BASE.replace("apiKey=\"\"", "apiKey=\"dummy-private-sentinel\"");
    fs::write(lab.file("player"), &raw).unwrap();
    let doc = p.read(FILE).unwrap();
    assert!(!serde_json::to_string(&doc)
        .unwrap()
        .contains("dummy-private-sentinel"));
    assert!(matches!(
        p.active_provider("chat"),
        Err(Error::InlineCredential)
    ));
    assert!(matches!(
        p.select_provider(FILE, &doc.revision, "chat", "two"),
        Err(Error::InlineCredential)
    ));
    choose(&author, "two");
    let wire = author.export_preset("p", 1, &full()).unwrap();
    assert!(matches!(
        p.apply_preset("p", &wire, &full(), true),
        Err(Error::InlineCredential)
    ));
    assert_eq!(fs::read_to_string(lab.file("player")).unwrap(), raw);
    edit(&p, json!({"/chat/on":false})).unwrap();
    assert!(fs::read_to_string(lab.file("player"))
        .unwrap()
        .contains("dummy-private-sentinel"));
}

#[test]
fn allowlisted_json_and_json5_text_only_touch_the_declared_spans() {
    let lab = Lab::new();
    for (file, raw) in [
        ("a.json", r#"{"text":"a","hidden":"b"}"#),
        ("a.json5", "{text:'a', /* preserved */ hidden:'b',}"),
    ] {
        let source = lab.file("author").with_file_name(file);
        fs::write(&source, raw).unwrap();
        let mut rules = json!({"version":1,"text":[{"file":file,"key":"/text","maxBytes":10,"choices":["a","b"]}]});
        let s = lab.base("author").with_policy(&rules.to_string()).unwrap();
        let doc = s.read(file).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(matches!(
            s.update(file, &doc.revision, &values(json!({"/text":"c"}))),
            Err(Error::Value)
        ));
        s.update(file, &doc.revision, &values(json!({"/text":"b"})))
            .unwrap();
        let actual = fs::read_to_string(source).unwrap();
        assert_eq!(
            actual,
            raw.replacen(
                if file.ends_with('5') { "'a'" } else { "\"a\"" },
                "\"b\"",
                1
            )
        );
        rules["text"][0]["maxBytes"] = json!(0);
        assert!(matches!(
            lab.base("author").with_policy(&rules.to_string()),
            Err(Error::Policy)
        ));
    }
}

#[test]
fn credential_guards_require_an_empty_string_and_do_not_copy_secrets_from_templates() {
    let lab = Lab::new();
    let player = lab.open("player");
    for guard in ["", "apiKey=[]", "apiKey={enabled=true}", "apiKey=false"] {
        let raw = BASE.replace("apiKey=\"\"", guard);
        fs::write(lab.file("player"), &raw).unwrap();
        let doc = player.read(FILE).unwrap();
        assert!(matches!(
            player.active_provider("chat"),
            Err(Error::InlineCredential)
        ));
        assert!(matches!(
            player.select_provider(FILE, &doc.revision, "chat", "two"),
            Err(Error::InlineCredential)
        ));
        assert_eq!(fs::read_to_string(lab.file("player")).unwrap(), raw);
    }
    fs::remove_file(lab.file("player")).unwrap();
    let defaults = Templates::from([(FILE.into(), BASE.replace("apiKey=\"\"", "apiKey=\"demo\""))]);
    let seeded = Store::open(&lab.0, "player", None, defaults)
        .unwrap()
        .with_policy(&policy().to_string())
        .unwrap();
    assert!(matches!(seeded.read(FILE), Err(Error::InlineCredential)));
    assert!(!lab.file("player").exists());
}

#[test]
fn default_receiver_rejects_shared_text_and_unknown_route_cannot_be_exported() {
    let lab = Lab::new();
    let author = lab.open("author");
    edit(&author, json!({"/chat/notes":"public description"})).unwrap();
    let choice = allow(&["/chat/notes"]);
    let wire = author.export_preset("pack", 1, &choice).unwrap();
    assert!(matches!(
        lab.base("player")
            .apply_preset("pack", &wire, &choice, true),
        Err(Error::Field)
    ));
    assert_eq!(fs::read_to_string(lab.file("player")).unwrap(), BASE);
    fs::write(
        lab.file("player"),
        BASE.replace("old.example/v1", "legacy.example/?inline=hidden"),
    )
    .unwrap();
    let player = lab.open("player");
    assert!(player.active_provider("chat").unwrap().is_none());
    let doc = player.read(FILE).unwrap();
    assert!(!serde_json::to_string(&doc)
        .unwrap()
        .contains("inline=hidden"));
    assert!(player.export_preset("pack", 2, &full()).is_err());
    choose(&player, "two");
    assert_eq!(player.active_provider("chat").unwrap().unwrap().id, "two");
}

#[test]
fn list_profiles_for_key_management_without_writing_or_selecting_a_route() {
    let lab = Lab::new();
    let player = lab.open("player");
    let current = player.active_provider_for("chat", "alex").unwrap().unwrap();
    fs::remove_file(lab.file("player")).unwrap();
    let profiles = player.provider_profiles_for("chat", "alex").unwrap();
    assert_eq!(
        profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["one", "two", "user"]
    );
    assert_eq!(current.scope, profiles[0].scope);
    assert_ne!(current.scope, profiles[1].scope);
    assert_ne!(
        current.scope,
        player.provider_profiles_for("chat", "pat").unwrap()[0].scope
    );
    assert!(matches!(
        player.provider_profiles_for("missing", "alex"),
        Err(Error::Provider)
    ));
    assert!(matches!(
        player.provider_profiles_for("chat", "\n"),
        Err(Error::Provider)
    ));
    assert!(!lab.file("player").exists());
}
