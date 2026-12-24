//! WebAuthn, the server's half, kept to what a passkey sign-in needs
//! (`docs/proposals/web-edition.md` §1.4) and built on `ring`, which serve
//! already verifies step-up signatures with — no new crate, and no OpenSSL.
//!
//! **Registration** reads the attestation object's authenticator data: the
//! RP ID hash, the user-present and user-verified flags, and the credential
//! id with its COSE public key. The attestation STATEMENT is not verified:
//! serve asks for `attestation: "none"`, and what authenticates an
//! enrollment is the one-use secret the console issued (`session.rs`), not
//! the authenticator's maker.
//!
//! **An assertion** is checked the way the spec's §7.2 says: the client data
//! is a `webauthn.get` for the challenge serve issued, from our origin and
//! not cross-origin; the authenticator data's RP ID hash is ours, user
//! presence AND user verification are set; the signature verifies over
//! `authenticatorData ‖ SHA-256(clientDataJSON)` under the stored key; and a
//! sign counter that is kept must move forward (a counter that went back is a
//! cloned authenticator). Platform passkeys that keep no counter report 0
//! every time, which is allowed only while the stored one is 0 too.
//!
//! **Why not `webauthn-rs`** (measured 2026-12-21): 0.6.3 no longer needs
//! OpenSSL, but its `crypto-glue` brings the `rsa` crate, whose
//! RUSTSEC-2023-0071 (Marvin, no fixed release) deny.toml would have to
//! ignore, and about forty crates this check has no use for (aes, argon2,
//! md5, p384, p521, x509-cert, der-parser, nom, serde_cbor_2). webauthn-rs-
//! core also had an origin-validation advisory (GHSA-22w3-693w-x895, fixed
//! 0.5.5). So the scope here is kept deliberately tiny, and every piece of it
//! is refused when it is anything but what serve asked for:
//!
//! - ES256 only (COSE -7, P-256, ASN.1 signature): every platform passkey
//!   offers it, and it is the one algorithm offered in `pubKeyCredParams`;
//! - `"none"` attestation only: `fmt` is `"none"`, `attStmt` is empty, the
//!   object has exactly those three keys and nothing after it;
//! - strict authenticator data: no extension data (ED), no reserved flag, no
//!   byte after the credential's key, and a COSE key with exactly its five
//!   labels;
//! - user presence AND user verification required;
//! - the origin and the RP ID hash compared exactly, the challenge one-use
//!   (`session.rs` forgets it before verifying), the counter checked.
//!
//! The tests run real vectors from Chrome's virtual authenticator besides the
//! software authenticator below, and every check has its negative case.

use ring::signature;

/// ES256, the one algorithm offered and verified.
pub const ES256: i64 = -7;

/// The flags byte (WebAuthn §6.1). BE and BS (backup eligible, backed up)
/// are a synced passkey's and allowed; bits 1 and 5 are reserved.
const UP: u8 = 0x01;
const RFU1: u8 = 0x02;
const UV: u8 = 0x04;
const RFU2: u8 = 0x20;
const AT: u8 = 0x40;
const ED: u8 = 0x80;

/// The most bytes any piece of a ceremony may be. A passkey's attestation
/// object is a few hundred bytes; this only bounds what a hostile client
/// can make serve parse.
pub const MAX_INPUT: usize = 16 * 1024;

