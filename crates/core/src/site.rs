use std::fmt::{Display, Formatter};
use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const DEFAULT_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS: u16 = 120;
pub const MAX_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS: u16 = 360;

const fn default_site_upstream_response_timeout_seconds() -> u16 {
  DEFAULT_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PhpVersion {
  pub major: u8,
  pub minor: u8,
  pub patch: Option<u16>,
}

impl PhpVersion {
  pub const fn new(major: u8, minor: u8) -> Self {
    Self {
      major,
      minor,
      patch: None,
    }
  }

  pub fn series(&self) -> Self {
    Self::new(self.major, self.minor)
  }
}

impl Display for PhpVersion {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
    write!(formatter, "{}.{}", self.major, self.minor)?;
    if let Some(patch) = self.patch {
      write!(formatter, ".{patch}")?;
    }
    Ok(())
  }
}

impl FromStr for PhpVersion {
  type Err = SiteError;

  fn from_str(value: &str) -> Result<Self, Self::Err> {
    let mut parts = value.split('.');
    let major = parts
      .next()
      .and_then(|part| part.parse::<u8>().ok())
      .ok_or_else(|| SiteError::InvalidPhpVersion(value.to_owned()))?;
    let minor = parts
      .next()
      .and_then(|part| part.parse::<u8>().ok())
      .ok_or_else(|| SiteError::InvalidPhpVersion(value.to_owned()))?;
    let patch = parts
      .next()
      .map(|part| {
        part
          .parse::<u16>()
          .map_err(|_| SiteError::InvalidPhpVersion(value.to_owned()))
      })
      .transpose()?;
    let version = Self {
      major,
      minor,
      patch,
    };
    if parts.next().is_some() || major < 7 || (patch.is_some() && version.to_string() != value) {
      return Err(SiteError::InvalidPhpVersion(value.to_owned()));
    }
    Ok(version)
  }
}

impl Serialize for PhpVersion {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: serde::Serializer,
  {
    serializer.serialize_str(&self.to_string())
  }
}

