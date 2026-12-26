//! Locally pinned fields and provider profiles. The wire preset never supplies this policy.
use crate::{digest, files, Error, Result, Store, Values};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

const MAX_TEXT: usize = 16384;
const MAX_POLICY: usize = 256 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Schema {
    version: u32,
    #[serde(default)]
    text: Vec<Text>,
    #[serde(default)]
    providers: Vec<Provider>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Text {
    file: String,
    key: String,
    max_bytes: usize,
    #[serde(default)]
    multiline: bool,
    #[serde(default)]
    shared: bool,
    #[serde(default)]
    choices: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Provider {
    pub id: String,
    pub file: String,
    provider_key: String,
    model_key: String,
    endpoint_key: String,
    credential_key: String,
    #[serde(default)]
    shared: bool,
    profiles: Vec<Profile>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    id: String,
    provider: String,
    model: String,
    endpoint: String,
}

/// A trusted profile. Use active_provider_for to resolve the current document. The scope is an opaque
/// identifier for private key storage. No key material passes through this type.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderProfile {
    pub id: String,
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub scope: String,
}

#[derive(Clone, Debug)]
pub(crate) enum Rule {
    Text {
        limit: usize,
        multiline: bool,
        choices: Vec<String>,
    },
    Provider {
        choices: Vec<String>,
    },
}

impl Rule {
    pub fn choices(&self) -> &[String] {
        match self {
            Self::Text { choices, .. } | Self::Provider { choices, .. } => choices,
        }
    }

    pub fn accepts(&self, s: &str, reading: bool) -> bool {
        match self {
            Self::Text {
                limit,
                multiline,
                choices,
            } => {
                valid_text(s, *limit, *multiline)
                    && (choices.is_empty()
                        || choices.iter().any(|v| v == s)
                        || (reading && s.is_empty()))
            }
            Self::Provider { choices } => {
                choices.iter().any(|v| v == s) || (reading && s.is_empty())
            }
        }
    }
}

fn valid_text(s: &str, limit: usize, multiline: bool) -> bool {
    s.len() <= limit
        && s.chars()
            .all(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\t')))
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
fn model_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 192
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./:@+".contains(&b))
}
fn approved_endpoint(s: &str) -> bool {
    if !s.is_ascii()
        || s.len() > 1024
        || s.contains(['\\', '?', '#', '@'])
        || s.bytes().any(|b| b <= 32 || b == 127)
    {
        return false;
    }
    let Ok(url) = Url::parse(s) else { return false };
    url.scheme() == "https"
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && (url.as_str() == s || url.as_str().strip_suffix('/') == Some(s))
}

fn valid_pointer(key: &str) -> bool {
    key.starts_with('/')
        && key.len() <= 768
        && key.split('/').skip(1).all(|part| {
            !part.is_empty()
                && !part.chars().any(char::is_control)
                && !part.replace("~0", "").replace("~1", "").contains('~')
        })
}
fn compact(key: &str) -> String {
    key.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|x| x.to_ascii_lowercase())
        .collect()
}
pub(crate) fn sensitive(key: &str) -> bool {
    let name = compact(key);
    [
        "password",
        "secret",
        "token",
        "apikey",
        "credential",
        "privatekey",
        "webhook",
        "accesskey",
        "authorization",
        "bearer",
        "cookie",
        "passphrase",
        "authkey",
        "groqkey",
    ]
    .iter()
    .any(|s| name.contains(s))
        || key.split('/').any(|p| p.eq_ignore_ascii_case("key"))
}
fn reserved_text(key: &str) -> bool {
    let name = compact(key);
    [
        "url",
        "endpoint",
        "headers",
        "file",
        "path",
        "command",
        "script",
        "executable",
        "provider",
        "key",
        "baseuri",
        "baseaddress",
        "proxy",
        "password",
    ]
    .iter()
    .any(|s| name.ends_with(s))
}

#[derive(Default)]
pub(crate) struct Policy {
    pub providers: Vec<Provider>,
    rules: BTreeMap<String, BTreeMap<String, Rule>>,
    local_only: BTreeSet<(String, String)>,
    credentials: BTreeMap<String, BTreeSet<String>>,
}

impl Policy {
    pub fn parse(input: &str) -> Result<Self> {
        if input.len() > MAX_POLICY {
            return Err(Error::Limit);
        }
        let schema: Schema = serde_json::from_str(input).map_err(|_| Error::Policy)?;
        if schema.version != 1 || schema.text.len() > 256 || schema.providers.len() > 32 {
            return Err(Error::Policy);
        }
        let mut out = Self::default();
        for t in schema.text {
            if !(1..=MAX_TEXT).contains(&t.max_bytes)
                || reserved_text(&t.key)
                || t.choices.len() > 128
                || t.choices.iter().any(|v| !valid_text(v, t.max_bytes, false))
                || t.choices.iter().collect::<BTreeSet<_>>().len() != t.choices.len()
            {
                return Err(Error::Policy);
            }
            out.add(
                &t.file,
                &t.key,
                t.shared,
                Rule::Text {
                    limit: t.max_bytes,
                    multiline: t.multiline,
                    choices: t.choices,
                },
            )?;
        }
        for group in schema.providers {
            if !identifier(&group.id)
                || group.profiles.is_empty()
                || group.profiles.len() > 64
                || out.providers.iter().any(|g| g.id == group.id)
                || !valid_pointer(&group.credential_key)
            {
                return Err(Error::Policy);
            }
            let mut ids = BTreeSet::new();
            let mut triples = BTreeSet::new();
            for profile in &group.profiles {
                if !identifier(&profile.id)
                    || !identifier(&profile.provider)
                    || !model_id(&profile.model)
                    || !approved_endpoint(&profile.endpoint)
                    || !ids.insert(&profile.id)
                    || !triples.insert((&profile.provider, &profile.model, &profile.endpoint))
                {
                    return Err(Error::Policy);
                }
            }
            for (i, key) in group.keys().iter().enumerate() {
                let choices = group
                    .profiles
                    .iter()
                    .map(|p| p.parts()[i].to_owned())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                out.add(&group.file, key, group.shared, Rule::Provider { choices })?;
            }
            out.credentials
                .entry(group.file.clone())
                .or_default()
                .insert(group.credential_key.clone());
            out.providers.push(group);
        }
        for (file, keys) in &out.credentials {
            if keys.iter().any(|key| out.rules[file].contains_key(key)) {
                return Err(Error::Policy);
            }
        }
        Ok(out)
    }

    fn add(&mut self, file: &str, key: &str, shared: bool, rule: Rule) -> Result<()> {
        files::validate_name(file)?;
        if file.ends_with(".properties")
            || !valid_pointer(key)
            || sensitive(key)
            || self
                .rules
                .entry(file.into())
                .or_default()
                .insert(key.into(), rule)
                .is_some()
        {
            return Err(Error::Policy);
        }
        if !shared {
            self.local_only.insert((file.into(), key.into()));
        }
        Ok(())
    }

    pub fn rules(&self, file: &str) -> BTreeMap<String, Rule> {
        self.rules.get(file).cloned().unwrap_or_default()
    }
    pub fn credentials(&self, file: &str) -> BTreeSet<String> {
        self.credentials.get(file).cloned().unwrap_or_default()
    }
    pub fn group(&self, id: &str) -> Result<&Provider> {
        self.providers
            .iter()
            .find(|p| p.id == id)
            .ok_or(Error::Provider)
    }

    pub fn check(&self, file: &str, values: &Values, share: bool) -> Result<()> {
        if share
            && !self.local_only.is_empty()
            && values
                .keys()
                .any(|k| self.local_only.contains(&(file.into(), k.clone())))
        {
            return Err(Error::Denied);
        }
        for g in self.providers.iter().filter(|g| g.file == file) {
            if g.keys().iter().any(|k| values.contains_key(*k))
                && g.matching(|k| values.get(k)).is_none()
            {
                return Err(Error::Provider);
            }
        }
        Ok(())
    }

    pub fn check_switch(
        &self,
        file: &str,
        keys: &Values,
        occupied: &BTreeSet<String>,
    ) -> Result<()> {
        for g in self.providers.iter().filter(|g| g.file == file) {
            if g.keys().iter().any(|k| keys.contains_key(*k))
                && occupied.contains(&g.credential_key)
            {
                return Err(Error::InlineCredential);
            }
        }
        Ok(())
    }
}
impl Profile {
    fn parts(&self) -> [&str; 3] {
        [&self.provider, &self.model, &self.endpoint]
    }
}
impl Provider {
    pub fn keys(&self) -> [&str; 3] {
        [&self.provider_key, &self.model_key, &self.endpoint_key]
    }
    fn matching<'a>(&self, lookup: impl Fn(&str) -> Option<&'a Value>) -> Option<&Profile> {
        self.profiles.iter().find(|p| {
            self.keys()
                .into_iter()
                .zip(p.parts())
                .all(|(k, s)| lookup(k).and_then(Value::as_str) == Some(s))
        })
    }
}

