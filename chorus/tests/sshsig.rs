//! SSHSIG with `ssh-mldsa44-ed25519`, against `ssh-keygen -Y sign` (OpenSSH
//! 10.6p1) with throwaway keys, deleted after. Made with:
//!   ssh-keygen -t mldsa44-ed25519 -f seal -N ''   (and other)
//!   ssh-keygen -t ed25519 -f classic -N ''
//!   ssh-keygen -Y sign -n spectral-seal -f seal seal-msg.txt
//!   ssh-keygen -Y sign -n other-namespace -f seal seal-msg.txt
//!   ssh-keygen -Y sign -n spectral-seal -O hashalg=sha256 -f seal seal-msg.txt
//!   ssh-keygen -Y sign -n spectral-seal -f classic seal-msg.txt
//! Each `.sig` was checked with `ssh-keygen -Y verify` before check-in.
//!
//! The half-key vectors (2026-12-11, OpenSSH 10.6p1, mirror audit A1.1):
//!   ssh-keygen -t mldsa44-ed25519 -f halfkey -N ''
//!   ssh-keygen -Y sign -n spectral-seal -f halfkey seal-msg.txt
//! then `halfkey-ed25519`, a plain `ssh-ed25519` private key written from
//! the second 32 bytes of halfkey's private field (mldsaSeed || ed25519Seed)
//! and its public key the last 32 bytes of halfkey's,
//!   ssh-keygen -Y sign -n spectral-seal -f halfkey-ed25519 seal-msg.txt
//! `ssh-keygen -Y verify` accepted the composite signature under halfkey,
//! accepted the plain one under halfkey-ed25519 and refused it under
//! halfkey. Both private keys were deleted.
//!
//! The plain sha256 vector (2026-12-11, OpenSSH 10.6p1):
//!   ssh-keygen -t ed25519 -f plain -N ''
//!   ssh-keygen -Y sign -n spectral-seal -O hashalg=sha256 -f plain seal-msg.txt
//! checked with `ssh-keygen -Y verify`; the private key deleted.

use base64ct::{Base64, Encoding as _};
use chorus::sshsig::{
    verify, verify_signer, Ruler, SealKey, SignerKey, SshsigError, COMPOSITE_LABEL,
    COMPOSITE_PREFIX, KEY_TYPE, MLDSA44_PUBLIC_KEY, MLDSA44_SIGNATURE, PUBLIC_KEY, SIGNATURE,
};
use sha2::{Digest, Sha512};

use crate::common::flip;

const SEAL_PUB: &str = include_str!("../../docs/spec/seal-vectors/seal.pub");
const OTHER_PUB: &str = include_str!("../../docs/spec/seal-vectors/other.pub");
const CLASSIC_PUB: &str = include_str!("../../docs/spec/seal-vectors/classic.pub");
const MSG: &[u8] = include_bytes!("../../docs/spec/seal-vectors/seal-msg.txt");
const SIG: &str = include_str!("../../docs/spec/seal-vectors/seal-msg.spectral-seal.sig");
const SIG_OTHER_NS: &str =
    include_str!("../../docs/spec/seal-vectors/seal-msg.other-namespace.sig");
const SIG_SHA256: &str = include_str!("../../docs/spec/seal-vectors/seal-msg.sha256.sig");
const SIG_CLASSIC: &str = include_str!("../../docs/spec/seal-vectors/seal-msg.classic-ed25519.sig");
// The half-key vectors (A1.1): a composite key, and a plain ed25519 key
// whose seed is that composite's Ed25519 half.
const HALFKEY_PUB: &str = include_str!("../../docs/spec/seal-vectors/halfkey.pub");
const HALFKEY_ED25519_PUB: &str = include_str!("../../docs/spec/seal-vectors/halfkey-ed25519.pub");
const SIG_HALFKEY: &str = include_str!("../../docs/spec/seal-vectors/seal-msg.halfkey.sig");
const SIG_HALFKEY_ED25519: &str =
    include_str!("../../docs/spec/seal-vectors/seal-msg.halfkey-ed25519.sig");
const PLAIN_PUB: &str = include_str!("../../docs/spec/seal-vectors/plain.pub");
const SIG_PLAIN_SHA256: &str =
    include_str!("../../docs/spec/seal-vectors/seal-msg.plain-sha256.sig");

const NS: &str = "spectral-seal";

fn seal() -> SealKey {
    SealKey::from_openssh(SEAL_PUB).expect("ssh-keygen's .pub parses")
}

fn signer(line: &str) -> SignerKey {
    SignerKey::from_openssh(line).expect("ssh-keygen's .pub parses as a signer")
}