impl<'de> Deserialize<'de> for PhpVersion {
  fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
  where
    D: serde::Deserializer<'de>,
  {
    let value = String::deserialize(deserializer)?;
    value.parse().map_err(serde::de::Error::custom)
  }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteInput {
  pub name: Option<String>,
  pub domain: Option<String>,
  pub project_path: PathBuf,
  pub document_root: Option<PathBuf>,
  pub php_version: Option<PhpVersion>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub upstream_response_timeout_seconds: Option<u16>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteEditInput {
  pub name: String,
  pub domain: String,
  pub project_path: PathBuf,
  pub document_root: Option<PathBuf>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub upstream_response_timeout_seconds: Option<u16>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Site {
  pub id: Uuid,
  pub name: String,
  pub domain: String,
  pub project_path: PathBuf,
  pub document_root: PathBuf,
  pub php_version: Option<PhpVersion>,
  pub enabled: bool,
  #[serde(default)]
  pub secured: bool,
  #[serde(default = "default_site_upstream_response_timeout_seconds")]
  pub upstream_response_timeout_seconds: u16,
}

#[derive(Debug, Error)]
pub enum SiteError {
  #[error("project path does not exist: {0}")]
  MissingProject(PathBuf),
  #[error("project path is not a directory: {0}")]
  ProjectIsNotDirectory(PathBuf),
  #[error("document root must be inside the project directory")]
  DocumentRootOutsideProject,
  #[error("document root is not a directory: {0}")]
  DocumentRootIsNotDirectory(PathBuf),
  #[error("invalid .test domain: {0}")]
  InvalidDomain(String),
  #[error("invalid PHP version: {0}")]
  InvalidPhpVersion(String),
  #[error("project directory does not have a valid name")]
  MissingProjectName,
  #[error("Site name cannot be empty")]
  EmptyName,
  #[error("Site upstream response timeout must be between 1 and {MAX_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS} seconds")]
  InvalidUpstreamResponseTimeout,
  #[error("unable to resolve project path: {0}")]
  ResolvePath(#[from] std::io::Error),
}

pub fn create_site(input: SiteInput) -> Result<Site, SiteError> {
  if !input.project_path.exists() {
    return Err(SiteError::MissingProject(input.project_path));
  }
  if !input.project_path.is_dir() {
    return Err(SiteError::ProjectIsNotDirectory(input.project_path));
  }

  let project_path = input.project_path.canonicalize()?;
  let fallback_name = project_path
    .file_name()
    .and_then(|name| name.to_str())
    .filter(|name| !name.is_empty())
    .ok_or(SiteError::MissingProjectName)?;
  let name = input
    .name
    .filter(|name| !name.trim().is_empty())
    .unwrap_or_else(|| fallback_name.to_owned());
  let domain = normalize_domain(
    &input
      .domain
      .unwrap_or_else(|| default_site_domain(fallback_name)),
  )?;
  let document_root = match input.document_root {
    Some(path) => {
      let candidate = if path.is_absolute() {
        path
      } else {
        project_path.join(path)
      };
      let candidate = candidate.canonicalize()?;
      if !candidate.starts_with(&project_path) {
        return Err(SiteError::DocumentRootOutsideProject);
      }
      if !candidate.is_dir() {
        return Err(SiteError::DocumentRootIsNotDirectory(candidate));
      }
      candidate
    }
    //2026.10.19 by codex, use the selected project directory without inferring a public subdirectory.
    None => project_path.clone(),
  };
  let upstream_response_timeout_seconds = input
    .upstream_response_timeout_seconds
    .unwrap_or(DEFAULT_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS);
  if !(1..=MAX_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS).contains(&upstream_response_timeout_seconds)
  {
    return Err(SiteError::InvalidUpstreamResponseTimeout);
  }

  Ok(Site {
    id: Uuid::new_v4(),
    name,
    domain,
    project_path,
    document_root,
    php_version: input.php_version,
    enabled: true,
    secured: false,
    upstream_response_timeout_seconds,
  })
}

pub fn edit_site(previous: &Site, input: SiteEditInput) -> Result<Site, SiteError> {
  let name = input.name.trim();
  if name.is_empty() {
    return Err(SiteError::EmptyName);
  }
  let mut updated = create_site(SiteInput {
    name: Some(name.to_owned()),
    domain: Some(input.domain),
    project_path: input.project_path,
    document_root: input.document_root,
    php_version: previous.php_version.clone(),
    upstream_response_timeout_seconds: input
      .upstream_response_timeout_seconds
      .or(Some(previous.upstream_response_timeout_seconds)),
  })?;
  updated.id = previous.id;
  updated.enabled = previous.enabled;
  updated.secured = previous.secured;
  Ok(updated)
}

pub fn normalize_domain(value: &str) -> Result<String, SiteError> {
  let domain = value.trim().trim_end_matches('.').to_ascii_lowercase();
  if !domain.ends_with(".test") || domain.len() > 253 {
    return Err(SiteError::InvalidDomain(value.to_owned()));
  }
  let valid = domain.split('.').all(|label| {
    !label.is_empty()
      && label.len() <= 63
      && !label.starts_with('-')
      && !label.ends_with('-')
      && label
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '-')
  });
  if !valid {
    return Err(SiteError::InvalidDomain(value.to_owned()));
  }
  Ok(domain)
}

fn slugify(value: &str) -> String {
  let slug = value
    .chars()
    .map(|character| {
      if character.is_ascii_alphanumeric() {
        character.to_ascii_lowercase()
      } else {
        '-'
      }
    })
    .collect::<String>();
  let slug = slug.trim_matches('-');
  if slug.is_empty() {
    "site".to_owned()
  } else {
    slug.to_owned()
  }
}

pub fn default_site_domain(value: &str) -> String {
  let candidate = format!("{value}.test");
  normalize_domain(&candidate).unwrap_or_else(|_| format!("{}.test", slugify(value)))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn temp_project() -> PathBuf {
    let root = std::env::temp_dir().join(format!("fabdev-site-{}", Uuid::new_v4()));
    std::fs::create_dir_all(root.join("public")).expect("create test project");
    std::fs::write(root.join("public/index.php"), "<?php echo 'ok';")
      .expect("write test front controller");
    root
  }

  #[test]
  fn parses_supported_php_version_shape() {
    assert_eq!(
      "8.2"
        .parse::<PhpVersion>()
        .expect("parse version")
        .to_string(),
      "8.2"
    );
    let pinned: PhpVersion = "8.2.33".parse().unwrap();
    assert_eq!(pinned.to_string(), "8.2.33");
    assert_eq!(pinned.series(), PhpVersion::new(8, 2));
    for bad in [
      "8.2.",
      "8.2.33.1",
      "8.2.033",
      "8.2.-1",
      "8.2.65536",
      "8.2.33/..",
    ] {
      assert!(bad.parse::<PhpVersion>().is_err());
    }
  }

  #[test]
  fn uses_project_path_even_with_a_public_php_entry_point() {
    let root = temp_project();
    let site = create_site(SiteInput {
      name: None,
      domain: None,
      project_path: root.clone(),
      document_root: None,
      php_version: None,
      upstream_response_timeout_seconds: None,
    })
    .expect("create Site without inferring public");
    assert_eq!(site.document_root, site.project_path);
    assert_eq!(site.project_path, root.canonicalize().unwrap());
    std::fs::remove_dir_all(root).expect("remove test project");
  }

  #[test]
  fn uses_project_path_even_with_a_public_html_entry_point() {
    let root = std::env::temp_dir().join(format!("fabdev-static-site-{}", Uuid::new_v4()));
    std::fs::create_dir_all(root.join("public")).expect("create static project");
    std::fs::write(root.join("public/index.html"), "static")
      .expect("write static front controller");
    let site = create_site(SiteInput {
      name: None,
      domain: None,
      project_path: root.clone(),
      document_root: None,
      php_version: None,
      upstream_response_timeout_seconds: None,
    })
    .expect("create static Site without inferring public");
    assert_eq!(site.document_root, site.project_path);
    std::fs::remove_dir_all(root).expect("remove static project");
  }

  #[test]
  fn creates_site_with_generated_domain() {
    let root = temp_project();
    let site = create_site(SiteInput {
      name: None,
      domain: None,
      project_path: root.clone(),
      document_root: None,
      php_version: Some("8.2".parse().expect("parse version")),
      upstream_response_timeout_seconds: None,
    })
    .expect("create site");
    assert!(site.domain.starts_with("fabdev-site-"));
    assert!(site.domain.ends_with(".test"));
    assert_eq!(
      site.document_root,
      root.canonicalize().expect("canonical root")
    );
    std::fs::remove_dir_all(root).expect("remove test project");
  }

  #[test]
  fn preserves_valid_subdomain_labels_in_generated_domain() {
    assert_eq!(default_site_domain("api.yxr"), "api.yxr.test");
    assert_eq!(default_site_domain("API.YXR"), "api.yxr.test");
    assert_eq!(default_site_domain("My ERP"), "my-erp.test");
  }

  #[test]
  fn edits_site_identity_without_changing_runtime_state() {
    let root = temp_project();
    let previous = create_site(SiteInput {
      name: Some("Old name".to_owned()),
      domain: Some("old.test".to_owned()),
      project_path: root.clone(),
      document_root: None,
      php_version: Some("8.2".parse().expect("parse version")),
      upstream_response_timeout_seconds: Some(180),
    })
    .expect("create Site");

    let updated = edit_site(
      &previous,
      SiteEditInput {
        name: "New name".to_owned(),
        domain: "NEW.test.".to_owned(),
        project_path: root.clone(),
        document_root: Some(root.join("public")),
        upstream_response_timeout_seconds: Some(240),
      },
    )
    .expect("edit Site");

    assert_eq!(updated.id, previous.id);
    assert_eq!(updated.name, "New name");
    assert_eq!(updated.domain, "new.test");
    assert_eq!(updated.php_version, previous.php_version);
    assert_eq!(updated.enabled, previous.enabled);
    assert_eq!(updated.secured, previous.secured);
    assert_eq!(updated.upstream_response_timeout_seconds, 240);
    assert!(matches!(
      edit_site(
        &previous,
        SiteEditInput {
          name: "   ".to_owned(),
          domain: "new.test".to_owned(),
          project_path: root.clone(),
          document_root: Some(root.join("public")),
          upstream_response_timeout_seconds: None,
        }
      ),
      Err(SiteError::EmptyName)
    ));
    std::fs::remove_dir_all(root).expect("remove test project");
  }

  #[test]
  fn editing_without_a_separate_root_uses_the_selected_project_path() {
    let root = temp_project();
    let previous = create_site(SiteInput {
      name: Some("ERP".to_owned()),
      domain: Some("erp.test".to_owned()),
      project_path: root.clone(),
      document_root: Some(root.join("public")),
      php_version: None,
      upstream_response_timeout_seconds: None,
    })
    .expect("create legacy Site");
    let updated = edit_site(
      &previous,
      SiteEditInput {
        name: previous.name.clone(),
        domain: previous.domain.clone(),
        project_path: root.clone(),
        document_root: None,
        upstream_response_timeout_seconds: None,
      },
    )
    .expect("edit Site with one path");
    assert_eq!(updated.id, previous.id);
    assert_eq!(updated.document_root, updated.project_path);
    assert_ne!(updated.document_root, previous.document_root);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[test]
  fn validates_site_upstream_response_timeout() {
    let root = temp_project();
    for timeout in [0, MAX_SITE_UPSTREAM_RESPONSE_TIMEOUT_SECONDS + 1] {
      let result = create_site(SiteInput {
        name: None,
        domain: None,
        project_path: root.clone(),
        document_root: None,
        php_version: None,
        upstream_response_timeout_seconds: Some(timeout),
      });
      assert!(matches!(
        result,
        Err(SiteError::InvalidUpstreamResponseTimeout)
      ));
    }
    std::fs::remove_dir_all(root).expect("remove test project");
  }

  #[test]
  fn rejects_domains_outside_test_tld() {
    assert!(normalize_domain("erp.local").is_err());
  }

  #[test]
  fn rejects_a_file_as_the_document_root() {
    let root = temp_project();
    for document_root in [
      PathBuf::from("public/index.php"),
      root.join("public/index.php"),
    ] {
      let result = create_site(SiteInput {
        name: None,
        domain: None,
        project_path: root.clone(),
        document_root: Some(document_root),
        php_version: None,
        upstream_response_timeout_seconds: None,
      });
      assert!(result.is_err(), "a document root must be a directory");
    }
    std::fs::remove_dir_all(root).expect("remove test project");
  }
}
