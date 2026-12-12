use aws_lc_rs::encoding::{AsDer, Pkcs8V1Der};
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::KeyPair as _;

use crate::secrets::Secret;

pub(in super::super) struct TestKey {
    pub(in super::super) pem: Secret,
    pub(in super::super) public_der: Vec<u8>,
}

pub(in super::super) fn generate() -> TestKey {
    let pair = KeyPair::generate(KeySize::Rsa2048).expect("generates a key");
    let der: Pkcs8V1Der = pair.as_der().expect("encodes the key");
    let label = "PRIVATE KEY";
    let body = base64(der.as_ref());
    let pem = format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n");
    TestKey {
        pem: Secret::new(pem.into_bytes()),
        public_der: pair.public_key().as_ref().to_vec(),
    }
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let group = (0..3).fold(0, |group, i| {
            group << 8 | u32::from(chunk.get(i).copied().unwrap_or(0))
        });
        for i in 0..4 {
            let sextet = (group >> (18 - 6 * i)) as usize & 63;
            let is_data = i <= chunk.len();
            text.push(if is_data {
                ALPHABET[sextet].into()
            } else {
                '='
            });
        }
    }
    text
}