/// The base64 field of a `.pub` line, decoded.
fn pub_blob(line: &str) -> Vec<u8> {
    Base64::decode_vec(line.split(' ').nth(1).unwrap()).unwrap()
}

// ── The blob, read and rewritten independently of the library ──

const BEGIN: &str = "-----BEGIN SSH SIGNATURE-----\n";
const END: &str = "-----END SSH SIGNATURE-----\n";

fn dearmor(armored: &str) -> Vec<u8> {
    let body = armored
        .strip_prefix(BEGIN)
        .unwrap()
        .strip_suffix(END)
        .unwrap();
    Base64::decode_vec(&body.replace('\n', "")).unwrap()
}

/// As ssh-keygen armors: 70 columns.
fn armor(blob: &[u8]) -> String {
    let b64 = Base64::encode_string(blob);
    let mut out = String::from(BEGIN);
    for chunk in b64.as_bytes().chunks(70) {
        out.push_str(std::str::from_utf8(chunk).unwrap());
        out.push('\n');
    }
    out.push_str(END);
    out
}

fn string(bytes: &[u8]) -> Vec<u8> {
    let mut out = (bytes.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(bytes);
    out
}

fn read<'a>(bytes: &mut &'a [u8]) -> &'a [u8] {
    let len = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
    let (field, rest) = bytes[4..].split_at(len);
    *bytes = rest;
    field
}

/// The blob's fields: version, publickey, namespace, reserved, hash, signature.
struct Blob {
    version: u32,
    publickey: Vec<u8>,
    namespace: Vec<u8>,
    reserved: Vec<u8>,
    hash: Vec<u8>,
    signature: Vec<u8>,
}

impl Blob {
    fn parse(blob: &[u8]) -> Blob {
        assert_eq!(&blob[..6], b"SSHSIG");
        let version = u32::from_be_bytes(blob[6..10].try_into().unwrap());
        let mut rest = &blob[10..];
        let b = Blob {
            version,
            publickey: read(&mut rest).to_vec(),
            namespace: read(&mut rest).to_vec(),
            reserved: read(&mut rest).to_vec(),
            hash: read(&mut rest).to_vec(),
            signature: read(&mut rest).to_vec(),
        };
        assert!(rest.is_empty());
        b
    }
    fn encode(&self) -> Vec<u8> {
        let mut out = b"SSHSIG".to_vec();
        out.extend_from_slice(&self.version.to_be_bytes());
        for f in [
            &self.publickey,
            &self.namespace,
            &self.reserved,
            &self.hash,
            &self.signature,
        ] {
            out.extend_from_slice(&string(f));
        }
        out
    }
    fn armored(&self) -> String {
        armor(&self.encode())
    }
}

fn blob() -> Blob {
    Blob::parse(&dearmor(SIG))
}

/// The composite signature bytes, mldsaSig || ed25519Sig.
fn composite(signature_field: &[u8]) -> Vec<u8> {
    let mut rest = signature_field;
    assert_eq!(read(&mut rest), KEY_TYPE.as_bytes());
    let sig = read(&mut rest).to_vec();
    assert!(rest.is_empty());
    sig
}

fn with_composite(sig: &[u8]) -> Vec<u8> {
    let mut out = string(KEY_TYPE.as_bytes());
    out.extend_from_slice(&string(sig));
    out
}

/// PROTOCOL.sshsig §3 and ssh-mldsa-eddsa.c's construct_m_prime, from
/// their text.
fn m_prime(namespace: &str, hash: &str, message: &[u8]) -> Vec<u8> {
    let h: Vec<u8> = match hash {
        "sha512" => Sha512::digest(message).to_vec(),
        "sha256" => sha2::Sha256::digest(message).to_vec(),
        _ => unreachable!(),
    };
    let mut data = b"SSHSIG".to_vec();
    data.extend_from_slice(&string(namespace.as_bytes()));
    data.extend_from_slice(&string(b""));
    data.extend_from_slice(&string(hash.as_bytes()));
    data.extend_from_slice(&string(&h));
    let mut m = b"CompositeAlgorithmSignatures2025".to_vec();
    m.extend_from_slice(b"COMPSIG-MLDSA44-Ed25519-SHA512");
    m.push(0);
    m.extend_from_slice(&Sha512::digest(&data));
    m
}

// ── The format, pinned against the tool's own output ──

