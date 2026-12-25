//! Local release tool. Never packaged with Sieve. Only the public key is checked in.
#[path = "../src/update_format.rs"]
mod update_format;
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use std::{fs, io::Write, path::PathBuf};
use update_format::{sha256, Release};
use windows::Win32::{
    Foundation::{LocalFree, HLOCAL},
    Security::Cryptography::*,
};
use zeroize::Zeroizing;

fn read_passphrase() -> Option<Zeroizing<Vec<u8>>> {
    let raw = std::env::var("SIEVE_KEY_PASSPHRASE").ok()?;
    if raw.is_empty() {
        return None;
    }
    Some(Zeroizing::new(raw.into_bytes()))
}

fn require_passphrase() -> Result<Zeroizing<Vec<u8>>, Box<dyn std::error::Error>> {
    let pass = read_passphrase().ok_or("SIEVE_KEY_PASSPHRASE ortam değişkeni gerekli.")?;
    if pass.len() < 12 {
        return Err("SIEVE_KEY_PASSPHRASE en az 12 karakter olmalıdır.".into());
    }
    Ok(pass)
}

fn dpapi(
    input: &[u8],
    entropy: Option<&[u8]>,
    protect: bool,
) -> Result<Zeroizing<Vec<u8>>, Box<dyn std::error::Error>> {
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr().cast_mut(),
    };
    let entropy_blob = entropy.map(|e| CRYPT_INTEGER_BLOB {
        cbData: e.len() as u32,
        pbData: e.as_ptr().cast_mut(),
    });
    let entropy_ptr = entropy_blob.as_ref().map(|b| b as *const CRYPT_INTEGER_BLOB);
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if protect {
            CryptProtectData(
                &data,
                windows::core::PCWSTR::null(),
                entropy_ptr,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        } else {
            CryptUnprotectData(
                &data,
                None,
                entropy_ptr,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        if out.pbData.is_null() || out.cbData == 0 {
            if !out.pbData.is_null() {
                let _ = LocalFree(HLOCAL(out.pbData.cast()));
            }
            return Err("DPAPI boş çıktı döndürdü.".into());
        }
        let buffer = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let result = Zeroizing::new(buffer.to_vec());
        buffer.fill(0);
        let _ = LocalFree(HLOCAL(out.pbData.cast()));
        Ok(result)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let key_dir =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?).join("SieveRelease");
    let key_file = key_dir.join("update-key.dpapi");
    let public = base.join("assets/update-key.pub");
    let cmd = std::env::args().nth(1).ok_or("init | rekey | sign | verify")?;
    if cmd == "init" {
        if key_file.exists() || public.exists() {
            return Err("Anahtar zaten var.".into());
        }
        let pass = require_passphrase()?;
        let private =
            Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "key generation")?;
        let key = Ed25519KeyPair::from_pkcs8(private.as_ref()).map_err(|_| "pkcs8")?;
        fs::create_dir_all(key_dir)?;
        let wrapped = dpapi(private.as_ref(), Some(&pass), true)?;
        fs::File::create_new(key_file)?.write_all(&wrapped)?;
        fs::File::create_new(public)?.write_all(key.public_key().as_ref())?;
        println!("DPAPI key initialized with passphrase entropy.");
        return Ok(());
    }
    if cmd == "rekey" {
        let pass = require_passphrase()?;
        let public_bytes = fs::read(&public)?;
        let private = dpapi(&fs::read(&key_file)?, None, false)?;
        let key = Ed25519KeyPair::from_pkcs8(&private).map_err(|_| "pkcs8")?;
        if public_bytes != key.public_key().as_ref() {
            return Err("Anahtar uyuşmuyor.".into());
        }
        let wrapped = dpapi(&private, Some(&pass), true)?;
        let tmp = key_dir.join("update-key.dpapi.new");
        fs::File::create_new(&tmp)?.write_all(&wrapped)?;
        fs::rename(&tmp, &key_file)?;
        println!("DPAPI key re-encrypted with passphrase entropy.");
        return Ok(());
    }
    let build = include_str!("../../../BUILD_NUMBER").trim().parse()?;
    let dist = base.join("dist");
    let manifest = dist.join("sieve-update.json");
    let public = fs::read(public)?;
    if cmd == "sign" {
        let pass = read_passphrase();
        if pass.is_none() {
            eprintln!(
                "Uyarı: SIEVE_KEY_PASSPHRASE ayarlı değil; parolasız DPAPI entropisi kullanılıyor (önerilen: 'rekey')."
            );
        }
        let private = dpapi(
            &fs::read(&key_file)?,
            pass.as_deref().map(|v| v.as_slice()),
            false,
        )?;
        let key = Ed25519KeyPair::from_pkcs8(&private).map_err(|_| "pkcs8")?;
        if public != key.public_key().as_ref() {
            return Err("Anahtar uyuşmuyor.".into());
        }
        let mut release = Release {
            build,
            filename: Some(update_format::default_setup_filename()),
            bytes: 0,
            sha256: String::new(),
            signature: String::new(),
        };
        let setup = fs::read(dist.join(release.filename()))?;
        release.bytes = setup.len() as u64;
        release.sha256 = sha256(&setup);
        release.signature = STANDARD.encode(key.sign(release.message().as_bytes()).as_ref());
        release.verify(&public)?;
        fs::write(&manifest, serde_json::to_vec_pretty(&release)?)?;
    } else if cmd != "verify" {
        return Err("init | rekey | sign | verify".into());
    }
    let release: Release = serde_json::from_slice(&fs::read(manifest)?)?;
    release.verify(&public)?;
    if release.build != build || !release.matches(&fs::read(dist.join(release.filename()))?) {
        return Err("Derleme veya dosya özeti uyuşmuyor.".into());
    }
    println!("Verified Ed25519 and SHA-256 for {}", release.filename());
    Ok(())
}