pub fn sha256(b: &[u8]) -> [u8; 32] {
    let d = ring::digest::digest(&ring::digest::SHA256, b);
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

pub fn b64url(b: &[u8]) -> String {
    worktrees_api::files::b64_encode(b).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string()
}

/// base64url, with or without padding (browsers' `toJSON` omits it; a
/// hand-built client may not).
pub fn unb64url(s: &str) -> Result<Vec<u8>, String> {
    if s.len() > MAX_INPUT * 2 {
        return Err("too long".into());
    }
    // Back to standard base64, padded, and through stepup's strict reader,
    // which accepts each value in one spelling only.
    let s = s.trim_end_matches('=');
    if s.contains(['+', '/']) {
        return Err("not base64url".into());
    }
    let mut std = s.replace('-', "+").replace('_', "/");
    while std.len() % 4 != 0 {
        std.push('=');
    }
    super::super::stepup::b64_decode(&std).ok_or_else(|| "not base64url".to_string())
}

// ── CBOR: just enough ────────────────────────────────────────────────────────

/// A CBOR value, of the kinds WebAuthn uses. Indefinite lengths, tags and
/// floats are refused: no authenticator sends them in these structures.
#[derive(Clone, Debug, PartialEq)]
pub enum Cbor {
    Uint(u64),
    Neg(i128),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Cbor>),
    Map(Vec<(Cbor, Cbor)>),
    Bool(bool),
    Null,
}

impl Cbor {
    fn int(&self) -> Option<i128> {
        match self {
            Cbor::Uint(u) => Some(*u as i128),
            Cbor::Neg(n) => Some(*n),
            _ => None,
        }
    }

    /// The value under an integer key of a map.
    pub fn at(&self, k: i128) -> Option<&Cbor> {
        match self {
            Cbor::Map(m) => m.iter().find(|(key, _)| key.int() == Some(k)).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The value under a text key of a map.
    pub fn get(&self, k: &str) -> Option<&Cbor> {
        match self {
            Cbor::Map(m) => m.iter().find(|(key, _)| matches!(key, Cbor::Text(t) if t == k)).map(|(_, v)| v),
            _ => None,
        }
    }

    fn bytes(&self) -> Option<&[u8]> {
        match self {
            Cbor::Bytes(b) => Some(b),
            _ => None,
        }
    }
}

/// Decode ONE value from the front of `b`: the value and the bytes it used.
pub fn cbor(b: &[u8]) -> Result<(Cbor, usize), String> {
    let mut p = 0usize;
    let v = item(b, &mut p, 0)?;
    Ok((v, p))
}

const DEPTH: usize = 8;
const ITEMS: u64 = 256;

fn take<'a>(b: &'a [u8], p: &mut usize, n: usize) -> Result<&'a [u8], String> {
    let end = p.checked_add(n).filter(|e| *e <= b.len()).ok_or("cbor: truncated")?;
    let s = &b[*p..end];
    *p = end;
    Ok(s)
}

fn arg(b: &[u8], p: &mut usize, info: u8) -> Result<u64, String> {
    Ok(match info {
        0..=23 => info as u64,
        24 => take(b, p, 1)?[0] as u64,
        25 => u16::from_be_bytes(take(b, p, 2)?.try_into().unwrap()) as u64,
        26 => u32::from_be_bytes(take(b, p, 4)?.try_into().unwrap()) as u64,
        27 => u64::from_be_bytes(take(b, p, 8)?.try_into().unwrap()),
        _ => return Err("cbor: an indefinite or reserved length".into()),
    })
}

fn item(b: &[u8], p: &mut usize, depth: usize) -> Result<Cbor, String> {
    if depth > DEPTH {
        return Err("cbor: nested too deep".into());
    }
    let first = take(b, p, 1)?[0];
    let (major, info) = (first >> 5, first & 0x1f);
    let n = arg(b, p, info)?;
    Ok(match major {
        0 => Cbor::Uint(n),
        1 => Cbor::Neg(-1 - n as i128),
        2 => Cbor::Bytes(take(b, p, usize::try_from(n).map_err(|_| "cbor: too long")?)?.to_vec()),
        3 => Cbor::Text(String::from_utf8(take(b, p, usize::try_from(n).map_err(|_| "cbor: too long")?)?.to_vec()).map_err(|_| "cbor: text is not UTF-8")?),
        4 => {
            if n > ITEMS {
                return Err("cbor: too many items".into());
            }
            Cbor::Array((0..n).map(|_| item(b, p, depth + 1)).collect::<Result<_, _>>()?)
        }
        5 => {
            if n > ITEMS {
                return Err("cbor: too many items".into());
            }
            Cbor::Map((0..n).map(|_| Ok((item(b, p, depth + 1)?, item(b, p, depth + 1)?))).collect::<Result<_, String>>()?)
        }
        7 => match info {
            20 => Cbor::Bool(false),
            21 => Cbor::Bool(true),
            22 => Cbor::Null,
            _ => return Err("cbor: a float or simple value".into()),
        },
        _ => return Err("cbor: a tag".into()),
    })
}

