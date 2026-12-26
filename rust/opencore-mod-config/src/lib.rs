//! Data-only mod settings for hosts and pack creators. This crate has no network client.
//! Local schemas and edit permissions are supplied by the host, never by a preset.

mod files;
mod format;
mod policy;
mod preset;
use policy::Policy;
pub use policy::ProviderProfile;

pub use format::{Field, Kind};
use opencore_instance::InstanceMetadata;
pub use preset::{Action, Change, Selection};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub type Values = BTreeMap<String, Value>;
pub type Templates = BTreeMap<String, String>;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("[INVALID_INSTANCE] Select a completed installation.")]
    Instance,
    #[error("[INVALID_CONFIG_PATH] Only regular files under config/ are supported.")]
    Path,
    #[error("[CONFIG_MISSING] Generate the config or supply a trusted local template.")]
    Missing,
    #[error("[CONFIG_FORMAT] Invalid or unsupported configuration syntax.")]
    Format,
    #[error("[CONFIG_LIMIT] Size, depth or item limit exceeded.")]
    Limit,
    #[error("[CONFIG_FIELD] Unknown or non-editable field.")]
    Field,
    #[error("[CONFIG_VALUE] Unexpected type, option or numeric range.")]
    Value,
    #[error("[CONFIG_CHANGED] File changed. Read it again before saving.")]
    Changed,
    #[error("[CONFIG_BUSY] Another configuration edit is active.")]
    Busy,
    #[error("[PRESET_INVALID] Invalid preset or selection.")]
    Preset,
    #[error("[PRESET_TARGET] Wrong pack, game version or mod loader.")]
    Target,
    #[error("[PRESET_DENIED] A field is outside the host's approved selection.")]
    Denied,
    #[error("[PRESET_REVISION] Stale or conflicting revision.")]
    Revision,
    #[error("[PRESET_HISTORY] Cannot read the previous publisher settings.")]
    History,
    #[error("[CONFIG_POLICY] Invalid local configuration policy.")]
    Policy,
    #[error("[CONFIG_PROVIDER] Unknown, incomplete or mixed provider profile.")]
    Provider,
    #[error(
        "[CONFIG_INLINE_KEY] The configured credential field must exist and be an empty string."
    )]
    InlineCredential,
    #[error("[CONFIG_IO] {0}")]
    Io(#[from] std::io::Error),
    #[error("[CONFIG_RECOVERY] An interrupted rollback needs manual recovery.")]
    Recovery,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub file: String,
    pub revision: String,
    pub from_template: bool,
    pub fields: Vec<Field>,
}

pub struct Store {
    instance: PathBuf,
    game: PathBuf,
    meta: InstanceMetadata,
    templates: Templates,
    policy: Policy,
}

pub(crate) fn digest(data: &str) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(data.as_bytes()) {
        write!(&mut hex, "{byte:02x}").unwrap();
    }
    hex
}

struct Loaded {
    name: String,
    text: String,
    from_template: bool,
    fields: BTreeMap<String, Field>,
    occupied: std::collections::BTreeSet<String>,
}

impl Loaded {
    fn revision(&self) -> String {
        let source = if self.from_template {
            "template"
        } else {
            "file"
        };
        format!("{source}:{}", digest(&self.text))
    }

    fn document(self) -> Document {
        Document {
            revision: self.revision(),
            file: self.name,
            from_template: self.from_template,
            fields: self.fields.into_values().collect(),
        }
    }

    fn updated(&self, changes: &Values, policy: &Policy) -> Result<String> {
        if changes.is_empty() {
            return Err(Error::Field);
        }
        policy.check_switch(&self.name, changes, &self.occupied)?;
        let mut replacements = Vec::with_capacity(changes.len());
        for (key, value) in changes {
            let field = self.fields.get(key).ok_or(Error::Field)?;
            let encoded = field.encode(value, self.name.ends_with(".properties"))?;
            if !field.equals(value) {
                replacements.push((field.span.clone(), encoded));
            }
        }
        replacements.sort_unstable_by_key(|(range, _)| range.start);
        let mut out = String::with_capacity(self.text.len());
        let mut cursor = 0;
        for (range, encoded) in replacements {
            out.push_str(self.text.get(cursor..range.start).ok_or(Error::Format)?);
            out.push_str(&encoded);
            cursor = range.end;
        }
        out.push_str(&self.text[cursor..]);
        if out.len() > files::MAX_FILE {
            return Err(Error::Limit);
        }
        // Validate the output before any destination is touched.
        let parsed = format::parse(&self.name, &out, policy)?.values;
        if changes
            .iter()
            .any(|(key, value)| !parsed.get(key).is_some_and(|f| f.equals(value)))
        {
            return Err(Error::Value);
        }
        Ok(out)
    }
}

impl Store {
    /// Open an existing installed instance. A custom game directory follows LaunchConfig.
    /// Templates are local, trusted defaults for files not yet created by a mod.
    pub fn open(root: &Path, id: &str, game: Option<&Path>, templates: Templates) -> Result<Self> {
        let (instance, meta) = files::installation(root, id)?;
        let game = game
            .map(Path::to_path_buf)
            .unwrap_or_else(|| instance.join(".minecraft"));
        files::check_game(&game)?;
        if templates.len() > 256
            || templates.values().map(String::len).sum::<usize>() > files::MAX_BATCH
        {
            return Err(Error::Limit);
        }
        for (name, text) in &templates {
            files::validate_name(name)?;
            if text.len() > files::MAX_FILE {
                return Err(Error::Limit);
            }
        }
        Ok(Self {
            instance,
            game,
            meta,
            templates,
            policy: Policy::default(),
        })
    }

    pub fn list_files(&self) -> Result<Vec<String>> {
        let mut files = files::list(&self.game)?;
        files.extend(self.templates.keys().cloned());
        Ok(files.into_iter().collect())
    }

    fn load(&self, file: &str) -> Result<Loaded> {
        let existing = files::read_config(&self.game, file)?;
        let from_template = existing.is_none();
        let text = existing
            .or_else(|| self.templates.get(file).cloned())
            .ok_or(Error::Missing)?;
        let parsed = format::parse(file, &text, &self.policy)?;
        if from_template && !parsed.occupied.is_empty() {
            // Never materialize a template carrying legacy credentials, even
            // when the caller only asks to edit an unrelated setting.
            return Err(Error::InlineCredential);
        }
        Ok(Loaded {
            name: file.to_owned(),
            text,
            fields: parsed.values,
            occupied: parsed.occupied,
            from_template,
        })
    }

    pub fn read(&self, file: &str) -> Result<Document> {
        Ok(self.load(file)?.document())
    }

    /// Compare-and-swap a set of scalar fields. Unknown keys never create new fields.
    pub fn update(&self, file: &str, revision: &str, changes: &Values) -> Result<Document> {
        let _guard = files::lock(&self.instance)?;
        let loaded = self.load(file)?;
        if loaded.revision() != revision {
            return Err(Error::Changed);
        }
        self.policy.check(file, changes, false)?;
        let text = loaded.updated(changes, &self.policy)?;
        if loaded.from_template || text != loaded.text {
            let write = files::Write::config(&self.game, &loaded, text)?;
            files::commit(vec![write])?;
        }
        self.read(file)
    }
}
