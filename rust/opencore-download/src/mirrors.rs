//! Host-selected mirrors. Preserve source URLs in manifests and repair records.
use crate::{
    selection::{Selector, LARGE},
    DownloadRequest,
};
use reqwest::Url;
use std::sync::{Arc, RwLock};

#[derive(Default)]
pub(super) struct Mirrors(RwLock<Vec<Rule>>);

struct Rule {
    prefix: String,
    target: String,
    selectors: Option<[Arc<Selector>; 4]>,
}

pub(super) struct Candidate {
    pub url: String,
    pub selector: Option<Arc<Selector>>,
}

fn valid_prefix(value: &str) -> bool {
    value.ends_with('/')
        && value.is_ascii()
        && Url::parse(value).is_ok_and(|u| {
            u.as_str() == value
                && u.scheme() == "https"
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
}

impl Mirrors {
    #[cfg(test)]
    pub(super) fn use_loopback(&self, prefix: String, target: String, auto: bool) {
        *self.0.write().unwrap() = vec![Rule {
            prefix,
            target,
            selectors: auto.then(Default::default),
        }];
    }

    pub(super) fn replace(&self, rules: &str) -> Result<(), &'static str> {
        if rules.len() > 8192 {
            return Err("Mirror list too large");
        }
        let mut next = Vec::new();
        for line in rules.lines() {
            let auto = line.strip_prefix("auto\t");
            let line = auto.unwrap_or(line);
            let Some((origin, mirror)) = line.split_once('\t') else {
                return Err("Invalid mirror pair");
            };
            if next.len() >= 16
                || !valid_prefix(origin)
                || !valid_prefix(mirror)
                || origin == mirror
            {
                return Err("Invalid mirror prefix");
            }
            next.push(Rule {
                prefix: origin.to_owned(),
                target: mirror.to_owned(),
                selectors: auto.map(|_| Default::default()),
            });
        }
        *self.0.write().unwrap() = next;
        Ok(())
    }

    pub(super) fn candidate(
        &self,
        request: &DownloadRequest,
        url: &str,
        direct: bool,
    ) -> Option<Candidate> {
        if (request.expected_sha1.is_none()
            && request.expected_sha256.is_none()
            && request.expected_sha512.is_none())
            || url.contains(['?', '#', '\\'])
            || url.chars().any(char::is_control)
        {
            return None;
        }
        let rules = self.0.read().unwrap();
        for rule in rules.iter() {
            if let Some(tail) = url.strip_prefix(&rule.prefix) {
                if tail.is_empty() || tail.starts_with('/') || Url::parse(url).ok()?.as_str() != url
                {
                    return None;
                }
                let large = request.expected_size.is_some_and(|size| size >= LARGE);
                let index = 2 * usize::from(direct) + usize::from(large);
                return Some(Candidate {
                    url: format!("{}{tail}", rule.target),
                    selector: rule.selectors.as_ref().map(|s| s[index].clone()),
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_only_pinned_public_files_and_replaces_atomically() {
        let rules = Mirrors::default();
        let request = DownloadRequest::new("file", ["https://origin.example/data/a.jar"]);
        let url = &request.sources[0];
        let pinned = request.clone().with_sha256("ab".repeat(32));
        assert!(rules.candidate(&pinned, url, false).is_none());
        rules
            .replace("https://origin.example/data/\thttps://mirror.example/cdn/")
            .unwrap();
        assert!(rules.candidate(&request, url, false).is_none());
        for invalid in [
            "https://origin.example/data/a?key=1",
            "https://origin.example/data/a#key",
            "https://origin.example/data/%2e%2e/b",
            "https://origin.example.invalid/data/a",
            "https://origin.example/data/../b",
        ] {
            assert!(rules.candidate(&pinned, invalid, false).is_none());
        }
        for invalid in [
            "https://domain/\thttp://insecure/",
            "https://domain/\thttps://user@target/",
            "https://domain\thttps://target/",
            "broken",
        ] {
            assert!(rules.replace(invalid).is_err());
        }
        assert_eq!(
            rules
                .candidate(&pinned, url, false)
                .map(|c| c.url)
                .as_deref(),
            Some("https://mirror.example/cdn/a.jar")
        );
        rules
            .replace("auto\thttps://origin.example/data/\thttps://mirror.example/cdn/")
            .unwrap();
        assert!(rules
            .candidate(&pinned, url, true)
            .unwrap()
            .selector
            .is_some());
        rules.replace("").unwrap();
        assert!(rules.candidate(&pinned, url, true).is_none());
    }
}
