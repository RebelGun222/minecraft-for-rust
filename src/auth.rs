use anyhow::{Result, ensure};
use uuid::Uuid;
pub struct Player {
    pub name: String,
    pub id: Uuid,
}
impl Player {
    pub fn local(name: &str) -> Result<Self> {
        ensure!(
            (1..=16).contains(&name.len())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "Invalid player name"
        );
        let bytes = format!("OfflinePlayer:{name}");
        let id = uuid::Builder::from_md5_bytes(md5::compute(bytes.as_bytes()).0).into_uuid();
        Ok(Self {
            name: name.into(),
            id,
        })
    }
}
#[test]
fn local_profile() {
    assert_eq!(
        Player::local("Steve").unwrap().id.to_string(),
        "5627dd98-e6be-3c21-b8a8-e92344183641"
    );
    assert!(Player::local("../").is_err());
}
