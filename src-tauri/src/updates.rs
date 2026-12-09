use crate::types::UpdateState;
use reqwest::redirect::Policy;
use serde_json::Value;
use std::cmp::Ordering;
use std::time::Duration;
use url::Url;

const PROJECT: &str = "https://github.com/GrayJS/LiveSub/releases/";
const API: &str = "https://api.github.com/repos/GrayJS/LiveSub/releases";
const ATOM_FEED: &str = "https://github.com/GrayJS/LiveSub/releases.atom";

#[derive(Debug, Clone)]
struct ParsedVersion {
    text: String,
    core: [u128; 3],
    pre: Vec<String>,
}

fn parse_version(text: &str) -> Option<ParsedVersion> {
    if text.len() > 150 {
        return None;
    }
    let clean = text.strip_prefix('v').unwrap_or(text);
    let no_build = clean.split('+').next()?;
    let (core_part, pre_part) = match no_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (no_build, None),
    };
    let nums: Vec<&str> = core_part.split('.').collect();
    if nums.len() != 3 {
        return None;
    }
    let mut core = [0u128; 3];
    for (i, n) in nums.iter().enumerate() {
        if n.is_empty() || (n.len() > 1 && n.starts_with('0')) || !n.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        core[i] = n.parse().ok()?;
    }
    let mut pre = Vec::new();
    if let Some(p) = pre_part {
        for id in p.split('.') {
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return None;
            }
            if id.len() > 1 && id.starts_with('0') && id.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            pre.push(id.to_string());
        }
    }
    Some(ParsedVersion {
        text: clean.to_string(),
        core,
        pre,
    })
}

pub fn compare_versions(a: &str, b: &str) -> Result<Ordering, String> {
    let left = parse_version(a).ok_or_else(|| "版本号格式无效".to_string())?;
    let right = parse_version(b).ok_or_else(|| "版本号格式无效".to_string())?;
    if left.core != right.core {
        return Ok(left.core.cmp(&right.core));
    }
    match (left.pre.is_empty(), right.pre.is_empty()) {
        (true, true) => return Ok(Ordering::Equal),
        (true, false) => return Ok(Ordering::Greater),
        (false, true) => return Ok(Ordering::Less),
        (false, false) => {}
    }
    let max_len = left.pre.len().max(right.pre.len());
    for i in 0..max_len {
        match (left.pre.get(i), right.pre.get(i)) {
            (None, Some(_)) => return Ok(Ordering::Less),
            (Some(_), None) => return Ok(Ordering::Greater),
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => {
                let xn = x.chars().all(|c| c.is_ascii_digit());
                let yn = y.chars().all(|c| c.is_ascii_digit());
                if xn && yn {
                    let xi: u128 = x.parse().unwrap_or(0);
                    let yi: u128 = y.parse().unwrap_or(0);
                    return Ok(xi.cmp(&yi));
                }
                if xn != yn {
                    return Ok(if xn { Ordering::Less } else { Ordering::Greater });
                }
                return Ok(x.cmp(y));
            }
            (None, None) => break,
        }
    }
    Ok(Ordering::Equal)
}

pub fn trusted_project_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str() == Some("github.com")
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && (url.path().starts_with("/GrayJS/LiveSub/releases/tag/")
            || url.path().starts_with("/GrayJS/LiveSub/releases/download/"))
}

fn newest_from_atom_feed(xml: &str) -> Option<(String, bool, String)> {
    let prefix = "https://github.com/GrayJS/LiveSub/releases/tag/";
    let mut newest: Option<(String, bool, String)> = None;
    let mut rest = xml;
    while let Some(pos) = rest.find(prefix) {
        let after = &rest[pos + prefix.len()..];
        let end = after
            .find(|c: char| matches!(c, '"' | '\'' | '<' | ' ' | '\n' | '\r'))
            .unwrap_or(after.len());
        let tag = &after[..end];
        rest = &after[end..];
        let Some(ver) = parse_version(tag) else {
            continue;
        };
        let release_url = format!("{prefix}{tag}");
        if !trusted_project_url(&release_url) {
            continue;
        }
        let prerelease = !ver.pre.is_empty();
        let replace = match &newest {
            None => true,
            Some((cur_ver, _, _)) => {
                compare_versions(&ver.text, cur_ver).unwrap_or(Ordering::Equal) == Ordering::Greater
            }
        };
        if replace {
            newest = Some((ver.text, prerelease, release_url));
        }
    }
    newest
}

async fn check_atom_fallback(client: &reqwest::Client, current_version: &str) -> Option<UpdateState> {
    let res = client
        .get(ATOM_FEED)
        .header("Accept", "application/atom+xml, application/xml")
        .header("User-Agent", format!("LiveSub/{current_version}"))
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let xml = res.text().await.ok()?;
    let (ver, prerelease, release_url) = newest_from_atom_feed(&xml)?;
    if compare_versions(&ver, current_version).unwrap_or(Ordering::Equal) == Ordering::Greater {
        Some(UpdateState {
            current_version: current_version.to_string(),
            status: "available".into(),
            message: format!("发现新版本 v{ver}{}", if prerelease { "（测试版）" } else { "" }),
            version: Some(ver),
            prerelease: Some(prerelease),
            release_url: Some(release_url),
            download_url: None,
        })
    } else {
        Some(UpdateState {
            current_version: current_version.to_string(),
            status: "latest".into(),
            message: format!("当前 v{current_version} 已是最新版本"),
            version: None,
            prerelease: None,
            release_url: None,
            download_url: None,
        })
    }
}