#[test]
fn the_composite_encoding_is_what_ssh_keygen_wrote() {
    assert_eq!(COMPOSITE_PREFIX, b"CompositeAlgorithmSignatures2025");
    assert_eq!(COMPOSITE_LABEL, b"COMPSIG-MLDSA44-Ed25519-SHA512");
    assert_eq!((PUBLIC_KEY, SIGNATURE), (1344, 2484));

    let b = blob();
    assert_eq!(b.version, 1);
    assert_eq!(b.namespace, NS.as_bytes());
    assert_eq!(b.reserved, b"");
    assert_eq!(b.hash, b"sha512");
    assert_eq!(b.publickey, seal().blob());
    let mut pk = b.publickey.as_slice();
    assert_eq!(read(&mut pk), KEY_TYPE.as_bytes());
    let pk = read(&mut pk).to_vec();
    assert_eq!(pk.len(), PUBLIC_KEY);
    let sig = composite(&b.signature);
    assert_eq!(sig.len(), SIGNATURE);

    // Each half, verified directly against M' as the source builds it:
    // ML-DSA-44 first with the label as FIPS 204 context, Ed25519 last.
    let m = m_prime(NS, "sha512", MSG);
    let ml = ml_dsa::VerifyingKey::<ml_dsa::MlDsa44>::decode(
        &ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa44>::try_from(&pk[..MLDSA44_PUBLIC_KEY])
            .unwrap(),
    );
    let ml_sig = ml_dsa::Signature::<ml_dsa::MlDsa44>::try_from(&sig[..MLDSA44_SIGNATURE]).unwrap();
    assert!(ml.verify_with_context(&m, COMPOSITE_LABEL, &ml_sig));
    assert!(!ml.verify_with_context(&m, &[], &ml_sig));
    let ed = ed25519_dalek::VerifyingKey::from_bytes(pk[MLDSA44_PUBLIC_KEY..].try_into().unwrap())
        .unwrap();
    let ed_sig = ed25519_dalek::Signature::from_bytes(sig[MLDSA44_SIGNATURE..].try_into().unwrap());
    assert!(ed.verify_strict(&m, &ed_sig).is_ok());
}

// ── The real vectors ──

#[test]
fn a_seal_made_by_ssh_keygen_verifies() {
    assert_eq!(verify(SIG, NS, MSG, &seal()), Ok(()));
}

#[test]
fn a_seal_with_sha256_verifies() {
    assert_eq!(Blob::parse(&dearmor(SIG_SHA256)).hash, b"sha256");
    assert_eq!(verify(SIG_SHA256, NS, MSG, &seal()), Ok(()));
}

#[test]
fn another_namespace_rejects() {
    assert_eq!(
        verify(SIG, "other-namespace", MSG, &seal()),
        Err(SshsigError::Namespace)
    );
    assert_eq!(
        verify(SIG_OTHER_NS, NS, MSG, &seal()),
        Err(SshsigError::Namespace)
    );
    assert_eq!(
        verify(SIG_OTHER_NS, "other-namespace", MSG, &seal()),
        Ok(())
    );
    assert_eq!(verify(SIG, "", MSG, &seal()), Err(SshsigError::Namespace));
    // The namespace is signed: relabelling the blob does not move it.
    let mut b = Blob::parse(&dearmor(SIG_OTHER_NS));
    b.namespace = NS.as_bytes().to_vec();
    assert_eq!(
        verify(&b.armored(), NS, MSG, &seal()),
        Err(SshsigError::Signature {
            ed25519: false,
            mldsa44: false
        })
    );
}

#[test]
fn another_message_rejects() {
    for message in [&flip(MSG, 0)[..], &MSG[..MSG.len() - 1], b""] {
        assert_eq!(
            verify(SIG, NS, message, &seal()),
            Err(SshsigError::Signature {
                ed25519: false,
                mldsa44: false
            })
        );
    }
}

#[test]
fn another_allowed_key_rejects() {
    let other = SealKey::from_openssh(OTHER_PUB).expect("parses");
    assert_eq!(verify(SIG, NS, MSG, &other), Err(SshsigError::Key));
    // Swapping the blob's key for the allowed one does not verify either.
    let mut b = blob();
    b.publickey = other.blob().to_vec();
    assert_eq!(
        verify(&b.armored(), NS, MSG, &other),
        Err(SshsigError::Signature {
            ed25519: false,
            mldsa44: false
        })
    );
}

// ── The AND rule ──

#[test]
fn corrupting_the_ed25519_half_only_rejects() {
    let sig = composite(&blob().signature);
    for at in [MLDSA44_SIGNATURE, MLDSA44_SIGNATURE + 31, SIGNATURE - 40] {
        let mut b = blob();
        b.signature = with_composite(&flip(&sig, at));
        assert_eq!(
            verify(&b.armored(), NS, MSG, &seal()),
            Err(SshsigError::Signature {
                ed25519: false,
                mldsa44: true
            }),
            "bit flipped at {at}"
        );
    }
}

