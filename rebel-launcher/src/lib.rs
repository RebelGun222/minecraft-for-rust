// SPDX-License-Identifier: LGPL-3.0-or-later
//! GitHub release selection for the 26.3 Windows channel. No network or installation side effects.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::collections::BTreeSet;

pub const RELEASE_FEED: &str =
    "https://api.github.com/repos/RebelGun222/minecraft-for-rust/releases?per_page=30";
pub const WINDOWS_X64_ASSET: &str = "rebel-26.3-windows-x64.zip";
const TAG_PREFIX: &str = "horizon-26.3-win-";
const TEST_TAG_PREFIX: &str = "horizon-26.3-test-win-";
const DOWNLOAD_BASE: &str = "https://github.com/RebelGun222/minecraft-for-rust/releases/download";
const FEED_LIMIT: usize = 512 * 1024;
const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub build: u64,
    pub preview: bool,
    pub sha256: String,
    pub bytes: u64,
    pub url: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FeedError {
    TooLarge,
    InvalidJson,
    TooManyEntries,
    DuplicateBuild(u64),
}

impl Release {
    pub fn canonical_download_url(&self)->String {
        let prefix=if self.preview{TEST_TAG_PREFIX}else{TAG_PREFIX};
        format!("{DOWNLOAD_BASE}/{prefix}{}/{WINDOWS_X64_ASSET}",self.build)
    }
}

fn candidate(row: &Value, installed: u64) -> Option<Release> {
    if row["draft"].as_bool() != Some(false) {
        return None;
    }
    let tag = row["tag_name"].as_str()?;
    let preview=row["prerelease"].as_bool()?;
    let n = tag.strip_prefix(if preview{TEST_TAG_PREFIX}else{TAG_PREFIX})?;
    let build = n.parse::<u64>().ok()?;
    if build == 0 || build <= installed || n != build.to_string() {
        return None;
    }

    let mut matches = row["assets"]
        .as_array()?
        .iter()
        .filter(|a| a["name"].as_str() == Some(WINDOWS_X64_ASSET));
    let asset = matches.next()?;
    if matches.next().is_some() || asset["state"].as_str() != Some("uploaded") {
        return None;
    }
    let bytes = asset["size"].as_u64()?;
    let hash = asset["digest"].as_str()?.strip_prefix("sha256:")?;
    if !(1024..=MAX_DOWNLOAD).contains(&bytes)
        || hash.len() != 64
        || !hash.bytes().all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x))
    {
        return None;
    }
    let url = format!("{DOWNLOAD_BASE}/{tag}/{WINDOWS_X64_ASSET}");
    if asset["browser_download_url"].as_str() != Some(url.as_str()) {
        return None;
    }
    Some(Release { build, preview, sha256: hash.to_owned(), bytes, url })
}

pub fn parse_feed(raw: &[u8], installed_build: u64) -> Result<Option<Release>, FeedError> {
    if raw.len() > FEED_LIMIT {
        return Err(FeedError::TooLarge);
    }
    let rows: Vec<Value> = serde_json::from_slice(raw).map_err(|_| FeedError::InvalidJson)?;
    if rows.len() > 30 {
        return Err(FeedError::TooManyEntries);
    }
    let mut seen = BTreeSet::new();
    let mut best: Option<Release> = None;
    for item in rows.iter().filter_map(|row| candidate(row, installed_build)) {
        if !seen.insert((item.preview,item.build)) {
            return Err(FeedError::DuplicateBuild(item.build));
        }
        if best.as_ref().is_none_or(|previous| (!item.preview, item.build) > (!previous.preview, previous.build)) {
            best = Some(item);
        }
    }
    Ok(best)
}