pub async fn check_github_updates(current_version: &str) -> UpdateState {
    let client = match reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => {
            return UpdateState {
                current_version: current_version.to_string(),
                status: "error".into(),
                message: "无法连接 GitHub 或检查超时，请检查网络后重试".into(),
                version: None,
                prerelease: None,
                release_url: None,
                download_url: None,
            };
        }
    };

    let mut values: Vec<Value> = Vec::new();
    for page in 1..=10 {
        let res = match client
            .get(format!("{API}?per_page=100&page={page}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2026-03-10")
            .header("User-Agent", format!("LiveSub/{current_version}"))
            .send()
            .await
        {
            Ok(r) => r,
            Err(_) => {
                return UpdateState {
                    current_version: current_version.to_string(),
                    status: "error".into(),
                    message: "无法连接 GitHub 或检查超时，请检查网络后重试".into(),
                    version: None,
                    prerelease: None,
                    release_url: None,
                    download_url: None,
                };
            }
        };

        if !res.status().is_success() {
            let code = res.status().as_u16();
            if code == 403 || code == 429 {
                if let Some(fallback) = check_atom_fallback(&client, current_version).await {
                    return fallback;
                }
            }
            let message = if code == 403 || code == 429 {
                "GitHub 请求受限，请稍后重试".to_string()
            } else {
                format!("GitHub 查询失败（HTTP {code}）")
            };
            return UpdateState {
                current_version: current_version.to_string(),
                status: "error".into(),
                message,
                version: None,
                prerelease: None,
                release_url: None,
                download_url: None,
            };
        }

        let data: Value = match res.json().await {
            Ok(d) => d,
            Err(_) => {
                return UpdateState {
                    current_version: current_version.to_string(),
                    status: "error".into(),
                    message: "GitHub 返回的发布信息无效，请重试".into(),
                    version: None,
                    prerelease: None,
                    release_url: None,
                    download_url: None,
                };
            }
        };
        let Some(arr) = data.as_array() else {
            return UpdateState {
                current_version: current_version.to_string(),
                status: "error".into(),
                message: "GitHub 返回的发布信息格式不正确，请重试".into(),
                version: None,
                prerelease: None,
                release_url: None,
                download_url: None,
            };
        };
        let len = arr.len();
        values.extend(arr.iter().cloned());
        if len < 100 {
            break;
        }
    }

    let mut newest: Option<(String, bool, String, Option<String>)> = None;
    for v in &values {
        if v.get("draft").and_then(|d| d.as_bool()) != Some(false) {
            continue;
        }
        let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
            continue;
        };
        let Some(ver) = parse_version(tag) else {
            continue;
        };
        let Some(html_url) = v.get("html_url").and_then(|u| u.as_str()) else {
            continue;
        };
        if !trusted_project_url(html_url) || !html_url.starts_with(PROJECT) {
            continue;
        }
        let prerelease = v.get("prerelease").and_then(|b| b.as_bool()) == Some(true) || !ver.pre.is_empty();
        let download_url = v
            .get("assets")
            .and_then(|a| a.as_array())
            .and_then(|arr| {
                arr.iter().find_map(|a| {
                    let name = a.get("name").and_then(|n| n.as_str())?;
                    let url = a.get("browser_download_url").and_then(|u| u.as_str())?;
                    if name.ends_with(".exe") && trusted_project_url(url) {
                        Some(url.to_string())
                    } else {
                        None
                    }
                })
            });
        let replace = match &newest {
            None => true,
            Some((cur_ver, _, _, _)) => {
                compare_versions(&ver.text, cur_ver).unwrap_or(Ordering::Equal) == Ordering::Greater
            }
        };
        if replace {
            newest = Some((ver.text, prerelease, html_url.to_string(), download_url));
        }
    }

    if let Some((ver, prerelease, release_url, download_url)) = newest {
        if compare_versions(&ver, current_version).unwrap_or(Ordering::Equal) == Ordering::Greater {
            return UpdateState {
                current_version: current_version.to_string(),
                status: "available".into(),
                message: format!("发现新版本 v{ver}{}", if prerelease { "（测试版）" } else { "" }),
                version: Some(ver),
                prerelease: Some(prerelease),
                release_url: Some(release_url),
                download_url,
            };
        }
        return UpdateState {
            current_version: current_version.to_string(),
            status: "latest".into(),
            message: format!("当前 v{current_version} 已是最新版本"),
            version: None,
            prerelease: None,
            release_url: None,
            download_url: None,
        };
    }

    UpdateState {
        current_version: current_version.to_string(),
        status: "latest".into(),
        message: "GitHub 暂无可用发布，未发现更新".into(),
        version: None,
        prerelease: None,
        release_url: None,
        download_url: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_handles_betas() {
        assert_eq!(compare_versions("0.3.0-beta.10", "0.3.0-beta.2").unwrap(), Ordering::Greater);
        assert_eq!(compare_versions("0.3.0", "0.3.0-beta.99").unwrap(), Ordering::Greater);
        assert_eq!(compare_versions("v0.3.0+build.1", "0.3.0").unwrap(), Ordering::Equal);
    }

    #[test]
    fn parses_atom_feed_tags_for_rate_limit_fallback() {
        let xml = r#"<feed>
            <entry><link rel="alternate" href="https://github.com/GrayJS/LiveSub/releases/tag/v0.4.0"/></entry>
            <entry><link rel="alternate" href="https://github.com/GrayJS/LiveSub/releases/tag/v0.5.0"/></entry>
        </feed>"#;
        let (ver, pre, url) = newest_from_atom_feed(xml).unwrap();
        assert_eq!(ver, "0.5.0");
        assert!(!pre);
        assert_eq!(url, "https://github.com/GrayJS/LiveSub/releases/tag/v0.5.0");
    }
}