#[test]
fn corrupting_the_mldsa44_half_only_rejects() {
    let sig = composite(&blob().signature);
    for at in [0, 1000, MLDSA44_SIGNATURE - 100] {
        let mut b = blob();
        b.signature = with_composite(&flip(&sig, at));
        assert_eq!(
            verify(&b.armored(), NS, MSG, &seal()),
            Err(SshsigError::Signature {
                ed25519: true,
                mldsa44: false
            }),
            "bit flipped at {at}"
        );
    }
}

#[test]
fn swapping_in_the_ed25519_half_of_another_signature_rejects() {
    // The sha256 seal's Ed25519 half is valid over another M'.
    let sig = composite(&blob().signature);
    let other = composite(&Blob::parse(&dearmor(SIG_SHA256)).signature);
    let mut mixed = sig[..MLDSA44_SIGNATURE].to_vec();
    mixed.extend_from_slice(&other[MLDSA44_SIGNATURE..]);
    let mut b = blob();
    b.signature = with_composite(&mixed);
    assert_eq!(
        verify(&b.armored(), NS, MSG, &seal()),
        Err(SshsigError::Signature {
            ed25519: false,
            mldsa44: true
        })
    );
}

// ── Key types ──

#[test]
fn a_classic_ed25519_sshsig_is_refused() {
    assert_eq!(
        SealKey::from_openssh(CLASSIC_PUB).err(),
        Some(SshsigError::KeyType)
    );
    assert_eq!(
        verify(SIG_CLASSIC, NS, MSG, &seal()),
        Err(SshsigError::KeyType)
    );
}

#[test]
fn the_seal_key_parses_as_ssh_keygen_writes_it() {
    let key = seal();
    let fields: Vec<&str> = SEAL_PUB.trim_end().splitn(3, ' ').collect();
    assert_eq!(fields[0], KEY_TYPE);
    assert_eq!(key.blob(), Base64::decode_vec(fields[1]).unwrap());
    // Without a comment, and as an allowed_signers key field.
    let bare = format!("{} {}", fields[0], fields[1]);
    assert_eq!(SealKey::from_openssh(&bare).unwrap().blob(), key.blob());
    // The text type and the blob's type must agree.
    let lie = format!("ssh-ed25519 {}", fields[1]);
    assert_eq!(
        SealKey::from_openssh(&lie).err(),
        Some(SshsigError::KeyType)
    );
    // A truncated or extended blob, bad base64, nothing.
    let raw = Base64::decode_vec(fields[1]).unwrap();
    let short = format!(
        "{KEY_TYPE} {}",
        Base64::encode_string(&raw[..raw.len() - 1])
    );
    let mut longer = raw.clone();
    longer.push(0);
    let long = format!("{KEY_TYPE} {}", Base64::encode_string(&longer));
    let mut wrong_len = raw.clone();
    wrong_len[4 + KEY_TYPE.len() + 3] -= 1; // the key string claims 1343
    let wrong_len = format!(
        "{KEY_TYPE} {}",
        Base64::encode_string(&wrong_len[..raw.len() - 1])
    );
    for bad in [
        short,
        long,
        wrong_len,
        format!("{KEY_TYPE} !{}", &fields[1][1..]),
        KEY_TYPE.to_string(),
        String::new(),
    ] {
        assert_eq!(
            SealKey::from_openssh(&bad).err(),
            Some(SshsigError::Format),
            "{bad:.60}"
        );
    }
}

// ── A signer: composite or plain (mirror audit A1.1) ──

/// A1.1 red 1. Kills: `verify_signer` refusing every plain signature.
#[test]
fn a_plain_ed25519_sshsig_verifies_as_the_ed25519_ruler() {
    let classic = signer(CLASSIC_PUB);
    assert!(matches!(classic, SignerKey::Ed25519(_)));
    assert_eq!(classic.blob(), pub_blob(CLASSIC_PUB));
    assert_eq!(Blob::parse(&dearmor(SIG_CLASSIC)).publickey, classic.blob());
    assert_eq!(
        verify_signer(SIG_CLASSIC, NS, MSG, &classic),
        Ok(Ruler::Ed25519)
    );
    // Twin: the same signature over another message is refused.
    assert_eq!(
        verify_signer(SIG_CLASSIC, NS, &flip(MSG, 0), &classic),
        Err(SshsigError::Signature {
            ed25519: false,
            mldsa44: false
        })
    );
}

