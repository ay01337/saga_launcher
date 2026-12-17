//! Small helpers: formatting, time, version comparison, HTML → text.

use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A short, unique-enough id (time based + counter), used for instance folders.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:04x}", (nanos / 1000) as u64, c & 0xffff)
}

pub fn fmt_count(n: i64) -> String {
    let n = n.max(0) as f64;
    if n >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if n >= 10_000.0 {
        format!("{:.0}k", n / 1_000.0)
    } else if n >= 1_000.0 {
        format!("{:.1}k", n / 1_000.0)
    } else {
        format!("{}", n as i64)
    }
}

pub fn fmt_bytes(n: u64) -> String {
    let n = n as f64;
    if n >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", n / (1024.0 * 1024.0 * 1024.0))
    } else if n >= 1024.0 * 1024.0 {
        format!("{:.1} MB", n / (1024.0 * 1024.0))
    } else if n >= 1024.0 {
        format!("{:.0} KB", n / 1024.0)
    } else {
        format!("{} B", n as u64)
    }
}

pub fn fmt_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        format!("{secs}s")
    }
}

pub fn fmt_ago(ts: i64) -> String {
    if ts <= 0 {
        return "never".into();
    }
    let d = (now_unix() - ts).max(0);
    let (v, unit) = if d < 60 {
        return "just now".into();
    } else if d < 3600 {
        (d / 60, "minute")
    } else if d < 86_400 {
        (d / 3600, "hour")
    } else if d < 86_400 * 30 {
        (d / 86_400, "day")
    } else if d < 86_400 * 365 {
        (d / (86_400 * 30), "month")
    } else {
        (d / (86_400 * 365), "year")
    };
    format!("{v} {unit}{} ago", if v == 1 { "" } else { "s" })
}

/// Parses the ModDB timestamp format `YYYY-MM-DD HH:MM:SS` (treated as UTC).
pub fn parse_api_date(s: &str) -> i64 {
    let b = s.as_bytes();
    if b.len() < 10 {
        return 0;
    }
    let num = |r: std::ops::Range<usize>| -> i64 {
        s.get(r).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0)
    };
    let (y, mo, d) = (num(0..4), num(5..7), num(8..10));
    let (h, mi, se) = if b.len() >= 19 {
        (num(11..13), num(14..16), num(17..19))
    } else {
        (0, 0, 0)
    };
    // days_from_civil (Howard Hinnant)
    let y = if mo <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + h * 3600 + mi * 60 + se
}

/// Compares versions like `1.22.7`, `2.0.0-rc.1`, `1.23.0-pre.2`.
/// A pre-release sorts before its release.
pub fn cmp_versions(a: &str, b: &str) -> Ordering {
    let split = |v: &str| -> (Vec<u64>, Option<String>) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let v = v.split('+').next().unwrap_or("");
        let (core, pre) = match v.find('-') {
            Some(i) => (&v[..i], Some(v[i + 1..].to_ascii_lowercase())),
            None => (v, None),
        };
        let nums = core
            .split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect();
        (nums, pre)
    };
    let (na, pa) = split(a);
    let (nb, pb) = split(b);
    let len = na.len().max(nb.len());
    for i in 0..len {
        let x = na.get(i).copied().unwrap_or(0);
        let y = nb.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => {}
            o => return o,
        }
    }
    match (pa, pb) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => cmp_prerelease(&x, &y),
    }
}

fn cmp_prerelease(a: &str, b: &str) -> Ordering {
    let pa: Vec<&str> = a.split(['.', '-']).collect();
    let pb: Vec<&str> = b.split(['.', '-']).collect();
    for i in 0..pa.len().max(pb.len()) {
        match (pa.get(i), pb.get(i)) {
            (Some(x), Some(y)) => {
                let o = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    _ => x.cmp(y),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(_), None) => return Ordering::Greater,
            (None, Some(_)) => return Ordering::Less,
            (None, None) => break,
        }
    }
    Ordering::Equal
}

/// Whether version `have` meets a dependency's minimum version `min`.
/// An empty or `*` minimum accepts anything; an unknown `have` is given the benefit of the doubt.
pub fn meets_min(have: &str, min: &str) -> bool {
    let min = min.trim();
    if min.is_empty() || min == "*" || have.trim().is_empty() {
        return true;
    }
    cmp_versions(have, min) != Ordering::Less
}

pub fn is_prerelease(v: &str) -> bool {
    v.contains('-')
}

/// `1.22.7` → `1.22`
pub fn minor_of(v: &str) -> String {
    let core = v.split('-').next().unwrap_or(v);
    let mut it = core.split('.');
    match (it.next(), it.next()) {
        (Some(a), Some(b)) => format!("{a}.{b}"),
        _ => core.to_string(),
    }
}

/// A rendered block of text for the mod description viewer.
#[derive(Clone, Debug)]
pub enum TextBlock {
    Heading(String),
    Para(String),
    Bullet(String),
    Quote(String),
}

