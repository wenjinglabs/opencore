// Source-authored synthetic canaries only, no auth, network or launch operation.
use opencore_launch_prepare::LaunchPrepareRequest;
use serde_json::json;

const MARKER: &str = "OC_AUTH_PREPARE_DEBUG_SYNTHETIC_CANARY";
fn c(field: &str) -> String {
    format!("{MARKER}_{field}")
}
#[test]
fn prepare_request_nested_all_string_fields_are_private_but_serde_exact() {
    let encoded = json!({
        "root": c("root"),
        "versionId": c("version_id"),
        "gameDirectory": c("game_directory"),
        "account": {
            "username": c("username"),
            "uuid": c("uuid"),
            "accessToken": c("game_access_token"),
            "accountType": c("unrecognized_account_type")
        },
        "nativeLibraryDir": c("native_library_dir"),
        "javaBinary": c("java_binary"),
        "renderer": c("renderer"),
        "allowRendererFallback": false,
        "runtimeRoot": c("runtime_root"),
        "extraJvmArgs": [c("extra_jvm_arg")],
        "extraGameArgs": [c("extra_game_arg")],
        "extraEnv": { (c("extra_env_key")): c("extra_env_value") },
        "memoryMb": 512,
        "resolution": [320, 240],
        "rendererMetadata": {
            "library": c("renderer_library"),
            "env": { (c("renderer_env_key")): c("renderer_env_value") },
            "abis": [c("abi_in_renderer")],
            "minApi": 29,
            "maxApi": 37,
            "minLwjgl": c("min_lwjgl"),
            "maxLwjgl": c("max_lwjgl")
        },
        "platformAbi": c("platform_abi"),
        "androidApi": 37
    });
    let r: LaunchPrepareRequest = serde_json::from_value(encoded.clone()).unwrap();
    for form in [
        format!("{r:?}"),
        format!("{r:#?}"),
        format!("{:?}", Some(vec![r.clone()])),
    ] {
        assert!(!form.contains(MARKER), "synthetic marker leaked through Debug");
        assert!(form.contains("LaunchPrepareRequest"));
        assert!(form.contains("allow_renderer_fallback"));
    }
    assert!(
        serde_json::to_value(&r).unwrap() == encoded,
        "existing request serde payload must remain exact"
    );
    assert!(r.account.access_token == c("game_access_token"));
}
#[test]
fn prepare_request_absent_optional_shape_and_defaults_remain_unchanged() {
    let input = json!({
        "root": c("root"),
        "versionId": c("version"),
        "account": {
            "username": c("username"),
            "uuid": c("uuid"),
            "accessToken": c("game_access_token"),
            "accountType": "msa"
        },
        "nativeLibraryDir": c("native_library_dir")
    });
    let r: LaunchPrepareRequest = serde_json::from_value(input).unwrap();
    assert!(r.allow_renderer_fallback);
    assert!(r.game_directory.is_none() && r.renderer_metadata.is_none());
    assert!(r.extra_env.is_empty() && r.extra_game_args.is_empty());
    assert!(!format!("{r:?}").contains(MARKER));
    assert!(!format!("{r:#?}").contains(MARKER));
}