// ── keys ─────────────────────────────────────────────────────────────────────

/// A COSE public key this build can verify with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub alg: i64,
    /// ES256: the uncompressed point `04 ‖ x ‖ y`; EdDSA: the 32-byte key.
    pub raw: Vec<u8>,
}

/// Read a COSE_Key (RFC 9053): EC2, P-256, ES256, with exactly the labels
/// 1, 3, -1, -2 and -3. Anything else is refused by name.
pub fn cose_key(bytes: &[u8]) -> Result<Key, String> {
    let (k, used) = cbor(bytes)?;
    if used != bytes.len() {
        return Err("COSE key: trailing bytes".into());
    }
    let Cbor::Map(m) = &k else { return Err("COSE key: not a map".into()) };
    let mut labels: Vec<i128> = m.iter().map(|(l, _)| l.int().unwrap_or(i128::MIN)).collect();
    labels.sort();
    let int = |label: i128| k.at(label).and_then(Cbor::int);
    let (kty, alg) = (int(1).ok_or("COSE key: no kty")?, int(3).ok_or("COSE key: no alg")?);
    if kty != 2 || alg != ES256 as i128 {
        return Err(format!("COSE key: kty {kty} with alg {alg} (this build verifies ES256 only)"));
    }
    if labels != [-3, -2, -1, 1, 3] {
        return Err("COSE key: labels other than an EC2 key's".into());
    }
    if int(-1) != Some(1) {
        return Err("COSE key: not P-256".into());
    }
    let x = k.at(-2).and_then(Cbor::bytes).filter(|x| x.len() == 32).ok_or("COSE key: x")?;
    let y = k.at(-3).and_then(Cbor::bytes).filter(|y| y.len() == 32).ok_or("COSE key: y")?;
    let mut raw = vec![0x04];
    raw.extend_from_slice(x);
    raw.extend_from_slice(y);
    // ring refuses a point off the curve at verify; refuse it here too, so a
    // bad key is never stored.
    let key = Key { alg: ES256, raw };
    if !key.on_curve() {
        return Err("COSE key: not a point on P-256".into());
    }
    Ok(key)
}

impl Key {
    pub fn verify(&self, msg: &[u8], sig: &[u8]) -> bool {
        self.alg == ES256 && signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, &self.raw).verify(msg, sig).is_ok()
    }

    /// ring has no "check this point" call, but its ECDH validates a peer's
    /// point (on the curve, not the identity) before agreeing, so one
    /// agreement with a throwaway key answers the question with ring's own
    /// check rather than arithmetic written here.
    fn on_curve(&self) -> bool {
        use ring::agreement;
        let Ok(mine) = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &ring::rand::SystemRandom::new()) else { return false };
        agreement::agree_ephemeral(mine, &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &self.raw), |_| ()).is_ok()
    }
}

// ── the authenticator data ───────────────────────────────────────────────────

#[derive(Debug)]
pub struct AuthData {
    pub rp_id_hash: [u8; 32],
    pub flags: u8,
    pub sign_count: u32,
    /// With the AT flag: the credential id and its COSE key's bytes.
    pub credential: Option<(Vec<u8>, Vec<u8>)>,
}

