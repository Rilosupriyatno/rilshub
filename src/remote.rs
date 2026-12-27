//! GitHub repo listing for the clone picker.
use crate::doctor::Api;

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteRepo {
    pub full_name: String,
    pub private: bool,
    pub clone_url: String,
    pub description: String,
}

/// Repos the account owns or collaborates on, newest push first (up to 300).
pub fn list_repos(api: &dyn Api, token: &str) -> anyhow::Result<Vec<RemoteRepo>> {
    let mut all = Vec::new();
    for page in 1..=3 {
        let path = format!("/user/repos?affiliation=owner,collaborator&sort=pushed&per_page=100&page={page}");
        let (v, _) = api.get(token, &path)?;
        let items = v.as_array().cloned().unwrap_or_default();
        let n = items.len();
        all.extend(items.iter().map(|r| RemoteRepo {
            full_name: r["full_name"].as_str().unwrap_or("").into(),
            private: r["private"].as_bool().unwrap_or(false),
            clone_url: r["clone_url"].as_str().unwrap_or("").into(),
            description: r["description"].as_str().unwrap_or("").into(),
        }));
        if n < 100 {
            break;
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pages;
    impl Api for Pages {
        fn get(&self, _: &str, path: &str) -> anyhow::Result<(serde_json::Value, Option<String>)> {
            assert!(path.starts_with("/user/repos?"), "{path}");
            let page: usize = path.split("&page=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
            let n = if page == 1 { 100 } else if page == 2 { 2 } else { 0 };
            let items: Vec<_> = (0..n)
                .map(|i| serde_json::json!({
                    "full_name": format!("o/r{page}-{i}"), "private": i == 0,
                    "clone_url": format!("https://github.com/o/r{page}-{i}.git"), "description": null
                }))
                .collect();
            Ok((serde_json::Value::Array(items), None))
        }
    }

    #[test]
    fn paginates_until_short_page() {
        let r = list_repos(&Pages, "t").unwrap();
        assert_eq!(r.len(), 102);
        assert!(r[0].private);
        assert_eq!(r[101].clone_url, "https://github.com/o/r2-1.git");
        assert_eq!(r[0].description, "");
    }
}
