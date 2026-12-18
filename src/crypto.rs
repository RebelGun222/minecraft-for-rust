use crate::{PROTOCOL_VERSION, read_string, wire::*};
use anyhow::{Result, ensure};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use x25519_dalek::{EphemeralSecret, PublicKey};

const X25519_SPKI: &[u8] = &[48, 42, 48, 5, 6, 3, 43, 101, 110, 3, 33, 0];
const SALT: [u64; 3] = [
    3195254534265565831,
    8302438179253405948,
    6794457759077931664,
];

pub struct Exchange {
    pub ciphers: Ciphers,
    pub reply: Vec<u8>,
    pub join_digest: Option<String>,
}

fn hmac(key: [u8; 32], fields: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(&key).unwrap();
    for (i, part) in fields.iter().enumerate() {
        if i != 0 {
            mac.update(b"+");
        }
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

// Protocol 779 uses java.util.Arrays.hashCode(byte[]) and Random.nextBytes
// for the two IVs. Ephemeral keys always come from the OS RNG.
fn iv_pair(signature: &[u8]) -> [u8; 32] {
    const A: u64 = 0x5deece66d;
    let hash = signature.iter().fold(1i32, |h, &b| {
        h.wrapping_mul(31).wrapping_add(b as i8 as i32)
    });
    let mut seed = hash as u64 ^ A;
    let mut iv = [0; 32];
    for chunk in iv.chunks_exact_mut(4) {
        seed = seed.wrapping_mul(A).wrapping_add(11) & ((1 << 48) - 1);
        chunk.copy_from_slice(&((seed >> 16) as u32).to_le_bytes());
    }
    iv
}

fn derive<const N: usize>(hk: &Hkdf<Sha256>, label: String) -> [u8; N] {
    let mut out = [0; N];
    hk.expand(label.as_bytes(), &mut out)
        .expect("fixed HKDF output size");
    out
}

pub fn exchange(mut packet: &[u8], name: &str) -> Result<Exchange> {
    let salt = take(&mut packet, 8)?;
    let server = read_string(&mut packet)?;
    ensure!(server.encode_utf16().count() <= 20, "invalid server id");
    ensure!(count(&mut packet, 44)? == 44, "X25519 public key length");
    let der = take(&mut packet, 44)?;
    let raw = der
        .strip_prefix(X25519_SPKI)
        .ok_or_else(|| crate::invalid("expected X25519 SPKI"))?;
    let peer = PublicKey::from(<[u8; 32]>::try_from(raw)?);
    let auth = byte(&mut packet)?;
    ensure!(auth <= 1 && packet.is_empty(), "bad key request");
    let secret = EphemeralSecret::random_from_rng(rand_core::OsRng);
    let public = PublicKey::from(&secret);
    let client = [X25519_SPKI, public.as_bytes()].concat();
    let shared = secret.diffie_hellman(&peer);
    ensure!(shared.was_contributory(), "invalid peer key");
    let mut hk_salt = salt.to_vec();
    for word in SALT {
        hk_salt.extend(word.to_be_bytes());
    }
    let hk = Hkdf::<Sha256>::new(Some(&hk_salt), shared.as_bytes());
    let params = format!("a={server};b={name}");
    let streams = format!("{params};protocol={PROTOCOL_VERSION}");
    let signature = hmac(
        derive(&hk, format!("verify;{params}")),
        &[
            &PROTOCOL_VERSION.to_be_bytes(),
            salt,
            &[if auth == 1 { 1 } else { 2 }],
            server.as_bytes(),
            der,
            name.as_bytes(),
            &client,
        ],
    );
    let join_digest = (auth == 1).then(|| {
        let hash = hmac(
            derive(&hk, format!("authenticate;{params}")),
            &[der, &client],
        );
        data_encoding::BASE32HEX_NOPAD.encode(&hash[..25])
    });
    let ciphers = Ciphers::new(
        derive(&hk, format!("a_to_b;{streams}")),
        derive(&hk, format!("b_to_a;{streams}")),
        iv_pair(&signature),
    );
    let mut reply = vec![44];
    reply.extend(client);
    reply.extend(signature);
    Ok(Exchange {
        ciphers,
        reply,
        join_digest,
    })
}

#[test]
fn rejects_empty_or_low_order_keys() {
    assert!(exchange(&[], "Alex").is_err());
    let mut bad = vec![0; 9];
    bad.push(44);
    bad.extend(X25519_SPKI);
    bad.extend([0; 33]);
    assert!(exchange(&bad, "Alex").is_err());
}