pub fn auth_data(b: &[u8]) -> Result<AuthData, String> {
    if b.len() < 37 {
        return Err("authenticator data: too short".into());
    }
    let mut rp_id_hash = [0u8; 32];
    rp_id_hash.copy_from_slice(&b[..32]);
    let flags = b[32];
    let sign_count = u32::from_be_bytes(b[33..37].try_into().unwrap());
    if flags & (RFU1 | RFU2) != 0 {
        return Err("authenticator data: a reserved flag".into());
    }
    if flags & ED != 0 {
        return Err("authenticator data: extensions serve did not ask for".into());
    }
    let mut credential = None;
    if flags & AT == 0 {
        if b.len() != 37 {
            return Err("authenticator data: trailing bytes".into());
        }
    } else {
        let mut p = 37 + 16; // the AAGUID
        let len = u16::from_be_bytes(take(b, &mut p, 2)?.try_into().unwrap()) as usize;
        if len == 0 || len > 1023 {
            return Err("authenticator data: credential id length".into());
        }
        let id = take(b, &mut p, len)?.to_vec();
        let (_, used) = cbor(&b[p..])?;
        if p + used != b.len() {
            return Err("authenticator data: trailing bytes".into());
        }
        credential = Some((id, b[p..p + used].to_vec()));
    }
    Ok(AuthData { rp_id_hash, flags, sign_count, credential })
}

// ── the client data ──────────────────────────────────────────────────────────

/// `clientDataJSON`'s checks (§7.1 steps 7–10, §7.2 steps 11–14).
pub fn client_data(json: &[u8], kind: &str, challenge: &[u8], origin: &str) -> Result<(), String> {
    if json.len() > MAX_INPUT {
        return Err("client data: too long".into());
    }
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "client data: not JSON")?;
    if v["type"].as_str() != Some(kind) {
        return Err("client data: wrong ceremony".into());
    }
    let got = v["challenge"].as_str().ok_or("client data: no challenge")?;
    if unb64url(got).ok().as_deref() != Some(challenge) {
        return Err("client data: not the challenge serve issued".into());
    }
    if v["origin"].as_str() != Some(origin) {
        return Err("client data: another origin".into());
    }
    if v["crossOrigin"].as_bool() == Some(true) {
        return Err("client data: cross-origin".into());
    }
    Ok(())
}

fn flags_ok(f: u8) -> Result<(), String> {
    if f & UP == 0 {
        return Err("the authenticator saw no user".into());
    }
    if f & UV == 0 {
        return Err("the authenticator did not verify the user".into());
    }
    Ok(())
}

/// What a registration gives serve to keep.
#[derive(Debug, PartialEq, Eq)]
pub struct Registered {
    pub credential: Vec<u8>,
    pub key: Key,
    /// The COSE key as the authenticator sent it, for the file.
    pub cose: Vec<u8>,
    pub sign_count: u32,
}

/// A registration (`navigator.credentials.create`'s answer).
pub fn register(client_data_json: &[u8], attestation_object: &[u8], challenge: &[u8], origin: &str, rp_id: &str) -> Result<Registered, String> {
    if attestation_object.len() > MAX_INPUT {
        return Err("attestation: too long".into());
    }
    client_data(client_data_json, "webauthn.create", challenge, origin)?;
    let (att, used) = cbor(attestation_object)?;
    if used != attestation_object.len() {
        return Err("attestation: trailing bytes".into());
    }
    match &att {
        Cbor::Map(m) if m.len() == 3 => {}
        _ => return Err("attestation: not exactly fmt, attStmt and authData".into()),
    }
    if att.get("fmt") != Some(&Cbor::Text("none".into())) || att.get("attStmt") != Some(&Cbor::Map(vec![])) {
        return Err("attestation: only \"none\" is accepted".into());
    }
    let ad = att.get("authData").and_then(Cbor::bytes).ok_or("attestation: no authData")?;
    let ad = auth_data(ad)?;
    if ad.rp_id_hash != sha256(rp_id.as_bytes()) {
        return Err("attestation: made for another RP ID".into());
    }
    flags_ok(ad.flags)?;
    let (credential, cose) = ad.credential.ok_or("attestation: no credential")?;
    let key = cose_key(&cose)?;
    Ok(Registered { credential, key, cose, sign_count: ad.sign_count })
}

