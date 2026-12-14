//! koy-sign keygen FILE            new secret key, readable only by its owner; prints the public key
//! koy-sign public FILE            public key of a secret key
//! koy-sign sign FILE DIGEST...    signatures of 32-byte digests, concatenated, in hex
//! In place of FILE, `test:N` is a fixed key for tests.
use koy_sign::Key;
use std::{fs::OpenOptions, io::Write, os::unix::fs::OpenOptionsExt};

fn load(from: &str) -> Result<Key, String> {
    match from.strip_prefix("test:") {
        Some(n) => Ok(Key::from_seeds(&[n.parse().map_err(|_| "test:0 to test:255")?; 48])),
        None => Key::parse(&std::fs::read_to_string(from).map_err(|e| e.to_string())?),
    }
}
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["keygen", file] => {
            let k = Key::generate()?;
            let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).map_err(|e| e.to_string())?;
            writeln!(f, "{}", k.secret_hex()).map_err(|e| e.to_string())?;
            print!("0x{}", hex::encode(k.public()));
        }
        ["public", file] => print!("0x{}", hex::encode(load(file)?.public())),
        ["sign", file, ref digests @ ..] if !digests.is_empty() => {
            let key = load(file)?;
            print!("0x");
            for d in digests {
                let d: [u8; 32] = hex::decode(d.trim_start_matches("0x")).ok().and_then(|b| b.try_into().ok()).ok_or("a digest has 32 bytes")?;
                print!("{}", hex::encode(key.sign(&d)));
            }
        }
        _ => return Err("usage: koy-sign keygen FILE | public FILE | sign FILE DIGEST...".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() { eprintln!("koy-sign: {e}"); std::process::exit(1) }
}
