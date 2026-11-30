use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use crate::error::ApiError;

pub struct FetchedFile {
    pub bytes: Vec<u8>,
    pub extension: String,
    pub title: String,
}

pub async fn fetch_study_file(
    raw_url: &str,
    title: Option<String>,
    max_bytes: usize,
    allow_private: bool,
) -> Result<FetchedFile, ApiError> {
    let mut current = parse_http_url(raw_url)?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| ApiError::Upstream("fetch failed".into()))?;
    let mut response = None;
    for _ in 0..4 {
        ensure_public(&current, allow_private).await?;
        let pending = client
            .get(current.clone())
            .send()
            .await
            .map_err(|_| ApiError::Upstream("fetch failed".into()))?;
        let status = pending.status();
        if status.is_redirection() {
            let location = pending
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| ApiError::Upstream("fetch failed".into()))?;
            current = current
                .join(location)
                .map_err(|_| ApiError::Upstream("fetch failed".into()))?;
            if current.scheme() != "http" && current.scheme() != "https" {
                return Err(ApiError::Upstream("fetch failed".into()));
            }
            continue;
        }
        if !status.is_success() {
            return Err(ApiError::Upstream("fetch failed".into()));
        }
        response = Some(pending);
        break;
    }
    let response = response.ok_or_else(|| ApiError::Upstream("fetch failed".into()))?;
    let extension = extension_for(&current, response.headers());
    if ingest::parser_for(&format!("file.{extension}")).is_none() {
        return Err(ApiError::Invalid("unsupported type"));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| ApiError::Upstream("fetch failed".into()))?;
    if bytes.is_empty() {
        return Err(ApiError::Invalid("empty body"));
    }
    if bytes.len() > max_bytes {
        return Err(ApiError::Invalid("file too large"));
    }
    let title = title
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| title_from_url(&current));
    Ok(FetchedFile {
        bytes: bytes.to_vec(),
        extension,
        title,
    })
}

fn parse_http_url(raw: &str) -> Result<reqwest::Url, ApiError> {
    let url = reqwest::Url::parse(raw).map_err(|_| ApiError::Invalid("url must be http or https"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(ApiError::Invalid("url must be http or https"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ApiError::Invalid("url must not include userinfo"));
    }
    if url.host_str().unwrap_or("").is_empty() {
        return Err(ApiError::Invalid("url must be http or https"));
    }
    Ok(url)
}

async fn ensure_public(url: &reqwest::Url, allow_private: bool) -> Result<(), ApiError> {
    if allow_private {
        return Ok(());
    }
    let host = url.host_str().unwrap_or("");
    let port = url.port_or_known_default().unwrap_or(80);
    let addresses = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| ApiError::Upstream("fetch failed".into()))?;
    let mut saw = false;
    for address in addresses {
        saw = true;
        if blocked(address.ip()) {
            return Err(ApiError::Upstream("fetch failed".into()));
        }
    }
    if !saw {
        return Err(ApiError::Upstream("fetch failed".into()));
    }
    Ok(())
}

fn blocked(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip == Ipv4Addr::new(0, 0, 0, 0)
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || is_unique_local(ip)
                || is_v6_link_local(ip)
        }
    }
}

fn is_unique_local(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xfe00) == 0xfc00
}

fn is_v6_link_local(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfe80
}

fn extension_for(url: &reqwest::Url, headers: &reqwest::header::HeaderMap) -> String {
    if let Some(value) = headers.get(reqwest::header::CONTENT_TYPE) {
        if let Ok(raw) = value.to_str() {
            let mime = raw.split(';').next().unwrap_or("").trim();
            let mapped = match mime {
                "application/pdf" => Some("pdf"),
                "text/plain" => Some("txt"),
                "text/markdown" => Some("md"),
                "application/epub+zip" => Some("epub"),
                _ => None,
            };
            if let Some(ext) = mapped {
                return ext.to_owned();
            }
        }
    }
    let path = url.path();
    let ext = path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "pdf" | "txt" | "md" | "markdown" | "epub") {
        ext
    } else {
        "bin".into()
    }
}

fn title_from_url(url: &reqwest::Url) -> String {
    let segment = url
        .path_segments()
        .and_then(|segments| segments.filter(|part| !part.is_empty()).next_back())
        .unwrap_or("");
    let stem = segment
        .rsplit_once('.')
        .map(|(name, _)| name)
        .unwrap_or(segment);
    let decoded = urlencoding_fallback(stem);
    if decoded.trim().is_empty() {
        "untitled".into()
    } else {
        decoded
    }
}

fn urlencoding_fallback(value: &str) -> String {
    let mut out = String::new();
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(
                std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""),
                16,
            ) {
                out.push(byte as char);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index] as char);
        index += 1;
    }
    out
}
