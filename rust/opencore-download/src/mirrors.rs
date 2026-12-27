//! Host-selected mirrors. Preserve source URLs in manifests and repair records.
use crate::DownloadRequest;
use reqwest::Url;
use std::sync::RwLock;

#[derive(Default)]
pub(super) struct Mirrors(RwLock<Vec<(String, String)>>);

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
    pub(super) fn use_loopback(&self, origin: String, target: String) {
        *self.0.write().unwrap() = vec![(origin, target)];
    }

    pub(super) fn replace(&self, rules: &str) -> Result<(), &'static str> {
        if rules.len() > 8192 {
            return Err("Mirror list too large");
        }
        let mut next = Vec::new();
        for line in rules.lines() {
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
            next.push((origin.to_owned(), mirror.to_owned()));
        }
        *self.0.write().unwrap() = next;
        Ok(())
    }

    pub(super) fn candidate(&self, request: &DownloadRequest, url: &str) -> Option<String> {
        if (request.expected_sha1.is_none()
            && request.expected_sha256.is_none()
            && request.expected_sha512.is_none())
            || url.contains(['?', '#', '\\'])
            || url.chars().any(char::is_control)
        {
            return None;
        }
        let rules = self.0.read().unwrap();
        for (prefix, target) in rules.iter() {
            if let Some(tail) = url.strip_prefix(prefix) {
                if tail.is_empty() || tail.starts_with('/') || Url::parse(url).ok()?.as_str() != url
                {
                    return None;
                }
                return Some(format!("{target}{tail}"));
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
        assert_eq!(rules.candidate(&pinned, url), None);
        rules
            .replace("https://origin.example/data/\thttps://mirror.example/cdn/")
            .unwrap();
        assert_eq!(rules.candidate(&request, url), None);
        for invalid in [
            "https://origin.example/data/a?key=1",
            "https://origin.example/data/a#key",
            "https://origin.example/data/%2e%2e/b",
            "https://origin.example.invalid/data/a",
            "https://origin.example/data/../b",
        ] {
            assert_eq!(rules.candidate(&pinned, invalid), None);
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
            rules.candidate(&pinned, url).as_deref(),
            Some("https://mirror.example/cdn/a.jar")
        );
        rules.replace("").unwrap();
        assert_eq!(rules.candidate(&pinned, url), None);
    }
}
