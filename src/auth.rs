use anyhow::{Context, Result, bail, ensure};
use reqwest::{blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use uuid::Uuid;

const MS: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const MC: &str = "https://api.minecraftservices.com";

pub struct Player {
    pub name: String,
    pub id: Uuid,
    token: Option<String>,
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .timeout(Duration::from_secs(20))
        .build()?)
}

fn name_ok(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn field<'a>(obj: &'a Value, key: &str) -> Result<&'a str> {
    obj[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .with_context(|| format!("missing response field {key}"))
}

fn device_login(http: &Client, app: &str) -> Result<String> {
    Uuid::parse_str(app).context("expected a Microsoft public application client ID")?;
    let code: Value = http
        .post(format!("{MS}/devicecode"))
        .form(&[("client_id", app), ("scope", "XboxLive.signin")])
        .send()?
        .error_for_status()?
        .json()?;
    eprintln!(
        "Open {} and enter code {}",
        field(&code, "verification_uri")?,
        field(&code, "user_code")?
    );
    let deadline =
        Instant::now() + Duration::from_secs(code["expires_in"].as_u64().unwrap_or(900).min(1800));
    let mut interval = code["interval"].as_u64().unwrap_or(5).clamp(1, 60);
    loop {
        std::thread::sleep(Duration::from_secs(interval));
        ensure!(Instant::now() < deadline, "device code expired");
        let value: Value = http
            .post(format!("{MS}/token"))
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", app),
                ("device_code", field(&code, "device_code")?),
            ])
            .send()?
            .json()?;
        match value["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => interval += 5,
            Some(_) => bail!(
                "Microsoft declined sign-in or the application is not enabled for device login"
            ),
            None => return Ok(field(&value, "access_token")?.to_owned()),
        }
    }
}

impl Player {
    pub fn local(name: &str) -> Result<Self> {
        ensure!(
            name_ok(name),
            "name must be 1-16 letters, digits or underscores (ASCII)"
        );
        let bytes = format!("OfflinePlayer:{name}");
        let id = uuid::Builder::from_md5_bytes(md5::compute(bytes.as_bytes()).0).into_uuid();
        Ok(Self {
            name: name.into(),
            id,
            token: None,
        })
    }

    pub fn microsoft(app: &str) -> Result<Self> {
        let http = client()?;
        let access = device_login(&http, app)?;
        let xbl: Value = http.post("https://user.auth.xboxlive.com/user/authenticate")
            .json(&json!({
                "Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={access}")},
                "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
            })).send()?.error_for_status()?.json()?;
        let xsts: Value = http
            .post("https://xsts.auth.xboxlive.com/xsts/authorize")
            .json(&json!({
                "Properties":{"SandboxId":"RETAIL","UserTokens":[field(&xbl,"Token")?]},
                "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
            }))
            .send()?
            .error_for_status()?
            .json()?;
        let hash = field(&xsts["DisplayClaims"]["xui"][0], "uhs")?;
        let jwt = field(&xsts, "Token")?;
        let mc: Value = http
            .post(format!("{MC}/authentication/login_with_xbox"))
            .json(&json!({"identityToken": format!("XBL3.0 x={hash};{jwt}")}))
            .send()?
            .error_for_status()?
            .json()?;
        let token = field(&mc, "access_token")?;
        let profile: Value = http
            .get(format!("{MC}/minecraft/profile"))
            .bearer_auth(token)
            .send()?
            .error_for_status()?
            .json()?;
        let name = field(&profile, "name")?;
        ensure!(name_ok(name), "invalid Minecraft profile name");
        Ok(Self {
            name: name.into(),
            id: Uuid::parse_str(field(&profile, "id")?)?,
            token: Some(token.into()),
        })
    }

    pub fn online(&self) -> bool {
        self.token.is_some()
    }

    pub fn authorize(&self, digest: &str) -> Result<()> {
        let token = self.token.as_ref().context(
            "server requires authentication, use online with your Microsoft application ID",
        )?;
        let res = client()?.post("https://sessionserver.mojang.com/session/minecraft/join")
            .json(&json!({"accessToken":token, "selectedProfile":self.id.simple().to_string(), "serverId":digest}))
            .send()?;
        ensure!(
            res.status().as_u16() == 204,
            "session service rejected join ({})",
            res.status()
        );
        Ok(())
    }
}

#[test]
fn local_account_has_no_credentials() {
    let p = Player::local("Steve").unwrap();
    assert_eq!(p.id.to_string(), "5627dd98-e6be-3c21-b8a8-e92344183641");
    assert!(p.authorize("test").is_err());
    assert!(Player::local("bad name").is_err());
}