/// Very small HTML → structured text converter, good enough for ModDB descriptions.
pub fn html_to_blocks(html: &str) -> Vec<TextBlock> {
    #[derive(PartialEq, Clone, Copy)]
    enum Kind {
        Para,
        Heading,
        Bullet,
        Quote,
    }
    let mut blocks = Vec::new();
    let mut cur = String::new();
    let mut kind = Kind::Para;
    let mut quote_depth = 0;

    let flush = |cur: &mut String, kind: Kind, blocks: &mut Vec<TextBlock>| {
        let t = collapse_ws(cur);
        if !t.is_empty() {
            blocks.push(match kind {
                Kind::Para => TextBlock::Para(t),
                Kind::Heading => TextBlock::Heading(t),
                Kind::Bullet => TextBlock::Bullet(t),
                Kind::Quote => TextBlock::Quote(t),
            });
        }
        cur.clear();
    };

    let mut i = 0;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = match html[i..].find('>') {
                Some(e) => i + e,
                None => break,
            };
            let tag = html[i + 1..end].trim().to_ascii_lowercase();
            let closing = tag.starts_with('/');
            let name: String = tag
                .trim_start_matches('/')
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            match name.as_str() {
                "br" => cur.push('\n'),
                "p" | "div" | "tr" | "table" | "ul" | "ol" | "hr" | "pre" | "details" | "summary" => {
                    flush(&mut cur, kind, &mut blocks);
                    if closing || name != "p" {
                        kind = if quote_depth > 0 { Kind::Quote } else { Kind::Para };
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    flush(&mut cur, kind, &mut blocks);
                    kind = if closing { Kind::Para } else { Kind::Heading };
                }
                "li" => {
                    flush(&mut cur, kind, &mut blocks);
                    kind = if closing { Kind::Para } else { Kind::Bullet };
                }
                "blockquote" => {
                    flush(&mut cur, kind, &mut blocks);
                    if closing {
                        quote_depth = (quote_depth - 1).max(0);
                    } else {
                        quote_depth += 1;
                    }
                    kind = if quote_depth > 0 { Kind::Quote } else { Kind::Para };
                }
                "td" | "th" => {
                    if closing {
                        cur.push_str("   ");
                    }
                }
                "img" => {}
                "script" | "style" => {
                    // skip contents
                    let close = format!("</{name}");
                    if let Some(p) = html[end..].to_ascii_lowercase().find(&close) {
                        i = end + p;
                        continue;
                    }
                }
                _ => {}
            }
            i = end + 1;
        } else if bytes[i] == b'&' {
            let end = html[i..].find(';').map(|e| i + e).filter(|e| e - i <= 10);
            match end {
                Some(e) => {
                    cur.push_str(&decode_entity(&html[i + 1..e]));
                    i = e + 1;
                }
                None => {
                    cur.push('&');
                    i += 1;
                }
            }
        } else {
            let ch = html[i..].chars().next().unwrap();
            cur.push(ch);
            i += ch.len_utf8();
        }
    }
    flush(&mut cur, kind, &mut blocks);
    blocks
}

fn decode_entity(e: &str) -> String {
    match e {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" | "#39" => "'".into(),
        "nbsp" => " ".into(),
        "ndash" => "–".into(),
        "mdash" => "—".into(),
        "hellip" => "…".into(),
        "rsquo" | "lsquo" => "'".into(),
        "rdquo" | "ldquo" => "\"".into(),
        "copy" => "©".into(),
        _ => {
            if let Some(n) = e.strip_prefix("#x").or_else(|| e.strip_prefix("#X")) {
                u32::from_str_radix(n, 16).ok().and_then(char::from_u32).map(String::from).unwrap_or_default()
            } else if let Some(n) = e.strip_prefix('#') {
                n.parse::<u32>().ok().and_then(char::from_u32).map(String::from).unwrap_or_default()
            } else {
                format!("&{e};")
            }
        }
    }
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (li, line) in s.split('\n').enumerate() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if li > 0 && !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&words.join(" "));
    }
    out.trim().to_string()
}

/// Plain text version of an HTML snippet (single paragraph-ish).
pub fn html_to_text(html: &str) -> String {
    html_to_blocks(html)
        .into_iter()
        .map(|b| match b {
            TextBlock::Bullet(t) => format!("• {t}"),
            TextBlock::Heading(t) | TextBlock::Para(t) | TextBlock::Quote(t) => t,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Splits a command-line string into arguments, honoring double quotes.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    let mut has = false;
    for c in s.chars() {
        match c {
            '"' => {
                in_q = !in_q;
                has = true;
            }
            c if c.is_whitespace() && !in_q => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

pub fn stable_hash(s: &str) -> u64 {
    // FNV-1a: stable across runs and Rust versions (used for cache file names).
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Recursively copies a directory.
pub fn copy_dir(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

pub fn dir_size(p: &std::path::Path) -> u64 {
    let mut total = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => total += dir_size(&e.path()),
                Ok(_) => total += e.metadata().map(|m| m.len()).unwrap_or(0),
                Err(_) => {}
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(cmp_versions("1.22.7", "1.22.10"), Ordering::Less);
        assert_eq!(cmp_versions("2.0.0-rc.1", "2.0.0"), Ordering::Less);
        assert_eq!(cmp_versions("1.23.0-pre.2", "1.23.0-pre.10"), Ordering::Less);
        assert_eq!(cmp_versions("v1.2", "1.2.0"), Ordering::Equal);
        assert_eq!(minor_of("1.22.7"), "1.22");
    }

    #[test]
    fn dates() {
        assert_eq!(parse_api_date("1970-01-02 00:00:00"), 86_400);
        assert_eq!(parse_api_date("2026-10-14 14:48:50"), 1_791_989_330);
    }

    #[test]
    fn html() {
        let b = html_to_blocks("<p>Hello &amp; <b>world</b></p><ul><li>One</li><li>Two</li></ul><h2>Title</h2>");
        assert!(matches!(&b[0], TextBlock::Para(t) if t == "Hello & world"));
        assert!(matches!(&b[1], TextBlock::Bullet(t) if t == "One"));
        assert!(matches!(&b[3], TextBlock::Heading(t) if t == "Title"));
    }

    #[test]
    fn args() {
        assert_eq!(split_args(r#"-a "b c" d"#), vec!["-a", "b c", "d"]);
    }
}
