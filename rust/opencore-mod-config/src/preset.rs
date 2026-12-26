//! Versioned pack defaults. An untrusted payload cannot set the target,
//! expand the host's selection or request replacement of personal settings.
use crate::{files, Error, Result, Store, Values};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub type Selection = BTreeMap<String, Vec<String>>;
const MAX_PRESET: usize = 256 * 1024;
const MAX_REVISION: u64 = 9_007_199_254_740_991;

#[derive(Debug, Serialize, PartialEq, Eq, Copy, Clone)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Action {
    Set,
    KeepLocal,
    Unchanged,
}

#[derive(Debug, Serialize)]
pub struct Change {
    pub file: String,
    pub key: String,
    pub action: Action,
    pub current: Value,
    pub incoming: Value,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Preset {
    format: u32,
    pack_id: String,
    revision: u64,
    minecraft: String,
    loader: Option<String>,
    loader_version: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    key: String,
    value: Value,
}

fn validate_scope(pack: &str, revision: u64) -> Result<()> {
    if pack.is_empty()
        || pack.len() > 128
        || !pack
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b':'))
        || !(1..=MAX_REVISION).contains(&revision)
    {
        return Err(Error::Preset);
    }
    Ok(())
}

fn check_selection(selection: &Selection) -> Result<()> {
    if selection.is_empty()
        || selection.len() > 256
        || selection.values().map(Vec::len).sum::<usize>() > 2048
    {
        return Err(Error::Preset);
    }
    for (file, keys) in selection {
        files::validate_name(file)?;
        if keys.is_empty()
            || keys.iter().collect::<BTreeSet<_>>().len() != keys.len()
            || keys.iter().any(|k| !k.starts_with('/') || k.len() > 768)
        {
            return Err(Error::Preset);
        }
    }
    Ok(())
}

impl Preset {
    fn decode(raw: &str) -> Result<Self> {
        if raw.len() > MAX_PRESET {
            return Err(Error::Limit);
        }
        let mut preset: Self = serde_json::from_str(raw).map_err(|_| Error::Preset)?;
        validate_scope(&preset.pack_id, preset.revision)?;
        if preset.format != 1 || preset.entries.is_empty() || preset.entries.len() > 2048 {
            return Err(Error::Preset);
        }
        preset
            .entries
            .sort_by(|a, b| (&a.file, &a.key).cmp(&(&b.file, &b.key)));
        for pair in preset.entries.windows(2) {
            if pair[0].file == pair[1].file && pair[0].key == pair[1].key {
                return Err(Error::Preset);
            }
        }
        Ok(preset)
    }

    fn encode(&self) -> Result<String> {
        let json = serde_json::to_string(self).map_err(|_| Error::Preset)?;
        if json.len() > MAX_PRESET {
            return Err(Error::Limit);
        }
        Ok(json)
    }
}

impl Store {
    /// Export only explicitly selected settings, without file contents or comments.
    pub fn export_preset(
        &self,
        pack: &str,
        revision: u64,
        selection: &Selection,
    ) -> Result<String> {
        validate_scope(pack, revision)?;
        check_selection(selection)?;
        let mut entries = Vec::new();
        let mut bytes = 0;
        for (file, keys) in selection {
            let loaded = self.load(file)?;
            bytes += loaded.text.len();
            if bytes > files::MAX_BATCH {
                return Err(Error::Limit);
            }
            let mut values = Values::new();
            for key in keys.iter().collect::<BTreeSet<_>>() {
                let field = loaded.fields.get(key).ok_or(Error::Field)?;
                field.encode(&field.value, file.ends_with(".properties"))?;
                values.insert(key.clone(), field.value.clone());
                entries.push(Entry {
                    file: file.clone(),
                    key: key.clone(),
                    value: field.value.clone(),
                });
            }
            self.policy.check(file, &values, true)?;
        }
        Preset {
            format: 1,
            pack_id: pack.to_string(),
            revision,
            minecraft: self.meta.mc_version.clone(),
            loader: self.meta.loader.clone(),
            loader_version: self.meta.loader_version.clone(),
            entries,
        }
        .encode()
    }

    /// The same checks as apply, without touching the instance or recording a revision.
    pub fn preview_preset(
        &self,
        pack: &str,
        json: &str,
        allowed: &Selection,
        replace_local: bool,
    ) -> Result<Vec<Change>> {
        self.sync(pack, json, allowed, replace_local, false)
    }