impl Store {
    /// Trust this local policy only. Never load it from a publisher's preset.
    pub fn with_policy(mut self, policy_json: &str) -> Result<Self> {
        self.policy = Policy::parse(policy_json)?;
        Ok(self)
    }

    pub fn select_provider(
        &self,
        file: &str,
        revision: &str,
        group: &str,
        profile: &str,
    ) -> Result<crate::Document> {
        let g = self.policy.group(group)?;
        if g.file != file {
            return Err(Error::Provider);
        }
        let p = g
            .profiles
            .iter()
            .find(|p| p.id == profile)
            .ok_or(Error::Provider)?;
        let changes = g
            .keys()
            .into_iter()
            .zip(p.parts())
            .map(|(k, s)| (k.into(), Value::from(s)))
            .collect();
        self.update(file, revision, &changes)
    }

    pub fn active_provider(&self, group: &str) -> Result<Option<ProviderProfile>> {
        self.active_provider_for(group, "default")
    }

    /// Isolate local credentials by the host's player/account identifier as well.
    pub fn active_provider_for(&self, group: &str, owner: &str) -> Result<Option<ProviderProfile>> {
        let g = self.policy.group(group)?;
        let path = self.binding_path(owner)?;
        let loaded = self.load(&g.file)?;
        if loaded.from_template {
            return Ok(None);
        }
        if loaded.occupied.contains(&g.credential_key) {
            return Err(Error::InlineCredential);
        }
        let Some(p) = g.matching(|k| loaded.fields.get(k).map(|f| &f.value)) else {
            return Ok(None);
        };
        Ok(Some(self.bind_profile(g, p, owner, &path)?))
    }

