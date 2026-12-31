// Source-authored synthetic inputs only. Never use real account credentials.
use opencore_launch::{AccountInfo, LaunchInputs, LaunchPlan, RendererMetadata, compile_launch_plan};
use serde_json::{Value, json};
use std::fmt::Debug;

const MARKER: &str = "OC_AUTH_DEBUG_SYNTHETIC_CANARY";
fn c(field: &str) -> String {
    format!("{MARKER}_{field}")
}
fn assert_debug_private<T: Debug + Clone>(value: &T, type_name: &str) {
    let forms = [
        format!("{value:?}"),
        format!("{value:#?}"),
        format!("{:?}", Some(vec![value.clone()])),
    ];
    for form in forms {
        assert!(form.contains(type_name), "missing useful diagnostic type");
        assert!(!form.contains(MARKER), "synthetic marker leaked through Debug");
    }
}
fn roundtrip<T>(value: Value) -> T
where
    T: serde::de::DeserializeOwned + serde::Serialize,
{
    let typed: T = serde_json::from_value(value.clone()).unwrap();
    assert!(
        serde_json::to_value(&typed).unwrap() == value,
        "existing serde payload must remain exact"
    );
    typed
}

fn account_json() -> Value {
    json!({
        "username": c("player"),
        "uuid": c("uuid"),
        "accessToken": c("game_token"),
        "accountType": c("arbitrary_account_type")
    })
}
#[test]
fn account_debug_is_safe_for_any_account_type_without_changing_serde() {
    let mut account: AccountInfo = roundtrip(account_json());
    assert_debug_private(&account, "AccountInfo");
    for allowed in ["msa", "legacy"] {
        account.account_type = allowed.into();
        assert_debug_private(&account, "AccountInfo");
        assert!(format!("{account:?}").contains(allowed));
    }
    assert!(account.access_token == c("game_token"));
}
fn launch_input() -> LaunchInputs {
    roundtrip(json!({
        "javaBinary": c("java_path"),
        "mainClass": c("main_class"),
        "classpath": [c("classpath_1"), c("classpath_2")],
        "jvmArgs": [c("permissive_jvm_arg"), "-Dtoken=\u{4f}C_AUTH_DEBUG_SYNTHETIC_CANARY_inline"],
        "gameArgs": ["--accessToken", "${auth_access_token}", c("arbitrary_game_arg"), "${auth_uuid}"],
        "gameDirectory": c("game_directory"),
        "assetsRoot": c("assets_root"),
        "assetsIndexName": c("assets_index"),
        "librariesDirectory": c("libraries_directory"),
        "nativesDirectory": c("natives_directory"),
        "nativeLibraryDir": c("native_library_dir"),
        "versionName": c("version_name"),
        "versionType": c("version_type"),
        "account": account_json(),
        "launcherName": c("launcher_name"),
        "launcherVersion": c("launcher_version"),
        "memoryMb": 512,
        "resolution": [320, 240],
        "extraJvmArgs": [c("extra_jvm_arg")],
        "extraGameArgs": [c("extra_game_arg")],
        "extraEnv": { (c("env_key")): c("env_value") }
    }))
}
#[test]
fn inputs_and_actual_compiled_plan_keep_launch_values_but_debug_redacts() {
    let input = launch_input();
    assert_debug_private(&input, "LaunchInputs");
    let plan = compile_launch_plan(&input).unwrap();
    assert_debug_private(&plan, "LaunchPlan");
    // The real compiler still receives and expands the GAME access token.
    // Debug redaction is not a change to serialization or launch semantics.
    assert!(
        plan.game_args.windows(2).any(|pair| {
            pair[0] == "--accessToken" && pair[1] == c("game_token")
        })
    );
    assert!(plan.game_args.contains(&c("uuid")));
    assert!(plan.game_args.contains(&c("extra_game_arg")));
    assert!(plan.jvm_args.contains(&c("extra_jvm_arg")));
    assert!(plan.env.get(&c("env_key")) == Some(&c("env_value")));
    let encoded = serde_json::to_value(&plan).unwrap();
    let rebuilt: LaunchPlan = serde_json::from_value(encoded).unwrap();
    assert!(plan == rebuilt);
}
#[test]
fn direct_plan_every_string_field_and_renderer_metadata_are_private() {
    let plan: LaunchPlan = roundtrip(json!({
        "javaBinary": c("plan_java"),
        "mainClass": c("plan_main"),
        "classpath": [c("plan_classpath")],
        "classpathArg": c("plan_classpath_arg"),
        "gameDirectory": c("plan_game_dir"),
        "jvmArgs": [c("plan_jvm")],
        "gameArgs": [c("plan_game_args")],
        "env": { (c("plan_env_key")): c("plan_env_value") },
        "ldLibraryPath": c("plan_ld_library_path")
    }));
    assert_debug_private(&plan, "LaunchPlan");
    let renderer: RendererMetadata = roundtrip(json!({
        "library": c("renderer_library"),
        "env": { (c("renderer_env_key")): c("renderer_env_value") },
        "abis": [c("renderer_abi")],
        "minApi": 29,
        "maxApi": 37,
        "minLwjgl": c("renderer_min_lwjgl"),
        "maxLwjgl": c("renderer_max_lwjgl")
    }));
    assert_debug_private(&renderer, "RendererMetadata");
    assert!(format!("{renderer:?}").contains("env_count"));
}
