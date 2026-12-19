use rebel_launcher::{parse_feed, FeedError, WINDOWS_X64_ASSET};
use serde_json::{json, Value};

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
fn release(n: u64) -> Value {
    let tag = format!("horizon-26.3-win-{n}");
    json!({"tag_name":tag,"draft":false,"prerelease":false,
        "assets":[{"name":WINDOWS_X64_ASSET,"state":"uploaded","size":160_000_000_u64,
        "digest":format!("sha256:{HASH}"),
        "browser_download_url":format!("https://github.com/RebelGun222/minecraft-for-rust/releases/download/{tag}/{WINDOWS_X64_ASSET}")}]})
}
fn parse(current: u64, rows: Vec<Value>) -> Result<Option<rebel_launcher::Release>, FeedError> {
    parse_feed(&serde_json::to_vec(&rows).unwrap(), current)
}

#[test]
fn newest_valid_entry_does_not_depend_on_order() {
    let chosen = parse(2, vec![release(7), release(3), release(9), release(2)]).unwrap().unwrap();
    assert_eq!(chosen.build, 9);
    assert_eq!(chosen.sha256, HASH);
    assert_eq!(chosen.bytes, 160_000_000);
    assert!(chosen.url.ends_with(&format!("/horizon-26.3-win-9/{WINDOWS_X64_ASSET}")));
    assert_eq!(parse(9, vec![release(8), release(9)]).unwrap(), None);
}
#[test]
fn legacy_and_unpublished_channels_do_not_cross_update() {
    let mut old = release(29); old["tag_name"] = json!("rust-win-29");
    let mut draft = release(30); draft["draft"] = json!(true);
    let mut prerelease = release(31); prerelease["prerelease"] = json!(true);
    let mut noncanonical = release(32); noncanonical["tag_name"] = json!("horizon-26.3-win-032");
    assert_eq!(parse(1, vec![old, draft, prerelease, noncanonical]).unwrap(), None);
}
#[test]
fn wrong_origin_digest_size_and_asset_state_are_rejected() {
    for (field, bad) in [
        ("browser_download_url", json!("https://example.org/fake.zip")),
        ("digest", json!("sha1:deadbeef")),
        ("digest", json!(format!("sha256:{}", HASH.to_ascii_uppercase()))),
        ("size", json!(0)),
        ("size", json!(2_000_000_000_u64)),
        ("state", json!("new")),
        ("name", json!("minecraft-rust-windows-x64.exe")),
    ] {
        let mut row = release(10);
        row["assets"][0][field] = bad;
        assert_eq!(parse(1, vec![row]).unwrap(), None, "accepted invalid {field}");
    }
}
#[test]
fn ambiguity_never_silently_picks_an_asset_or_entry() {
    let mut row = release(10);
    let dupe = row["assets"][0].clone();
    row["assets"].as_array_mut().unwrap().push(dupe);
    assert_eq!(parse(1, vec![row]).unwrap(), None);
    assert_eq!(parse(1, vec![release(9), release(10), release(9)]), Err(FeedError::DuplicateBuild(9)));
}
#[test]
fn feed_has_size_and_shape_limits() {
    assert_eq!(parse_feed(b"{\"message\":\"rate limited\"}", 0), Err(FeedError::InvalidJson));
    assert_eq!(parse_feed(&vec![b' '; 512 * 1024 + 1], 0), Err(FeedError::TooLarge));
    assert_eq!(parse(0, vec![json!(null);31]), Err(FeedError::TooManyEntries));
}

fn test_release(n:u64)->Value{
    let tag=format!("horizon-26.3-test-win-{n}");
    let mut row=release(n);
    row["tag_name"]=json!(tag);
    row["prerelease"]=json!(true);
    row["assets"][0]["browser_download_url"]=json!(format!(
        "https://github.com/RebelGun222/minecraft-for-rust/releases/download/{tag}/{WINDOWS_X64_ASSET}"
    ));
    row
}
#[test]
fn preview_is_found_by_default_but_a_stable_build_has_priority(){
    let test=parse(0,vec![test_release(3),test_release(7)]).unwrap().unwrap();
    assert!(test.preview);
    assert_eq!(test.build,7);
    let stable=parse(0,vec![test_release(40),release(1)]).unwrap().unwrap();
    assert!(!stable.preview);
    assert_eq!(stable.build,1);
    let mut invalid=test_release(8);invalid["prerelease"]=json!(false);
    assert_eq!(parse(0,vec![invalid]).unwrap(),None);
}
