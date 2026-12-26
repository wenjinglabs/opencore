//! The trusted caller creates the outer request. An untrusted publisher only
//! supplies the nested preset document and cannot set permissions or paths.
use crate::jni_util::jstring_arg;
use jni::objects::{JObject, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use opencore_engine::mod_config::{Error, Result, Selection, Store, Values};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    policy: Option<String>,
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Operation {
    List,
    Read {
        file: String,
    },
    Update {
        file: String,
        revision: String,
        changes: Values,
    },
    SelectProvider {
        file: String,
        revision: String,
        group: String,
        profile: String,
    },
    ProviderProfiles {
        group: String,
        owner: String,
    },
    ActiveProvider {
        group: String,
        owner: String,
    },
    Export {
        pack: String,
        revision: u64,
        selection: Selection,
    },
    Preview {
        pack: String,
        preset: String,
        allowed: Selection,
        replace: bool,
    },
    Apply {
        pack: String,
        preset: String,
        allowed: Selection,
        replace: bool,
    },
}

fn serialize(value: impl Serialize) -> Result<String> {
    serde_json::to_string(&value).map_err(|_| Error::Format)
}

fn execute(root: &str, id: &str, game: &str, templates: &str, request: &str) -> Result<String> {
    if templates.len() > 16 * 1024 * 1024 || request.len() > 2 * 1024 * 1024 {
        return Err(Error::Limit);
    }
    let args: Request = serde_json::from_str(request).map_err(|_| Error::Preset)?;
    let templates = serde_json::from_str(templates).map_err(|_| Error::Format)?;
    let store = Store::open(
        Path::new(root),
        id,
        (!game.is_empty()).then(|| Path::new(game)),
        templates,
    )?;
    let store = match args.policy {
        Some(policy) => store.with_policy(&policy)?,
        None => store,
    };
    match args.operation {
        Operation::List => serialize(store.list_files()?),
        Operation::Read { file } => serialize(store.read(&file)?),
        Operation::Update {
            file,
            revision,
            changes,
        } => serialize(store.update(&file, &revision, &changes)?),
        Operation::SelectProvider {
            file,
            revision,
            group,
            profile,
        } => serialize(store.select_provider(&file, &revision, &group, &profile)?),
        Operation::ProviderProfiles { group, owner } => {
            serialize(store.provider_profiles_for(&group, &owner)?)
        }
        Operation::ActiveProvider { group, owner } => {
            serialize(store.active_provider_for(&group, &owner)?)
        }
        Operation::Export {
            pack,
            revision,
            selection,
        } => store.export_preset(&pack, revision, &selection),
        Operation::Preview {
            pack,
            preset,
            allowed,
            replace,
        } => serialize(store.preview_preset(&pack, &preset, &allowed, replace)?),
        Operation::Apply {
            pack,
            preset,
            allowed,
            replace,
        } => serialize(store.apply_preset(&pack, &preset, &allowed, replace)?),
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeModConfigs<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    id: JString<'local>,
    game: JString<'local>,
    templates: JString<'local>,
    request: JString<'local>,
) -> jstring {
    let result = (|| -> std::result::Result<_, String> {
        let output = execute(
            &jstring_arg(&mut env, &root)?,
            &jstring_arg(&mut env, &id)?,
            &jstring_arg(&mut env, &game)?,
            &jstring_arg(&mut env, &templates)?,
            &jstring_arg(&mut env, &request)?,
        )
        .map_err(|e| e.to_string())?;
        env.new_string(output)
            .map(|s| s.into_raw())
            .map_err(|_| "[CONFIG_LIMIT] Result too large.".to_string())
    })();
    result.unwrap_or_else(|message| {
        let _ = env.throw_new("java/lang/IllegalArgumentException", message);
        std::ptr::null_mut()
    })
}