/// A1.1 red 2, a guard that held on arrival (A3: no faked red). A seal
/// stays composite: `SealKey` refuses a plain key, `verify` a plain
/// signature, while the same key and signature read as a plain signer.
/// Kills: `verify` without its embedded-key parse (`SealKey::from_blob`),
/// which reads the plain signature as `Key`.
#[test]
fn a_seal_stays_composite_while_a_signer_may_be_plain() {
    assert_eq!(
        SealKey::from_openssh(CLASSIC_PUB).err(),
        Some(SshsigError::KeyType)
    );
    assert_eq!(
        verify(SIG_CLASSIC, NS, MSG, &seal()),
        Err(SshsigError::KeyType)
    );
    // Twin: the same key and signature, read as a signer, verify plain;
    // the seal, read as a signer, still verifies composite.
    assert_eq!(
        verify_signer(SIG_CLASSIC, NS, MSG, &signer(CLASSIC_PUB)),
        Ok(Ruler::Ed25519)
    );
    let composite = signer(SEAL_PUB);
    assert!(matches!(&composite, SignerKey::Composite(k) if k.blob() == seal().blob()));
    assert_eq!(verify(SIG, NS, MSG, &seal()), Ok(()));
    assert_eq!(
        verify_signer(SIG, NS, MSG, &composite),
        Ok(Ruler::Composite)
    );
}

/// A1.1 red 3, the half-key downgrade. A plain signature made by the
/// Ed25519 half of a composite key, checked against that composite key, is
/// refused as `Key`: the embedded key must be the allowed key's blob, byte
/// for byte. Kills: `verify_signer` choosing the ruler from the embedded
/// key's type, checking a plain signature against a composite key's
/// Ed25519 half.
#[test]
fn the_half_key_downgrade_is_refused() {
    let composite = signer(HALFKEY_PUB);
    let half = signer(HALFKEY_ED25519_PUB);
    // The vector is what it claims: the plain key is the composite's half,
    // and the plain signature is valid under it.
    let SignerKey::Composite(seal) = &composite else {
        panic!("halfkey.pub is composite")
    };
    let SignerKey::Ed25519(half_key) = &half else {
        panic!("halfkey-ed25519.pub is plain")
    };
    assert_eq!(&seal.blob()[seal.blob().len() - 32..], half_key.as_bytes());
    assert_eq!(
        Blob::parse(&dearmor(SIG_HALFKEY_ED25519)).publickey,
        half.blob()
    );
    assert_eq!(
        verify_signer(SIG_HALFKEY_ED25519, NS, MSG, &half),
        Ok(Ruler::Ed25519)
    );

    assert_eq!(
        verify_signer(SIG_HALFKEY_ED25519, NS, MSG, &composite),
        Err(SshsigError::Key)
    );
    // Twin: the full composite signature verifies, composite.
    assert_eq!(
        verify_signer(SIG_HALFKEY, NS, MSG, &composite),
        Ok(Ruler::Composite)
    );
}

/// The signature field's (type, bytes).
fn signature_field(field: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut rest = field;
    let t = read(&mut rest).to_vec();
    let s = read(&mut rest).to_vec();
    assert!(rest.is_empty());
    (t, s)
}

fn typed(key_type: &str, sig: &[u8]) -> Vec<u8> {
    let mut out = string(key_type.as_bytes());
    out.extend_from_slice(&string(sig));
    out
}

/// A1.1 red 4, a type mismatch. With the embedded key the allowed one, a
/// composite-typed signature field under an `Ed25519` key, and a plain-typed
/// one under a `Composite` key, are refused as `KeyType`. Kills: the plain
/// path not reading the signature field's type, which verifies a valid
/// Ed25519 signature relabelled `ssh-mldsa44-ed25519`.
#[test]
fn a_signature_type_other_than_the_key_type_is_refused() {
    let classic = signer(CLASSIC_PUB);
    let composite = signer(SEAL_PUB);
    let (plain_type, plain_sig) = signature_field(&Blob::parse(&dearmor(SIG_CLASSIC)).signature);
    assert_eq!(plain_type, b"ssh-ed25519");
    let (_, composite_sig) = signature_field(&blob().signature);

    // Under the plain key: the plain signature relabelled composite, and a
    // whole composite signature field.
    for field in [typed(KEY_TYPE, &plain_sig), typed(KEY_TYPE, &composite_sig)] {
        let mut b = Blob::parse(&dearmor(SIG_CLASSIC));
        b.signature = field;
        assert_eq!(
            verify_signer(&b.armored(), NS, MSG, &classic),
            Err(SshsigError::KeyType)
        );
    }
    // Under the composite key: a plain signature field, and the composite
    // signature relabelled plain.
    for field in [
        Blob::parse(&dearmor(SIG_CLASSIC)).signature,
        typed("ssh-ed25519", &composite_sig),
    ] {
        let mut b = blob();
        b.signature = field;
        assert_eq!(
            verify_signer(&b.armored(), NS, MSG, &composite),
            Err(SshsigError::KeyType)
        );
    }
    // A whole signature by the other type of key is another key.
    assert_eq!(verify_signer(SIG, NS, MSG, &classic), Err(SshsigError::Key));
    assert_eq!(
        verify_signer(SIG_CLASSIC, NS, MSG, &composite),
        Err(SshsigError::Key)
    );
    // Twin: each field, back under its own type, verifies.
    let mut b = Blob::parse(&dearmor(SIG_CLASSIC));
    b.signature = typed("ssh-ed25519", &plain_sig);
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Ok(Ruler::Ed25519)
    );
    let mut b = blob();
    b.signature = typed(KEY_TYPE, &composite_sig);
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &composite),
        Ok(Ruler::Composite)
    );
}

