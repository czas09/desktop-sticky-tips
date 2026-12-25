use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{
    blocking::Client,
    header::{CONTENT_TYPE, LOCATION},
    redirect::Policy,
};
use scraper::{Html, Selector};
use serde::Serialize;
use std::{
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    time::Duration,
};
use url::Url;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMetadata {
    title: Option<String>,
    favicon_url: Option<String>,
}

pub fn web_url(text: &str) -> Result<Url, String> {
    let url = Url::parse(text.trim()).map_err(|_| "请输入完整的 http:// 或 https:// 网址")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("仅支持不含登录凭据的 HTTP 和 HTTPS 网址".into());
    }
    Ok(url)
}

fn public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || a == 0
                || a >= 224
                || a == 100 && (64..=127).contains(&b)
                || a == 198 && (18..=19).contains(&b)
                || (a, b, c) == (192, 0, 0)
                || (a, b, c) == (192, 0, 2)
                || (a, b, c) == (198, 51, 100)
                || (a, b, c) == (203, 0, 113))
        }
        IpAddr::V6(ip) => {
            let [first, second, ..] = ip.segments();
            (0x2000..=0x3fff).contains(&first)
                && (first, second) != (0x2001, 0x0db8)
                && first != 0x2002
                && !(first == 0x2001 && second <= 0x01ff)
        }
    }
}

// Fetch only public HTTP(S) addresses. Revalidate and pin DNS for each hop.
fn fetch(mut url: Url, limit: u64) -> Option<(Url, String, Vec<u8>)> {
    for _ in 0..3 {
        web_url(url.as_str()).ok()?;
        url.set_fragment(None);
        let host = url.host()?.to_string();
        let dns_host = host.trim_matches(['[', ']']);
        let port = url.port_or_known_default()?;
        let addresses: Vec<_> = (dns_host, port).to_socket_addrs().ok()?.collect();
        if addresses.is_empty() || !addresses.iter().all(|address| public_address(address.ip())) {
            return None;
        }
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(3))
            .resolve_to_addrs(dns_host, &addresses)
            .user_agent("DesktopStickyTips/1.0")
            .build()
            .ok()?;
        let response = client.get(url.clone()).send().ok()?;
        if response.status().is_redirection() {
            url = url
                .join(response.headers().get(LOCATION)?.to_str().ok()?)
                .ok()?;
            continue;
        }
        if !response.status().is_success() {
            return None;
        }
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let mut bytes = Vec::new();
        response.take(limit).read_to_end(&mut bytes).ok()?;
        return Some((url, content_type, bytes));
    }
    None
}

fn favicon(url: Url) -> Option<String> {
    let (_, _, bytes) = fetch(url, 96 * 1024 + 1)?;
    if bytes.len() > 96 * 1024 {
        return None;
    }
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(b"\0\0\x01\0") {
        "image/x-icon"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return None;
    };
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

fn fallback_icon_url(url: &Url) -> Option<Url> {
    let host = url.host()?;
    if matches!(host, url::Host::Ipv4(_) | url::Host::Ipv6(_)) {
        return None;
    }
    let domain = host.to_string();
    let mut fallback = Url::parse("https://favicon.im/").ok()?;
    fallback.path_segments_mut().ok()?.push(&domain);
    Some(fallback)
}

fn push_unique(icons: &mut Vec<Url>, candidate: Url) {
    if !icons.contains(&candidate) {
        icons.push(candidate);
    }
}

fn metadata(url: Url, include_title: bool) -> PageMetadata {
    let mut result = PageMetadata::default();
    let mut icons = Vec::new();
    let original = url.clone();
    let mut origin = url.clone();
    if let Some((page, mime, bytes)) = fetch(url, 384 * 1024) {
        if mime.is_empty() || mime.contains("html") {
            let document = Html::parse_document(&String::from_utf8_lossy(&bytes));
            if include_title {
                let title = Selector::parse("title").unwrap();
                result.title = document.select(&title).next().and_then(|element| {
                    let text = element.text().collect::<String>();
                    let title: String = text
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(120)
                        .collect();
                    (!title.is_empty()).then_some(title)
                });
            }
            let link = Selector::parse("link[rel][href]").unwrap();
            let candidates = document
                .select(&link)
                .filter(|element| {
                    element.attr("rel").is_some_and(|rel| {
                        rel.split_ascii_whitespace().any(|token| {
                            token.eq_ignore_ascii_case("icon")
                                || token.eq_ignore_ascii_case("apple-touch-icon")
                        })
                    })
                })
                .filter_map(|element| page.join(element.attr("href")?).ok())
                .filter(|url| matches!(url.scheme(), "https" | "http"));
            for candidate in candidates {
                push_unique(&mut icons, candidate);
                if icons.len() == 3 {
                    break;
                }
            }
        }
        origin = page;
    }
    if let Ok(default) = origin.join("/favicon.ico") {
        push_unique(&mut icons, default);
    }
    if original.origin() != origin.origin() {
        if let Ok(default) = original.join("/favicon.ico") {
            push_unique(&mut icons, default);
        }
    }
    if let Some(fallback) = fallback_icon_url(&original) {
        push_unique(&mut icons, fallback);
    }
    result.favicon_url = icons.into_iter().find_map(favicon);
    result
}

#[tauri::command]
pub async fn page_metadata(url: String, include_title: bool) -> Result<PageMetadata, String> {
    let url = web_url(&url)?;
    tauri::async_runtime::spawn_blocking(move || metadata(url, include_title))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links_without_credentials_are_accepted() {
        assert!(web_url("https://example.com/路径?name=a#heading").is_ok());
        assert!(web_url("http://intranet.example/path").is_ok());
        for url in [
            "file:///C:/Users",
            "javascript:alert(1)",
            "https://user:pass@example.com",
        ] {
            assert!(web_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn metadata_does_not_fetch_private_network_addresses() {
        for host in [
            "127.0.0.1",
            "169.254.169.254",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.0.1",
            "100.64.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fc00::1",
        ] {
            assert!(!public_address(host.parse().unwrap()), "{host}");
        }
        assert!(public_address("1.1.1.1".parse().unwrap()));
        assert!(public_address("2606:4700:4700::1111".parse().unwrap()));
    }

    #[test]
    fn fallback_icon_only_uses_domain_name() {
        let url = web_url("https://www.kdocs.cn/l/ckNupZXvFmTM?R=L1MvNA==#top").unwrap();
        assert_eq!(
            fallback_icon_url(&url).unwrap().as_str(),
            "https://favicon.im/www.kdocs.cn"
        );
        let ip = web_url("http://93.184.216.34/doc").unwrap();
        assert!(fallback_icon_url(&ip).is_none());
    }
}
