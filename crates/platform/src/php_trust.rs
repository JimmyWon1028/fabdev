use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use schannel::cert_context::{CertContext, ValidUses};
use schannel::cert_store::CertStore;
use schannel::RawPointer;
use sha2::{Digest, Sha256};
use windows_sys::Win32::Security::Cryptography::{
  szOID_COMMON_NAME, CertGetNameStringW, CERT_NAME_ATTR_TYPE,
};

const BUNDLE: &str = "fabdev-curl-ca.pem";
const HEADER: &str = "# fabDev PHP CA bundle\n";
const LOCAL: &str = "# fabDev local root\n";

#[derive(Debug, thiserror::Error)]
#[error("unable to configure Windows PHP trust: {0}")]
pub struct TrustError(pub anyhow::Error);

fn is_local(cert: &CertContext, common_name: &str) -> bool {
  let mut name = [0u16; 256];
  //2026.12.29 by codex, The context owns the live certificate and the buffer length is in UTF-16 units.
  let len = unsafe {
    CertGetNameStringW(
      cert.as_ptr().cast(),
      CERT_NAME_ATTR_TYPE,
      0,
      szOID_COMMON_NAME.cast(),
      name.as_mut_ptr(),
      name.len() as u32,
    )
  };
  len > 1
    && name[..len as usize - 1]
      .iter()
      .copied()
      .eq(common_name.encode_utf16())
}

fn windows_roots(common_name: &str) -> Result<BTreeSet<Vec<u8>>> {
  let blocked = CertStore::open_current_user("Disallowed")?
    .certs()
    .map(|cert| cert.to_der().to_vec())
    .collect::<BTreeSet<_>>();
  let mut roots = BTreeSet::new();
  for cert in CertStore::open_current_user("ROOT")?.certs() {
    let server = match cert.valid_uses() {
      Ok(ValidUses::All) => true,
      Ok(ValidUses::Oids(uses)) => uses.iter().any(|oid| oid == "1.3.6.1.5.5.7.3.1"),
      Err(_) => false,
    };
    if server && !blocked.contains(cert.to_der()) && !is_local(&cert, common_name) {
      roots.insert(cert.to_der().to_vec());
    }
  }
  ensure!(!roots.is_empty(), "Windows has no usable TLS roots for PHP");
  Ok(roots)
}

fn source_path(value: &str) -> Result<PathBuf> {
  let mut path = String::new();
  let mut rest = value;
  while let Some((prefix, tail)) = rest.split_once("${") {
    let (name, suffix) = tail.split_once('}').context("invalid PHP CA variable")?;
    path.push_str(prefix);
    path.push_str(&std::env::var(name).context("undefined PHP CA variable")?);
    rest = suffix;
  }
  path.push_str(rest);
  let path = PathBuf::from(path);
  ensure!(path.is_absolute(), "PHP CA file requires an absolute path");
  Ok(path)
}

fn sources(ini: &str) -> Result<(usize, Option<PathBuf>, bool)> {
  let mut end = 0;
  let mut curl = "";
  let mut openssl = "";
  for line in ini.split_inclusive('\n') {
    let trimmed = line.trim_start();
    if let Some(section) = trimmed.strip_prefix('[') {
      if let Some((key, _)) = section.split_once('=') {
        if ["PATH", "HOST"]
          .iter()
          .any(|name| key.trim().eq_ignore_ascii_case(name))
        {
          break;
        }
      }
    }
    end += line.len();
    let Some((key, raw)) = line.split_once('=') else {
      continue;
    };
    let raw = raw.trim();
    let value = match raw.chars().next() {
      Some(quote @ ('"' | '\'')) => raw[1..].split(quote).next().unwrap_or_default(),
      _ => raw.split(';').next().unwrap_or_default().trim(),
    };
    match key.trim().to_ascii_lowercase().as_str() {
      "curl.cainfo" => curl = value,
      "openssl.cafile" => openssl = value,
      _ => (),
    }
  }
  //2026.12.29 by codex, PHP 8.2 ext/curl consults openssl.cafile before curl.cainfo.
  let source = if !openssl.is_empty() {
    Some(source_path(openssl)?)
  } else if !curl.is_empty() {
    Some(source_path(curl)?)
  } else {
    std::env::var_os("SSL_CERT_FILE")
      .map(PathBuf::from)
      .or_else(|| {
        std::env::var_os("CommonProgramFiles").map(|p| PathBuf::from(p).join("SSL/cert.pem"))
      })
      .filter(|p| p.is_absolute() && p.is_file())
  };
  Ok((end, source, !openssl.is_empty()))
}