    /// When replace_local is false only values matching a previous publisher
    /// baseline, or missing files with a local template, can be overwritten.
    pub fn apply_preset(
        &self,
        pack: &str,
        json: &str,
        allowed: &Selection,
        replace_local: bool,
    ) -> Result<Vec<Change>> {
        self.sync(pack, json, allowed, replace_local, true)
    }

    fn sync(
        &self,
        pack: &str,
        json: &str,
        allowed: &Selection,
        replace_local: bool,
        apply: bool,
    ) -> Result<Vec<Change>> {
        check_selection(allowed)?;
        let preset = Preset::decode(json)?;
        if preset.pack_id != pack
            || preset.minecraft != self.meta.mc_version
            || preset.loader != self.meta.loader
            || preset.loader_version != self.meta.loader_version
        {
            return Err(Error::Target);
        }
        let mut groups: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
        for entry in &preset.entries {
            if !allowed
                .get(&entry.file)
                .is_some_and(|keys| keys.contains(&entry.key))
            {
                return Err(Error::Denied);
            }
            groups.entry(&entry.file).or_default().push(entry);
        }
        let _guard = apply.then(|| files::lock(&self.instance)).transpose()?;
        let (history_name, original) = files::history(&self.instance, &self.game, pack)?;
        let history = original
            .as_deref()
            .map(Preset::decode)
            .transpose()
            .map_err(|_| Error::History)?;
        let mut previous = BTreeMap::new();
        if let Some(old) = &history {
            if old.pack_id != pack {
                return Err(Error::History);
            }
            if preset.revision < old.revision || (preset.revision == old.revision && preset != *old)
            {
                return Err(Error::Revision);
            }
            if old.minecraft == preset.minecraft
                && old.loader == preset.loader
                && old.loader_version == preset.loader_version
            {
                for entry in &old.entries {
                    previous.insert((entry.file.as_str(), entry.key.as_str()), &entry.value);
                }
            }
        }
        let mut changes = Vec::new();
        let mut writes = Vec::new();
        let mut bytes = 0;
        for (file, entries) in groups {
            let loaded = self.load(file)?;
            bytes += loaded.text.len();
            if bytes > files::MAX_BATCH {
                return Err(Error::Limit);
            }
            let values = entries
                .iter()
                .map(|e| (e.key.clone(), e.value.clone()))
                .collect();
            self.policy.check(file, &values, true)?;
            // Do not combine half a publisher profile with the player's
            // model or endpoint, even when one new value happens to match.
            let follows = |key: &str| {
                previous
                    .get(&(file, key))
                    .is_some_and(|v| loaded.fields.get(key).is_some_and(|f| f.equals(v)))
            };
            let protected: BTreeSet<_> = self
                .policy
                .providers
                .iter()
                .filter(|g| g.file == file && g.keys().iter().any(|k| !follows(k)))
                .flat_map(|g| g.keys())
                .collect();
            let mut updates = Values::new();
            for e in entries {
                let f = loaded.fields.get(&e.key).ok_or(Error::Field)?;
                f.encode(&e.value, file.ends_with(".properties"))?;
                let action = if !loaded.from_template && f.equals(&e.value) {
                    Action::Unchanged
                } else if loaded.from_template
                    || replace_local
                    || (follows(&e.key) && !protected.contains(e.key.as_str()))
                {
                    updates.insert(e.key.clone(), e.value.clone());
                    Action::Set
                } else {
                    Action::KeepLocal
                };
                changes.push(Change {
                    file: e.file.clone(),
                    key: e.key.clone(),
                    action,
                    current: f.value.clone(),
                    incoming: e.value.clone(),
                });
            }
            if !updates.is_empty() {
                let next = loaded.updated(&updates, &self.policy)?;
                writes.push(files::Write::config(&self.game, &loaded, next)?);
            }
        }
        let serialized = preset.encode()?;
        if apply {
            if original.as_deref() != Some(&serialized) {
                writes.push(files::Write::state(
                    &self.instance,
                    history_name,
                    original,
                    serialized,
                ));
            }
            files::commit(writes)?;
        }
        Ok(changes)
    }
}