    /// List only host-approved profiles, including inactive ones, to provision
    /// or erase a key without modifying a config or selecting a new route.
    pub fn provider_profiles_for(&self, group: &str, owner: &str) -> Result<Vec<ProviderProfile>> {
        let g = self.policy.group(group)?;
        let path = self.binding_path(owner)?;
        g.profiles
            .iter()
            .map(|p| self.bind_profile(g, p, owner, &path))
            .collect()
    }

    fn binding_path(&self, owner: &str) -> Result<std::path::PathBuf> {
        if owner.trim().is_empty() || owner.len() > 256 || owner.chars().any(char::is_control) {
            return Err(Error::Provider);
        }
        Ok(self.game.canonicalize()?)
    }

    fn bind_profile(
        &self,
        g: &Provider,
        p: &Profile,
        owner: &str,
        path: &std::path::Path,
    ) -> Result<ProviderProfile> {
        let binding = serde_json::to_string(&(
            "opencore/provider/1",
            owner,
            &self.meta.id,
            path.to_str().ok_or(Error::Path)?,
            &g.file,
            &g.id,
            g.keys(),
            &g.credential_key,
            p,
        ))
        .map_err(|_| Error::Provider)?;
        Ok(ProviderProfile {
            id: p.id.clone(),
            provider: p.provider.clone(),
            model: p.model.clone(),
            endpoint: p.endpoint.clone(),
            scope: digest(&binding),
        })
    }
}