fn base_bundle(source: Option<&Path>, common_name: &str) -> Result<String> {
  let mut result = HEADER.to_owned();
  if let Some(path) = source {
    let bytes = fs::read(path).context("unable to read the configured PHP CA file")?;
    let mut count = 0;
    for block in pem::parse_many(bytes).context("invalid PHP CA bundle")? {
      if !matches!(block.tag(), "CERTIFICATE" | "TRUSTED CERTIFICATE") {
        continue;
      }
      let cert = CertContext::new(block.contents()).context("invalid PHP CA certificate")?;
      if !is_local(&cert, common_name) {
        result.push_str(&pem::encode(&pem::Pem::new(block.tag(), block.contents())));
      }
      count += 1;
    }
    ensure!(count > 0, "no certificates in the configured PHP CA file");
  } else {
    for der in windows_roots(common_name)? {
      result.push_str(&pem::encode(&pem::Pem::new("CERTIFICATE", der)));
    }
  }
  result.push_str(LOCAL);
  Ok(result)
}

fn current_root(tls: &Path, common_name: &str) -> Result<String> {
  let path = tls.join("ca.crt");
  if !path.try_exists()? {
    return Ok(String::new());
  }
  let certs = pem::parse_many(fs::read(path)?)?;
  let [root] = certs.as_slice() else {
    bail!("expected one fabDev CA certificate")
  };
  ensure!(
    root.tag() == "CERTIFICATE"
      && is_local(&CertContext::new(root.contents())?, common_name)
      && fs::read_to_string(tls.join("ca.sha256"))?
        .trim()
        .eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(root.contents()))),
    "invalid fabDev CA certificate or fingerprint"
  );
  Ok(pem::encode(&pem::Pem::new("CERTIFICATE", root.contents())))
}

fn publish(path: &Path, contents: &str) -> Result<()> {
  match fs::read_to_string(path) {
    Ok(previous) if previous == contents => return Ok(()),
    Ok(previous) => ensure!(
      previous.starts_with(HEADER),
      "PHP CA output file is not managed by fabDev"
    ),
    Err(error) if error.kind() == ErrorKind::NotFound => (),
    Err(error) => return Err(error.into()),
  }
  let pending = path.with_extension(format!("pem.{}.pending", std::process::id()));
  let mut file = fs::File::create_new(&pending)?;
  let result = file.write_all(contents.as_bytes());
  drop(file);
  if let Err(error) = result.and_then(|_| fs::rename(&pending, path)) {
    let _ = fs::remove_file(pending);
    return Err(error.into());
  }
  Ok(())
}

pub fn configure(ini: &str, service: &Path, tls: &Path, common_name: &str) -> Result<String> {
  let (end, source, openssl) = sources(ini)?;
  let path = std::path::absolute(service.join(BUNDLE))?;
  ensure!(
    source.as_deref() != Some(&path),
    "the generated PHP CA bundle cannot be its own source"
  );
  let mut contents = base_bundle(source.as_deref(), common_name)?;
  contents.push_str(&current_root(tls, common_name)?);
  publish(&path, &contents)?;
  let value = path.to_string_lossy().replace('\\', "/");
  let mut output = ini[..end].to_owned();
  output.push_str(&format!("\n[curl]\ncurl.cainfo = \"{value}\"\n"));
  if openssl {
    output.push_str(&format!("openssl.cafile = \"{value}\"\n"));
  }
  output.push_str(&ini[end..]);
  Ok(output)
}

//2026.12.29 by codex, Existing CGI workers keep their INI path when HTTPS is first enabled or the CA changes.
pub fn rotate(php: &Path, certificate: &str) -> Result<()> {
  if !php.try_exists()? {
    return Ok(());
  }
  for entry in fs::read_dir(php)? {
    let entry = entry?;
    if !entry.file_type()?.is_dir() {
      continue;
    }
    let path = entry.path().join(BUNDLE);
    if path.is_file() {
      let contents = fs::read_to_string(&path)?;
      if let Some((base, _)) = contents.split_once(LOCAL) {
        if base.starts_with(HEADER) {
          publish(&path, &format!("{base}{LOCAL}{certificate}"))?;
        }
      }
    }
  }
  Ok(())
}