/// A1.1 red 5: the plain path refuses a wrong namespace, a wrong key, an
/// unknown hash algorithm and a flipped signature byte. Kills: the plain
/// path not comparing the blob's namespace with the expected one (a wrong
/// namespace reads as `Signature`, and an empty one is not refused before
/// the signature).
#[test]
fn the_plain_path_refuses_what_the_composite_path_refuses() {
    let classic = signer(CLASSIC_PUB);
    let plain = || Blob::parse(&dearmor(SIG_CLASSIC));
    let bad_signature = Err(SshsigError::Signature {
        ed25519: false,
        mldsa44: false,
    });

    // A wrong namespace, expected or in the blob; an empty one.
    assert_eq!(
        verify_signer(SIG_CLASSIC, "other-namespace", MSG, &classic),
        Err(SshsigError::Namespace)
    );
    assert_eq!(
        verify_signer(SIG_CLASSIC, "", MSG, &classic),
        Err(SshsigError::Namespace)
    );
    let mut b = plain();
    b.namespace = b"other-namespace".to_vec();
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Err(SshsigError::Namespace)
    );
    // The namespace is signed: relabelling the blob and the expectation
    // together does not move it.
    assert_eq!(
        verify_signer(&b.armored(), "other-namespace", MSG, &classic),
        bad_signature
    );

    // A wrong key: another plain key, and the blob's key swapped for it.
    let half = signer(HALFKEY_ED25519_PUB);
    assert_eq!(
        verify_signer(SIG_CLASSIC, NS, MSG, &half),
        Err(SshsigError::Key)
    );
    let mut b = plain();
    b.publickey = half.blob();
    assert_eq!(verify_signer(&b.armored(), NS, MSG, &half), bad_signature);

    // An unknown hash algorithm.
    for hash in [&b"sha384"[..], b"SHA512", b"sha1", b""] {
        let mut b = plain();
        b.hash = hash.to_vec();
        assert_eq!(
            verify_signer(&b.armored(), NS, MSG, &classic),
            Err(SshsigError::HashAlgorithm),
            "{hash:?}"
        );
    }

    // A flipped signature byte, in R and in S; a short or long signature.
    let (_, sig) = signature_field(&plain().signature);
    for at in [0, 31, 32, 63] {
        let mut b = plain();
        b.signature = typed("ssh-ed25519", &flip(&sig, at));
        assert_eq!(
            verify_signer(&b.armored(), NS, MSG, &classic),
            bad_signature,
            "bit flipped at {at}"
        );
    }
    let mut longer = sig.clone();
    longer.push(0);
    for bytes in [&sig[..63], &longer[..]] {
        let mut b = plain();
        b.signature = typed("ssh-ed25519", bytes);
        assert_eq!(
            verify_signer(&b.armored(), NS, MSG, &classic),
            Err(SshsigError::Format)
        );
    }

    // Twin: the untouched signature verifies, and a reserved value is
    // ignored as OpenSSH does.
    assert_eq!(
        verify_signer(SIG_CLASSIC, NS, MSG, &classic),
        Ok(Ruler::Ed25519)
    );
    let mut b = plain();
    b.reserved = b"tag".to_vec();
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Ok(Ruler::Ed25519)
    );
}

/// ℓ, the order of Ed25519's prime subgroup (RFC 8032 §5.1), little-endian.
const ELL: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];

/// a + b, little-endian, 32 bytes (no carry out: s < ℓ < 2^253).
fn add_le(a: &[u8], b: &[u8; 32]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut carry = 0u16;
    for i in 0..32 {
        let v = a[i] as u16 + b[i] as u16 + carry;
        out[i] = v as u8;
        carry = v >> 8;
    }
    assert_eq!(carry, 0);
    out
}