/// An assertion (`navigator.credentials.get`'s answer) against a stored key:
/// the authenticator's new sign counter.
pub fn assert(client_data_json: &[u8], authenticator_data: &[u8], sig: &[u8], key: &Key, stored_count: u32, challenge: &[u8], origin: &str, rp_id: &str) -> Result<u32, String> {
    if authenticator_data.len() > MAX_INPUT || sig.len() > 1024 {
        return Err("assertion: too long".into());
    }
    client_data(client_data_json, "webauthn.get", challenge, origin)?;
    let ad = auth_data(authenticator_data)?;
    if ad.credential.is_some() {
        return Err("assertion: carries a credential".into());
    }
    if ad.rp_id_hash != sha256(rp_id.as_bytes()) {
        return Err("assertion: made for another RP ID".into());
    }
    flags_ok(ad.flags)?;
    let mut msg = authenticator_data.to_vec();
    msg.extend_from_slice(&sha256(client_data_json));
    if !key.verify(&msg, sig) {
        return Err("assertion: the signature does not verify".into());
    }
    if (stored_count != 0 || ad.sign_count != 0) && ad.sign_count <= stored_count {
        return Err("assertion: the sign counter went back (a cloned authenticator?)".into());
    }
    Ok(ad.sign_count)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};

    pub const ORIGIN: &str = "https://host.tail0.ts.net";
    pub const RP: &str = "host.tail0.ts.net";

    // A tiny CBOR writer, for the fixtures only.
    fn head(major: u8, n: u64) -> Vec<u8> {
        let m = major << 5;
        match n {
            0..=23 => vec![m | n as u8],
            24..=0xff => vec![m | 24, n as u8],
            0x100..=0xffff => [vec![m | 25], (n as u16).to_be_bytes().to_vec()].concat(),
            _ => [vec![m | 26], (n as u32).to_be_bytes().to_vec()].concat(),
        }
    }
    pub fn int(i: i64) -> Vec<u8> {
        if i >= 0 { head(0, i as u64) } else { head(1, (-1 - i) as u64) }
    }
    pub fn bytes(b: &[u8]) -> Vec<u8> {
        [head(2, b.len() as u64), b.to_vec()].concat()
    }
    pub fn text(s: &str) -> Vec<u8> {
        [head(3, s.len() as u64), s.as_bytes().to_vec()].concat()
    }
    pub fn map(kv: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let mut out = head(5, kv.len() as u64);
        for (k, v) in kv {
            out.extend(k);
            out.extend(v);
        }
        out
    }

    /// A software authenticator: one key, and the bytes a browser would hand
    /// back for each ceremony.
    pub struct Authenticator {
        pub signer: EcdsaKeyPair,
        pub credential: Vec<u8>,
        pub count: u32,
    }

    impl Authenticator {
        pub fn p256() -> Authenticator {
            let rng = SystemRandom::new();
            let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
            let kp = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap();
            Authenticator { signer: kp, credential: vec![7; 20], count: 0 }
        }
        pub fn cose(&self) -> Vec<u8> {
            let pt = self.signer.public_key().as_ref();
            map(&[(int(1), int(2)), (int(3), int(-7)), (int(-1), int(1)), (int(-2), bytes(&pt[1..33])), (int(-3), bytes(&pt[33..65]))])
        }
        pub fn auth_data(&self, rp: &str, flags: u8, with_cred: bool) -> Vec<u8> {
            let mut ad = sha256(rp.as_bytes()).to_vec();
            ad.push(flags | if with_cred { AT } else { 0 });
            ad.extend(self.count.to_be_bytes());
            if with_cred {
                ad.extend([0u8; 16]);
                ad.extend((self.credential.len() as u16).to_be_bytes());
                ad.extend(&self.credential);
                ad.extend(self.cose());
            }
            ad
        }
        pub fn client_data(kind: &str, challenge: &[u8], origin: &str) -> Vec<u8> {
            serde_json::json!({"type": kind, "challenge": b64url(challenge), "origin": origin, "crossOrigin": false}).to_string().into_bytes()
        }
        /// `create()`'s answer: (clientDataJSON, attestationObject).
        pub fn create(&self, challenge: &[u8], origin: &str, rp: &str, flags: u8) -> (Vec<u8>, Vec<u8>) {
            let cd = Self::client_data("webauthn.create", challenge, origin);
            let att = map(&[(text("fmt"), text("none")), (text("attStmt"), map(&[])), (text("authData"), bytes(&self.auth_data(rp, flags, true)))]);
            (cd, att)
        }
        /// `get()`'s answer: (clientDataJSON, authenticatorData, signature).
        pub fn get(&mut self, challenge: &[u8], origin: &str, rp: &str, flags: u8, bump: bool) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
            if bump {
                self.count += 1;
            }
            let cd = Self::client_data("webauthn.get", challenge, origin);
            let ad = self.auth_data(rp, flags, false);
            let mut msg = ad.clone();
            msg.extend(sha256(&cd));
            let sig = self.signer.sign(&SystemRandom::new(), &msg).unwrap().as_ref().to_vec();
            (cd, ad, sig)
        }
    }

    const UPUV: u8 = UP | UV;

    #[test]
    fn a_passkey_registers_and_then_signs_in() {
        {
            let mut a = Authenticator::p256();
            let ch = [1u8; 32];
            let (cd, att) = a.create(&ch, ORIGIN, RP, UPUV);
            let reg = register(&cd, &att, &ch, ORIGIN, RP).unwrap();
            assert_eq!(reg.credential, a.credential);
            let ch2 = [2u8; 32];
            let (cd, ad, sig) = a.get(&ch2, ORIGIN, RP, UPUV, false);
            assert_eq!(assert(&cd, &ad, &sig, &reg.key, 0, &ch2, ORIGIN, RP), Ok(0), "a counter of 0 stays allowed while it is 0");
            let (cd, ad, sig) = a.get(&ch2, ORIGIN, RP, UPUV, true);
            assert_eq!(assert(&cd, &ad, &sig, &reg.key, 0, &ch2, ORIGIN, RP), Ok(1));
            assert!(assert(&cd, &ad, &sig, &reg.key, 1, &ch2, ORIGIN, RP).is_err(), "a counter that did not move forward");
        }
    }

    #[test]
    fn every_check_of_a_registration_refuses() {
        let a = Authenticator::p256();
        let ch = [1u8; 32];
        let ok = |cd: &[u8], att: &[u8]| register(cd, att, &ch, ORIGIN, RP);
        let (cd, att) = a.create(&ch, ORIGIN, RP, UPUV);
        assert!(ok(&cd, &att).is_ok());
        assert!(ok(&cd, &a.create(&ch, ORIGIN, "other.ts.net", UPUV).1).is_err(), "another RP ID");
        assert!(ok(&cd, &a.create(&ch, ORIGIN, RP, UP).1).is_err(), "no user verification");
        assert!(ok(&cd, &a.create(&ch, ORIGIN, RP, UV).1).is_err(), "no user presence");
        assert!(ok(&Authenticator::client_data("webauthn.create", &[9; 32], ORIGIN), &att).is_err(), "another challenge");
        assert!(ok(&Authenticator::client_data("webauthn.create", &ch, "https://evil.example"), &att).is_err(), "another origin");
        assert!(ok(&Authenticator::client_data("webauthn.get", &ch, ORIGIN), &att).is_err(), "the wrong ceremony");
        let cross = serde_json::json!({"type": "webauthn.create", "challenge": b64url(&ch), "origin": ORIGIN, "crossOrigin": true}).to_string();
        assert!(ok(cross.as_bytes(), &att).is_err(), "cross-origin");
        assert!(ok(&cd, &att[..att.len() - 5]).is_err(), "a truncated object");
    }

    #[test]
    fn every_check_of_an_assertion_refuses() {
        let mut a = Authenticator::p256();
        let ch = [1u8; 32];
        let (cd, att) = a.create(&ch, ORIGIN, RP, UPUV);
        let key = register(&cd, &att, &ch, ORIGIN, RP).unwrap().key;
        let (cd, ad, sig) = a.get(&ch, ORIGIN, RP, UPUV, true);
        assert!(assert(&cd, &ad, &sig, &key, 0, &ch, ORIGIN, RP).is_ok());
        assert!(assert(&cd, &ad, &sig, &key, 0, &[3; 32], ORIGIN, RP).is_err(), "a challenge serve did not issue");
        assert!(assert(&cd, &ad, &sig, &key, 0, &ch, "https://evil.example", RP).is_err(), "another origin");
        assert!(assert(&cd, &ad, &sig, &key, 0, &ch, ORIGIN, "other.ts.net").is_err(), "another RP ID");
        let mut bad = sig.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(assert(&cd, &ad, &bad, &key, 0, &ch, ORIGIN, RP).is_err(), "a signature that does not verify");
        let other = Authenticator::p256();
        let (ocd, oatt) = other.create(&ch, ORIGIN, RP, UPUV);
        let okey = register(&ocd, &oatt, &ch, ORIGIN, RP).unwrap().key;
        assert!(assert(&cd, &ad, &sig, &okey, 0, &ch, ORIGIN, RP).is_err(), "another passkey's key");
        let (cd, ad, sig) = a.get(&ch, ORIGIN, RP, UP, true);
        assert!(assert(&cd, &ad, &sig, &key, 0, &ch, ORIGIN, RP).is_err(), "no user verification");
    }

    #[test]
    fn anything_but_none_attestation_and_plain_authenticator_data_is_refused() {
        let a = Authenticator::p256();
        let ch = [1u8; 32];
        let (cd, _) = a.create(&ch, ORIGIN, RP, UPUV);
        let ad = a.auth_data(RP, UPUV, true);
        let att = |fmt: &str, stmt: Vec<u8>, ad: &[u8]| map(&[(text("fmt"), text(fmt)), (text("attStmt"), stmt), (text("authData"), bytes(ad))]);
        let reg = |att: &[u8]| register(&cd, att, &ch, ORIGIN, RP);
        assert!(reg(&att("none", map(&[]), &ad)).is_ok());
        assert!(reg(&att("packed", map(&[]), &ad)).is_err(), "packed attestation");
        assert!(reg(&att("none", map(&[(text("alg"), int(-7))]), &ad)).is_err(), "a statement with none");
        assert!(reg(&[att("none", map(&[]), &ad), vec![0]].concat()).is_err(), "a byte after the object");
        let four = map(&[(text("fmt"), text("none")), (text("attStmt"), map(&[])), (text("authData"), bytes(&ad)), (text("x"), int(1))]);
        assert!(reg(&four).is_err(), "a fourth key");
        assert!(reg(&att("none", map(&[]), &[ad.clone(), vec![0xa0]].concat())).is_err(), "bytes after the credential key");
        let mut ed = ad.clone();
        ed[32] |= ED;
        assert!(reg(&att("none", map(&[]), &ed)).is_err(), "extension data");
        let mut rfu = ad.clone();
        rfu[32] |= RFU2;
        assert!(reg(&att("none", map(&[]), &rfu)).is_err(), "a reserved flag");
        let mut synced = ad.clone();
        synced[32] |= 0x18;
        assert!(reg(&att("none", map(&[]), &synced)).is_ok(), "a synced passkey's BE and BS flags are allowed");
    }

    #[test]
    fn only_a_plain_p256_es256_key_is_kept() {
        let a = Authenticator::p256();
        let pt = a.signer.public_key().as_ref().to_vec();
        let (x, y) = (bytes(&pt[1..33]), bytes(&pt[33..65]));
        assert!(cose_key(&a.cose()).is_ok());
        assert!(cose_key(&map(&[(int(1), int(1)), (int(3), int(-8)), (int(-1), int(6)), (int(-2), x.clone())])).is_err(), "EdDSA");
        assert!(cose_key(&map(&[(int(1), int(3)), (int(3), int(-257))])).is_err(), "RSA");
        assert!(cose_key(&map(&[(int(1), int(2)), (int(3), int(-7)), (int(-1), int(2)), (int(-2), x.clone()), (int(-3), y.clone())])).is_err(), "P-384's crv");
        assert!(cose_key(&map(&[(int(1), int(2)), (int(3), int(-7)), (int(-1), int(1)), (int(-2), x.clone()), (int(-3), y.clone()), (int(-4), bytes(&[1]))])).is_err(), "a private key's label");
        let mut off = pt[33..65].to_vec();
        off[31] ^= 1;
        assert!(cose_key(&map(&[(int(1), int(2)), (int(3), int(-7)), (int(-1), int(1)), (int(-2), x), (int(-3), bytes(&off))])).is_err(), "a point off the curve");
    }

    /// A real ceremony from Chrome's virtual authenticator (the fixture says
    /// which build): registered and signed in with, then each part changed.
    #[test]
    fn a_chrome_virtual_authenticator_ceremony_verifies() {
        let v: serde_json::Value = serde_json::from_str(include_str!("fixtures/chrome-virtual-authenticator.json")).unwrap();
        let s = |p: &str| v.pointer(p).and_then(|x| x.as_str()).unwrap().to_string();
        let b = |p: &str| unb64url(&s(p)).unwrap();
        let (origin, rp) = (s("/origin"), s("/rp_id"));
        let reg = register(&b("/create/client_data_json"), &b("/create/attestation_object"), &b("/create_challenge"), &origin, &rp).unwrap();
        assert_eq!(reg.credential, b("/credential"));
        assert_eq!(reg.sign_count, 1);
        let (cd, ad, sig, ch) = (b("/get/client_data_json"), b("/get/authenticator_data"), b("/get/signature"), b("/get_challenge"));
        assert_eq!(assert(&cd, &ad, &sig, &reg.key, reg.sign_count, &ch, &origin, &rp), Ok(2));
        assert!(assert(&cd, &ad, &sig, &reg.key, 2, &ch, &origin, &rp).is_err(), "the same assertion again: the counter did not move");
        assert!(assert(&cd, &ad, &sig, &reg.key, 1, &b("/create_challenge"), &origin, &rp).is_err(), "another challenge");
        assert!(assert(&cd, &ad, &sig, &reg.key, 1, &ch, "http://localhost:1", &rp).is_err(), "another port is another origin");
        assert!(assert(&cd, &ad, &sig, &reg.key, 1, &ch, &origin, "localhost.").is_err(), "another RP ID");
        let mut flipped = ad.clone();
        flipped[36] ^= 1;
        assert!(assert(&cd, &flipped, &sig, &reg.key, 1, &ch, &origin, &rp).is_err(), "signed data changed");
        assert!(register(&b("/get/client_data_json"), &b("/create/attestation_object"), &b("/get_challenge"), &origin, &rp).is_err(), "a get's client data at registration");
    }

    #[test]
    fn cbor_refuses_what_it_does_not_read() {
        assert!(cbor(&[0x9f]).is_err(), "an indefinite array");
        assert!(cbor(&[0xc0, 0x00]).is_err(), "a tag");
        assert!(cbor(&[0xf9, 0, 0]).is_err(), "a float");
        assert!(cbor(&[0x5a, 0xff, 0xff, 0xff, 0xff]).is_err(), "a length past the end");
        let mut deep = vec![0x81; 20];
        deep.push(0);
        assert!(cbor(&deep).is_err(), "nested too deep");
        assert_eq!(cbor(&map(&[(int(-7), text("x"))])).unwrap().0.at(-7), Some(&Cbor::Text("x".into())));
        assert!(cose_key(&map(&[(int(1), int(3)), (int(3), int(-257))])).is_err(), "RSA is named and refused");
    }
}
