//! Vintage Story ModDB (mods.vintagestory.at) API client + local catalog index.
//!
//! The ModDB "text" search is fuzzy and unordered, so the launcher downloads the full
//! catalog once (~4.5 MB, cached on disk) and searches/sorts it locally, which makes
//! searching instant.

use crate::{net, paths, util};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{HashMap, HashSet};

pub const API: &str = "https://mods.vintagestory.at/api";
pub const SITE: &str = "https://mods.vintagestory.at";

fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// A list of strings that may be null, or hold nulls or numbers among its entries
/// (some mods' tag lists do: `["Crafting", null, "Creatures"]`). Empty entries are dropped.
fn string_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Option::<Vec<serde_json::Value>>::deserialize(d)?.unwrap_or_default();
    Ok(v.into_iter()
        .filter_map(|e| match e {
            serde_json::Value::String(s) if !s.trim().is_empty() => Some(s),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .collect())
}

/// Some numeric fields arrive as strings ("200") — accept both.
fn lenient_i64<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Number(n) => n.as_i64().unwrap_or(0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0),
        _ => 0,
    })
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ModSummary {
    #[serde(deserialize_with = "lenient_i64", default)]
    pub modid: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub assetid: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub downloads: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub follows: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub trendingpoints: i64,
    #[serde(deserialize_with = "null_default", default)]
    pub name: String,
    #[serde(deserialize_with = "null_default", default)]
    pub summary: String,
    #[serde(deserialize_with = "string_list", default)]
    pub modidstrs: Vec<String>,
    #[serde(deserialize_with = "null_default", default)]
    pub author: String,
    #[serde(deserialize_with = "null_default", default)]
    pub urlalias: String,
    #[serde(deserialize_with = "null_default", default)]
    pub side: String,
    #[serde(rename = "type", deserialize_with = "null_default", default)]
    pub kind: String,
    #[serde(deserialize_with = "null_default", default)]
    pub logo: String,
    #[serde(deserialize_with = "string_list", default)]
    pub tags: Vec<String>,
    #[serde(deserialize_with = "null_default", default)]
    pub lastreleased: String,
}

impl ModSummary {
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Release {
    #[serde(deserialize_with = "lenient_i64", default)]
    pub releaseid: i64,
    #[serde(deserialize_with = "null_default", default)]
    pub mainfile: String,
    #[serde(deserialize_with = "null_default", default)]
    pub filename: String,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub fileid: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub downloads: i64,
    #[serde(deserialize_with = "string_list", default)]
    pub tags: Vec<String>,
    #[serde(deserialize_with = "null_default", default)]
    pub modidstr: String,
    #[serde(deserialize_with = "null_default", default)]
    pub modversion: String,
    #[serde(deserialize_with = "null_default", default)]
    pub created: String,
    #[serde(deserialize_with = "null_default", default)]
    pub changelog: String,
}

impl Release {
    /// Where to download the release's file. The API's `mainfile` used to be a full CDN
    /// link; it is now a site-relative path that can be missing the file id
    /// ("/download//name.zip"), so the file id is preferred.
    pub fn download_url(&self) -> Result<String, String> {
        let m = self.mainfile.trim();
        if m.starts_with("https://") || m.starts_with("http://") {
            return Ok(m.to_string());
        }
        if self.fileid > 0 {
            return Ok(format!("{SITE}/download?fileid={}", self.fileid));
        }
        if m.starts_with('/') && !m.contains("//") {
            return Ok(format!("{SITE}{m}"));
        }
        Err(format!("The ModDB gave no usable download link for {}", self.filename))
    }