/// A plain SSHSIG with `-O hashalg=sha256` verifies; the same blob labelled
/// sha512 does not. Kills: the plain path's sha256 arm refused
/// (`HashAlgorithm`) or hashed as sha512.
#[test]
fn a_plain_sshsig_with_sha256_verifies() {
    let plain = signer(PLAIN_PUB);
    assert_eq!(Blob::parse(&dearmor(SIG_PLAIN_SHA256)).hash, b"sha256");
    assert_eq!(
        verify_signer(SIG_PLAIN_SHA256, NS, MSG, &plain),
        Ok(Ruler::Ed25519)
    );
    // Twin: relabelled sha512, the digest is another, and the signature
    // doesn't verify.
    let mut b = Blob::parse(&dearmor(SIG_PLAIN_SHA256));
    b.hash = b"sha512".to_vec();
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &plain),
        Err(SshsigError::Signature {
            ed25519: false,
            mldsa44: false
        })
    );
}

/// A1.1 red 6, a guard that held on arrival (A3: no faked red;
/// `verify_strict` refuses it, as does ed25519-dalek's `Signature`
/// reading). A plain signature with S replaced by S + ℓ, the same scalar
/// mod ℓ but not canonical (RFC 8032 §5.1.7 requires S < ℓ), is refused.
/// Kills: the plain path reducing S mod ℓ before `verify_strict`.
#[test]
fn a_non_canonical_s_is_refused() {
    let classic = signer(CLASSIC_PUB);
    let (_, sig) = signature_field(&Blob::parse(&dearmor(SIG_CLASSIC)).signature);
    let mut malleable = sig[..32].to_vec();
    malleable.extend_from_slice(&add_le(&sig[32..], &ELL));
    assert_ne!(malleable, sig);
    let mut b = Blob::parse(&dearmor(SIG_CLASSIC));
    b.signature = typed("ssh-ed25519", &malleable);
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Err(SshsigError::Signature {
            ed25519: false,
            mldsa44: false
        })
    );
    // Twin: the canonical S, through the same rewrite, verifies.
    b.signature = typed("ssh-ed25519", &sig);
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Ok(Ruler::Ed25519)
    );
}

#[test]
fn a_signer_key_parses_either_type_as_ssh_keygen_writes_it() {
    for line in [CLASSIC_PUB, HALFKEY_ED25519_PUB, SEAL_PUB, HALFKEY_PUB] {
        let key = signer(line);
        assert_eq!(key.blob(), pub_blob(line));
        let fields: Vec<&str> = line.trim_end().splitn(3, ' ').collect();
        let bare = format!("{} {}", fields[0], fields[1]);
        assert_eq!(signer(&bare).blob(), key.blob());
    }
    // The text type and the blob's must agree, either way round.
    let classic = pub_blob(CLASSIC_PUB);
    let b64 = |b: &[u8]| Base64::encode_string(b);
    let lie = format!("{KEY_TYPE} {}", b64(&classic));
    let other_lie = format!("ssh-ed25519 {}", b64(&pub_blob(SEAL_PUB)));
    let unknown = format!("ssh-rsa {}", b64(&classic));
    for bad in [lie, other_lie, unknown] {
        assert_eq!(
            SignerKey::from_openssh(&bad).err(),
            Some(SshsigError::KeyType),
            "{bad:.40}"
        );
    }
    // An unknown blob type, read as such.
    let rsa = typed("ssh-rsa", &[1, 2, 3]);
    assert_eq!(
        SignerKey::from_openssh(&format!("ssh-ed25519 {}", b64(&rsa))).err(),
        Some(SshsigError::KeyType)
    );
    // A short, long or trailing-byte key, a point not on the curve, bad
    // base64, nothing.
    let pk = &classic[classic.len() - 32..];
    let mut trailing = classic.clone();
    trailing.push(0);
    let mut not_a_point = [0u8; 32];
    not_a_point[0] = 2; // y = 2: (y² − 1)/(d·y² + 1) is not a square
    for blob in [
        typed("ssh-ed25519", &pk[..31]),
        typed("ssh-ed25519", &[pk, &[0]].concat()),
        trailing,
        typed("ssh-ed25519", &not_a_point),
        classic[..10].to_vec(),
    ] {
        assert_eq!(
            SignerKey::from_openssh(&format!("ssh-ed25519 {}", b64(&blob))).err(),
            Some(SshsigError::Format)
        );
    }
    let fields: Vec<&str> = CLASSIC_PUB.splitn(3, ' ').collect();
    for bad in [
        format!("ssh-ed25519 !{}", &fields[1][1..]),
        "ssh-ed25519".to_string(),
        String::new(),
    ] {
        assert_eq!(
            SignerKey::from_openssh(&bad).err(),
            Some(SshsigError::Format),
            "{bad:.40}"
        );
    }
}

