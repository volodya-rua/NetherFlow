// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// With your people, the small tools: what the page does with btoa, CompressionStream and WebCrypto, done here with
// flate2 and ring so that what one makes the other opens — base64 for links, deflate-raw, SHA-256, AES-GCM (the 12
// bytes it was sealed with first, then the sealed bytes and their tag), PBKDF2.
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use ring::rand::{SecureRandom, SystemRandom};
use ring::{aead, digest, pbkdf2};
use std::io::{Read, Write};

/// Bytes nobody can guess (keys, a link's id, a room's code).
pub fn random(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    SystemRandom::new().fill(&mut b).expect("the system's random numbers");
    b
}

/// `n` characters of `abc`, picked as the page picks them (a random byte each, modulo the alphabet's length).
pub fn code(abc: &str, n: usize) -> String {
    let abc = abc.as_bytes();
    random(n).iter().map(|b| abc[*b as usize % abc.len()] as char).collect()
}

fn b64_with(b: &[u8], abc: &[u8; 64], pad: bool) -> String {
    let mut s = String::with_capacity(b.len() * 4 / 3 + 3);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(abc[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else if pad {
                s.push('=');
            }
        }
    }
    s
}

/// The page's b64url: base64 with - and _, no padding.
pub fn b64url(b: &[u8]) -> String {
    b64_with(b, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_", false)
}

/// Plain base64, padded (btoa).
pub fn b64(b: &[u8]) -> String {
    b64_with(b, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", true)
}

/// base64 back to bytes, either alphabet, padded or not (atob after the page's swaps). None: not base64.
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=').as_bytes();
    if s.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut n, mut bits) = (0u32, 0);
    for &c in s {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        n = n << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn sha256(b: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA256, b).as_ref().to_vec()
}

pub fn sha256hex(b: &[u8]) -> String {
    hex(&sha256(b))
}

/// (only for a WebSocket's opening handshake, which is defined with it)
pub fn sha1(b: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, b).as_ref().to_vec()
}

/// deflate-raw, as the page's CompressionStream('deflate-raw').
pub fn deflate(b: &[u8]) -> Vec<u8> {
    let mut e = DeflateEncoder::new(Vec::new(), Compression::best());
    let _ = e.write_all(b);
    e.finish().unwrap_or_default()
}

/// deflate-raw unpacked, to `cap` bytes at most (anyone can make a link: None when it's broken, or would be bigger).
pub fn inflate(b: &[u8], cap: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    DeflateDecoder::new(b).take(cap as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() <= cap).then_some(out)
}

fn gcm(key: &[u8]) -> Option<aead::LessSafeKey> {
    let alg = if key.len() == 16 { &aead::AES_128_GCM } else { &aead::AES_256_GCM };
    Some(aead::LessSafeKey::new(aead::UnboundKey::new(alg, key).ok()?))
}

/// AES-GCM with a key of 16 or 32 bytes and these 12 bytes: `iv || sealed || tag`, as the page sends it.
pub fn seal_with(key: &[u8], iv: &[u8; 12], plain: &[u8]) -> Vec<u8> {
    let mut buf = plain.to_vec();
    let k = gcm(key).expect("a key of 16 or 32 bytes");
    k.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(*iv), aead::Aad::empty(), &mut buf).expect("sealing");
    [&iv[..], &buf].concat()
}

/// … with 12 new random bytes.
pub fn seal(key: &[u8], plain: &[u8]) -> Vec<u8> {
    seal_with(key, random(12)[..].try_into().unwrap(), plain)
}

/// What was sealed: None when the key isn't its key, or a byte of it was changed.
pub fn open(key: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 12 + 16 {
        return None;
    }
    let mut buf = sealed[12..].to_vec();
    let n = gcm(key)?.open_in_place(aead::Nonce::assume_unique_for_key(sealed[..12].try_into().ok()?), aead::Aad::empty(), &mut buf).ok()?.len();
    buf.truncate(n);
    Some(buf)
}

/// PBKDF2 with HMAC-SHA-256 (the page's deriveKey / deriveBits): `len` bytes from a code and a salt.
pub fn stretch(code: &str, salt: &str, rounds: u32, len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, std::num::NonZeroU32::new(rounds).unwrap(), salt.as_bytes(), code.as_bytes(), &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_round_trips() {
        for n in 0..40usize {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
            assert_eq!(unb64(&b64url(&b)).unwrap(), b);
            assert_eq!(unb64(&b64(&b)).unwrap(), b);
        }
        assert_eq!(b64url(&[0xfb, 0xff, 0xfe]), "-__-");
        assert_eq!(b64(b"ab"), "YWI=");
        assert!(unb64("a").is_none() && unb64("a b c").is_none());
        let words = "With your people ".repeat(200);
        let z = deflate(words.as_bytes());
        assert!(z.len() < words.len() / 10);
        assert_eq!(inflate(&z, 4_000_000).unwrap(), words.as_bytes());
        assert!(inflate(&z, 100).is_none(), "a link that unpacks bigger than the cap is refused");
        for key in [random(16), random(32)] {
            let s = seal(&key, b"a song and a pause");
            assert_eq!(open(&key, &s).unwrap(), b"a song and a pause");
            let mut bad = s.clone();
            *bad.last_mut().unwrap() ^= 1;
            assert!(open(&key, &bad).is_none() && open(&random(key.len()), &s).is_none());
        }
        assert_eq!(code("ABC", 9).len(), 9);
    }
}