    pub fn supports(&self, game_version: &str) -> bool {
        self.tags.iter().any(|t| t == game_version)
    }
    /// e.g. "1.22.0 – 1.22.7"
    pub fn version_range(&self) -> String {
        if self.tags.is_empty() {
            return "unknown".into();
        }
        let mut v = self.tags.clone();
        v.sort_by(|a, b| util::cmp_versions(a, b));
        if v.len() == 1 {
            v[0].clone()
        } else {
            format!("{} – {}", v[0], v[v.len() - 1])
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Screenshot {
    #[serde(deserialize_with = "null_default", default)]
    pub mainfile: String,
    #[serde(deserialize_with = "null_default", default)]
    pub thumbnailfilename: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ModDetail {
    #[serde(deserialize_with = "lenient_i64", default)]
    pub modid: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub assetid: i64,
    #[serde(deserialize_with = "null_default", default)]
    pub name: String,
    #[serde(deserialize_with = "null_default", default)]
    pub text: String,
    #[serde(deserialize_with = "null_default", default)]
    pub author: String,
    #[serde(deserialize_with = "null_default", default)]
    pub urlalias: String,
    #[serde(deserialize_with = "null_default", default)]
    pub logofile: String,
    #[serde(deserialize_with = "null_default", default)]
    pub homepageurl: String,
    #[serde(deserialize_with = "null_default", default)]
    pub sourcecodeurl: String,
    #[serde(deserialize_with = "null_default", default)]
    pub issuetrackerurl: String,
    #[serde(deserialize_with = "null_default", default)]
    pub wikiurl: String,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub downloads: i64,
    #[serde(deserialize_with = "lenient_i64", default)]
    pub follows: i64,
    #[serde(deserialize_with = "null_default", default)]
    pub side: String,
    #[serde(deserialize_with = "null_default", default)]
    pub created: String,
    #[serde(deserialize_with = "null_default", default)]
    pub lastreleased: String,
    #[serde(deserialize_with = "string_list", default)]
    pub tags: Vec<String>,
    #[serde(deserialize_with = "null_default", default)]
    pub releases: Vec<Release>,
    #[serde(deserialize_with = "null_default", default)]
    pub screenshots: Vec<Screenshot>,
}

impl ModDetail {
    pub fn page_url(&self) -> String {
        if self.urlalias.is_empty() {
            format!("{SITE}/show/mod/{}", self.assetid)
        } else {
            format!("{SITE}/{}", self.urlalias)
        }
    }
    pub fn primary_modidstr(&self) -> String {
        self.releases.first().map(|r| r.modidstr.clone()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compat {
    /// The release lists this exact game version.
    Exact,
    /// Same minor version (e.g. 1.22.x) but not explicitly listed.
    SameMinor,
    /// Explicitly chosen by the user.
    Manual,
}

/// Picks the release to install for a game version.
/// Prefers exact matches, newest first, stable mod versions over pre-releases.
pub fn best_release<'a>(releases: &'a [Release], game_version: &str, allow_pre: bool) -> Option<(&'a Release, Compat)> {
    let mut sorted: Vec<&Release> = releases.iter().filter(|r| !r.mainfile.is_empty()).collect();
    sorted.sort_by(|a, b| b.created.cmp(&a.created));

    let pick = |pred: &dyn Fn(&Release) -> bool| -> Option<&'a Release> {
        let stable = sorted.iter().copied().find(|r| pred(r) && !util::is_prerelease(&r.modversion));
        if allow_pre {
            sorted.iter().copied().find(|r| pred(r))
        } else {
            stable.or_else(|| sorted.iter().copied().find(|r| pred(r)))
        }
    };
    if let Some(r) = pick(&|r| r.supports(game_version)) {
        return Some((r, Compat::Exact));
    }
    let minor = util::minor_of(game_version);
    let same_minor = |r: &Release| r.tags.iter().any(|t| util::minor_of(t) == minor);
    if let Some(r) = pick(&same_minor) {
        return Some((r, Compat::SameMinor));
    }
    None
}

#[derive(Deserialize)]
struct ModsResponse {
    #[serde(default)]
    mods: Vec<ModSummary>,
}

#[derive(Deserialize)]
struct ModResponse {
    #[serde(deserialize_with = "lenient_i64", default)]
    statuscode: i64,
    #[serde(rename = "mod")]
    m: Option<ModDetail>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct GameVersionTag {
    #[serde(deserialize_with = "lenient_i64", default)]
    pub tagid: i64,
    #[serde(deserialize_with = "null_default", default)]
    pub name: String,
}

#[derive(Deserialize)]
struct GameVersionsResponse {
    #[serde(default)]
    gameversions: Vec<GameVersionTag>,
}

pub fn fetch_all_mods() -> Result<Vec<ModSummary>, String> {
    let r: ModsResponse = net::get_json(&format!("{API}/mods"))?;
    Ok(r.mods)
}

/// `id` can be the numeric mod id, asset id or the string mod id ("carryon").
pub fn fetch_mod(id: &str) -> Result<ModDetail, String> {
    let r: ModResponse = net::get_json(&format!("{API}/mod/{}", net::urlencode(id)))?;
    match r.m {
        Some(m) => Ok(m),
        None => Err(if r.statuscode == 404 {
            format!("Mod '{id}' was not found on the ModDB")
        } else {
            format!("ModDB returned status {} for '{id}'", r.statuscode)
        }),
    }
}

pub fn fetch_game_version_tags() -> Result<Vec<GameVersionTag>, String> {
    let r: GameVersionsResponse = net::get_json(&format!("{API}/gameversions"))?;
    Ok(r.gameversions)
}

/// Numeric mod ids of mods that have a release tagged with this game version.
pub fn fetch_compatible(tagid: i64) -> Result<HashSet<i64>, String> {
    let r: ModsResponse = net::get_json(&format!("{API}/mods?gameversions%5B%5D={tagid}"))?;
    Ok(r.mods.into_iter().map(|m| m.modid).collect())
}

// ---------------------------------------------------------------------------------------
// Catalog (local index of every mod)

#[derive(Serialize, Deserialize)]
struct CatalogFile {
    fetched_at: i64,
    mods: Vec<ModSummary>,
}

pub struct Catalog {
    pub mods: Vec<ModSummary>,
    pub fetched_at: i64,
    lower_name: Vec<String>,
    lower_author: Vec<String>,
    lower_summary: Vec<String>,
    lower_ids: Vec<String>,
    pub released_ts: Vec<i64>,
    by_modidstr: HashMap<String, usize>,
    by_modid: HashMap<i64, usize>,
    pub tag_counts: Vec<(String, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum SortBy {
    #[default]
    Relevance,
    Downloads,
    Follows,
    Trending,
    Updated,
    Name,
}

impl SortBy {
    pub const ALL: [SortBy; 6] = [
        SortBy::Relevance,
        SortBy::Downloads,
        SortBy::Follows,
        SortBy::Trending,
        SortBy::Updated,
        SortBy::Name,
    ];
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Relevance => "Relevance",
            SortBy::Downloads => "Downloads",
            SortBy::Follows => "Follows",
            SortBy::Trending => "Trending",
            SortBy::Updated => "Recently updated",
            SortBy::Name => "Name",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum SideFilter {
    #[default]
    Any,
    Client,
    Server,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Query {
    pub text: String,
    pub sort: SortBy,
    pub side: SideFilter,
    pub tags: Vec<String>,
    /// Only mods by this author (case-insensitive).
    pub author: Option<String>,
    pub only: Option<std::sync::Arc<HashSet<i64>>>,
    pub include_other: bool,
}

impl Catalog {
    pub fn from_mods(mods: Vec<ModSummary>, fetched_at: i64) -> Self {
        let lower_name = mods.iter().map(|m| m.name.to_lowercase()).collect();
        let lower_author = mods.iter().map(|m| m.author.to_lowercase()).collect();
        let lower_summary = mods.iter().map(|m| m.summary.to_lowercase()).collect();
        let lower_ids = mods.iter().map(|m| m.modidstrs.join(" ").to_lowercase()).collect();
        let released_ts = mods.iter().map(|m| util::parse_api_date(&m.lastreleased)).collect();
        let mut by_modidstr = HashMap::new();
        let mut by_modid = HashMap::new();
        let mut tags: HashMap<String, usize> = HashMap::new();
        for (i, m) in mods.iter().enumerate() {
            for s in &m.modidstrs {
                by_modidstr.entry(s.to_lowercase()).or_insert(i);
            }
            by_modid.insert(m.modid, i);
            for t in m.tags.iter().filter(|t| !t.trim().is_empty()) {
                *tags.entry(t.trim().to_string()).or_default() += 1;
            }
        }
        let mut tag_counts: Vec<(String, usize)> = tags.into_iter().collect();
        tag_counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Catalog {
            mods,
            fetched_at,
            lower_name,
            lower_author,
            lower_summary,
            lower_ids,
            released_ts,
            by_modidstr,
            by_modid,
            tag_counts,
        }
    }

    pub fn by_modidstr(&self, id: &str) -> Option<&ModSummary> {
        self.by_modidstr.get(&id.to_lowercase()).map(|&i| &self.mods[i])
    }

    pub fn by_modid(&self, id: i64) -> Option<&ModSummary> {
        self.by_modid.get(&id).map(|&i| &self.mods[i])
    }

    /// Returns indices into `mods`, filtered and sorted.
    pub fn search(&self, q: &Query) -> Vec<usize> {
        let text = q.text.trim().to_lowercase();
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let mut out: Vec<(usize, f32)> = Vec::with_capacity(self.mods.len());
        for (i, m) in self.mods.iter().enumerate() {
            if !q.include_other && m.kind != "mod" && !m.kind.is_empty() {
                continue;
            }
            match q.side {
                SideFilter::Any => {}
                SideFilter::Client => {
                    if m.side == "server" {
                        continue;
                    }
                }
                SideFilter::Server => {
                    if m.side == "client" {
                        continue;
                    }
                }
            }
            if !q.tags.is_empty() && !q.tags.iter().all(|t| m.tags.contains(t)) {
                continue;
            }
            if q.author.as_ref().is_some_and(|a| !m.author.trim().eq_ignore_ascii_case(a.trim())) {
                continue;
            }
            if let Some(only) = &q.only {
                if !only.contains(&m.modid) {
                    continue;
                }
            }
            let mut score = 0.0f32;
            if !tokens.is_empty() {
                let name = &self.lower_name[i];
                let mut all = true;
                for tok in &tokens {
                    let mut s = 0.0;
                    if name.starts_with(tok) {
                        s += 60.0;
                    } else if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(tok)) {
                        s += 45.0;
                    } else if name.contains(tok) {
                        s += 30.0;
                    }
                    if self.lower_ids[i].contains(tok) {
                        s += 25.0;
                    }
                    if self.lower_author[i].contains(tok) {
                        s += 15.0;
                    }
                    if m.tags.iter().any(|t| t.to_lowercase().contains(tok)) {
                        s += 12.0;
                    }
                    if self.lower_summary[i].contains(tok) {
                        s += 8.0;
                    }
                    if s == 0.0 {
                        all = false;
                        break;
                    }
                    score += s;
                }
                if !all {
                    continue;
                }
                if *name == text {
                    score += 200.0;
                }
                score += (m.downloads.max(1) as f32).log10() * 6.0;
            }
            out.push((i, score));
        }
        let sort = if tokens.is_empty() && q.sort == SortBy::Relevance {
            SortBy::Downloads
        } else {
            q.sort
        };
        let mods = &self.mods;
        match sort {
            SortBy::Relevance => out.sort_by(|a, b| b.1.total_cmp(&a.1)),
            SortBy::Downloads => out.sort_by(|a, b| mods[b.0].downloads.cmp(&mods[a.0].downloads)),
            SortBy::Follows => out.sort_by(|a, b| mods[b.0].follows.cmp(&mods[a.0].follows)),
            SortBy::Trending => out.sort_by(|a, b| {
                mods[b.0]
                    .trendingpoints
                    .cmp(&mods[a.0].trendingpoints)
                    .then(mods[b.0].downloads.cmp(&mods[a.0].downloads))
            }),
            SortBy::Updated => out.sort_by(|a, b| self.released_ts[b.0].cmp(&self.released_ts[a.0])),
            SortBy::Name => out.sort_by(|a, b| self.lower_name[a.0].cmp(&self.lower_name[b.0])),
        }
        out.into_iter().map(|(i, _)| i).collect()
    }
}

fn catalog_path() -> std::path::PathBuf {
    paths::cache_dir().join("moddb-catalog.json")
}

pub fn load_cached_catalog() -> Option<Catalog> {
    let text = std::fs::read_to_string(catalog_path()).ok()?;
    let f: CatalogFile = serde_json::from_str(&text).ok()?;
    if f.mods.is_empty() {
        return None;
    }
    Some(Catalog::from_mods(f.mods, f.fetched_at))
}

pub fn refresh_catalog() -> Result<Catalog, String> {
    let mods = fetch_all_mods()?;
    if mods.is_empty() {
        return Err("The ModDB returned an empty mod list".into());
    }
    let now = util::now_unix();
    let file = CatalogFile { fetched_at: now, mods };
    if let Ok(text) = serde_json::to_string(&file) {
        let _ = std::fs::write(catalog_path(), text);
    }
    Ok(Catalog::from_mods(file.mods, now))
}

#[cfg(test)]
mod tests {
    #[test]
    fn null_entries_in_tag_lists_are_skipped() {
        // Mods 2019 and 4591 on the ModDB had `null` among their tags.
        let json = r#"{"statuscode":"200","mod":{"modid":2019,"assetid":1,"name":"X","text":"","author":"A","tags":["Crafting",null,"Creatures"],"releases":[],"screenshots":[]}}"#;
        let r: super::ModResponse = serde_json::from_str(json).unwrap();
        assert_eq!(r.m.unwrap().tags, vec!["Crafting".to_string(), "Creatures".to_string()]);
        // Optionally also a real response saved to disk.
        if let Ok(path) = std::env::var("SAGA_TEST_MODJSON") {
            for p in path.split(';') {
                let r: super::ModResponse = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
                assert!(r.m.is_some(), "{p}");
            }
        }
    }

    use super::*;

    fn rel(v: &str, tags: &[&str], created: &str) -> Release {
        Release {
            releaseid: 1,
            mainfile: "x".into(),
            modversion: v.into(),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            created: created.into(),
            ..Default::default()
        }
    }

    #[test]
    fn download_url_handles_relative_links() {
        let r = Release { mainfile: "/download//a_1.0.zip".into(), fileid: 42, ..Default::default() };
        assert_eq!(r.download_url().unwrap(), "https://mods.vintagestory.at/download?fileid=42");
        let r = Release { mainfile: "https://moddbcdn.vintagestory.at/a.zip".into(), fileid: 42, ..Default::default() };
        assert_eq!(r.download_url().unwrap(), "https://moddbcdn.vintagestory.at/a.zip");
        let r = Release { mainfile: "/download//a.zip".into(), ..Default::default() };
        assert!(r.download_url().is_err());
    }

    #[test]
    fn picks_stable_exact() {
        let rs = vec![
            rel("2.0.0-rc.1", &["1.22.7"], "2026-10-14"),
            rel("1.14.3", &["1.22.7"], "2026-08-07"),
            rel("1.10.0", &["1.21.5"], "2025-01-01"),
        ];
        let (r, c) = best_release(&rs, "1.22.7", false).unwrap();
        assert_eq!(r.modversion, "1.14.3");
        assert_eq!(c, Compat::Exact);
        let (r, c) = best_release(&rs, "1.21.6", false).unwrap();
        assert_eq!(r.modversion, "1.10.0");
        assert_eq!(c, Compat::SameMinor);
        assert!(best_release(&rs, "1.19.0", false).is_none());
    }
}