#[test]
fn a_malformed_blob_under_a_plain_key_rejects() {
    let classic = signer(CLASSIC_PUB);
    let mut b = Blob::parse(&dearmor(SIG_CLASSIC));
    b.version = 2;
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Err(SshsigError::Version)
    );
    let mut bytes = Blob::parse(&dearmor(SIG_CLASSIC)).encode();
    bytes[0] = b's';
    assert_eq!(
        verify_signer(&armor(&bytes), NS, MSG, &classic),
        Err(SshsigError::Format)
    );
    let bytes = Blob::parse(&dearmor(SIG_CLASSIC)).encode();
    for cut in [3, 8, 20, bytes.len() - 1] {
        assert_eq!(
            verify_signer(&armor(&bytes[..cut]), NS, MSG, &classic),
            Err(SshsigError::Format),
            "cut at {cut}"
        );
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(
        verify_signer(&armor(&longer), NS, MSG, &classic),
        Err(SshsigError::Format)
    );
    let mut b = Blob::parse(&dearmor(SIG_CLASSIC));
    b.signature.push(0);
    assert_eq!(
        verify_signer(&b.armored(), NS, MSG, &classic),
        Err(SshsigError::Format)
    );
    assert_eq!(
        verify_signer("", NS, MSG, &classic),
        Err(SshsigError::Armor)
    );
    // Twin: the same bytes, re-armored, verify.
    assert_eq!(
        verify_signer(&armor(&bytes), NS, MSG, &classic),
        Ok(Ruler::Ed25519)
    );
}

// ── The blob's other fields ──

#[test]
fn a_malformed_blob_rejects() {
    let check = |b: &Blob, want: SshsigError, what: &str| {
        assert_eq!(verify(&b.armored(), NS, MSG, &seal()), Err(want), "{what}");
    };
    let mut b = blob();
    b.version = 2;
    check(&b, SshsigError::Version, "version 2");
    b.version = 0;
    check(&b, SshsigError::Version, "version 0");

    for hash in [&b"sha384"[..], b"SHA512", b""] {
        let mut b = blob();
        b.hash = hash.to_vec();
        check(&b, SshsigError::HashAlgorithm, "hash");
    }

    let mut b = blob();
    b.signature = {
        let mut s = string(b"ssh-ed25519");
        s.extend_from_slice(&string(&composite(&blob().signature)));
        s
    };
    check(&b, SshsigError::KeyType, "signature type");

    let mut b = blob();
    let sig = composite(&b.signature);
    b.signature = with_composite(&sig[..SIGNATURE - 1]);
    check(&b, SshsigError::Format, "short signature");
    let mut b = blob();
    b.signature.push(0);
    check(&b, SshsigError::Format, "trailing byte in the signature");

    let mut b = blob();
    b.publickey.push(0);
    check(&b, SshsigError::Format, "trailing byte in the key");

    // Trailing bytes after the blob, a bad preamble, a truncated blob.
    let mut bytes = blob().encode();
    bytes.push(0);
    assert_eq!(
        verify(&armor(&bytes), NS, MSG, &seal()),
        Err(SshsigError::Format)
    );
    let mut bytes = blob().encode();
    bytes[0] = b's';
    assert_eq!(
        verify(&armor(&bytes), NS, MSG, &seal()),
        Err(SshsigError::Format)
    );
    let bytes = blob().encode();
    for cut in [3, 8, 20, bytes.len() - 1] {
        assert_eq!(
            verify(&armor(&bytes[..cut]), NS, MSG, &seal()),
            Err(SshsigError::Format),
            "cut at {cut}"
        );
    }
}

#[test]
fn a_reserved_value_is_ignored_as_openssh_does() {
    // PROTOCOL.sshsig: "Implementations should ignore the reserved field
    // if it is not empty"; sshsig.c signs and verifies with it empty.
    let mut b = blob();
    b.reserved = b"tag".to_vec();
    assert_eq!(verify(&b.armored(), NS, MSG, &seal()), Ok(()));
}

#[test]
fn the_armor_is_required() {
    let body = SIG.strip_prefix(BEGIN).unwrap();
    let no_newline = SIG.strip_suffix('\n').unwrap();
    assert_eq!(verify(no_newline, NS, MSG, &seal()), Ok(()));
    for bad in [
        body.to_string(),
        SIG.replace("END SSH SIGNATURE", "END SSH SIGNATUR"),
        SIG.replace("SSH SIGNATURE", "PGP SIGNATURE"),
        SIG.replacen("U1NI", "U1N!", 1),
        String::new(),
    ] {
        assert_eq!(
            verify(&bad, NS, MSG, &seal()),
            Err(SshsigError::Armor),
            "{bad:.40}"
        );
    }
}
