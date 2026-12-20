//! Blocking HTTP helpers (always called from worker threads, never the UI thread).

use serde::de::DeserializeOwned;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ureq::Agent;

pub fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .build();
        let cfg = Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .user_agent(concat!("Saga-Launcher/", env!("CARGO_PKG_VERSION")))
            .build();
        Agent::new_with_config(cfg)
    })
}

/// get request with our own redirect handling.
/// moddb redirects can have spaces in the address, ureq rejects those, so we fix them first.
fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    const MAX_REDIRECTS: usize = 10;
    let mut current = encode_url(url);
    for _ in 0..=MAX_REDIRECTS {
        let resp = agent()
            .get(&current)
            .config()
            .max_redirects(0)
            .max_redirects_will_error(false)
            .build()
            .call();
        let r = match resp {
            Ok(r) => r,
            Err(e) => {
                crate::log::debug(format!("GET {current} failed: {e}"));
                return Err(format!("Request failed: {e}"));
            }
        };
        crate::log::debug(format!("GET {current} -> {}", r.status()));
        if !r.status().is_redirection() {
            return Ok(r);
        }
        let Some(location) = r.headers().get("location") else {
            return Err(format!("Request failed: redirect without a target from {current}"));
        };
        current = join_url(&current, &encode_url(&String::from_utf8_lossy(location.as_bytes())));
    }
    Err(format!("Request failed: too many redirects for {url}"))
}

/// encodes characters that aren't allowed in a url (like spaces)
fn encode_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for b in url.trim().bytes() {
        let ok = b.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&b);
        if ok {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// joins a redirect target with the url it came from
fn join_url(base: &str, target: &str) -> String {
    if target.contains("://") {
        return target.to_string();
    }
    let scheme_end = base.find("://").map(|i| i + 3).unwrap_or(0);
    let host_end = base[scheme_end..].find('/').map(|i| scheme_end + i).unwrap_or(base.len());
    if let Some(rest) = target.strip_prefix("//") {
        return format!("{}{rest}", &base[..scheme_end]);
    }
    if target.starts_with('/') {
        return format!("{}{target}", &base[..host_end]);
    }
    let path = base.split(['?', '#']).next().unwrap_or(base);
    let dir_end = path.rfind('/').filter(|&i| i >= host_end).map(|i| i + 1).unwrap_or(path.len());
    let dir = if dir_end == path.len() && dir_end == host_end { format!("{path}/") } else { path[..dir_end].to_string() };
    format!("{dir}{target}")
}

pub fn get_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    let mut resp = get(url)?;
    let text = resp
        .body_mut()
        .with_config()
        .limit(128 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("Reading response failed: {e}"))?;
    serde_json::from_str(&text).map_err(|e| {
        crate::log::debug(format!("Bad JSON from {url}: {e}"));
        format!("Unexpected response from {url}: {e}")
    })
}

pub fn get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut resp = get(url)?;
    resp.body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| format!("Download failed: {e}"))
}

/// Downloads `url` to `dest` (via a `.part` file), reporting `(done, total)` bytes.
/// Returns the MD5 hex digest of the downloaded file.
pub fn download_file(
    url: &str,
    dest: &Path,
    cancel: Option<&AtomicBool>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut resp = get(url)?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let part = dest.with_extension(format!(
        "{}part",
        dest.extension().map(|e| format!("{}.", e.to_string_lossy())).unwrap_or_default()
    ));
    let mut file = std::fs::File::create(&part).map_err(|e| format!("Cannot write {}: {e}", part.display()))?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let mut ctx = md5::Context::new();
    let mut last_report = std::time::Instant::now();
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("Cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("Write failed: {e}"))?;
        ctx.consume(&buf[..n]);
        done += n as u64;
        if last_report.elapsed() > Duration::from_millis(100) {
            progress(done, total);
            last_report = std::time::Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    progress(done, total);
    if let Some(t) = total {
        if t != done {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Download incomplete ({done} of {t} bytes)"));
        }
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&part, dest).map_err(|e| format!("Cannot move download into place: {e}"))?;
    Ok(format!("{:x}", ctx.finalize()))
}

pub fn md5_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut ctx = md5::Context::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        ctx.consume(&buf[..n]);
    }
    Ok(format!("{:x}", ctx.finalize()))
}

/// Percent-encodes a query parameter value.
pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(all(test, local_tests))]
#[path = "tests/net.rs"]
mod tests;
