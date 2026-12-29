use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use fabdev_core::{
  default_mariadb_system_socket, site::normalize_domain, AgentStatus, AppPaths,
  MariaDbConnectionMode, MariaDbSettings, PhpFpmPoolStatus, PhpVersion, ProxyConnectionSettings,
  ServiceState, Site, SiteDiagnosticCheck, SiteDiagnosticCheckKind, SiteDiagnosticLogEntry,
  SiteDiagnosticReport, SiteDiagnosticStatus, PROTOCOL_VERSION,
};
use fabdev_sites::{render_nginx_site, FastCgiEndpoint, NginxSiteConfig, NginxTlsConfig};
use futures_util::{stream, StreamExt};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

mod tls;

use tls::ensure_site_certificate;
pub use tls::{
  ensure_local_ca, ensure_proxy_certificate, remove_site_certificate, LocalSiteCertificate,
};

const NGINX_CONFIG_TEMPLATE: &str = include_str!("../../../resources/nginx/nginx.conf");
const PHP_INI_TEMPLATE: &str = include_str!("../../../resources/php/php.ini");
const PHP_74_INI_TEMPLATE: &str = include_str!("../../../resources/php/php-7.4.ini");
const PHP_82_INI_TEMPLATE: &str = include_str!("../../../resources/php/php-8.2.ini");
const PHP_85_INI_TEMPLATE: &str = include_str!("../../../resources/php/php-8.5.ini");
const PHP_WINDOWS_INI_TEMPLATE: &str = include_str!("../../../resources/php/php-windows.ini");
const PHP_WINDOWS_85_INI_TEMPLATE: &str =
  include_str!("../../../resources/php/php-windows-8.5.ini");
const PHP_FPM_TEMPLATE: &str = include_str!("../../../resources/php/php-fpm.conf");
const PHP_POOL_TEMPLATE: &str = include_str!("../../../resources/php/www.conf");
const MARIADB_CONFIG_TEMPLATE: &str = include_str!("../../../resources/mariadb/my.cnf");
const MARIADB_CUSTOM_CONFIG_TEMPLATE: &str = "[mariadbd]\n\n";
const MARIADB_CONFIG_MAX_BYTES: usize = 512 * 1024;
const PHP_FPM_STATUS_PATH: &str = "/__fabdev/php-fpm-status";
#[cfg(unix)]
const DEFAULT_PHP_FPM_REQUEST_TIMEOUT_SECONDS: u16 = 180;
#[cfg(unix)]
const MAX_PHP_FPM_REQUEST_TIMEOUT_SECONDS: u16 = 360;
#[cfg(any(windows, test))]
const DEFAULT_WINDOWS_PHP_FASTCGI_WORKERS: u8 = 4;
#[cfg(any(windows, test))]
const WINDOWS_PHP_FASTCGI_WORKER_OPTIONS: &[u8] = &[2, 4, 8];
#[cfg(any(windows, test))]
const WINDOWS_PHP_FASTCGI_MAX_REQUESTS: &str = "500";
const MANAGED_LOG_MAX_BYTES: u64 = 20 * 1024 * 1024;
const MANAGED_LOG_RETENTION: usize = 7;
const LOG_ROTATION_CHECK_INTERVAL: Duration = Duration::from_secs(60);
const NGINX_RELOAD_DRAIN_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug)]
enum NginxReloadDrain {
  NotNeeded,
  Workers(Vec<u32>),
  Unavailable(String),
}

#[derive(Clone, Debug)]
pub struct RuntimePaths {
  pub dnsmasq: PathBuf,
  pub nginx: PathBuf,
  pub php: PathBuf,
  pub mariadb: PathBuf,
}

impl RuntimePaths {
  pub fn from_runtime_root(root: impl AsRef<Path>) -> Self {
    let root = root.as_ref();
    Self {
      dnsmasq: root.join("dnsmasq/current"),
      nginx: root.join("nginx/current"),
      php: root.join("php"),
      mariadb: root.join("mariadb/current"),
    }
  }

  pub fn base_services_installed(&self) -> bool {
    nginx_binary(&self.nginx).is_file()
      && (cfg!(windows) || dnsmasq_binary(&self.dnsmasq).is_file())
  }

  pub fn resolve_php(&self, version: &PhpVersion) -> Result<PathBuf> {
    self
      .find_php(version)?
      .with_context(|| format!("PHP {version} Runtime is not installed"))
  }

  fn find_php(&self, version: &PhpVersion) -> Result<Option<PathBuf>> {
    if version.patch.is_some() {
      let name = version.to_string();
      let path = if self.php.ends_with(&name) {
        self.php.clone()
      } else {
        self.php.join(name)
      };
      return Ok(php_server_binary(&path).is_file().then_some(path));
    }
    if php_server_binary(&self.php).is_file() {
      return Ok(Some(self.php.clone()));
    }

    let prefix = format!("{version}.");
    let entries = match std::fs::read_dir(&self.php) {
      Ok(entries) => entries,
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
      Err(error) => return Err(error.into()),
    };
    let mut candidates = entries
      .filter_map(|entry| entry.ok())
      .filter_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let patch = name.strip_prefix(&prefix)?.parse::<u16>().ok()?;
        let path = entry.path();
        php_server_binary(&path).is_file().then_some((patch, path))
      })
      .collect::<Vec<_>>();
    candidates.sort_by_key(|(patch, _)| *patch);
    Ok(candidates.pop().map(|(_, path)| path))
  }

  pub fn has_any_php(&self) -> bool {
    if php_server_binary(&self.php).is_file() {
      return true;
    }
    std::fs::read_dir(&self.php)
      .map(|entries| {
        entries
          .filter_map(|entry| entry.ok())
          .any(|entry| php_server_binary(&entry.path()).is_file())
      })
      .unwrap_or(false)
  }

  fn installed_php_versions(&self) -> BTreeSet<PhpVersion> {
    std::fs::read_dir(&self.php)
      .map(|entries| {
        entries
          .filter_map(|entry| entry.ok())
          .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let mut parts = name.split('.');
            let major = parts.next()?.parse::<u8>().ok()?;
            let minor = parts.next()?.parse::<u8>().ok()?;
            parts.next()?.parse::<u16>().ok()?;
            if parts.next().is_some() || major < 7 || !php_server_binary(&entry.path()).is_file() {
              return None;
            }
            Some(PhpVersion::new(major, minor))
          })
          .collect()
      })
      .unwrap_or_default()
  }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServicePorts {
  pub dns: u16,
  pub http: u16,
  pub https: u16,
  pub mariadb: u16,
}

impl ServicePorts {
  pub const fn system() -> Self {
    Self {
      dns: 53,
      http: 80,
      https: 443,
      mariadb: 3306,
    }
  }
}

#[derive(Clone, Debug)]
pub struct GeneratedPhpConfig {
  pub version: PhpVersion,
  pub runtime: PathBuf,
  pub php_fpm: PathBuf,
  pub php_ini: PathBuf,
  pub php_socket: PathBuf,
  pub fastcgi_endpoint: FastCgiEndpoint,
  #[cfg(any(windows, test))]
  pub windows_fastcgi_workers: u8,
}

#[cfg(any(windows, test))]
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowsPhpFastCgiSettings {
  workers: u8,
}

#[cfg(unix)]
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PhpFpmSettings {
  request_terminate_timeout_seconds: u16,
}

#[derive(Clone, Debug)]
pub struct GeneratedConfigs {
  pub dnsmasq: PathBuf,
  pub nginx: PathBuf,
  pub php: Vec<GeneratedPhpConfig>,
}

#[derive(Clone, Debug)]
pub struct GeneratedMariaDbConfig {
  pub config: PathBuf,
  pub data: PathBuf,
  pub pid: PathBuf,
  pub socket: PathBuf,
}

struct PhpProcess {
  child: Child,
  runtime: PathBuf,
}

pub struct ServiceSupervisor {
  paths: AppPaths,
  runtimes: RuntimePaths,
  ports: ServicePorts,
  ingress_ports: Option<ServicePorts>,
  dnsmasq: Option<Child>,
  nginx: Option<Child>,
  php_fpm: HashMap<PhpVersion, PhpProcess>,
  expected_php_versions: BTreeSet<PhpVersion>,
  mariadb: Option<Child>,
  recovered_mariadb_pid: Option<u32>,
  last_log_rotation_check: Option<Instant>,
}

impl ServiceSupervisor {
  pub fn new(paths: AppPaths, runtimes: RuntimePaths, ports: ServicePorts) -> Self {
    #[cfg(unix)]
    let ingress_ports = (ports != ServicePorts::system()).then_some(ServicePorts::system());
    #[cfg(windows)]
    let ingress_ports = None;
    let recovered_mariadb_pid = recover_mariadb_pid(&paths, &runtimes, ports.mariadb);
    Self {
      paths,
      runtimes,
      ports,
      ingress_ports,
      dnsmasq: None,
      nginx: None,
      php_fpm: HashMap::new(),
      expected_php_versions: BTreeSet::new(),
      mariadb: None,
      recovered_mariadb_pid,
      last_log_rotation_check: None,
    }
  }

  //2026.12.29 by codex, a live pool can still use the previous patch after an install.
  pub fn php_runtime_usage(&mut self, sites: &[Site]) -> Result<HashMap<PathBuf, Vec<String>>> {
    let mut by_version = BTreeMap::<_, Vec<String>>::new();
    for site in sites {
      if let Some(version) = &site.php_version {
        by_version
          .entry(version.clone())
          .or_default()
          .push(site.domain.clone());
      }
    }
    let mut usage = HashMap::<_, Vec<String>>::new();
    for (version, process) in &mut self.php_fpm {
      if process.child.try_wait()?.is_none() {
        let domains = by_version.remove(version).unwrap_or_default();
        usage
          .entry(process.runtime.clone())
          .or_default()
          .extend(domains);
      }
    }
    for (version, domains) in by_version {
      if let Some(runtime) = self.runtimes.find_php(&version)? {
        usage.entry(runtime).or_default().extend(domains);
      }
    }
    Ok(usage)
  }

  pub fn set_mariadb_runtime(&mut self, runtime: PathBuf) {
    self.runtimes.mariadb = runtime;
    self.recovered_mariadb_pid =
      recover_mariadb_pid(&self.paths, &self.runtimes, self.ports.mariadb);
  }

  pub fn status(&mut self) -> AgentStatus {
    #[cfg(unix)]
    let mut dns = child_state(&mut self.dnsmasq, dnsmasq_binary(&self.runtimes.dnsmasq));
    #[cfg(windows)]
    let mut dns = if self.nginx.is_some() {
      ServiceState::Running
    } else {
      ServiceState::Installed
    };
    let mut nginx = child_state(&mut self.nginx, nginx_binary(&self.runtimes.nginx));
    if let Some(ports) = self.ingress_ports {
      if dns == ServiceState::Running && !dns_ingress_ready(ports.dns) {
        dns = ServiceState::Failed;
      }
      if nginx == ServiceState::Running && !http_ingress_ready(ports.http) {
        nginx = ServiceState::Failed;
      }
      if nginx == ServiceState::Running && !http_ingress_ready(ports.https) {
        nginx = ServiceState::Failed;
      }
    }

    AgentStatus {
      protocol_version: PROTOCOL_VERSION,
      agent_version: env!("CARGO_PKG_VERSION").to_owned(),
      dns,
      nginx,
      php_fpm: php_fpm_state(
        &mut self.php_fpm,
        &self.expected_php_versions,
        &self.runtimes,
      ),
      php_fpm_pools: Vec::new(),
      mariadb: mariadb_state(
        &mut self.mariadb,
        &mut self.recovered_mariadb_pid,
        &self.paths,
        &self.runtimes,
        self.ports.mariadb,
      ),
    }
  }

  pub async fn diagnose_site(&mut self, site: &Site) -> SiteDiagnosticReport {
    let status = self.status();
    let diagnostic_ports = self.ingress_ports.unwrap_or(self.ports);
    let mut checks = Vec::new();

    checks.push(site_diagnostic_check(
      SiteDiagnosticCheckKind::Site,
      if site.enabled {
        SiteDiagnosticStatus::Passed
      } else {
        SiteDiagnosticStatus::Warning
      },
      Some(if site.enabled { "Enabled" } else { "Disabled" }.to_owned()),
    ));
    checks.push(path_diagnostic_check(
      SiteDiagnosticCheckKind::ProjectFolder,
      &site.project_path,
    ));
    checks.push(path_diagnostic_check(
      SiteDiagnosticCheckKind::DocumentRoot,
      &site.document_root,
    ));

    checks.push(match resolve_site_domain(&site.domain).await {
      Ok(addresses) if addresses.iter().any(std::net::IpAddr::is_loopback) => {
        site_diagnostic_check(
          SiteDiagnosticCheckKind::Dns,
          if status.dns == ServiceState::Running {
            SiteDiagnosticStatus::Passed
          } else {
            SiteDiagnosticStatus::Warning
          },
          Some(format!(
            "Loopback resolution available · DNS ingress 127.0.0.1:{} {}",
            diagnostic_ports.dns,
            if status.dns == ServiceState::Running {
              "available"
            } else {
              "not confirmed"
            }
          )),
        )
      }
      Ok(addresses) => site_diagnostic_check(
        SiteDiagnosticCheckKind::Dns,
        SiteDiagnosticStatus::Failed,
        (!addresses.is_empty()).then(|| {
          addresses
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
        }),
      ),
      Err(_) => site_diagnostic_check(
        SiteDiagnosticCheckKind::Dns,
        SiteDiagnosticStatus::Failed,
        Some(format!(
          "Resolution failed · DNS ingress 127.0.0.1:{} {}",
          diagnostic_ports.dns,
          if status.dns == ServiceState::Running {
            "available"
          } else {
            "unavailable"
          }
        )),
      ),
    });

    let site_config = self.paths.sites.join(format!("{}.conf", site.domain));
    let nginx_running = status.nginx == ServiceState::Running;
    let nginx_status = if !site_config.is_file() {
      SiteDiagnosticStatus::Failed
    } else if nginx_running {
      SiteDiagnosticStatus::Passed
    } else if status.nginx == ServiceState::Failed {
      SiteDiagnosticStatus::Failed
    } else {
      SiteDiagnosticStatus::Warning
    };
    let nginx_detail = if !site_config.is_file() {
      "Site config missing".to_owned()
    } else if nginx_running {
      format!("127.0.0.1:{} · config available", diagnostic_ports.http)
    } else if status.nginx == ServiceState::Failed {
      "Service or system ingress unavailable · config available".to_owned()
    } else {
      "Service stopped · config available".to_owned()
    };
    checks.push(site_diagnostic_check(
      SiteDiagnosticCheckKind::Nginx,
      nginx_status,
      Some(nginx_detail),
    ));

    checks.push(if nginx_running {
      match probe_site_http(diagnostic_ports.http, &site.domain).await {
        Ok(probe) if probe.default_server => site_diagnostic_check(
          SiteDiagnosticCheckKind::Http,
          SiteDiagnosticStatus::Failed,
          Some(format!("HTTP {} · default server", probe.status_code)),
        ),
        Ok(probe) => site_diagnostic_check(
          SiteDiagnosticCheckKind::Http,
          if probe.status_code >= 500 {
            SiteDiagnosticStatus::Failed
          } else if probe.status_code >= 400 {
            SiteDiagnosticStatus::Warning
          } else {
            SiteDiagnosticStatus::Passed
          },
          Some(format!("HTTP {}", probe.status_code)),
        ),
        Err(_) => site_diagnostic_check(
          SiteDiagnosticCheckKind::Http,
          SiteDiagnosticStatus::Failed,
          None,
        ),
      }
    } else {
      site_diagnostic_check(
        SiteDiagnosticCheckKind::Http,
        SiteDiagnosticStatus::Warning,
        Some("Nginx stopped".to_owned()),
      )
    });

    checks.push(if site.secured {
      let certificate = self
        .paths
        .config
        .join("tls/sites")
        .join(format!("{}.crt", site.domain));
      let private_key = certificate.with_extension("key");
      let listener_ready = tcp_listener_ready(diagnostic_ports.https).await;
      if certificate.is_file() && private_key.is_file() && listener_ready {
        site_diagnostic_check(
          SiteDiagnosticCheckKind::Https,
          SiteDiagnosticStatus::Passed,
          Some(format!(
            "Certificate available · 127.0.0.1:{}",
            diagnostic_ports.https
          )),
        )
      } else {
        let mut missing = Vec::new();
        if !certificate.is_file() || !private_key.is_file() {
          missing.push("certificate");
        }
        if !listener_ready {
          missing.push("listener");
        }
        site_diagnostic_check(
          SiteDiagnosticCheckKind::Https,
          if nginx_running {
            SiteDiagnosticStatus::Failed
          } else {
            SiteDiagnosticStatus::Warning
          },
          Some(format!("Missing {}", missing.join(" and "))),
        )
      }
    } else {
      site_diagnostic_check(
        SiteDiagnosticCheckKind::Https,
        SiteDiagnosticStatus::Passed,
        Some("Disabled".to_owned()),
      )
    });

    checks.push(match &site.php_version {
      None => site_diagnostic_check(
        SiteDiagnosticCheckKind::Php,
        SiteDiagnosticStatus::Passed,
        Some("Static Site".to_owned()),
      ),
      Some(version) => match self.runtimes.resolve_php(version) {
        Err(_) => site_diagnostic_check(
          SiteDiagnosticCheckKind::Php,
          SiteDiagnosticStatus::Failed,
          Some(format!("PHP {version} · Runtime missing")),
        ),
        Ok(_) if status.php_fpm != ServiceState::Running => site_diagnostic_check(
          SiteDiagnosticCheckKind::Php,
          SiteDiagnosticStatus::Warning,
          Some(format!("PHP {version} · service stopped")),
        ),
        Ok(_) => {
          let ready = match php_fastcgi_endpoint(&self.paths, version) {
            Ok(endpoint) => fastcgi_endpoint_ready(&endpoint).await,
            Err(_) => false,
          };
          site_diagnostic_check(
            SiteDiagnosticCheckKind::Php,
            if ready {
              SiteDiagnosticStatus::Passed
            } else {
              SiteDiagnosticStatus::Failed
            },
            Some(format!("PHP {version} · FastCGI")),
          )
        }
      },
    });

    checks.push(match self.mariadb_settings() {
      Ok(settings) if status.mariadb == ServiceState::Running => site_diagnostic_check(
        SiteDiagnosticCheckKind::MariaDb,
        SiteDiagnosticStatus::Passed,
        Some(format!("Managed · 127.0.0.1:{}", settings.port)),
      ),
      Ok(settings) if external_mariadb_connection_ready(&self.paths, &settings) => {
        site_diagnostic_check(
          SiteDiagnosticCheckKind::MariaDb,
          SiteDiagnosticStatus::Passed,
          Some("System · local connection available".to_owned()),
        )
      }
      Ok(_) => site_diagnostic_check(
        SiteDiagnosticCheckKind::MariaDb,
        SiteDiagnosticStatus::Warning,
        Some("No local connection detected".to_owned()),
      ),
      Err(_) => site_diagnostic_check(
        SiteDiagnosticCheckKind::MariaDb,
        SiteDiagnosticStatus::Warning,
        Some("Settings unavailable".to_owned()),
      ),
    });

    SiteDiagnosticReport {
      site_id: site.id,
      site_name: site.name.clone(),
      domain: site.domain.clone(),
      checks,
      recent_logs: collect_site_diagnostic_logs(&self.paths, site),
    }
  }

  pub async fn php_fpm_pool_statuses(&self, sites: &[Site]) -> Vec<PhpFpmPoolStatus> {
    let mut queries = Vec::new();
    for version in &self.expected_php_versions {
      let Some(site) = sites
        .iter()
        .find(|site| site.enabled && site.php_version.as_ref() == Some(version))
      else {
        continue;
      };
      queries.push(async move {
        match query_php_fpm_status(self.ports.http, &site.domain, version).await {
          Ok(status) => Some(status),
          Err(error) => {
            eprintln!("unable to read PHP {version} FPM status: {error:#}");
            None
          }
        }
      });
    }
    //2026.10.04 modify by codex, reason: overlap independent pool queries with bounded connections while retaining version order and cancellation.
    stream::iter(queries)
      .buffered(4)
      .filter_map(|status| async move { status })
      .collect()
      .await
  }

  pub const fn supports_php_fpm_pool_statuses(&self) -> bool {
    cfg!(unix)
  }

  pub fn rotate_logs_if_due(&mut self) -> Result<()> {
    let now = Instant::now();
    if self
      .last_log_rotation_check
      .is_some_and(|last| now.duration_since(last) < LOG_ROTATION_CHECK_INTERVAL)
    {
      return Ok(());
    }
    self.last_log_rotation_check = Some(now);
    rotate_managed_logs(&self.paths, MANAGED_LOG_MAX_BYTES, MANAGED_LOG_RETENTION)
  }

  pub async fn start_mariadb(&mut self) -> Result<()> {
    if self.mariadb.is_some() || self.recovered_mariadb_running() {
      bail!("fabDev MariaDB is already running");
    }
    let server = mariadb_server_binary(&self.runtimes.mariadb);
    if !server.is_file() {
      bail!("fabDev MariaDB Runtime is not installed");
    }
    let settings = self.mariadb_settings()?;
    ensure_tcp_port_available(settings.port, "MariaDB")?;

    let config =
      generate_mariadb_config_with_settings(&self.paths, &self.runtimes.mariadb, &settings)?;
    if !config.data.join("mysql").is_dir() {
      initialize_mariadb(&self.runtimes.mariadb, &config).await?;
    }
    remove_file_if_exists(&config.pid)?;
    remove_file_if_exists(&config.socket)?;
    self.recovered_mariadb_pid = None;
    self.mariadb = Some(spawn_service(
      server,
      [format!("--defaults-file={}", config.config.display())],
      self.paths.logs.join("mariadb-process.log"),
    )?);
    #[cfg(unix)]
    if let Err(error) = wait_for_path(&config.socket, Duration::from_secs(10)).await {
      let _ = self.stop_mariadb().await;
      return Err(error.context("fabDev MariaDB did not create its Unix Socket"));
    }
    if let Err(error) = wait_for_tcp_port(settings.port, Duration::from_secs(10)).await {
      let _ = self.stop_mariadb().await;
      return Err(error.context("fabDev MariaDB did not become ready"));
    }
    Ok(())
  }

  pub async fn stop_mariadb(&mut self) -> Result<()> {
    let mut errors = Vec::new();
    collect_stop_error(
      &mut errors,
      "MariaDB child process",
      stop_child(&mut self.mariadb).await,
    );
    #[cfg(unix)]
    if let Some(pid) = self.recovered_mariadb_pid.take() {
      collect_stop_error(
        &mut errors,
        "recovered MariaDB process",
        stop_process(pid, "recovered fabDev MariaDB").await,
      );
    }
    #[cfg(not(unix))]
    {
      self.recovered_mariadb_pid = None;
    }
    collect_stop_error(
      &mut errors,
      "untracked MariaDB processes",
      stop_untracked_mariadb_processes(&self.paths, &self.runtimes).await,
    );
    let service = self.paths.services.join("mariadb");
    collect_stop_error(
      &mut errors,
      "MariaDB PID file",
      remove_file_if_exists(&service.join("mariadb.pid")),
    );
    collect_stop_error(
      &mut errors,
      "MariaDB Socket",
      remove_file_if_exists(&service.join("mariadb.sock")),
    );
    finish_stop(errors)
  }

  pub async fn start_mariadb_and_remember(&mut self) -> Result<()> {
    if matches!(self.status().mariadb, ServiceState::Running) {
      save_mariadb_desired_state(&self.paths, true)?;
      return self.refresh_php_mariadb_connection().await;
    }
    let previous_state = load_mariadb_desired_state(&self.paths)?;
    save_mariadb_desired_state(&self.paths, true)?;
    if let Err(error) = self.start_mariadb().await {
      let _ = save_mariadb_desired_state(&self.paths, previous_state);
      return Err(error);
    }
    if let Err(error) = self.refresh_php_mariadb_connection().await {
      let _ = self.stop_mariadb().await;
      let _ = self.refresh_php_mariadb_connection().await;
      let _ = save_mariadb_desired_state(&self.paths, previous_state);
      return Err(error);
    }
    Ok(())
  }

  pub async fn stop_mariadb_and_remember(&mut self) -> Result<()> {
    let previous_state = load_mariadb_desired_state(&self.paths)?;
    save_mariadb_desired_state(&self.paths, false)?;
    if let Err(error) = self.stop_mariadb().await {
      let _ = save_mariadb_desired_state(&self.paths, previous_state);
      return Err(error);
    }
    self.refresh_php_mariadb_connection().await
  }

  pub async fn restore_mariadb_last_state(&mut self) -> Result<()> {
    if !load_mariadb_desired_state(&self.paths)? {
      return Ok(());
    }
    if matches!(self.status().mariadb, ServiceState::Running) {
      return self.refresh_php_mariadb_connection().await;
    }
    if !mariadb_server_binary(&self.runtimes.mariadb).is_file() {
      return Ok(());
    }
    self.start_mariadb().await?;
    self.refresh_php_mariadb_connection().await
  }

  pub fn remember_mariadb_stopped(&self) -> Result<()> {
    save_mariadb_desired_state(&self.paths, false)
  }

  pub fn mariadb_settings(&self) -> Result<MariaDbSettings> {
    load_mariadb_settings(&self.paths, self.ports.mariadb)
  }

  fn recovered_mariadb_running(&mut self) -> bool {
    recovered_process_running(
      &mut self.recovered_mariadb_pid,
      &self.paths,
      &self.runtimes,
      self.ports.mariadb,
    )
  }

  pub fn save_mariadb_settings(&mut self, settings: MariaDbSettings) -> Result<MariaDbSettings> {
    if self.mariadb.is_some() || self.recovered_mariadb_running() {
      bail!("stop MariaDB before changing its settings");
    }
    let settings = validate_mariadb_settings(settings)?;
    save_mariadb_settings_file(&self.paths, &settings)?;
    Ok(settings)
  }

  pub async fn save_mariadb_settings_and_apply(
    &mut self,
    settings: MariaDbSettings,
  ) -> Result<MariaDbSettings> {
    let previous = self.mariadb_settings()?;
    let settings = self.save_mariadb_settings(settings)?;
    if let Err(error) = self.refresh_php_mariadb_connection().await {
      save_mariadb_settings_file(&self.paths, &previous)?;
      let _ = self.refresh_php_mariadb_connection().await;
      return Err(error.context("unable to apply MariaDB connection to PHP-FPM"));
    }
    Ok(settings)
  }

  pub async fn refresh_php_mariadb_connection(&mut self) -> Result<()> {
    let active_versions = self.expected_php_versions.clone();
    let installed_versions = self.runtimes.installed_php_versions();
    for version in installed_versions.difference(&active_versions) {
      generate_php_config(&self.paths, &self.runtimes, version)
        .with_context(|| format!("unable to refresh inactive PHP {version} MariaDB connection"))?;
    }
    if active_versions.is_empty() {
      return Ok(());
    }
    self
      .restart_php_versions(&active_versions)
      .await
      .context("unable to apply the automatic MariaDB connection to PHP-FPM")
  }

  pub fn read_mariadb_config(&self) -> Result<(String, String)> {
    let path = ensure_mariadb_custom_config(&self.paths)?;
    let contents = std::fs::read_to_string(&path)
      .with_context(|| format!("unable to read MariaDB configuration: {}", path.display()))?;
    Ok((mariadb_config_filename().to_owned(), contents))
  }

  pub fn save_mariadb_config(&mut self, contents: &str) -> Result<(String, String)> {
    if self.mariadb.is_some() || self.recovered_mariadb_running() {
      bail!("stop MariaDB before changing its configuration");
    }
    validate_mariadb_custom_config(contents)?;

    let server = mariadb_server_binary(&self.runtimes.mariadb);
    if !server.is_file() {
      bail!("fabDev MariaDB Runtime is not installed");
    }
    let settings = self.mariadb_settings()?;
    let staging = self
      .paths
      .config
      .join("mariadb")
      .join(format!(".{}.validating", mariadb_config_filename()));
    if let Some(parent) = staging.parent() {
      std::fs::create_dir_all(parent)?;
    }
    let rendered = render_mariadb_config(&self.paths, &self.runtimes.mariadb, &settings, contents);
    std::fs::write(&staging, rendered).with_context(|| {
      format!(
        "unable to stage MariaDB configuration: {}",
        staging.display()
      )
    })?;
    let validation = run_check(
      server,
      [
        format!("--defaults-file={}", staging.display()),
        "--verbose".to_owned(),
        "--help".to_owned(),
      ],
      "MariaDB",
    );
    let _ = std::fs::remove_file(&staging);
    validation?;

    save_mariadb_custom_config(&self.paths, contents)?;
    Ok((mariadb_config_filename().to_owned(), contents.to_owned()))
  }

  pub async fn set_mariadb_root_password(
    &mut self,
    current_password: &str,
    new_password: &str,
  ) -> Result<()> {
    if new_password.is_empty() || new_password.len() > 256 || new_password.contains('\0') {
      bail!("MariaDB root password must contain between 1 and 256 bytes");
    }
    if current_password.len() > 256 || current_password.contains('\0') {
      bail!("current MariaDB root password is invalid");
    }

    let child_running = match self.mariadb.as_mut() {
      Some(child) => child.try_wait()?.is_none(),
      None => false,
    };
    if !child_running && !self.recovered_mariadb_running() {
      bail!("start MariaDB before changing the root password");
    }

    let client = mariadb_client_binary(&self.runtimes.mariadb);
    if !client.is_file() {
      bail!(
        "fabDev MariaDB Runtime does not contain the MariaDB client: {}",
        client.display()
      );
    }
    let settings = self.mariadb_settings()?;
    let arguments = vec![
      "--no-defaults".to_owned(),
      "--user=root".to_owned(),
      "--connect-timeout=5".to_owned(),
      "--batch".to_owned(),
      "--skip-column-names".to_owned(),
      "--protocol=tcp".to_owned(),
      "--host=127.0.0.1".to_owned(),
      format!("--port={}", settings.port),
    ];

    let statement = mariadb_password_statement(new_password);
    let mut command = Command::new(&client);
    command
      .args(arguments)
      .stdin(Stdio::piped())
      .stdout(Stdio::null())
      .stderr(Stdio::piped());
    if !current_password.is_empty() {
      command.env("MYSQL_PWD", current_password);
    }
    let mut child = command
      .spawn()
      .with_context(|| format!("unable to run MariaDB client: {}", client.display()))?;
    child
      .stdin
      .take()
      .context("unable to open MariaDB client input")?
      .write_all(statement.as_bytes())
      .await?;
    let output = child.wait_with_output().await?;
    if !output.status.success() {
      bail!(mariadb_password_error(&output.stderr));
    }
    Ok(())
  }

  pub async fn shutdown(&mut self) -> Result<()> {
    let mut errors = Vec::new();
    collect_stop_error(&mut errors, "Web services", self.stop_all().await);
    collect_stop_error(&mut errors, "MariaDB", self.stop_mariadb().await);
    finish_stop(errors)
  }

  pub async fn start_all(&mut self, sites: &[Site]) -> Result<()> {
    if self.dnsmasq.is_some() || self.nginx.is_some() || !self.php_fpm.is_empty() {
      bail!("one or more fabDev services are already running");
    }
    if !self.runtimes.base_services_installed() {
      bail!("required domain routing or Nginx Runtime is not installed");
    }
    rotate_managed_logs(&self.paths, MANAGED_LOG_MAX_BYTES, MANAGED_LOG_RETENTION)?;
    self.last_log_rotation_check = Some(Instant::now());
    self.sync_site_domains(sites).await?;

    let configs = generate_configs(&self.paths, &self.runtimes, self.ports, sites)?;
    validate_configs(&self.runtimes, &configs)?;
    stop_untracked_web_processes(&self.paths, &self.runtimes).await?;
    remove_web_service_artifacts(&self.paths)?;

    if let Err(error) = self.start_validated(&configs).await {
      let _ = self.stop_all().await;
      return Err(error);
    }
    if let Some(ports) = self.ingress_ports {
      if let Err(error) = wait_for_ingress(ports, Duration::from_secs(5)).await {
        let _ = self.stop_all().await;
        return Err(error);
      }
    }
    Ok(())
  }

  pub async fn sync_site_domains(&self, sites: &[Site]) -> Result<()> {
    #[cfg(unix)]
    {
      let _ = sites;
      Ok(())
    }

    #[cfg(windows)]
    {
      let executable = std::env::current_exe().context("unable to locate fabDev Agent")?;
      let helper = executable
        .parent()
        .context("fabDev Agent executable has no parent directory")?
        .join("fabdev-windows-helper.exe");
      if !helper.is_file() {
        bail!("fabDev Windows Helper is not bundled: {}", helper.display());
      }
      let domains = sites
        .iter()
        .filter(|site| site.enabled)
        .map(|site| site.domain.as_str());
      let status = Command::new(&helper)
        .arg("sync-hosts")
        .args(domains)
        .status()
        .await
        .with_context(|| format!("unable to start Windows Helper: {}", helper.display()))?;
      if !status.success() {
        bail!("Windows Helper could not synchronize .test domains");
      }
      Ok(())
    }
  }

  async fn start_validated(&mut self, configs: &GeneratedConfigs) -> Result<()> {
    #[cfg(unix)]
    {
      self.dnsmasq = Some(spawn_service(
        dnsmasq_binary(&self.runtimes.dnsmasq),
        [
          "--keep-in-foreground".to_owned(),
          format!("--conf-file={}", configs.dnsmasq.display()),
        ],
        self.paths.logs.join("dnsmasq-process.log"),
      )?);
    }

    for config in &configs.php {
      let child = spawn_php_fpm(config, &self.paths.logs)?;
      self.php_fpm.insert(config.version.clone(), child);
      self.expected_php_versions.insert(config.version.clone());
    }
    for config in &configs.php {
      wait_for_fastcgi(&config.fastcgi_endpoint, Duration::from_secs(5)).await?;
    }
    self.nginx = Some(spawn_service(
      nginx_binary(&self.runtimes.nginx),
      [
        "-p".to_owned(),
        format!("{}/", self.runtimes.nginx.display()),
        "-c".to_owned(),
        configs.nginx.to_string_lossy().into_owned(),
        "-g".to_owned(),
        "daemon off;".to_owned(),
      ],
      self.paths.logs.join("nginx-process.log"),
    )?);
    Ok(())
  }

  pub async fn stop_all(&mut self) -> Result<()> {
    let mut errors = Vec::new();
    collect_stop_error(
      &mut errors,
      "Nginx child process",
      stop_child(&mut self.nginx).await,
    );
    let php_versions = self
      .php_fpm
      .keys()
      .cloned()
      .chain(self.expected_php_versions.iter().cloned())
      .collect::<BTreeSet<_>>();
    for version in &php_versions {
      let mut child = self.php_fpm.remove(version).map(|process| process.child);
      collect_stop_error(
        &mut errors,
        &format!("PHP {version} child process"),
        stop_child(&mut child).await,
      );
    }
    self.expected_php_versions.clear();
    collect_stop_error(
      &mut errors,
      "dnsmasq child process",
      stop_child(&mut self.dnsmasq).await,
    );
    collect_stop_error(
      &mut errors,
      "untracked Web processes",
      stop_untracked_web_processes(&self.paths, &self.runtimes).await,
    );
    collect_stop_error(
      &mut errors,
      "Web service PID and Socket files",
      remove_web_service_artifacts(&self.paths),
    );
    finish_stop(errors)
  }

  pub async fn remove_site_config(&mut self, site: &Site, remaining_sites: &[Site]) -> Result<()> {
    let domain = normalize_domain(&site.domain).context("invalid Site domain in registry")?;
    if domain != site.domain {
      bail!("Site domain is not normalized: {}", site.domain);
    }

    let config_path = self.paths.sites.join(format!("{domain}.conf"));
    let existing_config = match std::fs::read(&config_path) {
      Ok(config) => Some(config),
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
      Err(error) => return Err(error.into()),
    };
    if existing_config.is_some() {
      std::fs::remove_file(&config_path)
        .with_context(|| format!("unable to remove Site config at {}", config_path.display()))?;
    }

    let nginx_running = existing_config.is_some() && self.nginx_running();
    let nginx_reload_drain = self.nginx_reload_drain(nginx_running);
    if nginx_running {
      let nginx_config = self.paths.services.join("nginx/nginx.conf");
      let reload_result = validate_nginx_config(&self.runtimes, &nginx_config)
        .and_then(|()| reload_nginx(&self.runtimes, &nginx_config));
      if let Err(error) = reload_result {
        restore_site_config(&config_path, existing_config)?;
        let _ = reload_nginx(&self.runtimes, &nginx_config);
        return Err(error.context("unable to apply Site removal to Nginx"));
      }
      if let Err(error) =
        wait_for_default_server(self.ports.http, &site.domain, Duration::from_secs(3)).await
      {
        restore_site_config(&config_path, existing_config)?;
        let _ = reload_nginx(&self.runtimes, &nginx_config);
        return Err(error.context("Nginx did not finish applying Site removal"));
      }
    }

    if let Some(version) = &site.php_version {
      let version_still_used = remaining_sites
        .iter()
        .any(|remaining| remaining.enabled && remaining.php_version.as_ref() == Some(version));
      if !version_still_used {
        let _ = self
          .stop_php_version_after_nginx_reload(version, &nginx_reload_drain)
          .await;
      }
    }
    if site.secured {
      remove_site_certificate(&self.paths, &site.domain)?;
    }
    Ok(())
  }

  pub async fn add_site_config(&mut self, site: &Site) -> Result<()> {
    self.paths.ensure()?;
    let php_config = site
      .php_version
      .as_ref()
      .map(|version| generate_php_config(&self.paths, &self.runtimes, version))
      .transpose()?;
    let (config_path, rendered_config) =
      render_site_config(&self.paths, &self.runtimes, self.ports, site)?;
    let existing_config = match std::fs::read(&config_path) {
      Ok(config) => Some(config),
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
      Err(error) => return Err(error.into()),
    };
    std::fs::write(&config_path, rendered_config)
      .with_context(|| format!("unable to write Site config at {}", config_path.display()))?;

    let nginx_running = self.nginx_running();
    if nginx_running {
      let php_started = match &php_config {
        Some(config) => {
          validate_php_config(config)?;
          match self.ensure_php_version_running(config).await {
            Ok(started) => started,
            Err(error) => {
              restore_site_config(&config_path, existing_config)?;
              return Err(error.context("unable to start Site PHP-FPM Runtime"));
            }
          }
        }
        None => false,
      };
      let nginx_config = self.paths.services.join("nginx/nginx.conf");
      let reload_result = validate_nginx_config(&self.runtimes, &nginx_config)
        .and_then(|()| reload_nginx(&self.runtimes, &nginx_config));
      if let Err(error) = reload_result {
        restore_site_config(&config_path, existing_config)?;
        let _ = reload_nginx(&self.runtimes, &nginx_config);
        if php_started {
          if let Some(version) = &site.php_version {
            let _ = self.stop_php_version(version).await;
          }
        }
        return Err(error.context("unable to apply Site addition to Nginx"));
      }
    }
    Ok(())
  }

  pub async fn apply_site_config_batch(
    &mut self,
    previous_sites: &[Site],
    updated_sites: &[Site],
    all_sites_before_update: &[Site],
    all_sites_after_update: &[Site],
  ) -> Result<()> {
    if previous_sites == updated_sites {
      return Ok(());
    }

    self.paths.ensure()?;
    let mut affected_paths = BTreeSet::new();
    for site in previous_sites.iter().chain(updated_sites) {
      let domain = normalize_domain(&site.domain).context("invalid Site domain in registry")?;
      if domain != site.domain {
        bail!("Site domain is not normalized: {}", site.domain);
      }
      affected_paths.insert(self.paths.sites.join(format!("{domain}.conf")));
    }

    let php_versions = updated_sites
      .iter()
      .filter_map(|site| site.php_version.clone())
      .collect::<BTreeSet<_>>();
    let php_configs = php_versions
      .iter()
      .map(|version| generate_php_config(&self.paths, &self.runtimes, version))
      .collect::<Result<Vec<_>>>()?;

    let new_certificate_domains = updated_sites
      .iter()
      .filter(|site| site.secured)
      .filter(|site| {
        let directory = self.paths.config.join("tls/sites");
        !directory.join(format!("{}.crt", site.domain)).is_file()
          || !directory.join(format!("{}.key", site.domain)).is_file()
      })
      .map(|site| site.domain.clone())
      .collect::<BTreeSet<_>>();
    let rendered_configs = match updated_sites
      .iter()
      .map(|site| render_site_config(&self.paths, &self.runtimes, self.ports, site))
      .collect::<Result<Vec<_>>>()
    {
      Ok(configs) => configs,
      Err(error) => {
        remove_new_site_certificates(&self.paths, &new_certificate_domains);
        return Err(error.context("unable to render Site configuration batch"));
      }
    };

    let nginx_running = self.nginx_running();
    let nginx_reload_drain = self.nginx_reload_drain(nginx_running);
    let mut started_php_versions = BTreeSet::new();
    if nginx_running {
      for config in &php_configs {
        if let Err(error) = validate_php_config(config) {
          remove_new_site_certificates(&self.paths, &new_certificate_domains);
          return Err(error.context("invalid Site PHP-FPM configuration"));
        }
        match self.ensure_php_version_running(config).await {
          Ok(true) => {
            started_php_versions.insert(config.version.clone());
          }
          Ok(false) => {}
          Err(error) => {
            remove_new_site_certificates(&self.paths, &new_certificate_domains);
            self
              .stop_unused_started_php_versions(&started_php_versions, all_sites_before_update)
              .await;
            return Err(error.context("unable to start Site PHP-FPM Runtime batch"));
          }
        }
      }
    }

    let nginx_config = self.paths.services.join("nginx/nginx.conf");
    let apply_result =
      apply_site_config_files(&affected_paths, &rendered_configs, nginx_running, || {
        validate_nginx_config(&self.runtimes, &nginx_config)
          .and_then(|()| reload_nginx(&self.runtimes, &nginx_config))
      });
    if let Err(error) = apply_result {
      remove_new_site_certificates(&self.paths, &new_certificate_domains);
      self
        .stop_unused_started_php_versions(&started_php_versions, all_sites_before_update)
        .await;
      return Err(error.context("unable to apply Site configuration batch to Nginx"));
    }

    let updated_secured_domains = updated_sites
      .iter()
      .filter(|site| site.secured)
      .map(|site| site.domain.as_str())
      .collect::<BTreeSet<_>>();
    for site in previous_sites
      .iter()
      .filter(|site| site.secured && !updated_secured_domains.contains(site.domain.as_str()))
    {
      if let Err(error) = remove_site_certificate(&self.paths, &site.domain) {
        eprintln!(
          "unable to remove obsolete Site certificate for {}: {error:#}",
          site.domain
        );
      }
    }

    let previous_php_versions = previous_sites
      .iter()
      .filter_map(|site| site.php_version.clone())
      .collect::<BTreeSet<_>>();
    for version in previous_php_versions {
      let version_still_used = all_sites_after_update
        .iter()
        .any(|site| site.enabled && site.php_version.as_ref() == Some(&version));
      if !version_still_used {
        let _ = self
          .stop_php_version_after_nginx_reload(&version, &nginx_reload_drain)
          .await;
      }
    }
    Ok(())
  }

  async fn stop_unused_started_php_versions(
    &mut self,
    versions: &BTreeSet<PhpVersion>,
    sites: &[Site],
  ) {
    for version in versions {
      let version_was_used = sites
        .iter()
        .any(|site| site.enabled && site.php_version.as_ref() == Some(version));
      if !version_was_used {
        let _ = self.stop_php_version(version).await;
      }
    }
  }

  pub async fn update_site_config(&mut self, previous: &Site, updated: &Site) -> Result<()> {
    if previous.domain == updated.domain
      && previous.project_path == updated.project_path
      && previous.document_root == updated.document_root
    {
      return Ok(());
    }

    self.paths.ensure()?;
    let previous_domain =
      normalize_domain(&previous.domain).context("invalid previous Site domain in registry")?;
    if previous_domain != previous.domain {
      bail!(
        "previous Site domain is not normalized: {}",
        previous.domain
      );
    }
    let previous_path = self.paths.sites.join(format!("{previous_domain}.conf"));
    let (updated_path, rendered_config) =
      render_site_config(&self.paths, &self.runtimes, self.ports, updated)?;
    let previous_config = match std::fs::read(&previous_path) {
      Ok(config) => Some(config),
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
      Err(error) => return Err(error.into()),
    };
    let updated_config = if updated_path == previous_path {
      previous_config.clone()
    } else {
      match std::fs::read(&updated_path) {
        Ok(config) => Some(config),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
      }
    };

    if let Err(error) = std::fs::write(&updated_path, rendered_config) {
      if previous.secured && previous.domain != updated.domain {
        let _ = remove_site_certificate(&self.paths, &updated.domain);
      }
      return Err(error)
        .with_context(|| format!("unable to write Site config at {}", updated_path.display()));
    }
    if updated_path != previous_path {
      if let Err(error) = remove_file_if_exists(&previous_path) {
        restore_site_config(&updated_path, updated_config)?;
        if previous.secured {
          let _ = remove_site_certificate(&self.paths, &updated.domain);
        }
        return Err(error).context("unable to remove previous Site config");
      }
    }

    let nginx_running = self.nginx_running();
    if nginx_running {
      let nginx_config = self.paths.services.join("nginx/nginx.conf");
      let reload_result = validate_nginx_config(&self.runtimes, &nginx_config)
        .and_then(|()| reload_nginx(&self.runtimes, &nginx_config));
      let apply_result = match reload_result {
        Ok(()) => {
          let updated_result = wait_for_site_http_config(
            self.ports.http,
            &updated.domain,
            updated.secured,
            Duration::from_secs(3),
          )
          .await;
          if updated_result.is_ok() && previous.domain != updated.domain {
            wait_for_default_server(self.ports.http, &previous.domain, Duration::from_secs(3)).await
          } else {
            updated_result
          }
        }
        Err(error) => Err(error),
      };
      if let Err(error) = apply_result {
        restore_site_config(&updated_path, updated_config)?;
        if updated_path != previous_path {
          restore_site_config(&previous_path, previous_config)?;
        }
        let _ = reload_nginx(&self.runtimes, &nginx_config);
        if previous.secured && previous.domain != updated.domain {
          let _ = remove_site_certificate(&self.paths, &updated.domain);
        }
        return Err(error.context("unable to apply Site update to Nginx"));
      }
    }

    if previous.secured && previous.domain != updated.domain {
      remove_site_certificate(&self.paths, &previous.domain)?;
    }
    Ok(())
  }

  pub async fn update_site_php_config(
    &mut self,
    previous: &Site,
    updated: &Site,
    sites_after_update: &[Site],
  ) -> Result<()> {
    if previous.php_version == updated.php_version {
      return Ok(());
    }
    self.paths.ensure()?;
    let php_config = updated
      .php_version
      .as_ref()
      .map(|version| generate_php_config(&self.paths, &self.runtimes, version))
      .transpose()?;
    let (config_path, rendered_config) =
      render_site_config(&self.paths, &self.runtimes, self.ports, updated)?;
    let existing_config = std::fs::read(&config_path)
      .with_context(|| format!("unable to read Site config at {}", config_path.display()))?;
    std::fs::write(&config_path, rendered_config)
      .with_context(|| format!("unable to write Site config at {}", config_path.display()))?;

    let nginx_running = self.nginx_running();
    let nginx_reload_drain = self.nginx_reload_drain(nginx_running);
    if nginx_running {
      let php_started = match &php_config {
        Some(config) => {
          if let Err(error) = validate_php_config(config) {
            std::fs::write(&config_path, &existing_config)?;
            return Err(error.context("invalid target PHP-FPM configuration"));
          }
          match self.ensure_php_version_running(config).await {
            Ok(started) => started,
            Err(error) => {
              std::fs::write(&config_path, &existing_config)?;
              return Err(error.context("unable to start target PHP-FPM Runtime"));
            }
          }
        }
        None => false,
      };
      let nginx_config = self.paths.services.join("nginx/nginx.conf");
      let reload_result = validate_nginx_config(&self.runtimes, &nginx_config)
        .and_then(|()| reload_nginx(&self.runtimes, &nginx_config));
      if let Err(error) = reload_result {
        std::fs::write(&config_path, &existing_config)?;
        let _ = reload_nginx(&self.runtimes, &nginx_config);
        if php_started {
          if let Some(version) = &updated.php_version {
            let _ = self.stop_php_version(version).await;
          }
        }
        return Err(error.context("unable to switch Site PHP Runtime in Nginx"));
      }
    }

    if let Some(previous_version) = &previous.php_version {
      let previous_still_used = sites_after_update
        .iter()
        .any(|site| site.enabled && site.php_version.as_ref() == Some(previous_version));
      if !previous_still_used {
        self
          .stop_php_version_after_nginx_reload(previous_version, &nginx_reload_drain)
          .await?;
      }
    }
    Ok(())
  }

  pub async fn sync_proxy_https(
    &mut self,
    connections: &[ProxyConnectionSettings],
    running_ids: &[String],
    _sites: &[Site],
  ) -> Result<()> {
    let directory = self.paths.services.join("nginx/proxies");
    std::fs::create_dir_all(&directory)?;
    let mut affected = std::fs::read_dir(&directory)?
      .map(|entry| entry.map(|entry| entry.path()))
      .collect::<std::io::Result<Vec<_>>>()?
      .into_iter()
      .filter(|path| {
        path
          .extension()
          .is_some_and(|extension| extension == "conf")
      })
      .collect::<BTreeSet<_>>();
    let mut rendered = Vec::new();
    for connection in connections.iter().filter(|connection| connection.secured) {
      let domain = normalize_domain(&connection.domain)?;
      let https_port = connection
        .https_port
        .context("Proxy HTTPS port is missing")?;
      if https_port < 1024
        || [self.ports.http, self.ports.https].contains(&https_port)
        || connections.iter().any(|other| {
          other.listen_port == https_port
            || (other.id != connection.id && other.secured && other.https_port == Some(https_port))
        })
      {
        bail!("Proxy HTTPS port {https_port} conflicts with another listener or is privileged");
      }
      if connection.listen_host != "127.0.0.1" || connection.listen_port < 1024 {
        bail!("Proxy HTTPS upstream must use a non-privileged loopback port");
      }
      if [self.ports.http, self.ports.https].contains(&connection.listen_port) {
        bail!("Proxy HTTP port conflicts with the shared Web service ingress");
      }
      let certificate = ensure_proxy_certificate(&self.paths, &domain)?;
      let location = if running_ids.contains(&connection.id) {
        format!(
          "    proxy_pass http://127.0.0.1:{};\n    proxy_http_version 1.1;\n    proxy_set_header Host $http_host;\n    proxy_set_header Connection \"\";\n    proxy_set_header X-Forwarded-Proto https;\n    proxy_request_buffering off;\n    proxy_buffering off;\n    proxy_redirect off;\n    proxy_read_timeout {}s;\n    proxy_send_timeout {}s;",
          connection.listen_port,
          connection.upstream_response_timeout_seconds,
          connection.upstream_response_timeout_seconds,
        )
      } else {
        "    return 503;".to_owned()
      };
      let contents = format!(
        "server {{\n  listen 127.0.0.1:{} ssl;\n  server_name {};\n  ssl_certificate \"{}\";\n  ssl_certificate_key \"{}\";\n  client_max_body_size 0;\n  location / {{\n{}\n  }}\n}}\n",
        https_port,
        domain,
        escape_nginx_quoted_value(&certificate.certificate.to_string_lossy()),
        escape_nginx_quoted_value(&certificate.private_key.to_string_lossy()),
        location,
      );
      let path = directory.join(format!("{domain}.conf"));
      affected.insert(path.clone());
      rendered.push((path, contents));
    }
    let revision = proxy_config_revision(&rendered);
    let nginx_config = self.paths.services.join("nginx/nginx.conf");
    if nginx_config.is_file() {
      affected.insert(nginx_config.clone());
      rendered.push((
        nginx_config.clone(),
        render_global_nginx_config(&self.paths, &self.runtimes, self.ports, &revision),
      ));
    }
    if affected.len() == rendered.len()
      && rendered.iter().all(|(path, contents)| {
        std::fs::read_to_string(path).is_ok_and(|existing| existing == *contents)
      })
    {
      return Ok(());
    }
    //2026.10.06 modify by codex, reason: apply independent loopback TLS ports and roll back failed route reloads.
    let nginx_running = self.nginx_running();
    let snapshots = affected
      .iter()
      .map(|path| {
        let contents = match std::fs::read(path) {
          Ok(contents) => Some(contents),
          Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
          Err(error) => return Err(error.into()),
        };
        Ok((path.clone(), contents))
      })
      .collect::<Result<Vec<_>>>()?;
    apply_site_config_files(&affected, &rendered, nginx_running, || {
      validate_nginx_config(&self.runtimes, &nginx_config)?;
      reload_nginx(&self.runtimes, &nginx_config)
    })?;
    if nginx_running {
      if let Err(error) = wait_for_proxy_revision(self.ports.http, &revision).await {
        for (path, contents) in snapshots {
          restore_site_config(&path, contents)?;
        }
        reload_nginx(&self.runtimes, &nginx_config)?;
        return Err(error);
      }
    }
    Ok(())
  }

  pub async fn update_site_https_config(&mut self, previous: &Site, updated: &Site) -> Result<()> {
    if previous.secured == updated.secured {
      return Ok(());
    }
    self.paths.ensure()?;
    let (config_path, rendered_config) =
      render_site_config(&self.paths, &self.runtimes, self.ports, updated)?;
    let existing_config = std::fs::read(&config_path)
      .with_context(|| format!("unable to read Site config at {}", config_path.display()))?;
    std::fs::write(&config_path, rendered_config)
      .with_context(|| format!("unable to write Site config at {}", config_path.display()))?;

    if self.nginx_running() {
      let nginx_config = self.paths.services.join("nginx/nginx.conf");
      let reload_result = validate_nginx_config(&self.runtimes, &nginx_config)
        .and_then(|()| reload_nginx(&self.runtimes, &nginx_config));
      let apply_result = match reload_result {
        Ok(()) => {
          wait_for_site_http_config(
            self.ports.http,
            &updated.domain,
            updated.secured,
            Duration::from_secs(3),
          )
          .await
        }
        Err(error) => Err(error),
      };
      if let Err(error) = apply_result {
        std::fs::write(&config_path, &existing_config)?;
        let _ = reload_nginx(&self.runtimes, &nginx_config);
        if updated.secured && !previous.secured {
          let _ = remove_site_certificate(&self.paths, &updated.domain);
        }
        return Err(error.context("unable to apply Site HTTPS setting to Nginx"));
      }
    }

    if !updated.secured {
      remove_site_certificate(&self.paths, &updated.domain)?;
    }
    Ok(())
  }

  fn editable_php_ini(&self, version: &PhpVersion) -> Result<PathBuf> {
    let managed = managed_php_ini_path(&self.paths, version);
    match generate_php_config(&self.paths, &self.runtimes, version) {
      Ok(_) => Ok(managed),
      //2026.12.29 by codex, A missing custom CA must not lock the user out of the INI editor.
      #[cfg(windows)]
      Err(error) if error.is::<fabdev_platform::php_trust::TrustError>() => Ok(managed),
      Err(error) => Err(error),
    }
  }

  pub fn read_php_ini(&self, version: &PhpVersion) -> Result<String> {
    std::fs::read_to_string(self.editable_php_ini(version)?)
      .with_context(|| format!("unable to read PHP {version} configuration"))
  }

  #[cfg(unix)]
  pub fn read_php_fpm_settings(&self, version: &PhpVersion) -> Result<u16> {
    self.runtimes.resolve_php(version)?;
    load_php_fpm_request_timeout(&self.paths, version)
  }

  #[cfg(not(unix))]
  pub fn read_php_fpm_settings(&self, _version: &PhpVersion) -> Result<u16> {
    bail!("PHP-FPM settings are only available on macOS")
  }

  #[cfg(any(windows, test))]
  pub fn read_php_fastcgi_settings(&self, version: &PhpVersion) -> Result<u8> {
    self.runtimes.resolve_php(version)?;
    load_windows_php_fastcgi_workers(&self.paths, version)
  }

  #[cfg(not(any(windows, test)))]
  pub fn read_php_fastcgi_settings(&self, _version: &PhpVersion) -> Result<u8> {
    bail!("PHP FastCGI settings are only available on Windows")
  }

  pub fn read_default_php_ini(&self) -> Result<String> {
    let path = ensure_default_php_ini_template(&self.paths, &self.runtimes)?;
    std::fs::read_to_string(&path).with_context(|| {
      format!(
        "unable to read default PHP configuration at {}",
        path.display()
      )
    })
  }

  pub fn save_default_php_ini(&self, contents: &str) -> Result<()> {
    validate_php_ini_contents(contents)?;
    let path = default_php_ini_path(&self.paths);
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, contents).with_context(|| {
      format!(
        "unable to save default PHP configuration at {}",
        path.display()
      )
    })
  }

  pub fn ensure_default_php_ini(&self) -> Result<()> {
    ensure_default_php_ini_template(&self.paths, &self.runtimes).map(|_| ())
  }

  pub fn initialize_empty_php_ini(&self, version: &PhpVersion) -> Result<()> {
    self.runtimes.resolve_php(version)?;
    let path = managed_php_ini_path(&self.paths, version);
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)?;
    }
    if !path.exists() {
      std::fs::write(&path, "")?;
    }
    generate_php_config(&self.paths, &self.runtimes, version).map(|_| ())
  }

  pub fn validate_php_runtime_install(
    &self,
    version: &PhpVersion,
    expected_patch_version: &str,
  ) -> Result<()> {
    self.runtimes.resolve_php(version)?;
    let managed_php_ini = managed_php_ini_path(&self.paths, version);
    if !managed_php_ini.exists() {
      if let Some(parent) = managed_php_ini.parent() {
        std::fs::create_dir_all(parent)?;
      }
      std::fs::write(&managed_php_ini, "")?;
    }
    let config = generate_php_config(&self.paths, &self.runtimes, version)?;
    validate_php_config(&config)?;
    validate_php_cli(&config, expected_patch_version)
  }

  pub fn read_erp_php_ini(&self, version: Option<&PhpVersion>) -> Result<String> {
    let Some(version) = version else {
      let template_path = ensure_default_php_ini_template(&self.paths, &self.runtimes)?;
      return std::fs::read_to_string(template_path)
        .context("unable to read legacy default php.ini");
    };

    let template = php_ini_template(version);
    let runtime = self.runtimes.resolve_php(version)?;
    let service = php_service_path(&self.paths, version);
    let mariadb_settings = self.mariadb_settings()?;
    let mariadb_socket = effective_mariadb_php_socket(&self.paths, &mariadb_settings);
    #[cfg(unix)]
    let extension_api = resolve_php_extension_api(&runtime)?;
    #[cfg(windows)]
    let extension_api = String::new();

    Ok(
      template
        .replace("@RUNTIME_ROOT@", runtime.to_string_lossy().as_ref())
        .replace("@SERVICE_ROOT@", service.to_string_lossy().as_ref())
        .replace("@GD_EXTENSION@", php_gd_extension_name(version))
        .replace(
          "@MARIADB_SOCKET@",
          mariadb_socket.to_string_lossy().as_ref(),
        )
        .replace("@PHP_EXTENSION_API@", &extension_api),
    )
  }

  fn active_php_series(&self, version: &PhpVersion) -> BTreeSet<PhpVersion> {
    self
      .expected_php_versions
      .iter()
      .filter(|active| active.series() == version.series())
      .cloned()
      .collect()
  }

  pub async fn save_php_ini(&mut self, version: &PhpVersion, contents: &str) -> Result<()> {
    validate_php_ini_contents(contents)?;
    let managed_path = self.editable_php_ini(version)?;
    let previous = std::fs::read(&managed_path)?;
    let active = self.active_php_series(version);
    let mut restart_attempted = false;
    let apply_result = async {
      std::fs::write(&managed_path, contents)?;
      let config = generate_php_config(&self.paths, &self.runtimes, version)?;
      validate_php_config(&config).context("invalid php.ini")?;
      if !active.is_empty() {
        restart_attempted = true;
        self.restart_php_versions(&active).await?;
      }
      Ok::<(), anyhow::Error>(())
    }
    .await;

    if let Err(error) = apply_result {
      //2026.10.04 modify by codex, reason: restore both config copies after any failed apply stage and retain recovery errors.
      let restore_result = async {
        std::fs::write(&managed_path, &previous)?;
        generate_php_config(&self.paths, &self.runtimes, version)?;
        if restart_attempted {
          self.restart_php_versions(&active).await?;
        }
        Ok::<(), anyhow::Error>(())
      }
      .await;
      if let Err(restore_error) = restore_result {
        bail!("unable to apply php.ini: {error:#}; unable to restore previous PHP configuration: {restore_error:#}");
      }
      bail!("unable to apply php.ini: {error:#}");
    }
    Ok(())
  }

  #[cfg(unix)]
  pub async fn save_php_fpm_settings(
    &mut self,
    version: &PhpVersion,
    request_terminate_timeout_seconds: u16,
  ) -> Result<()> {
    validate_php_fpm_request_timeout(request_terminate_timeout_seconds)?;
    self.runtimes.resolve_php(version)?;
    let settings_path = php_fpm_settings_path(&self.paths, version);
    let previous = match std::fs::read(&settings_path) {
      Ok(contents) => Some(contents),
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
      Err(error) => {
        return Err(error).with_context(|| {
          format!(
            "unable to read PHP-FPM settings: {}",
            settings_path.display()
          )
        })
      }
    };
    let active = self.active_php_series(version);
    let mut restart_attempted = false;
    let apply_result = async {
      save_php_fpm_request_timeout(&self.paths, version, request_terminate_timeout_seconds)?;
      let config = generate_php_config(&self.paths, &self.runtimes, version)?;
      validate_php_config(&config)?;
      if !active.is_empty() {
        restart_attempted = true;
        self.restart_php_versions(&active).await?;
      }
      Ok::<(), anyhow::Error>(())
    }
    .await;
    if let Err(error) = apply_result {
      //2026.10.04 modify by codex, reason: retain the original running state after a failed restart and report recovery failures.
      let restore_result = async {
        restore_optional_file(&settings_path, previous.as_deref())?;
        generate_php_config(&self.paths, &self.runtimes, version)?;
        if restart_attempted {
          self.restart_php_versions(&active).await?;
        }
        Ok::<(), anyhow::Error>(())
      }
      .await;
      if let Err(restore_error) = restore_result {
        bail!("unable to apply PHP-FPM request timeout: {error:#}; unable to restore previous PHP-FPM request timeout: {restore_error:#}");
      }
      bail!("unable to apply PHP-FPM request timeout: {error:#}");
    }
    Ok(())
  }

  #[cfg(not(unix))]
  pub async fn save_php_fpm_settings(
    &mut self,
    _version: &PhpVersion,
    _request_terminate_timeout_seconds: u16,
  ) -> Result<()> {
    bail!("PHP-FPM settings are only available on macOS")
  }

  #[cfg(any(windows, test))]
  pub async fn save_php_fastcgi_settings(
    &mut self,
    version: &PhpVersion,
    workers: u8,
  ) -> Result<()> {
    validate_windows_php_fastcgi_workers(workers)?;
    generate_php_config(&self.paths, &self.runtimes, version)?;
    let settings_path = windows_php_fastcgi_settings_path(&self.paths, version);
    let previous = std::fs::read(&settings_path).ok();
    save_windows_php_fastcgi_settings(&self.paths, version, workers)?;
    let active = self.active_php_series(version);
    if let Err(error) = self.restart_php_versions(&active).await {
      restore_optional_file(&settings_path, previous.as_deref())?;
      self.restart_php_versions(&active).await?;
      return Err(error.context("unable to restart PHP FastCGI with updated worker count"));
    }
    Ok(())
  }

  #[cfg(not(any(windows, test)))]
  pub async fn save_php_fastcgi_settings(
    &mut self,
    _version: &PhpVersion,
    _workers: u8,
  ) -> Result<()> {
    bail!("PHP FastCGI settings are only available on Windows")
  }

  fn nginx_running(&mut self) -> bool {
    matches!(
      child_state(&mut self.nginx, nginx_binary(&self.runtimes.nginx)),
      ServiceState::Running
    )
  }

  async fn ensure_php_version_running(&mut self, config: &GeneratedPhpConfig) -> Result<bool> {
    if let Some(process) = self.php_fpm.get_mut(&config.version) {
      if process.child.try_wait()?.is_none() {
        self.expected_php_versions.insert(config.version.clone());
        return Ok(false);
      }
      self.php_fpm.remove(&config.version);
    }

    if let FastCgiEndpoint::UnixSocket(socket) = &config.fastcgi_endpoint {
      remove_file_if_exists(socket)?;
    }
    let child = spawn_php_fpm(config, &self.paths.logs)?;
    self.php_fpm.insert(config.version.clone(), child);
    self.expected_php_versions.insert(config.version.clone());
    if let Err(error) = wait_for_fastcgi(&config.fastcgi_endpoint, Duration::from_secs(5)).await {
      let _ = self.stop_php_version(&config.version).await;
      return Err(error);
    }
    Ok(true)
  }

  async fn stop_php_version(&mut self, version: &PhpVersion) -> Result<()> {
    let mut child = self.php_fpm.remove(version).map(|process| process.child);
    stop_child(&mut child).await?;
    self.expected_php_versions.remove(version);
    let php_service = php_service_path(&self.paths, version);
    remove_file_if_exists(&php_service.join("php-fpm.pid"))?;
    remove_file_if_exists(&php_service.join("php-fpm.sock"))?;
    Ok(())
  }

  fn nginx_reload_drain(&self, nginx_running: bool) -> NginxReloadDrain {
    if !nginx_running {
      return NginxReloadDrain::NotNeeded;
    }
    let result = self
      .nginx
      .as_ref()
      .and_then(Child::id)
      .context("unable to identify the managed Nginx master process")
      .and_then(nginx_worker_process_ids);
    match result {
      Ok(workers) if !workers.is_empty() => NginxReloadDrain::Workers(workers),
      Ok(_) => NginxReloadDrain::Unavailable(
        "no Nginx worker process was available before reload".to_owned(),
      ),
      Err(error) => NginxReloadDrain::Unavailable(error.to_string()),
    }
  }

  async fn stop_php_version_after_nginx_reload(
    &mut self,
    version: &PhpVersion,
    drain: &NginxReloadDrain,
  ) -> Result<()> {
    match drain {
      NginxReloadDrain::NotNeeded => self.stop_php_version(version).await,
      NginxReloadDrain::Workers(workers) => {
        if let Err(error) = wait_for_processes_to_exit(workers, NGINX_RELOAD_DRAIN_TIMEOUT).await {
          eprintln!(
            "retaining unused PHP {version} until Web services stop because Nginx reload did not drain safely: {error:#}"
          );
          return Ok(());
        }
        self.stop_php_version(version).await
      }
      NginxReloadDrain::Unavailable(error) => {
        eprintln!(
          "retaining unused PHP {version} until Web services stop because Nginx reload could not be tracked: {error}"
        );
        Ok(())
      }
    }
  }

  async fn restart_php_versions(&mut self, versions: &BTreeSet<PhpVersion>) -> Result<()> {
    let configs = versions
      .iter()
      .map(|version| generate_php_config(&self.paths, &self.runtimes, version))
      .collect::<Result<Vec<_>>>()?;
    for config in &configs {
      validate_php_config(config)?;
    }
    for version in versions {
      self.stop_php_version(version).await?;
    }
    for config in &configs {
      self.ensure_php_version_running(config).await?;
    }
    Ok(())
  }
}

fn proxy_config_revision(configs: &[(PathBuf, String)]) -> String {
  let mut digest = Sha256::new();
  for (path, contents) in configs
    .iter()
    .map(|(path, contents)| (path.file_name(), contents))
    .collect::<BTreeMap<_, _>>()
  {
    if let Some(path) = path {
      digest.update(path.to_string_lossy().as_bytes());
    }
    digest.update([0]);
    digest.update(contents.as_bytes());
    digest.update([0]);
  }
  format!("{:x}", digest.finalize())
}

fn render_global_nginx_config(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  ports: ServicePorts,
  proxy_revision: &str,
) -> String {
  NGINX_CONFIG_TEMPLATE
    .replace(
      "@FABDEV_ROOT@",
      &escape_nginx_quoted_value(&paths.root.to_string_lossy()),
    )
    .replace(
      "@NGINX_ROOT@",
      &escape_nginx_quoted_value(&runtimes.nginx.to_string_lossy()),
    )
    .replace("@HTTP_PORT@", &ports.http.to_string())
    .replace("@HTTPS_PORT@", &ports.https.to_string())
    .replace("@PROXY_REVISION@", proxy_revision)
}

pub fn generate_configs(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  ports: ServicePorts,
  sites: &[Site],
) -> Result<GeneratedConfigs> {
  if sites.is_empty() {
    bail!("at least one enabled Site is required");
  }
  paths.ensure()?;
  let nginx_service = paths.services.join("nginx");
  std::fs::create_dir_all(&nginx_service)?;
  std::fs::create_dir_all(nginx_service.join("proxies"))?;
  #[cfg(windows)]
  ensure_windows_nginx_work_directories(&runtimes.nginx)?;

  let nginx_config = nginx_service.join("nginx.conf");
  let dnsmasq_config = paths.services.join("dnsmasq.conf");
  let php_versions = sites
    .iter()
    .filter_map(|site| site.php_version.clone())
    .collect::<BTreeSet<_>>();
  let php = php_versions
    .iter()
    .map(|version| generate_php_config(paths, runtimes, version))
    .collect::<Result<Vec<_>>>()?;

  let proxy_configs = std::fs::read_dir(nginx_service.join("proxies"))?
    .map(|entry| {
      let path = entry?.path();
      let contents = std::fs::read_to_string(&path)?;
      Ok((path, contents))
    })
    .collect::<Result<Vec<_>>>()?;
  let global_nginx = render_global_nginx_config(
    paths,
    runtimes,
    ports,
    &proxy_config_revision(&proxy_configs),
  );
  std::fs::write(&nginx_config, global_nginx)?;
  for site in sites {
    let (config_path, rendered_config) = render_site_config(paths, runtimes, ports, site)?;
    std::fs::write(config_path, rendered_config)?;
  }

  let dnsmasq = format!(
    "port={}\nlisten-address=127.0.0.1\nbind-interfaces\nno-resolv\nlocal=/.test/\naddress=/.test/127.0.0.1\npid-file={}\nlog-facility={}\n",
    ports.dns,
    paths.services.join("dnsmasq.pid").display(),
    paths.logs.join("dnsmasq.log").display()
  );
  std::fs::write(&dnsmasq_config, dnsmasq)?;

  Ok(GeneratedConfigs {
    dnsmasq: dnsmasq_config,
    nginx: nginx_config,
    php,
  })
}

#[cfg(any(windows, test))]
fn ensure_windows_nginx_work_directories(runtime: &Path) -> Result<()> {
  for directory in ["logs", "temp"] {
    std::fs::create_dir_all(runtime.join(directory)).with_context(|| {
      format!(
        "unable to create Windows Nginx work directory: {}",
        runtime.join(directory).display()
      )
    })?;
  }
  Ok(())
}

pub fn generate_mariadb_config(
  paths: &AppPaths,
  runtime: &Path,
  port: u16,
) -> Result<GeneratedMariaDbConfig> {
  generate_mariadb_config_with_settings(
    paths,
    runtime,
    &MariaDbSettings {
      port,
      data_dir: paths.services.join("mariadb/data"),
      connection_mode: MariaDbConnectionMode::Managed,
      system_socket: default_mariadb_system_socket(),
    },
  )
}

fn generate_mariadb_config_with_settings(
  paths: &AppPaths,
  runtime: &Path,
  settings: &MariaDbSettings,
) -> Result<GeneratedMariaDbConfig> {
  paths.ensure()?;
  let service = paths.services.join("mariadb");
  std::fs::create_dir_all(&service)?;
  let data = settings.data_dir.clone();
  std::fs::create_dir_all(&data)?;
  let config = service.join("my.cnf");
  let pid = service.join("mariadb.pid");
  let socket = service.join("mariadb.sock");
  let custom_config = std::fs::read_to_string(ensure_mariadb_custom_config(paths)?)?;
  let rendered = render_mariadb_config(paths, runtime, settings, &custom_config);
  std::fs::write(&config, rendered)?;
  Ok(GeneratedMariaDbConfig {
    config,
    data,
    pid,
    socket,
  })
}

fn render_mariadb_config(
  paths: &AppPaths,
  runtime: &Path,
  settings: &MariaDbSettings,
  custom_config: &str,
) -> String {
  let service = paths.services.join("mariadb");
  let managed = MARIADB_CONFIG_TEMPLATE
    .replace(
      "@RUNTIME_ROOT@",
      &escape_mariadb_quoted_value(&runtime.to_string_lossy()),
    )
    .replace(
      "@DATA_ROOT@",
      &escape_mariadb_quoted_value(&settings.data_dir.to_string_lossy()),
    )
    .replace("@MARIADB_PORT@", &settings.port.to_string())
    .replace(
      "@MARIADB_SOCKET@",
      &escape_mariadb_quoted_value(&service.join("mariadb.sock").to_string_lossy()),
    )
    .replace(
      "@MARIADB_PID@",
      &escape_mariadb_quoted_value(&service.join("mariadb.pid").to_string_lossy()),
    )
    .replace(
      "@MARIADB_LOG@",
      &escape_mariadb_quoted_value(&paths.logs.join("mariadb-error.log").to_string_lossy()),
    )
    .replace(
      "@MARIADB_PLATFORM_OPTIONS@",
      mariadb_platform_config_options(),
    );
  format!(
    "# User configuration ({})\n{}\n# fabDev managed configuration; managed values below take precedence.\n{}",
    mariadb_config_filename(),
    custom_config.trim_end(),
    managed
  )
}

fn mariadb_platform_config_options() -> &'static str {
  #[cfg(windows)]
  {
    "skip-ssl"
  }
  #[cfg(not(windows))]
  {
    ""
  }
}

fn mariadb_config_filename() -> &'static str {
  if cfg!(windows) {
    "my.ini"
  } else {
    "my.cnf"
  }
}

fn mariadb_custom_config_path(paths: &AppPaths) -> PathBuf {
  paths.config.join("mariadb").join(mariadb_config_filename())
}

fn ensure_mariadb_custom_config(paths: &AppPaths) -> Result<PathBuf> {
  paths.ensure()?;
  let path = mariadb_custom_config_path(paths);
  if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent)?;
  }
  if !path.is_file() {
    std::fs::write(&path, MARIADB_CUSTOM_CONFIG_TEMPLATE)
      .with_context(|| format!("unable to create MariaDB configuration: {}", path.display()))?;
  }
  Ok(path)
}

fn validate_mariadb_custom_config(contents: &str) -> Result<()> {
  if contents.is_empty() || contents.len() > MARIADB_CONFIG_MAX_BYTES || contents.contains('\0') {
    bail!("MariaDB configuration must contain between 1 byte and 512 KiB of text");
  }

  const MANAGED_KEYS: &[&str] = &[
    "basedir",
    "bind-address",
    "datadir",
    "host",
    "lc-messages-dir",
    "log-error",
    "named-pipe",
    "pid-file",
    "plugin-dir",
    "port",
    "shared-memory",
    "skip-grant-tables",
    "skip-name-resolve",
    "skip-networking",
    "skip-ssl",
    "socket",
    "ssl",
    "user",
  ];
  for (index, line) in contents.lines().enumerate() {
    let trimmed = line.trim();
    if trimmed.to_ascii_lowercase().starts_with("!include") {
      bail!(
        "MariaDB configuration line {} cannot include another file",
        index + 1
      );
    }
    if trimmed.is_empty()
      || trimmed.starts_with('#')
      || trimmed.starts_with(';')
      || trimmed.starts_with('[')
    {
      continue;
    }
    let key = trimmed
      .split_once('=')
      .map(|(key, _)| key)
      .unwrap_or_else(|| trimmed.split_whitespace().next().unwrap_or_default())
      .trim_start_matches("--")
      .trim()
      .to_ascii_lowercase()
      .replace('_', "-");
    let managed_key = key.strip_prefix("loose-").unwrap_or(&key);
    if MANAGED_KEYS.contains(&managed_key) {
      bail!(
        "MariaDB configuration line {} uses fabDev-managed option: {}",
        index + 1,
        managed_key
      );
    }
  }
  Ok(())
}

fn save_mariadb_custom_config(paths: &AppPaths, contents: &str) -> Result<()> {
  let path = ensure_mariadb_custom_config(paths)?;
  let pending = path.with_extension(format!(
    "{}.pending",
    path
      .extension()
      .and_then(|value| value.to_str())
      .unwrap_or("config")
  ));
  std::fs::write(&pending, contents).with_context(|| {
    format!(
      "unable to write MariaDB configuration: {}",
      pending.display()
    )
  })?;
  #[cfg(windows)]
  if path.is_file() {
    std::fs::remove_file(&path).with_context(|| {
      format!(
        "unable to replace MariaDB configuration: {}",
        path.display()
      )
    })?;
  }
  std::fs::rename(&pending, &path).with_context(|| {
    format!(
      "unable to activate MariaDB configuration: {}",
      path.display()
    )
  })?;
  Ok(())
}

fn mariadb_settings_path(paths: &AppPaths) -> PathBuf {
  paths.config.join("mariadb.json")
}

fn mariadb_connection_settings_path(paths: &AppPaths) -> PathBuf {
  paths.config.join("mariadb-connection.json")
}

fn mariadb_desired_state_path(paths: &AppPaths) -> PathBuf {
  paths.state.join("mariadb.json")
}

fn load_mariadb_desired_state(paths: &AppPaths) -> Result<bool> {
  let path = mariadb_desired_state_path(paths);
  let file = match File::open(&path) {
    Ok(file) => file,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
    Err(error) => {
      return Err(error).with_context(|| format!("unable to open {}", path.display()));
    }
  };
  serde_json::from_reader(file)
    .with_context(|| format!("invalid MariaDB service state: {}", path.display()))
}

fn save_mariadb_desired_state(paths: &AppPaths, running: bool) -> Result<()> {
  paths.ensure()?;
  let path = mariadb_desired_state_path(paths);
  let pending = paths.state.join(".mariadb.json.pending");
  let mut contents = serde_json::to_vec_pretty(&running)?;
  contents.push(b'\n');
  std::fs::write(&pending, contents).with_context(|| {
    format!(
      "unable to write MariaDB service state: {}",
      pending.display()
    )
  })?;
  #[cfg(windows)]
  if path.is_file() {
    std::fs::remove_file(&path).with_context(|| {
      format!(
        "unable to replace MariaDB service state: {}",
        path.display()
      )
    })?;
  }
  std::fs::rename(&pending, &path).with_context(|| {
    format!(
      "unable to activate MariaDB service state: {}",
      path.display()
    )
  })?;
  Ok(())
}

fn default_mariadb_settings(paths: &AppPaths, port: u16) -> MariaDbSettings {
  MariaDbSettings {
    port,
    data_dir: default_mariadb_data_dir(paths),
    connection_mode: MariaDbConnectionMode::Managed,
    system_socket: default_mariadb_system_socket(),
  }
}

fn default_mariadb_data_dir(paths: &AppPaths) -> PathBuf {
  paths.services.join("mariadb/data")
}

fn load_mariadb_settings(paths: &AppPaths, default_port: u16) -> Result<MariaDbSettings> {
  let path = mariadb_settings_path(paths);
  let (mut settings, settings_file_exists) = match File::open(&path) {
    Ok(file) => (
      serde_json::from_reader(file)
        .with_context(|| format!("invalid MariaDB settings: {}", path.display()))?,
      true,
    ),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
      (default_mariadb_settings(paths, default_port), false)
    }
    Err(error) => {
      return Err(error).with_context(|| format!("unable to open {}", path.display()));
    }
  };
  let connection_path = mariadb_connection_settings_path(paths);
  match File::open(&connection_path) {
    Ok(file) => {
      let connection: MariaDbConnectionSettings =
        serde_json::from_reader(file).with_context(|| {
          format!(
            "invalid MariaDB connection settings: {}",
            connection_path.display()
          )
        })?;
      settings.connection_mode = connection.connection_mode;
      settings.system_socket = connection.system_socket;
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => {
      return Err(error).with_context(|| format!("unable to open {}", connection_path.display()));
    }
  }
  if !settings_file_exists && settings.connection_mode == MariaDbConnectionMode::Managed {
    return Ok(settings);
  }
  restore_missing_default_mariadb_data_dir(paths, &mut settings)?;
  restore_incomplete_default_mariadb_initialization(paths, &settings, cfg!(windows))?;
  validate_mariadb_settings(settings)
}

fn restore_missing_default_mariadb_data_dir(
  paths: &AppPaths,
  settings: &mut MariaDbSettings,
) -> Result<()> {
  if settings.connection_mode != MariaDbConnectionMode::Managed || settings.data_dir.exists() {
    return Ok(());
  }
  let default_data_dir = default_mariadb_data_dir(paths);
  if !mariadb_data_dirs_match(&settings.data_dir, &default_data_dir) {
    return Ok(());
  }
  std::fs::create_dir_all(&default_data_dir).with_context(|| {
    format!(
      "unable to restore the default MariaDB data directory: {}",
      user_visible_path(&default_data_dir)
    )
  })?;
  settings.data_dir = default_data_dir;
  Ok(())
}

fn mariadb_data_dirs_match(left: &Path, right: &Path) -> bool {
  mariadb_data_dirs_match_for_platform(left, right, cfg!(windows))
}

fn mariadb_data_dirs_match_for_platform(left: &Path, right: &Path, windows_paths: bool) -> bool {
  if windows_paths {
    return normalize_windows_path(left) == normalize_windows_path(right);
  }
  left == right
}

fn restore_incomplete_default_mariadb_initialization(
  paths: &AppPaths,
  settings: &MariaDbSettings,
  windows_paths: bool,
) -> Result<()> {
  if !windows_paths || settings.connection_mode != MariaDbConnectionMode::Managed {
    return Ok(());
  }
  let default_data_dir = default_mariadb_data_dir(paths);
  if !mariadb_data_dirs_match_for_platform(&settings.data_dir, &default_data_dir, windows_paths)
    || !settings.data_dir.is_dir()
  {
    return Ok(());
  }
  let mut entries = std::fs::read_dir(&settings.data_dir)?;
  let Some(entry) = entries.next().transpose()? else {
    return Ok(());
  };
  if entries.next().transpose()?.is_some()
    || !entry
      .file_name()
      .to_string_lossy()
      .eq_ignore_ascii_case("my.ini")
    || !entry.file_type()?.is_file()
    || entry.metadata()?.len() > 4096
  {
    return Ok(());
  }
  let contents = std::fs::read_to_string(entry.path())?;
  if !is_windows_mariadb_install_db_stub(paths, &default_data_dir, &contents) {
    return Ok(());
  }
  std::fs::remove_file(entry.path()).with_context(|| {
    format!(
      "unable to remove incomplete MariaDB initialization file: {}",
      user_visible_path(&entry.path())
    )
  })?;
  Ok(())
}

fn is_windows_mariadb_install_db_stub(
  paths: &AppPaths,
  default_data_dir: &Path,
  contents: &str,
) -> bool {
  let mut lines = contents
    .lines()
    .map(str::trim)
    .filter(|line| !line.is_empty());
  let matches = lines.next() == Some("[mysqld]")
    && lines
      .next()
      .and_then(|line| line.strip_prefix("datadir="))
      .is_some_and(|value| {
        mariadb_data_dirs_match_for_platform(Path::new(value), default_data_dir, true)
      })
    && lines.next() == Some("[client]")
    && lines
      .next()
      .and_then(|line| line.strip_prefix("plugin-dir="))
      .is_some_and(|value| {
        let plugin_dir = normalize_windows_path(Path::new(value));
        let runtime_root = normalize_windows_path(&paths.runtimes.join("mariadb"));
        windows_path_is_under(&plugin_dir, &runtime_root) && plugin_dir.ends_with("/lib/plugin")
      });
  matches && lines.next().is_none()
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MariaDbConnectionSettings {
  connection_mode: MariaDbConnectionMode,
  system_socket: PathBuf,
}

fn validate_mariadb_settings(mut settings: MariaDbSettings) -> Result<MariaDbSettings> {
  if settings.connection_mode == MariaDbConnectionMode::System {
    if !settings.system_socket.is_absolute() || settings.system_socket.parent().is_none() {
      bail!("System MariaDB Socket must be an absolute path");
    }
    return Ok(settings);
  }
  if settings.port < 1024 {
    bail!("MariaDB port must be between 1024 and 65535");
  }
  if !settings.data_dir.is_absolute() {
    bail!("MariaDB data directory must be an absolute path");
  }
  let data_dir = settings.data_dir.canonicalize().with_context(|| {
    format!(
      "MariaDB data directory does not exist: {}",
      user_visible_path(&settings.data_dir)
    )
  })?;
  if !data_dir.is_dir() {
    bail!(
      "MariaDB data path is not a directory: {}",
      user_visible_path(&data_dir)
    );
  }
  if data_dir.parent().is_none() {
    bail!("MariaDB data directory cannot be a filesystem root");
  }
  let has_entries = std::fs::read_dir(&data_dir)?.next().transpose()?.is_some();
  if has_entries && !data_dir.join("mysql").is_dir() {
    bail!(
      "MariaDB data directory must be empty or contain an existing MariaDB database: {}",
      user_visible_path(&data_dir)
    );
  }
  settings.data_dir = data_dir;
  Ok(settings)
}

fn effective_mariadb_php_socket(paths: &AppPaths, settings: &MariaDbSettings) -> PathBuf {
  let managed_socket = paths.services.join("mariadb/mariadb.sock");
  if managed_mariadb_connection_available(paths, settings) {
    return managed_socket;
  }
  detect_system_mariadb_socket(&settings.system_socket)
}

#[cfg(unix)]
fn managed_mariadb_connection_available(paths: &AppPaths, _settings: &MariaDbSettings) -> bool {
  use std::os::unix::fs::FileTypeExt;

  std::fs::metadata(paths.services.join("mariadb/mariadb.sock"))
    .is_ok_and(|metadata| metadata.file_type().is_socket())
}

#[cfg(windows)]
fn managed_mariadb_connection_available(paths: &AppPaths, settings: &MariaDbSettings) -> bool {
  let pid_is_valid = std::fs::read_to_string(paths.services.join("mariadb/mariadb.pid"))
    .ok()
    .and_then(|pid| pid.trim().parse::<u32>().ok())
    .is_some_and(|pid| pid > 0);
  pid_is_valid
    && TcpStream::connect_timeout(
      &std::net::SocketAddr::from((Ipv4Addr::LOCALHOST, settings.port)),
      Duration::from_millis(100),
    )
    .is_ok()
}

#[cfg(unix)]
fn detect_system_mariadb_socket(configured: &Path) -> PathBuf {
  let candidates = [
    configured.to_path_buf(),
    default_mariadb_system_socket(),
    PathBuf::from("/opt/homebrew/var/mysql/mysql.sock"),
    PathBuf::from("/usr/local/var/mysql/mysql.sock"),
  ];
  first_existing_unix_socket(&candidates).unwrap_or_else(|| configured.to_path_buf())
}

#[cfg(unix)]
fn first_existing_unix_socket(candidates: &[PathBuf]) -> Option<PathBuf> {
  use std::os::unix::fs::FileTypeExt;

  candidates.iter().find_map(|candidate| {
    std::fs::metadata(candidate)
      .ok()
      .filter(|metadata| metadata.file_type().is_socket())
      .map(|_| candidate.clone())
  })
}

#[cfg(windows)]
fn detect_system_mariadb_socket(configured: &Path) -> PathBuf {
  configured.to_path_buf()
}

fn save_mariadb_settings_file(paths: &AppPaths, settings: &MariaDbSettings) -> Result<()> {
  paths.ensure()?;
  let path = mariadb_settings_path(paths);
  let pending = paths.config.join(".mariadb.json.pending");
  let mut contents = serde_json::to_vec_pretty(settings)?;
  contents.push(b'\n');
  std::fs::write(&pending, contents)
    .with_context(|| format!("unable to write MariaDB settings: {}", pending.display()))?;
  #[cfg(windows)]
  if path.is_file() {
    std::fs::remove_file(&path)
      .with_context(|| format!("unable to replace MariaDB settings: {}", path.display()))?;
  }
  std::fs::rename(&pending, &path)
    .with_context(|| format!("unable to activate MariaDB settings: {}", path.display()))?;
  let connection_path = mariadb_connection_settings_path(paths);
  let connection_pending = paths.config.join(".mariadb-connection.json.pending");
  let connection = MariaDbConnectionSettings {
    connection_mode: settings.connection_mode.clone(),
    system_socket: settings.system_socket.clone(),
  };
  let mut connection_contents = serde_json::to_vec_pretty(&connection)?;
  connection_contents.push(b'\n');
  std::fs::write(&connection_pending, connection_contents).with_context(|| {
    format!(
      "unable to write MariaDB connection settings: {}",
      connection_pending.display()
    )
  })?;
  #[cfg(windows)]
  if connection_path.is_file() {
    std::fs::remove_file(&connection_path).with_context(|| {
      format!(
        "unable to replace MariaDB connection settings: {}",
        connection_path.display()
      )
    })?;
  }
  std::fs::rename(&connection_pending, &connection_path).with_context(|| {
    format!(
      "unable to activate MariaDB connection settings: {}",
      connection_path.display()
    )
  })?;
  Ok(())
}

fn escape_mariadb_quoted_value(value: &str) -> String {
  value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn mariadb_password_statement(password: &str) -> String {
  let escaped = password.replace('\'', "''");
  format!(
    "SET SESSION sql_mode = 'NO_BACKSLASH_ESCAPES';\nALTER USER 'root'@'127.0.0.1' IDENTIFIED BY '{escaped}', 'root'@'localhost' IDENTIFIED BY '{escaped}';\n"
  )
}

fn mariadb_password_error(stderr: &[u8]) -> String {
  let message = String::from_utf8_lossy(stderr);
  if message.contains("ERROR 1045") || message.contains("Access denied") {
    return "unable to authenticate as MariaDB root; verify the current password".to_owned();
  }
  let code = message.lines().find_map(|line| {
    let (_, suffix) = line.split_once("ERROR ")?;
    suffix.split_whitespace().next()
  });
  match code {
    Some(code) => format!("MariaDB rejected the root password change (error {code})"),
    None => "MariaDB rejected the root password change".to_owned(),
  }
}

async fn initialize_mariadb(runtime: &Path, config: &GeneratedMariaDbConfig) -> Result<()> {
  let installer = mariadb_install_db_binary(runtime);
  if !installer.is_file() {
    bail!(
      "fabDev MariaDB Runtime does not contain mariadb-install-db: {}",
      installer.display()
    );
  }
  let mut command = mariadb_install_command(runtime, &installer)?;
  let output = command
    .args(mariadb_install_args(config))
    .output()
    .await
    .with_context(|| {
      format!(
        "unable to initialize fabDev MariaDB using {}",
        installer.display()
      )
    })?;
  if output.status.success() {
    Ok(())
  } else {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let detail = if stderr.is_empty() { stdout } else { stderr };
    bail!("fabDev MariaDB initialization failed: {detail}")
  }
}

fn mariadb_install_command(runtime: &Path, installer: &Path) -> Result<Command> {
  #[cfg(windows)]
  {
    let mut command = Command::new(installer);
    command.current_dir(runtime);
    Ok(command)
  }
  #[cfg(not(windows))]
  {
    let relative_installer = installer.strip_prefix(runtime).with_context(|| {
      format!(
        "MariaDB installer is outside its Runtime: {}",
        installer.display()
      )
    })?;
    let mut command = Command::new("/bin/sh");
    command.current_dir(runtime).arg(relative_installer);
    Ok(command)
  }
}

fn mariadb_install_args(config: &GeneratedMariaDbConfig) -> Vec<String> {
  #[cfg(windows)]
  {
    vec![
      mariadb_install_data_dir_argument(&config.data, true),
      "--silent".to_owned(),
    ]
  }
  #[cfg(not(windows))]
  {
    vec![
      "--no-defaults".to_owned(),
      format!("--datadir={}", config.data.display()),
      "--auth-root-authentication-method=normal".to_owned(),
      "--skip-name-resolve".to_owned(),
      "--skip-test-db".to_owned(),
    ]
  }
}

#[cfg(any(windows, test))]
fn mariadb_install_data_dir_argument(data_dir: &Path, windows_path: bool) -> String {
  let data_dir = if windows_path {
    windows_path_without_verbatim_prefix(data_dir)
  } else {
    data_dir.display().to_string()
  };
  format!("--datadir={data_dir}")
}

fn escape_nginx_quoted_value(value: &str) -> String {
  value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn generate_php_config(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  version: &PhpVersion,
) -> Result<GeneratedPhpConfig> {
  let runtime = runtimes.resolve_php(version)?;
  let php_service = php_service_path(paths, version);
  std::fs::create_dir_all(php_service.join("logs"))?;
  std::fs::create_dir_all(php_service.join("session"))?;

  #[cfg(unix)]
  std::fs::create_dir_all(php_service.join("php-fpm.d"))?;

  let php_ini = php_service.join("php.ini");
  let php_fpm = php_service.join("php-fpm.conf");
  let php_service_value = php_service.to_string_lossy();
  let php_runtime_value = runtime.to_string_lossy();
  let mariadb_settings = load_mariadb_settings(paths, 3306)?;
  let mariadb_socket = effective_mariadb_php_socket(paths, &mariadb_settings);
  let mariadb_socket_value = mariadb_socket.to_string_lossy();
  #[cfg(unix)]
  let php_extension_api = resolve_php_extension_api(&runtime)?;
  #[cfg(windows)]
  let php_extension_api = String::new();
  let render_php = |template: &str| {
    template
      .replace("@RUNTIME_ROOT@", &php_runtime_value)
      .replace("@SERVICE_ROOT@", &php_service_value)
      .replace("@GD_EXTENSION@", php_gd_extension_name(version))
      .replace("@MARIADB_SOCKET@", &mariadb_socket_value)
      .replace("@PHP_EXTENSION_API@", &php_extension_api)
  };
  let managed_php_ini = managed_php_ini_path(paths, version);
  if let Some(parent) = managed_php_ini.parent() {
    std::fs::create_dir_all(parent)?;
  }
  let initialize_managed_php_ini =
    !managed_php_ini.exists() || std::fs::read_to_string(&managed_php_ini)?.trim().is_empty();
  if initialize_managed_php_ini {
    if version.patch.is_some() {
      generate_php_config(paths, runtimes, &version.series())?;
    } else {
      std::fs::write(&managed_php_ini, render_php(php_ini_template(version)))?;
    }
  }
  let original_managed_php_ini_contents = std::fs::read_to_string(&managed_php_ini)?;
  let managed_php_ini_contents = migrate_managed_php_ini_paths(
    &original_managed_php_ini_contents,
    paths,
    runtimes,
    &runtime,
    &php_service,
    &php_extension_api,
  );
  //2026.12.29 by codex, pinned pools relocate their own paths without rewriting the shared series INI.
  if version.patch.is_none() && managed_php_ini_contents != original_managed_php_ini_contents {
    std::fs::write(&managed_php_ini, &managed_php_ini_contents)?;
  }
  let service_php_ini_contents =
    effective_php_ini_contents(&managed_php_ini_contents, cfg!(windows), &render_php);
  #[cfg(windows)]
  let service_php_ini_contents = fabdev_platform::php_trust::configure(
    &service_php_ini_contents,
    &php_service,
    &paths.config.join("tls"),
    tls::CA_COMMON_NAME,
  )
  .map_err(fabdev_platform::php_trust::TrustError)?;
  std::fs::write(&php_ini, service_php_ini_contents)?;
  #[cfg(unix)]
  {
    let php_pool = php_service.join("php-fpm.d/www.conf");
    let request_timeout = load_php_fpm_request_timeout(paths, version)?;
    std::fs::write(&php_fpm, render_php(PHP_FPM_TEMPLATE))?;
    std::fs::write(
      &php_pool,
      render_php(PHP_POOL_TEMPLATE).replace(
        "@REQUEST_TERMINATE_TIMEOUT_SECONDS@",
        &request_timeout.to_string(),
      ),
    )?;
  }

  Ok(GeneratedPhpConfig {
    version: version.clone(),
    runtime,
    php_fpm,
    php_ini,
    php_socket: php_service.join("php-fpm.sock"),
    fastcgi_endpoint: php_fastcgi_endpoint(paths, version)?,
    #[cfg(any(windows, test))]
    windows_fastcgi_workers: load_windows_php_fastcgi_workers(paths, version)?,
  })
}

fn php_ini_template(version: &PhpVersion) -> &'static str {
  php_ini_template_for_platform(version, cfg!(windows))
}

fn php_ini_template_for_platform(version: &PhpVersion, windows: bool) -> &'static str {
  if windows {
    //2026.10.25 by codex, PHP 8.5 includes OPcache in the Windows executable.
    return if version.major == 8 && version.minor == 5 {
      PHP_WINDOWS_85_INI_TEMPLATE
    } else {
      PHP_WINDOWS_INI_TEMPLATE
    };
  }
  match version.series().to_string().as_str() {
    "7.4" => PHP_74_INI_TEMPLATE,
    "8.2" => PHP_82_INI_TEMPLATE,
    "8.4" => PHP_82_INI_TEMPLATE,
    "8.5" => PHP_85_INI_TEMPLATE,
    _ => PHP_INI_TEMPLATE,
  }
}

fn php_gd_extension_name(version: &PhpVersion) -> &'static str {
  if version.major < 8 {
    "gd2"
  } else {
    "gd"
  }
}

fn effective_php_ini_contents(
  managed_contents: &str,
  windows: bool,
  render_php: &impl Fn(&str) -> String,
) -> String {
  if windows && managed_contents.is_empty() {
    render_php(PHP_WINDOWS_INI_TEMPLATE)
  } else {
    managed_contents.to_owned()
  }
}

fn migrate_managed_php_ini_paths(
  contents: &str,
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  runtime: &Path,
  php_service: &Path,
  php_extension_api: &str,
) -> String {
  contents
    .split_inclusive('\n')
    .map(|line| {
      migrate_managed_php_ini_line(
        line,
        paths,
        runtimes,
        runtime,
        php_service,
        php_extension_api,
      )
    })
    .collect()
}

fn migrate_managed_php_ini_line(
  line: &str,
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  runtime: &Path,
  php_service: &Path,
  php_extension_api: &str,
) -> String {
  let Some((directive_text, raw_value)) = line.split_once('=') else {
    return line.to_owned();
  };
  let directive = directive_text.trim().to_ascii_lowercase();
  let source_root = match directive.as_str() {
    "error_log" | "session.save_path" => ManagedPhpPathRoot::Service,
    "extension" | "extension_dir" | "zend_extension" => ManagedPhpPathRoot::Runtime,
    _ => return line.to_owned(),
  };
  let value_offset = raw_value.len() - raw_value.trim_start().len();
  let value = &raw_value[value_offset..];
  let (quote, path_length) = match value.as_bytes().first().copied() {
    Some(b'\'' | b'"') => {
      let quote = value.as_bytes()[0];
      let Some(end) = value.as_bytes()[1..].iter().position(|byte| *byte == quote) else {
        return line.to_owned();
      };
      (Some(quote), end)
    }
    Some(_) => (
      None,
      value
        .find(|character: char| character.is_whitespace() || character == ';')
        .unwrap_or(value.len()),
    ),
    None => return line.to_owned(),
  };
  let path_start = usize::from(quote.is_some());
  let path_end = path_start + path_length;
  let Some(path) = value.get(path_start..path_end) else {
    return line.to_owned();
  };
  let Some(migrated) = relocate_managed_php_ini_path(
    path,
    source_root,
    paths,
    runtimes,
    runtime,
    php_service,
    php_extension_api,
  ) else {
    return line.to_owned();
  };
  let absolute_path_start = directive_text.len() + 1 + value_offset + path_start;
  let absolute_path_end = absolute_path_start + path.len();
  format!(
    "{}{}{}",
    &line[..absolute_path_start],
    migrated,
    &line[absolute_path_end..]
  )
}

#[derive(Clone, Copy)]
enum ManagedPhpPathRoot {
  Runtime,
  Service,
}

fn relocate_managed_php_ini_path(
  value: &str,
  source_root: ManagedPhpPathRoot,
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  runtime: &Path,
  php_service: &Path,
  php_extension_api: &str,
) -> Option<String> {
  let value = value.replace('\\', "/");
  let root = match source_root {
    ManagedPhpPathRoot::Runtime => runtimes.php.to_string_lossy().replace('\\', "/"),
    ManagedPhpPathRoot::Service => paths
      .services
      .join("php")
      .to_string_lossy()
      .replace('\\', "/"),
  };
  let remainder = strip_ascii_case_path_prefix(&value, &root)?;
  let (_, suffix) = remainder.split_once('/')?;
  let destination = match source_root {
    ManagedPhpPathRoot::Runtime => {
      let extension_prefix = "lib/php/extensions/";
      if let Some(extension_path) = suffix.strip_prefix(extension_prefix) {
        let (_, extension_file) = extension_path.split_once('/')?;
        runtime
          .join(extension_prefix)
          .join(php_extension_api)
          .join(extension_file)
      } else {
        runtime.join(suffix)
      }
    }
    ManagedPhpPathRoot::Service => php_service.join(suffix),
  };
  Some(destination.to_string_lossy().into_owned())
}

fn strip_ascii_case_path_prefix<'a>(value: &'a str, root: &str) -> Option<&'a str> {
  let prefix = value.get(..root.len())?;
  if !prefix.eq_ignore_ascii_case(root) {
    return None;
  }
  value.get(root.len()..)?.strip_prefix('/')
}

fn validate_php_ini_contents(contents: &str) -> Result<()> {
  if contents.is_empty() || contents.len() > 512 * 1024 || contents.contains('\0') {
    bail!("php.ini must contain between 1 byte and 512 KiB of text");
  }
  Ok(())
}

fn ensure_default_php_ini_template(paths: &AppPaths, runtimes: &RuntimePaths) -> Result<PathBuf> {
  let path = default_php_ini_path(paths);
  if std::fs::metadata(&path)
    .map(|metadata| metadata.len() > 0)
    .unwrap_or(false)
  {
    return Ok(path);
  }
  if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent)?;
  }

  let version = PhpVersion::new(8, 2);
  let current = managed_php_ini_path(paths, &version);
  let template = match (
    std::fs::read_to_string(&current),
    runtimes.resolve_php(&version),
  ) {
    (Ok(contents), Ok(runtime)) if !contents.trim().is_empty() => {
      let service = php_service_path(paths, &version);
      let mut template = contents
        .replace(runtime.to_string_lossy().as_ref(), "@RUNTIME_ROOT@")
        .replace(service.to_string_lossy().as_ref(), "@SERVICE_ROOT@")
        .replace(
          paths
            .services
            .join("mariadb/mariadb.sock")
            .to_string_lossy()
            .as_ref(),
          "@MARIADB_SOCKET@",
        );
      #[cfg(unix)]
      if let Ok(extension_api) = resolve_php_extension_api(&runtime) {
        template = template.replace(&extension_api, "@PHP_EXTENSION_API@");
      }
      template
    }
    _ => php_ini_template(&version).to_owned(),
  };
  std::fs::write(&path, template).with_context(|| {
    format!(
      "unable to initialize default PHP configuration at {}",
      path.display()
    )
  })?;
  Ok(path)
}

fn resolve_php_extension_api(runtime: &Path) -> Result<String> {
  let extension_root = runtime.join("lib/php/extensions");
  let mut candidates = std::fs::read_dir(&extension_root)
    .with_context(|| {
      format!(
        "PHP extension directory is missing: {}",
        extension_root.display()
      )
    })?
    .filter_map(|entry| entry.ok())
    .filter(|entry| entry.path().join("imagick.so").is_file())
    .map(|entry| entry.file_name().to_string_lossy().into_owned())
    .collect::<Vec<_>>();
  candidates.sort();
  candidates.pop().with_context(|| {
    format!(
      "PHP Runtime does not contain shared PHP extensions: {}",
      runtime.display()
    )
  })
}

fn php_service_path(paths: &AppPaths, version: &PhpVersion) -> PathBuf {
  paths.services.join("php").join(version.to_string())
}

fn managed_php_ini_path(paths: &AppPaths, version: &PhpVersion) -> PathBuf {
  paths
    .config
    .join("php")
    .join(version.series().to_string())
    .join("php.ini")
}

#[cfg(unix)]
fn php_fpm_settings_path(paths: &AppPaths, version: &PhpVersion) -> PathBuf {
  paths
    .config
    .join("php")
    .join(version.series().to_string())
    .join("fpm.json")
}

#[cfg(unix)]
fn validate_php_fpm_request_timeout(seconds: u16) -> Result<()> {
  if !(1..=MAX_PHP_FPM_REQUEST_TIMEOUT_SECONDS).contains(&seconds) {
    bail!(
      "PHP-FPM request timeout must be between 1 and {MAX_PHP_FPM_REQUEST_TIMEOUT_SECONDS} seconds"
    );
  }
  Ok(())
}

#[cfg(unix)]
fn load_php_fpm_request_timeout(paths: &AppPaths, version: &PhpVersion) -> Result<u16> {
  let path = php_fpm_settings_path(paths, version);
  if !path.exists() {
    return Ok(DEFAULT_PHP_FPM_REQUEST_TIMEOUT_SECONDS);
  }
  let settings: PhpFpmSettings = serde_json::from_slice(&std::fs::read(&path)?)
    .with_context(|| format!("unable to read PHP-FPM settings: {}", path.display()))?;
  validate_php_fpm_request_timeout(settings.request_terminate_timeout_seconds)?;
  Ok(settings.request_terminate_timeout_seconds)
}

#[cfg(unix)]
fn save_php_fpm_request_timeout(
  paths: &AppPaths,
  version: &PhpVersion,
  seconds: u16,
) -> Result<()> {
  validate_php_fpm_request_timeout(seconds)?;
  let path = php_fpm_settings_path(paths, version);
  let parent = path
    .parent()
    .context("PHP-FPM settings path has no parent")?;
  std::fs::create_dir_all(parent)?;
  let pending = parent.join(".fpm.json.pending");
  let mut contents = serde_json::to_vec_pretty(&PhpFpmSettings {
    request_terminate_timeout_seconds: seconds,
  })?;
  contents.push(b'\n');
  std::fs::write(&pending, contents)
    .with_context(|| format!("unable to write PHP-FPM settings: {}", pending.display()))?;
  std::fs::rename(&pending, &path)
    .with_context(|| format!("unable to activate PHP-FPM settings: {}", path.display()))
}

#[cfg(any(windows, test))]
fn windows_php_fastcgi_settings_path(paths: &AppPaths, version: &PhpVersion) -> PathBuf {
  paths
    .config
    .join("php")
    .join(version.series().to_string())
    .join("fastcgi.json")
}

#[cfg(any(windows, test))]
fn validate_windows_php_fastcgi_workers(workers: u8) -> Result<()> {
  if !WINDOWS_PHP_FASTCGI_WORKER_OPTIONS.contains(&workers) {
    bail!("PHP FastCGI workers must be 2, 4, or 8");
  }
  Ok(())
}

#[cfg(any(windows, test))]
fn load_windows_php_fastcgi_workers(paths: &AppPaths, version: &PhpVersion) -> Result<u8> {
  let path = windows_php_fastcgi_settings_path(paths, version);
  if !path.exists() {
    return Ok(DEFAULT_WINDOWS_PHP_FASTCGI_WORKERS);
  }
  let settings: WindowsPhpFastCgiSettings = serde_json::from_slice(&std::fs::read(&path)?)
    .with_context(|| format!("unable to read PHP FastCGI settings: {}", path.display()))?;
  validate_windows_php_fastcgi_workers(settings.workers)?;
  Ok(settings.workers)
}

#[cfg(any(windows, test))]
fn save_windows_php_fastcgi_settings(
  paths: &AppPaths,
  version: &PhpVersion,
  workers: u8,
) -> Result<()> {
  validate_windows_php_fastcgi_workers(workers)?;
  let path = windows_php_fastcgi_settings_path(paths, version);
  let parent = path
    .parent()
    .context("PHP FastCGI settings path does not have a parent")?;
  std::fs::create_dir_all(parent)?;
  let pending = parent.join(".fastcgi.json.pending");
  let mut contents = serde_json::to_vec_pretty(&WindowsPhpFastCgiSettings { workers })?;
  contents.push(b'\n');
  std::fs::write(&pending, contents).with_context(|| {
    format!(
      "unable to write PHP FastCGI settings: {}",
      pending.display()
    )
  })?;
  #[cfg(windows)]
  if path.is_file() {
    std::fs::remove_file(&path)
      .with_context(|| format!("unable to replace PHP FastCGI settings: {}", path.display()))?;
  }
  std::fs::rename(&pending, &path).with_context(|| {
    format!(
      "unable to activate PHP FastCGI settings: {}",
      path.display()
    )
  })
}

fn restore_optional_file(path: &Path, contents: Option<&[u8]>) -> Result<()> {
  match contents {
    Some(contents) => std::fs::write(path, contents)?,
    None => remove_file_if_exists(path)?,
  }
  Ok(())
}

fn default_php_ini_path(paths: &AppPaths) -> PathBuf {
  paths.config.join("php/default/php.ini")
}

fn php_socket_path(paths: &AppPaths, version: &PhpVersion) -> PathBuf {
  php_service_path(paths, version).join("php-fpm.sock")
}

#[cfg(any(windows, test))]
fn windows_php_port(paths: &AppPaths, version: &PhpVersion) -> Result<u16> {
  if version.patch.is_none() {
    return Ok(19_000 + u16::from(version.major) * 10 + u16::from(version.minor));
  }
  //2026.12.29 by codex, keep a distinct loopback endpoint for each pinned CGI pool across reloads.
  let service = php_service_path(paths, version);
  let file = service.join("fastcgi.port");
  if file.exists() {
    let port: u16 = std::fs::read_to_string(&file)?.trim().parse()?;
    if port < 22_000 {
      bail!("invalid PHP {version} FastCGI port");
    }
    return Ok(port);
  }
  std::fs::create_dir_all(&service)?;
  let mut used = BTreeSet::<u16>::new();
  for entry in std::fs::read_dir(paths.services.join("php"))? {
    let other = entry?.path().join("fastcgi.port");
    if other.is_file() {
      used.insert(std::fs::read_to_string(other)?.trim().parse()?);
    }
  }
  let port = (22_000..=u16::MAX)
    .find(|port| !used.contains(port) && TcpListener::bind((Ipv4Addr::LOCALHOST, *port)).is_ok())
    .context("no free PHP FastCGI port")?;
  std::fs::write(file, port.to_string())?;
  Ok(port)
}

fn php_fastcgi_endpoint(paths: &AppPaths, version: &PhpVersion) -> Result<FastCgiEndpoint> {
  #[cfg(unix)]
  {
    Ok(FastCgiEndpoint::UnixSocket(php_socket_path(paths, version)))
  }
  #[cfg(windows)]
  {
    let port = windows_php_port(paths, version)?;
    Ok(FastCgiEndpoint::Tcp(
      SocketAddrV4::new(Ipv4Addr::LOCALHOST, port).into(),
    ))
  }
}

fn render_site_config(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  ports: ServicePorts,
  site: &Site,
) -> Result<(PathBuf, String)> {
  let domain = normalize_domain(&site.domain).context("invalid Site domain in registry")?;
  if domain != site.domain {
    bail!("Site domain is not normalized: {}", site.domain);
  }
  let tls = site
    .secured
    .then(|| ensure_site_certificate(paths, &site.domain))
    .transpose()?
    .map(|certificate| NginxTlsConfig {
      certificate: certificate.certificate,
      private_key: certificate.private_key,
    });
  let rendered = render_nginx_site(&NginxSiteConfig {
    site: site.clone(),
    nginx_root: runtimes.nginx.clone(),
    fastcgi_endpoint: site
      .php_version
      .as_ref()
      .map(|version| php_fastcgi_endpoint(paths, version))
      .transpose()?,
    listen_port: ports.http,
    https_listen_port: ports.https,
    tls,
  })?;
  Ok((paths.sites.join(format!("{domain}.conf")), rendered))
}

fn restore_site_config(path: &Path, existing_config: Option<Vec<u8>>) -> Result<()> {
  match existing_config {
    Some(config) => std::fs::write(path, config)
      .with_context(|| format!("unable to restore Site config at {}", path.display())),
    None => remove_file_if_exists(path),
  }
}

fn apply_site_config_files<F>(
  affected_paths: &BTreeSet<PathBuf>,
  rendered_configs: &[(PathBuf, String)],
  apply_running_config: bool,
  mut apply: F,
) -> Result<()>
where
  F: FnMut() -> Result<()>,
{
  let snapshots = affected_paths
    .iter()
    .map(|path| {
      let contents = match std::fs::read(path) {
        Ok(contents) => Some(contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
      };
      Ok((path.clone(), contents))
    })
    .collect::<Result<BTreeMap<_, _>>>()?;

  let mut apply_attempted = false;
  let update_result = (|| {
    for path in affected_paths {
      remove_file_if_exists(path)
        .with_context(|| format!("unable to remove Site config at {}", path.display()))?;
    }
    for (path, rendered) in rendered_configs {
      std::fs::write(path, rendered)
        .with_context(|| format!("unable to write Site config at {}", path.display()))?;
    }
    if apply_running_config {
      apply_attempted = true;
      apply()?;
    }
    Ok(())
  })();
  let Err(error) = update_result else {
    return Ok(());
  };

  let restore_errors = snapshots
    .into_iter()
    .filter_map(|(path, contents)| {
      restore_site_config(&path, contents)
        .err()
        .map(|error| format!("{}: {error:#}", path.display()))
    })
    .collect::<Vec<_>>();
  let reload_result = if apply_attempted { apply() } else { Ok(()) };
  if restore_errors.is_empty() && reload_result.is_ok() {
    return Err(error);
  }
  let mut rollback_errors = Vec::new();
  if !restore_errors.is_empty() {
    rollback_errors.push(format!(
      "file restore failed: {}",
      restore_errors.join(", ")
    ));
  }
  if let Err(reload_error) = reload_result {
    rollback_errors.push(format!("Nginx restore reload failed: {reload_error:#}"));
  }
  Err(error.context(format!(
    "Site configuration rollback also failed: {}",
    rollback_errors.join("; ")
  )))
}

fn remove_new_site_certificates(paths: &AppPaths, domains: &BTreeSet<String>) {
  for domain in domains {
    if let Err(error) = remove_site_certificate(paths, domain) {
      eprintln!("unable to remove new Site certificate for {domain}: {error:#}");
    }
  }
}

fn validate_configs(runtimes: &RuntimePaths, configs: &GeneratedConfigs) -> Result<()> {
  #[cfg(unix)]
  run_check(
    dnsmasq_binary(&runtimes.dnsmasq),
    [
      "--test".to_owned(),
      format!("--conf-file={}", configs.dnsmasq.display()),
    ],
    "dnsmasq",
  )?;
  for config in &configs.php {
    validate_php_config(config)?;
  }
  validate_nginx_config(runtimes, &configs.nginx)
}

fn validate_php_config(config: &GeneratedPhpConfig) -> Result<()> {
  #[cfg(windows)]
  return run_check(
    php_server_binary(&config.runtime),
    [
      "-c".to_owned(),
      config.php_ini.to_string_lossy().into_owned(),
      "-v".to_owned(),
    ],
    &format!("PHP {} CGI", config.version),
  );

  #[cfg(unix)]
  run_check(
    php_server_binary(&config.runtime),
    [
      "-c".to_owned(),
      config.php_ini.to_string_lossy().into_owned(),
      "-y".to_owned(),
      config.php_fpm.to_string_lossy().into_owned(),
      "-t".to_owned(),
    ],
    &format!("PHP {} FPM", config.version),
  )
}

fn validate_php_cli(config: &GeneratedPhpConfig, expected_patch_version: &str) -> Result<()> {
  let script = format!(
    "if (PHP_VERSION !== '{expected_patch_version}' || !extension_loaded('mysqli') || !extension_loaded('pdo_mysql')) {{ fwrite(STDERR, 'PHP Runtime health check failed'); exit(1); }}"
  );
  run_check(
    php_cli_binary(&config.runtime),
    [
      "-c".to_owned(),
      config.php_ini.to_string_lossy().into_owned(),
      "-r".to_owned(),
      script,
    ],
    &format!("PHP {expected_patch_version} CLI and required extensions"),
  )
}

fn validate_nginx_config(runtimes: &RuntimePaths, config: &Path) -> Result<()> {
  run_check(
    nginx_binary(&runtimes.nginx),
    [
      "-p".to_owned(),
      format!("{}/", runtimes.nginx.display()),
      "-c".to_owned(),
      config.to_string_lossy().into_owned(),
      "-t".to_owned(),
    ],
    "Nginx",
  )
}

fn reload_nginx(runtimes: &RuntimePaths, config: &Path) -> Result<()> {
  run_check(
    nginx_binary(&runtimes.nginx),
    [
      "-p".to_owned(),
      format!("{}/", runtimes.nginx.display()),
      "-c".to_owned(),
      config.to_string_lossy().into_owned(),
      "-s".to_owned(),
      "reload".to_owned(),
    ],
    "Nginx reload",
  )
}

fn run_check(
  executable: impl AsRef<Path>,
  arguments: impl IntoIterator<Item = String>,
  name: &str,
) -> Result<()> {
  let mut command = background_std_command(executable.as_ref().as_os_str());
  let output = command
    .args(arguments)
    .output()
    .with_context(|| format!("unable to validate {name} configuration"))?;
  if output.status.success() {
    Ok(())
  } else {
    bail!(
      "{name} configuration validation failed: {}",
      String::from_utf8_lossy(&output.stderr).trim()
    )
  }
}

fn spawn_service(
  executable: impl AsRef<Path>,
  arguments: impl IntoIterator<Item = String>,
  log_path: impl AsRef<Path>,
) -> Result<Child> {
  let stdout = File::create(log_path.as_ref())?;
  let stderr = stdout.try_clone()?;
  let mut command = background_command(executable.as_ref().as_os_str());
  command
    .args(arguments)
    .stdin(Stdio::null())
    .stdout(Stdio::from(stdout))
    .stderr(Stdio::from(stderr))
    .kill_on_drop(false);
  command
    .spawn()
    .with_context(|| format!("unable to start {}", executable.as_ref().display()))
}

fn spawn_php_fpm(config: &GeneratedPhpConfig, logs: &Path) -> Result<PhpProcess> {
  Ok(PhpProcess {
    child: spawn_php_child(config, logs)?,
    runtime: config.runtime.clone(),
  })
}

fn spawn_php_child(config: &GeneratedPhpConfig, logs: &Path) -> Result<Child> {
  #[cfg(windows)]
  {
    let FastCgiEndpoint::Tcp(address) = &config.fastcgi_endpoint else {
      bail!("Windows PHP CGI requires a TCP FastCGI endpoint");
    };
    TcpListener::bind(address).context("PHP FastCGI endpoint is already in use")?;
    let stdout = File::create(logs.join(format!("php-cgi-{}-process.log", config.version)))?;
    let stderr = stdout.try_clone()?;
    let mut command = background_command(php_server_binary(&config.runtime).as_os_str());
    command
      .args([
        "-b".to_owned(),
        address.to_string(),
        "-c".to_owned(),
        config.php_ini.to_string_lossy().into_owned(),
      ])
      .stdin(Stdio::null())
      .stdout(Stdio::from(stdout))
      .stderr(Stdio::from(stderr))
      .kill_on_drop(false);
    for (name, value) in windows_php_fastcgi_environment(config.windows_fastcgi_workers) {
      command.env(name, value);
    }
    return command
      .spawn()
      .with_context(|| format!("unable to start PHP {} CGI", config.version));
  }

  #[cfg(unix)]
  spawn_service(
    php_server_binary(&config.runtime),
    [
      "-c".to_owned(),
      config.php_ini.to_string_lossy().into_owned(),
      "-y".to_owned(),
      config.php_fpm.to_string_lossy().into_owned(),
      "-F".to_owned(),
      "-O".to_owned(),
    ],
    logs.join(format!("php-fpm-{}-process.log", config.version)),
  )
}

#[cfg(any(windows, test))]
fn windows_php_fastcgi_environment(workers: u8) -> [(&'static str, String); 2] {
  [
    ("PHP_FCGI_CHILDREN", workers.to_string()),
    (
      "PHP_FCGI_MAX_REQUESTS",
      WINDOWS_PHP_FASTCGI_MAX_REQUESTS.to_owned(),
    ),
  ]
}

fn background_command(executable: impl AsRef<OsStr>) -> Command {
  let command = Command::new(executable);
  #[cfg(windows)]
  let command = {
    let mut command = command;
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    command
  };
  command
}

fn background_std_command(executable: impl AsRef<OsStr>) -> std::process::Command {
  let command = std::process::Command::new(executable);
  #[cfg(windows)]
  let command = {
    use std::os::windows::process::CommandExt;

    let mut command = command;
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    command
  };
  command
}

fn site_diagnostic_check(
  kind: SiteDiagnosticCheckKind,
  status: SiteDiagnosticStatus,
  detail: Option<String>,
) -> SiteDiagnosticCheck {
  SiteDiagnosticCheck {
    kind,
    status,
    detail,
  }
}

fn path_diagnostic_check(kind: SiteDiagnosticCheckKind, path: &Path) -> SiteDiagnosticCheck {
  let available = path.is_dir();
  site_diagnostic_check(
    kind,
    if available {
      SiteDiagnosticStatus::Passed
    } else {
      SiteDiagnosticStatus::Failed
    },
    Some(if available { "Available" } else { "Missing" }.to_owned()),
  )
}

async fn resolve_site_domain(domain: &str) -> Result<Vec<std::net::IpAddr>> {
  let addresses =
    tokio::time::timeout(Duration::from_secs(2), tokio::net::lookup_host((domain, 0)))
      .await
      .context("Site DNS lookup timed out")??;
  let mut unique = Vec::new();
  for address in addresses.map(|address| address.ip()) {
    if !unique.contains(&address) {
      unique.push(address);
    }
  }
  Ok(unique)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SiteHttpProbe {
  status_code: u16,
  default_server: bool,
}

async fn probe_site_http(port: u16, domain: &str) -> Result<SiteHttpProbe> {
  let mut stream = tokio::time::timeout(
    Duration::from_secs(1),
    tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)),
  )
  .await
  .context("Site HTTP connection timed out")??;
  let request = format!("GET / HTTP/1.1\r\nHost: {domain}\r\nConnection: close\r\n\r\n");
  stream.write_all(request.as_bytes()).await?;
  let mut response = vec![0_u8; 8 * 1024];
  let length = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut response))
    .await
    .context("Site HTTP response timed out")??;
  let headers = String::from_utf8_lossy(&response[..length]);
  let status_code = headers
    .lines()
    .next()
    .and_then(|line| line.split_whitespace().nth(1))
    .and_then(|value| value.parse::<u16>().ok())
    .context("Site HTTP response has no valid status code")?;
  let headers_lower = headers.to_ascii_lowercase();
  Ok(SiteHttpProbe {
    status_code,
    default_server: headers_lower.contains("\r\nx-fabdev-default: 1\r\n"),
  })
}

async fn tcp_listener_ready(port: u16) -> bool {
  tokio::time::timeout(
    Duration::from_millis(500),
    tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)),
  )
  .await
  .is_ok_and(|result| result.is_ok())
}

async fn fastcgi_endpoint_ready(endpoint: &FastCgiEndpoint) -> bool {
  match endpoint {
    FastCgiEndpoint::UnixSocket(path) => unix_socket_ready(path),
    FastCgiEndpoint::Tcp(address) => tokio::time::timeout(
      Duration::from_millis(500),
      tokio::net::TcpStream::connect(address),
    )
    .await
    .is_ok_and(|result| result.is_ok()),
  }
}

#[cfg(unix)]
fn unix_socket_ready(path: &Path) -> bool {
  use std::os::unix::fs::FileTypeExt;

  std::fs::metadata(path).is_ok_and(|metadata| metadata.file_type().is_socket())
}

#[cfg(not(unix))]
fn unix_socket_ready(_path: &Path) -> bool {
  false
}

#[cfg(unix)]
fn external_mariadb_connection_ready(paths: &AppPaths, settings: &MariaDbSettings) -> bool {
  unix_socket_ready(&effective_mariadb_php_socket(paths, settings))
}

#[cfg(windows)]
fn external_mariadb_connection_ready(_paths: &AppPaths, settings: &MariaDbSettings) -> bool {
  TcpStream::connect_timeout(
    &std::net::SocketAddr::from((Ipv4Addr::LOCALHOST, settings.port)),
    Duration::from_millis(100),
  )
  .is_ok()
}

fn collect_site_diagnostic_logs(paths: &AppPaths, site: &Site) -> Vec<SiteDiagnosticLogEntry> {
  let mut log_paths = vec![
    paths.logs.join("nginx-error.log"),
    paths.logs.join("nginx-access.log"),
    paths.logs.join("nginx-process.log"),
    paths.logs.join("mariadb-error.log"),
    paths.logs.join("mariadb-process.log"),
  ];
  if let Some(version) = &site.php_version {
    let php_logs = php_service_path(paths, version).join("logs");
    if let Ok(entries) = std::fs::read_dir(php_logs) {
      log_paths.extend(entries.filter_map(|entry| {
        let entry = entry.ok()?;
        let path = entry.path();
        (path.extension() == Some(OsStr::new("log"))).then_some(path)
      }));
    }
  }

  let mut entries = Vec::new();
  for path in log_paths {
    let source = path
      .file_name()
      .and_then(OsStr::to_str)
      .unwrap_or("managed.log")
      .to_owned();
    let Ok(lines) = read_bounded_log_tail(&path) else {
      continue;
    };
    for line in lines.into_iter().rev() {
      if !diagnostic_log_line_relevant(&line, &site.domain) {
        continue;
      }
      entries.push(SiteDiagnosticLogEntry {
        source: source.clone(),
        line: redact_diagnostic_log_line(&line, paths, site),
      });
      if entries.len() == 20 {
        return entries;
      }
    }
  }
  entries
}

fn read_bounded_log_tail(path: &Path) -> Result<Vec<String>> {
  let metadata = std::fs::symlink_metadata(path)?;
  if !metadata.file_type().is_file() {
    bail!("diagnostic log is not a regular file");
  }
  let mut file = File::open(path)?;
  let start = metadata.len().saturating_sub(64 * 1024);
  file.seek(SeekFrom::Start(start))?;
  let mut contents = Vec::new();
  file.read_to_end(&mut contents)?;
  let contents = String::from_utf8_lossy(&contents);
  let mut lines = contents.lines();
  if start > 0 {
    lines.next();
  }
  Ok(lines.map(str::to_owned).collect())
}

fn diagnostic_log_line_relevant(line: &str, domain: &str) -> bool {
  let line = line.to_ascii_lowercase();
  line.contains(&domain.to_ascii_lowercase())
    || ["error", "warn", "fail", "fatal", "critical"]
      .iter()
      .any(|keyword| line.contains(keyword))
}

fn redact_diagnostic_log_line(line: &str, paths: &AppPaths, site: &Site) -> String {
  let lower = line.to_ascii_lowercase();
  if [
    "authorization",
    "cookie",
    "password",
    "passwd",
    "token",
    "secret",
    "api_key",
    "apikey",
    "private key",
  ]
  .iter()
  .any(|keyword| lower.contains(keyword))
  {
    return "[sensitive content redacted]".to_owned();
  }

  let mut redacted = redact_known_path(line, &site.document_root, "<documentRoot>");
  redacted = redact_known_path(&redacted, &site.project_path, "<projectPath>");
  redacted = redact_known_path(&redacted, &paths.root, "<fabdevData>");
  for home_variable in ["HOME", "USERPROFILE"] {
    if let Some(home) = std::env::var_os(home_variable) {
      let home = PathBuf::from(home);
      redacted = redact_known_path(&redacted, &home, "<home>");
    }
  }
  redacted = redact_url_credentials(&redacted);
  redacted.retain(|character| !character.is_control() || character == '\t');
  redacted.chars().take(500).collect()
}

fn redact_known_path(value: &str, path: &Path, replacement: &str) -> String {
  let path = path.to_string_lossy();
  if path.is_empty() {
    value.to_owned()
  } else {
    value.replace(path.as_ref(), replacement)
  }
}

fn redact_url_credentials(value: &str) -> String {
  let mut redacted = value.to_owned();
  let mut search_from = 0;
  while let Some(scheme_offset) = redacted[search_from..].find("://") {
    let credentials_start = search_from + scheme_offset + 3;
    let remaining = &redacted[credentials_start..];
    let Some(at_offset) = remaining.find('@') else {
      break;
    };
    let credentials = &remaining[..at_offset];
    if credentials.is_empty() || credentials.chars().any(char::is_whitespace) {
      search_from = credentials_start;
      continue;
    }
    let credentials_end = credentials_start + at_offset;
    redacted.replace_range(credentials_start..credentials_end, "<credentials>");
    search_from = credentials_start + "<credentials>@".len();
  }
  redacted
}

async fn wait_for_path(path: &Path, timeout: Duration) -> Result<()> {
  let started = tokio::time::Instant::now();
  while started.elapsed() < timeout {
    if path.exists() {
      return Ok(());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!("service did not create expected path: {}", path.display())
}

async fn wait_for_fastcgi(endpoint: &FastCgiEndpoint, timeout: Duration) -> Result<()> {
  match endpoint {
    FastCgiEndpoint::UnixSocket(path) => wait_for_path(path, timeout).await,
    FastCgiEndpoint::Tcp(address) => {
      let started = tokio::time::Instant::now();
      while started.elapsed() < timeout {
        if tokio::net::TcpStream::connect(address).await.is_ok() {
          return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
      }
      bail!("FastCGI service did not listen at {address}")
    }
  }
}

fn dnsmasq_binary(runtime: &Path) -> PathBuf {
  runtime.join("sbin/dnsmasq")
}

fn nginx_binary(runtime: &Path) -> PathBuf {
  if cfg!(windows) {
    runtime.join("nginx.exe")
  } else {
    runtime.join("sbin/nginx")
  }
}

fn php_server_binary(runtime: &Path) -> PathBuf {
  if cfg!(windows) {
    runtime.join("php-cgi.exe")
  } else {
    runtime.join("sbin/php-fpm")
  }
}

fn php_cli_binary(runtime: &Path) -> PathBuf {
  if cfg!(windows) {
    runtime.join("php.exe")
  } else {
    runtime.join("bin/php")
  }
}

fn mariadb_server_binary(runtime: &Path) -> PathBuf {
  if cfg!(windows) {
    runtime.join("bin/mariadbd.exe")
  } else {
    runtime.join("bin/mariadbd")
  }
}

fn mariadb_client_binary(runtime: &Path) -> PathBuf {
  if cfg!(windows) {
    runtime.join("bin/mariadb.exe")
  } else {
    runtime.join("bin/mariadb")
  }
}

fn mariadb_install_db_binary(runtime: &Path) -> PathBuf {
  #[cfg(windows)]
  {
    return runtime.join("bin/mariadb-install-db.exe");
  }
  #[cfg(not(windows))]
  {
    let script = runtime.join("scripts/mariadb-install-db");
    if script.is_file() {
      script
    } else {
      runtime.join("bin/mariadb-install-db")
    }
  }
}

fn ensure_tcp_port_available(port: u16, service: &str) -> Result<()> {
  TcpListener::bind((Ipv4Addr::LOCALHOST, port))
    .map_err(|error| tcp_port_unavailable_error(error, port, service))?;
  Ok(())
}

fn tcp_port_unavailable_error(error: std::io::Error, port: u16, service: &str) -> anyhow::Error {
  anyhow::Error::new(error).context(format!(
    "{service} cannot use 127.0.0.1:{port}; the port is unavailable"
  ))
}

async fn wait_for_tcp_port(port: u16, timeout: Duration) -> Result<()> {
  let started = tokio::time::Instant::now();
  while started.elapsed() < timeout {
    if tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))
      .await
      .is_ok()
    {
      return Ok(());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!("service did not listen at 127.0.0.1:{port}")
}

async fn wait_for_default_server(port: u16, domain: &str, timeout: Duration) -> Result<()> {
  let started = tokio::time::Instant::now();
  while started.elapsed() < timeout {
    if let Ok(mut stream) = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await {
      let request = format!("GET / HTTP/1.1\r\nHost: {domain}\r\nConnection: close\r\n\r\n");
      if stream.write_all(request.as_bytes()).await.is_ok() {
        let mut response = vec![0_u8; 2048];
        if let Ok(Ok(length)) =
          tokio::time::timeout(Duration::from_millis(250), stream.read(&mut response)).await
        {
          let headers = String::from_utf8_lossy(&response[..length]);
          if headers.contains("\r\nX-fabDev-Default: 1\r\n") {
            return Ok(());
          }
        }
      }
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!("Nginx default server did not become active for {domain}")
}

//2026.10.06 modify by codex, reason: a new worker PID can precede the requested reload; verify the applied route contents.
async fn wait_for_proxy_revision(port: u16, revision: &str) -> Result<()> {
  let expected = format!("\r\nx-fabdev-proxy-revision: {revision}\r\n");
  let started = tokio::time::Instant::now();
  let mut stable_since = None;
  while started.elapsed() < Duration::from_secs(3) {
    let probe = async {
      let mut stream = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
      stream
        .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .await?;
      let mut response = Vec::new();
      (&mut stream).take(8192).read_to_end(&mut response).await?;
      Ok::<_, std::io::Error>(
        String::from_utf8_lossy(&response)
          .to_ascii_lowercase()
          .contains(&expected),
      )
    };
    if matches!(
      tokio::time::timeout(Duration::from_millis(250), probe).await,
      Ok(Ok(true))
    ) {
      //2026.10.06 modify by codex, reason: old workers can briefly accept TLS after the first new HTTP response.
      let since = stable_since.get_or_insert_with(tokio::time::Instant::now);
      if since.elapsed() >= Duration::from_millis(250) {
        return Ok(());
      }
    } else {
      stable_since = None;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!("Nginx did not finish applying the Proxy HTTPS routes")
}

async fn wait_for_site_http_config(
  port: u16,
  domain: &str,
  secured: bool,
  timeout: Duration,
) -> Result<()> {
  let started = tokio::time::Instant::now();
  while started.elapsed() < timeout {
    if let Ok(mut stream) = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await {
      let request = format!(
        "GET /__fabdev/https-status HTTP/1.1\r\nHost: {domain}\r\nConnection: close\r\n\r\n"
      );
      if stream.write_all(request.as_bytes()).await.is_ok() {
        let mut response = vec![0_u8; 2048];
        if let Ok(Ok(length)) =
          tokio::time::timeout(Duration::from_millis(250), stream.read(&mut response)).await
        {
          let headers = String::from_utf8_lossy(&response[..length]);
          let expected = if secured { "enabled" } else { "disabled" };
          if headers.starts_with("HTTP/1.1 204 ")
            && headers
              .to_ascii_lowercase()
              .contains(&format!("\r\nx-fabdev-https: {expected}\r\n"))
          {
            return Ok(());
          }
        }
      }
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!("Nginx did not finish applying the HTTPS setting for {domain}")
}

async fn stop_child(child: &mut Option<Child>) -> Result<()> {
  if let Some(mut process) = child.take() {
    if process.try_wait()?.is_none() {
      #[cfg(unix)]
      {
        use nix::sys::signal::{kill, Signal};
        use nix::unistd::Pid;

        if let Some(id) = process.id() {
          let _ = kill(Pid::from_raw(id as i32), Signal::SIGTERM);
        }
        if tokio::time::timeout(Duration::from_secs(3), process.wait())
          .await
          .is_err()
        {
          process.kill().await?;
        }
      }
      #[cfg(not(unix))]
      process.kill().await?;
    }
  }
  Ok(())
}

fn collect_stop_error(errors: &mut Vec<String>, target: &str, result: Result<()>) {
  if let Err(error) = result {
    errors.push(format!("{target}: {error}"));
  }
}

fn finish_stop(errors: Vec<String>) -> Result<()> {
  if errors.is_empty() {
    Ok(())
  } else {
    bail!(
      "unable to fully stop fabDev services: {}",
      errors.join("; ")
    )
  }
}

#[cfg(unix)]
fn command_starts_with_path(command: &str, path: &Path) -> bool {
  let path = path.to_string_lossy();
  command
    .strip_prefix(path.as_ref())
    .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with(' '))
}

#[cfg(unix)]
fn command_contains_path(command: &str, path: &Path) -> bool {
  command.contains(path.to_string_lossy().as_ref())
}

#[cfg(unix)]
fn command_starts_inside_path(command: &str, path: &Path) -> bool {
  let path = path.to_string_lossy();
  command
    .strip_prefix(path.as_ref())
    .is_some_and(|suffix| suffix.starts_with(std::path::MAIN_SEPARATOR))
}

#[cfg(unix)]
fn command_contains_managed_php_config(command: &str, paths: &AppPaths) -> bool {
  let php_root = format!("{}/", paths.services.join("php").display());
  command
    .find(&php_root)
    .is_some_and(|position| command[position + php_root.len()..].contains("/php-fpm.conf"))
}

#[cfg(unix)]
fn is_managed_web_process(command: &str, paths: &AppPaths, runtimes: &RuntimePaths) -> bool {
  let dnsmasq = command_starts_with_path(command, &dnsmasq_binary(&runtimes.dnsmasq))
    && command_contains_path(command, &paths.services.join("dnsmasq.conf"));
  let nginx_command = command
    .strip_prefix("nginx: master process ")
    .unwrap_or(command);
  let nginx = command_starts_with_path(nginx_command, &nginx_binary(&runtimes.nginx))
    && command_contains_path(nginx_command, &paths.services.join("nginx/nginx.conf"));
  let php_config = command_contains_managed_php_config(command, paths);
  let php = php_config
    && (command.starts_with("php-fpm: master process (")
      || command_starts_inside_path(command, &runtimes.php));
  dnsmasq || nginx || php
}

#[cfg(unix)]
fn is_managed_mariadb_process(command: &str, paths: &AppPaths, runtimes: &RuntimePaths) -> bool {
  command_starts_with_path(command, &mariadb_server_binary(&runtimes.mariadb))
    && command_contains_path(command, &paths.services.join("mariadb/my.cnf"))
}

#[cfg(unix)]
fn managed_process_ids_from_output(
  output: &str,
  current_pid: u32,
  matcher: impl Fn(&str) -> bool,
) -> Vec<u32> {
  output
    .lines()
    .filter_map(|line| {
      let line = line.trim_start();
      let split = line.find(char::is_whitespace)?;
      let pid = line[..split].parse::<u32>().ok()?;
      let command = line[split..].trim_start();
      (pid != current_pid && matcher(command)).then_some(pid)
    })
    .collect()
}

#[cfg(unix)]
fn managed_process_ids(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  matcher: impl Fn(&str, &AppPaths, &RuntimePaths) -> bool,
) -> Result<Vec<u32>> {
  let output = std::process::Command::new("/bin/ps")
    .args(["-axo", "pid=,command="])
    .output()
    .context("unable to inspect running processes")?;
  if !output.status.success() {
    bail!(
      "unable to inspect running processes: {}",
      String::from_utf8_lossy(&output.stderr).trim()
    );
  }
  Ok(managed_process_ids_from_output(
    &String::from_utf8_lossy(&output.stdout),
    std::process::id(),
    |command| matcher(command, paths, runtimes),
  ))
}

#[cfg(unix)]
fn nginx_worker_process_ids(master_pid: u32) -> Result<Vec<u32>> {
  let output = std::process::Command::new("/bin/ps")
    .args(["-axo", "pid=,ppid="])
    .output()
    .context("unable to inspect Nginx worker processes")?;
  if !output.status.success() {
    bail!(
      "unable to inspect Nginx worker processes: {}",
      String::from_utf8_lossy(&output.stderr).trim()
    );
  }
  Ok(child_process_ids_from_ps_output(
    &String::from_utf8_lossy(&output.stdout),
    master_pid,
  ))
}

#[cfg(unix)]
fn child_process_ids_from_ps_output(output: &str, parent_pid: u32) -> Vec<u32> {
  output
    .lines()
    .filter_map(|line| {
      let mut fields = line.split_whitespace();
      let pid = fields.next()?.parse::<u32>().ok()?;
      let process_parent_pid = fields.next()?.parse::<u32>().ok()?;
      (process_parent_pid == parent_pid).then_some(pid)
    })
    .collect()
}

#[cfg(windows)]
fn nginx_worker_process_ids(master_pid: u32) -> Result<Vec<u32>> {
  use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
  use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
  };

  let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
  if snapshot == INVALID_HANDLE_VALUE {
    return Err(std::io::Error::last_os_error()).context("unable to inspect Nginx workers");
  }
  let mut entry = PROCESSENTRY32W {
    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
    ..Default::default()
  };
  let mut workers = Vec::new();
  let mut has_entry = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
  while has_entry {
    if entry.th32ParentProcessID == master_pid {
      workers.push(entry.th32ProcessID);
    }
    has_entry = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
  }
  unsafe {
    CloseHandle(snapshot);
  }
  Ok(workers)
}

#[cfg(not(any(unix, windows)))]
fn nginx_worker_process_ids(_master_pid: u32) -> Result<Vec<u32>> {
  bail!("Nginx worker tracking is not supported on this platform")
}

async fn wait_for_processes_to_exit(process_ids: &[u32], timeout: Duration) -> Result<()> {
  if process_ids.is_empty() {
    bail!("no process IDs were provided");
  }
  let started = tokio::time::Instant::now();
  while started.elapsed() < timeout {
    if process_ids.iter().all(|pid| !process_running(*pid)) {
      return Ok(());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!("previous Nginx workers did not exit within {timeout:?}")
}

#[cfg(unix)]
fn process_running(pid: u32) -> bool {
  unix_process_running(pid)
}

#[cfg(windows)]
fn process_running(pid: u32) -> bool {
  use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
  use windows_sys::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
  };

  if pid == 0 {
    return true;
  }
  let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
  if process.is_null() {
    return windows_process_may_be_running(Err(unsafe { GetLastError() }));
  }
  let result = unsafe { WaitForSingleObject(process, 0) };
  unsafe {
    CloseHandle(process);
  }
  windows_process_may_be_running(Ok(result))
}

#[cfg(windows)]
fn windows_process_may_be_running(result: std::result::Result<u32, u32>) -> bool {
  use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};

  // Unknown or inaccessible process states must not retire a PHP pool still serving requests.
  match result {
    Ok(wait_result) => wait_result != WAIT_OBJECT_0,
    Err(open_error) => open_error != ERROR_INVALID_PARAMETER,
  }
}

#[cfg(not(any(unix, windows)))]
fn process_running(_pid: u32) -> bool {
  true
}

#[cfg(unix)]
async fn stop_untracked_web_processes(paths: &AppPaths, runtimes: &RuntimePaths) -> Result<()> {
  let pids = managed_process_ids(paths, runtimes, |command, paths, runtimes| {
    is_managed_web_process(command, paths, runtimes)
  })?;
  for pid in pids {
    stop_process(pid, "untracked fabDev web service").await?;
  }
  Ok(())
}

#[cfg(not(unix))]
async fn stop_untracked_web_processes(_paths: &AppPaths, runtimes: &RuntimePaths) -> Result<()> {
  #[cfg(windows)]
  {
    stop_windows_processes(|path| is_managed_windows_web_executable(path, runtimes))
  }

  #[cfg(not(windows))]
  Ok(())
}

#[cfg(unix)]
async fn stop_untracked_mariadb_processes(paths: &AppPaths, runtimes: &RuntimePaths) -> Result<()> {
  let pids = managed_process_ids(paths, runtimes, is_managed_mariadb_process)?;
  for pid in pids {
    stop_process(pid, "untracked fabDev MariaDB").await?;
  }
  Ok(())
}

#[cfg(not(unix))]
async fn stop_untracked_mariadb_processes(
  _paths: &AppPaths,
  runtimes: &RuntimePaths,
) -> Result<()> {
  #[cfg(windows)]
  {
    stop_windows_processes(|path| is_managed_windows_mariadb_executable(path, runtimes))
  }

  #[cfg(not(windows))]
  Ok(())
}

fn windows_path_without_verbatim_prefix(path: &Path) -> String {
  let path = path.to_string_lossy();
  path
    .strip_prefix(r"\\?\UNC\")
    .map(|path| format!(r"\\{path}"))
    .or_else(|| {
      path
        .strip_prefix("//?/UNC/")
        .map(|path| format!("//{path}"))
    })
    .or_else(|| path.strip_prefix(r"\\?\").map(str::to_owned))
    .or_else(|| path.strip_prefix("//?/").map(str::to_owned))
    .unwrap_or_else(|| path.into_owned())
}

fn user_visible_path(path: &Path) -> String {
  if cfg!(windows) {
    return windows_path_without_verbatim_prefix(path);
  }
  path.display().to_string()
}

fn normalize_windows_path(path: &Path) -> String {
  windows_path_without_verbatim_prefix(path)
    .replace('\\', "/")
    .to_lowercase()
}

fn windows_path_is_under(path: &str, root: &str) -> bool {
  path
    .strip_prefix(root)
    .is_some_and(|suffix| suffix.starts_with('/'))
}

#[cfg(any(windows, test))]
fn windows_runtime_family_root(runtime: &Path) -> String {
  normalize_windows_path(runtime)
    .strip_suffix("/current")
    .map(str::to_owned)
    .unwrap_or_else(|| normalize_windows_path(runtime))
}

#[cfg(any(windows, test))]
fn is_managed_windows_web_executable(path: &Path, runtimes: &RuntimePaths) -> bool {
  let path = normalize_windows_path(path);
  let nginx_root = windows_runtime_family_root(&runtimes.nginx);
  let php_root = normalize_windows_path(&runtimes.php);
  (windows_path_is_under(&path, &nginx_root) && path.ends_with("/nginx.exe"))
    || (windows_path_is_under(&path, &php_root) && path.ends_with("/php-cgi.exe"))
}

#[cfg(any(windows, test))]
fn is_managed_windows_mariadb_executable(path: &Path, runtimes: &RuntimePaths) -> bool {
  let path = normalize_windows_path(path);
  let mariadb_root = windows_runtime_family_root(&runtimes.mariadb);
  windows_path_is_under(&path, &mariadb_root) && path.ends_with("/mariadbd.exe")
}

#[cfg(windows)]
fn stop_windows_processes(matcher: impl Fn(&Path) -> bool) -> Result<()> {
  use std::ffi::OsString;
  use std::os::windows::ffi::OsStringExt;

  use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
  use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
  };
  use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
  };

  let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
  if snapshot == INVALID_HANDLE_VALUE {
    return Err(std::io::Error::last_os_error()).context("unable to inspect Windows processes");
  }
  let mut entry = PROCESSENTRY32W {
    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
    ..Default::default()
  };
  let mut process_ids = Vec::new();
  let mut has_entry = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
  while has_entry {
    if entry.th32ProcessID != std::process::id() {
      process_ids.push(entry.th32ProcessID);
    }
    has_entry = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
  }
  unsafe {
    CloseHandle(snapshot);
  }

  for process_id in process_ids {
    let process = unsafe {
      OpenProcess(
        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE,
        0,
        process_id,
      )
    };
    if process.is_null() {
      continue;
    }
    let mut buffer = vec![0_u16; 32_768];
    let mut length = buffer.len() as u32;
    let has_path =
      unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) } != 0;
    let path = has_path.then(|| {
      PathBuf::from(OsString::from_wide(
        &buffer[..usize::try_from(length).unwrap_or_default()],
      ))
    });
    if path.as_deref().is_some_and(&matcher) {
      if unsafe { TerminateProcess(process, 1) } == 0 {
        unsafe {
          CloseHandle(process);
        }
        return Err(std::io::Error::last_os_error())
          .with_context(|| format!("unable to stop managed Windows process {process_id}"));
      }
      if unsafe { WaitForSingleObject(process, 3_000) } != WAIT_OBJECT_0 {
        unsafe {
          CloseHandle(process);
        }
        bail!("managed Windows process {process_id} did not stop");
      }
    }
    unsafe {
      CloseHandle(process);
    }
  }
  Ok(())
}

fn remove_web_service_artifacts(paths: &AppPaths) -> Result<()> {
  for path in [
    paths.services.join("nginx/nginx.pid"),
    paths.services.join("dnsmasq.pid"),
  ] {
    remove_file_if_exists(&path)?;
  }
  let php_root = paths.services.join("php");
  let entries = match std::fs::read_dir(&php_root) {
    Ok(entries) => entries,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
    Err(error) => {
      return Err(error).with_context(|| {
        format!(
          "unable to list PHP service directory: {}",
          php_root.display()
        )
      })
    }
  };
  for entry in entries.filter_map(|entry| entry.ok()) {
    let service = entry.path();
    remove_file_if_exists(&service.join("php-fpm.pid"))?;
    remove_file_if_exists(&service.join("php-fpm.sock"))?;
  }
  Ok(())
}

fn remove_file_if_exists(path: &Path) -> Result<()> {
  match std::fs::remove_file(path) {
    Ok(()) => Ok(()),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(error.into()),
  }
}

fn rotate_managed_logs(paths: &AppPaths, max_bytes: u64, retention: usize) -> Result<()> {
  if retention == 0 {
    bail!("managed log retention must be greater than zero");
  }
  let mut logs = Vec::new();
  collect_log_files(&paths.logs, &mut logs)?;
  let php_root = paths.services.join("php");
  match std::fs::read_dir(&php_root) {
    Ok(entries) => {
      for entry in entries.filter_map(|entry| entry.ok()) {
        collect_log_files(&entry.path().join("logs"), &mut logs)?;
      }
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => {
      return Err(error)
        .with_context(|| format!("unable to list PHP logs at {}", php_root.display()))
    }
  }
  for log in logs {
    rotate_log_file(&log, max_bytes, retention)?;
  }
  Ok(())
}

fn collect_log_files(directory: &Path, logs: &mut Vec<PathBuf>) -> Result<()> {
  let entries = match std::fs::read_dir(directory) {
    Ok(entries) => entries,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
    Err(error) => {
      return Err(error)
        .with_context(|| format!("unable to list managed logs at {}", directory.display()))
    }
  };
  for entry in entries.filter_map(|entry| entry.ok()) {
    let path = entry.path();
    if path.is_file() && path.extension().is_some_and(|extension| extension == "log") {
      logs.push(path);
    }
  }
  Ok(())
}

fn rotated_log_path(path: &Path, index: usize) -> PathBuf {
  let filename = path.file_name().unwrap_or_default().to_string_lossy();
  path.with_file_name(format!("{filename}.{index}"))
}

fn rotate_log_file(path: &Path, max_bytes: u64, retention: usize) -> Result<bool> {
  let metadata = match std::fs::metadata(path) {
    Ok(metadata) => metadata,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
    Err(error) => return Err(error.into()),
  };
  if metadata.len() < max_bytes {
    return Ok(false);
  }
  remove_file_if_exists(&rotated_log_path(path, retention))?;
  for index in (1..retention).rev() {
    let source = rotated_log_path(path, index);
    if !source.exists() {
      continue;
    }
    let destination = rotated_log_path(path, index + 1);
    remove_file_if_exists(&destination)?;
    std::fs::rename(&source, &destination).with_context(|| {
      format!(
        "unable to rotate managed log {} to {}",
        source.display(),
        destination.display()
      )
    })?;
  }
  let archive = rotated_log_path(path, 1);
  std::fs::copy(path, &archive).with_context(|| {
    format!(
      "unable to archive managed log {} to {}",
      path.display(),
      archive.display()
    )
  })?;
  OpenOptions::new()
    .write(true)
    .truncate(true)
    .open(path)
    .with_context(|| format!("unable to truncate managed log at {}", path.display()))?;
  Ok(true)
}

fn child_state(child: &mut Option<Child>, executable: PathBuf) -> ServiceState {
  if let Some(process) = child {
    match process.try_wait() {
      Ok(None) => ServiceState::Running,
      Ok(Some(_)) | Err(_) => {
        *child = None;
        ServiceState::Failed
      }
    }
  } else if executable.is_file() {
    ServiceState::Installed
  } else {
    ServiceState::NotInstalled
  }
}

fn mariadb_state(
  child: &mut Option<Child>,
  recovered_pid: &mut Option<u32>,
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  default_port: u16,
) -> ServiceState {
  let state = child_state(child, mariadb_server_binary(&runtimes.mariadb));
  if matches!(state, ServiceState::Installed)
    && recovered_process_running(recovered_pid, paths, runtimes, default_port)
  {
    ServiceState::Running
  } else {
    state
  }
}

#[cfg(unix)]
fn recover_mariadb_pid(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  _default_port: u16,
) -> Option<u32> {
  use std::os::unix::fs::FileTypeExt;
  use std::os::unix::net::UnixStream;

  if !mariadb_server_binary(&runtimes.mariadb).is_file() {
    return None;
  }
  let service = paths.services.join("mariadb");
  let socket = service.join("mariadb.sock");
  if !std::fs::symlink_metadata(&socket)
    .ok()?
    .file_type()
    .is_socket()
  {
    return None;
  }
  let pid = std::fs::read_to_string(service.join("mariadb.pid"))
    .ok()?
    .trim()
    .parse::<u32>()
    .ok()?;
  if !unix_process_running(pid) || UnixStream::connect(socket).is_err() {
    return None;
  }
  Some(pid)
}

#[cfg(windows)]
fn recover_mariadb_pid(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  default_port: u16,
) -> Option<u32> {
  recover_windows_mariadb_pid(
    paths,
    runtimes,
    default_port,
    running_windows_process_executable,
  )
}

#[cfg(any(windows, test))]
fn recover_windows_mariadb_pid(
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  default_port: u16,
  process_executable: impl FnOnce(u32) -> Option<PathBuf>,
) -> Option<u32> {
  if !runtimes.mariadb.join("bin/mariadbd.exe").is_file() {
    return None;
  }
  let pid = std::fs::read_to_string(paths.services.join("mariadb/mariadb.pid"))
    .ok()?
    .trim()
    .parse::<u32>()
    .ok()
    .filter(|pid| *pid > 0)?;
  let executable = process_executable(pid)?;
  if !is_managed_windows_mariadb_executable(&executable, runtimes) {
    return None;
  }
  let settings = load_mariadb_settings(paths, default_port).ok()?;
  TcpStream::connect_timeout(
    &std::net::SocketAddr::from((Ipv4Addr::LOCALHOST, settings.port)),
    Duration::from_millis(100),
  )
  .ok()?;
  Some(pid)
}

#[cfg(windows)]
fn running_windows_process_executable(pid: u32) -> Option<PathBuf> {
  use std::ffi::OsString;
  use std::os::windows::ffi::OsStringExt;

  use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
  use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
  };

  let process = unsafe {
    OpenProcess(
      PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
      0,
      pid,
    )
  };
  if process.is_null() {
    return None;
  }
  let mut buffer = vec![0_u16; 32_768];
  let mut length = buffer.len() as u32;
  let running = unsafe { WaitForSingleObject(process, 0) } == WAIT_TIMEOUT;
  let has_path = running
    && unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) } != 0;
  unsafe {
    CloseHandle(process);
  }
  has_path.then(|| PathBuf::from(OsString::from_wide(&buffer[..length as usize])))
}

#[cfg(unix)]
fn recovered_process_running(
  pid: &mut Option<u32>,
  _paths: &AppPaths,
  _runtimes: &RuntimePaths,
  _default_port: u16,
) -> bool {
  if pid.is_some_and(unix_process_running) {
    true
  } else {
    *pid = None;
    false
  }
}

#[cfg(windows)]
fn recovered_process_running(
  pid: &mut Option<u32>,
  paths: &AppPaths,
  runtimes: &RuntimePaths,
  default_port: u16,
) -> bool {
  *pid = recover_mariadb_pid(paths, runtimes, default_port);
  pid.is_some()
}

#[cfg(unix)]
fn unix_process_running(pid: u32) -> bool {
  use nix::sys::signal::kill;
  use nix::unistd::Pid;

  i32::try_from(pid)
    .ok()
    .is_some_and(|pid| kill(Pid::from_raw(pid), None).is_ok())
}

#[cfg(unix)]
async fn stop_process(pid: u32, description: &str) -> Result<()> {
  use nix::errno::Errno;
  use nix::sys::signal::{kill, Signal};
  use nix::unistd::Pid;

  let pid = i32::try_from(pid)
    .with_context(|| format!("{description} PID is outside the supported range"))?;
  let pid = Pid::from_raw(pid);
  if let Err(error) = kill(pid, Signal::SIGTERM) {
    if error != Errno::ESRCH {
      return Err(error).with_context(|| format!("unable to stop {description} process"));
    }
    return Ok(());
  }

  let started = tokio::time::Instant::now();
  while started.elapsed() < Duration::from_secs(3) {
    if !unix_process_running(pid.as_raw() as u32) {
      return Ok(());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }

  if let Err(error) = kill(pid, Signal::SIGKILL) {
    if error != Errno::ESRCH {
      return Err(error).with_context(|| format!("unable to force-stop {description} process"));
    }
  }
  Ok(())
}

#[derive(Debug, serde::Deserialize)]
struct RawPhpFpmPoolStatus {
  #[serde(rename = "active processes")]
  active_processes: u32,
  #[serde(rename = "idle processes")]
  idle_processes: u32,
  #[serde(rename = "total processes")]
  total_processes: u32,
  #[serde(rename = "listen queue")]
  listen_queue: u32,
  #[serde(rename = "max listen queue")]
  max_listen_queue: u32,
  #[serde(rename = "max children reached")]
  max_children_reached: u64,
  #[serde(rename = "slow requests")]
  slow_requests: u64,
}

async fn query_php_fpm_status(
  http_port: u16,
  domain: &str,
  version: &PhpVersion,
) -> Result<PhpFpmPoolStatus> {
  let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, http_port);
  let mut stream = tokio::time::timeout(
    Duration::from_millis(500),
    tokio::net::TcpStream::connect(address),
  )
  .await
  .context("PHP-FPM status connection timed out")??;
  let request = format!(
    "GET {PHP_FPM_STATUS_PATH}?json HTTP/1.0\r\nHost: {domain}\r\nConnection: close\r\n\r\n"
  );
  tokio::time::timeout(
    Duration::from_millis(500),
    stream.write_all(request.as_bytes()),
  )
  .await
  .context("PHP-FPM status request timed out")??;
  let mut response = Vec::new();
  tokio::time::timeout(
    Duration::from_millis(500),
    stream.read_to_end(&mut response),
  )
  .await
  .context("PHP-FPM status response timed out")??;
  let response = String::from_utf8(response).context("PHP-FPM status response is not UTF-8")?;
  parse_php_fpm_status_response(&response, version)
}

fn parse_php_fpm_status_response(response: &str, version: &PhpVersion) -> Result<PhpFpmPoolStatus> {
  let (headers, body) = response
    .split_once("\r\n\r\n")
    .context("PHP-FPM status response is missing HTTP headers")?;
  let status_line = headers.lines().next().unwrap_or_default();
  if !status_line.contains(" 200 ") {
    bail!("PHP-FPM status returned {status_line}");
  }
  let raw: RawPhpFpmPoolStatus =
    serde_json::from_str(body.trim()).context("invalid PHP-FPM status JSON")?;
  Ok(PhpFpmPoolStatus {
    version: version.clone(),
    active_processes: raw.active_processes,
    idle_processes: raw.idle_processes,
    total_processes: raw.total_processes,
    listen_queue: raw.listen_queue,
    max_listen_queue: raw.max_listen_queue,
    max_children_reached: raw.max_children_reached,
    slow_requests: raw.slow_requests,
  })
}

fn php_fpm_state(
  processes: &mut HashMap<PhpVersion, PhpProcess>,
  expected_versions: &BTreeSet<PhpVersion>,
  runtimes: &RuntimePaths,
) -> ServiceState {
  if expected_versions.is_empty() {
    return if runtimes.has_any_php() {
      ServiceState::Installed
    } else {
      ServiceState::NotInstalled
    };
  }

  let mut failed_versions = Vec::new();
  for version in expected_versions {
    match processes.get_mut(version) {
      Some(process) => match process.child.try_wait() {
        Ok(None) => {}
        Ok(Some(_)) | Err(_) => failed_versions.push(version.clone()),
      },
      None => failed_versions.push(version.clone()),
    }
  }
  if failed_versions.is_empty() {
    ServiceState::Running
  } else {
    for version in failed_versions {
      processes.remove(&version);
    }
    ServiceState::Failed
  }
}

fn dns_ingress_ready(port: u16) -> bool {
  let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
  let Ok(socket) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)) else {
    return false;
  };
  if socket
    .set_read_timeout(Some(Duration::from_millis(200)))
    .is_err()
  {
    return false;
  }

  let query = [
    0xFA, 0xBD, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, b'f', b'a', b'b',
    b'd', b'e', b'v', 0x04, b't', b'e', b's', b't', 0x00, 0x00, 0x01, 0x00, 0x01,
  ];
  if socket.send_to(&query, address).is_err() {
    return false;
  }

  let mut response = [0u8; 512];
  match socket.recv_from(&mut response) {
    Ok((length, _)) => dns_response_is_success(&response[..length], [0xFA, 0xBD]),
    Err(_) => false,
  }
}

fn dns_response_is_success(response: &[u8], transaction_id: [u8; 2]) -> bool {
  response.len() >= 12
    && response[0..2] == transaction_id
    && response[2] & 0x80 != 0
    && response[3] & 0x0F == 0
    && u16::from_be_bytes([response[6], response[7]]) > 0
}

fn http_ingress_ready(port: u16) -> bool {
  TcpStream::connect_timeout(
    &SocketAddrV4::new(Ipv4Addr::LOCALHOST, port).into(),
    Duration::from_millis(200),
  )
  .is_ok()
}

async fn wait_for_ingress(ports: ServicePorts, timeout: Duration) -> Result<()> {
  let started = tokio::time::Instant::now();
  while started.elapsed() < timeout {
    if dns_ingress_ready(ports.dns)
      && http_ingress_ready(ports.http)
      && http_ingress_ready(ports.https)
    {
      return Ok(());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  bail!(
    "system ingress is unavailable on DNS port {}, HTTP port {}, or HTTPS port {}",
    ports.dns,
    ports.http,
    ports.https
  )
}

#[cfg(test)]
mod tests {
  use std::cell::Cell;

  use fabdev_core::PhpVersion;
  use uuid::Uuid;

  use super::*;

  #[tokio::test]
  async fn diagnoses_a_site_without_exposing_project_paths() {
    let root = std::env::temp_dir().join(format!("fabdev-diagnostic-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    paths.ensure().expect("create diagnostic directories");
    let project = root.join("projects/erp-demo");
    let document_root = project.join("public");
    std::fs::create_dir_all(&document_root).expect("create document root");
    std::fs::write(
      paths.logs.join("nginx-error.log"),
      format!(
        "localhost error while reading {}\n",
        document_root.display()
      ),
    )
    .expect("write diagnostic log");
    let site = Site {
      id: Uuid::new_v4(),
      name: "ERP Demo".to_owned(),
      domain: "localhost".to_owned(),
      project_path: project,
      document_root,
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let mut supervisor = ServiceSupervisor::new(
      paths,
      RuntimePaths::from_runtime_root(root.join("runtimes")),
      ServicePorts {
        dns: 53_535,
        http: 59_080,
        https: 59_443,
        mariadb: 53_306,
      },
    );

    let report = supervisor.diagnose_site(&site).await;

    assert_eq!(report.checks.len(), 9);
    assert!(report.checks.iter().any(|check| {
      check.kind == SiteDiagnosticCheckKind::Dns
        && check.status == SiteDiagnosticStatus::Warning
        && check
          .detail
          .as_deref()
          .is_some_and(|detail| detail.contains("Loopback resolution available"))
    }));
    assert_eq!(report.recent_logs.len(), 1);
    assert!(report.recent_logs[0].line.contains("<documentRoot>"));
    assert!(!report.recent_logs[0]
      .line
      .contains(root.to_string_lossy().as_ref()));

    std::fs::remove_dir_all(root).expect("remove diagnostic fixture");
  }

  #[test]
  fn redacts_sensitive_diagnostic_log_lines_and_url_credentials() {
    let root = PathBuf::from("/Users/example/Library/Application Support/FabDev");
    let paths = AppPaths::from_root(&root);
    let site = Site {
      id: Uuid::new_v4(),
      name: "ERP Demo".to_owned(),
      domain: "erp-demo.test".to_owned(),
      project_path: PathBuf::from("/Users/example/Sites/erp-demo"),
      document_root: PathBuf::from("/Users/example/Sites/erp-demo/public"),
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };

    assert_eq!(
      redact_diagnostic_log_line("Authorization: Bearer private", &paths, &site),
      "[sensitive content redacted]"
    );
    assert_eq!(
      redact_diagnostic_log_line(
        "erp-demo.test upstream http://admin:private@example.test failed; retry https://user:hidden@example.test",
        &paths,
        &site,
      ),
      "erp-demo.test upstream http://<credentials>@example.test failed; retry https://<credentials>@example.test"
    );
    assert_eq!(
      redact_known_path("unchanged", Path::new(""), "<path>"),
      "unchanged"
    );
  }

  fn add_php_runtime(root: &Path, version: &str) -> PathBuf {
    let runtime = root.join(version);
    if cfg!(windows) {
      std::fs::create_dir_all(&runtime).expect("create PHP Runtime fixture");
      std::fs::write(runtime.join("php-cgi.exe"), "fixture").expect("write PHP CGI fixture");
    } else {
      std::fs::create_dir_all(runtime.join("sbin")).expect("create PHP Runtime fixture");
      std::fs::create_dir_all(runtime.join("lib/php/extensions/no-debug-non-zts-fixture"))
        .expect("create PHP extension fixture");
      std::fs::write(runtime.join("sbin/php-fpm"), "fixture").expect("write PHP-FPM fixture");
      std::fs::write(
        runtime.join("lib/php/extensions/no-debug-non-zts-fixture/opcache.so"),
        "fixture",
      )
      .expect("write OPcache fixture");
      std::fs::write(
        runtime.join("lib/php/extensions/no-debug-non-zts-fixture/imagick.so"),
        "fixture",
      )
      .expect("write Imagick fixture");
    }
    runtime
  }

  #[cfg(unix)]
  fn php_ini_save_fixture(script: &str) -> (PathBuf, ServiceSupervisor, PhpVersion) {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!(
      "fd-ini-{}",
      &Uuid::new_v4().simple().to_string()[..8]
    ));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create PHP settings fixture");
    let runtimes = RuntimePaths::from_runtime_root(root.join("runtime"));
    let runtime = add_php_runtime(&runtimes.php, "8.2.33");
    let executable = php_server_binary(&runtime);
    std::fs::write(&executable, script).expect("write PHP validator fixture");
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755))
      .expect("make PHP validator executable");
    let version = PhpVersion::new(8, 2);
    generate_php_config(&paths, &runtimes, &version).expect("initialize PHP settings");
    std::fs::write(
      managed_php_ini_path(&paths, &version),
      "memory_limit = 256M\n",
    )
    .expect("write original PHP settings");
    let supervisor = ServiceSupervisor::new(
      paths,
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    (root, supervisor, version)
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn php_fpm_save_attempts_recovery_after_a_failed_restart() {
    let (root, mut supervisor, version) = php_ini_save_fixture(
      "#!/bin/sh\nfor arg in \"$@\"; do\n  if [ \"$arg\" = \"-t\" ]; then exit 0; fi\ndone\nprintf 'start\\n' >> \"$(dirname \"$0\")/starts\"\nexit 1\n",
    );
    save_php_fpm_request_timeout(&supervisor.paths, &version, 180).unwrap();
    let settings = php_fpm_settings_path(&supervisor.paths, &version);
    let previous = std::fs::read(&settings).unwrap();
    supervisor.expected_php_versions.insert(version.clone());
    let result = supervisor.save_php_fpm_settings(&version, 240).await;
    let restored = std::fs::read(&settings).unwrap();
    let pool = std::fs::read_to_string(
      php_service_path(&supervisor.paths, &version).join("php-fpm.d/www.conf"),
    )
    .unwrap();
    let starts = std::fs::read_to_string(
      supervisor
        .runtimes
        .resolve_php(&version)
        .unwrap()
        .join("sbin/starts"),
    )
    .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(result.is_err());
    assert_eq!(restored, previous);
    assert!(pool.contains("request_terminate_timeout = 180s"));
    assert_eq!(
      starts.lines().count(),
      2,
      "the previous PHP-FPM configuration must be restarted after an apply failure"
    );
    assert!(result
      .unwrap_err()
      .to_string()
      .contains("unable to restore previous PHP-FPM request timeout"));
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn php_fpm_save_preserves_inactive_state_and_absent_settings_on_failure() {
    let (root, mut supervisor, version) = php_ini_save_fixture("#!/bin/sh\nexit 1\n");
    let settings = php_fpm_settings_path(&supervisor.paths, &version);
    assert!(!settings.exists());
    assert!(supervisor
      .save_php_fpm_settings(&version, 240)
      .await
      .is_err());
    assert!(!settings.exists());
    assert!(!supervisor.expected_php_versions.contains(&version));
    assert!(!supervisor.php_fpm.contains_key(&version));
    let pool = std::fs::read_to_string(
      php_service_path(&supervisor.paths, &version).join("php-fpm.d/www.conf"),
    )
    .unwrap();
    assert!(pool.contains("request_terminate_timeout = 180s"));
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn php_ini_save_restores_contents_after_stop_cleanup_failure() {
    let (root, mut supervisor, version) = php_ini_save_fixture("#!/bin/sh\nexit 0\n");
    let service = php_service_path(&supervisor.paths, &version);
    std::fs::create_dir(service.join("php-fpm.pid")).expect("force PID cleanup failure");
    supervisor.expected_php_versions.insert(version.clone());

    let result = supervisor
      .save_php_ini(&version, "memory_limit = 384M\n")
      .await;
    let managed = std::fs::read_to_string(managed_php_ini_path(&supervisor.paths, &version))
      .expect("read managed PHP settings");
    let generated =
      std::fs::read_to_string(service.join("php.ini")).expect("read generated PHP settings");
    std::fs::remove_dir_all(root).expect("remove PHP settings fixture");

    assert!(result.is_err());
    let error = result.unwrap_err().to_string();
    assert!(error.contains("unable to apply php.ini"), "{error}");
    assert!(
      error.contains("unable to restore previous PHP configuration"),
      "{error}"
    );
    assert_eq!(managed, "memory_limit = 256M\n");
    assert_eq!(generated, managed);
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn php_ini_save_keeps_inactive_php_stopped_after_success_or_validation_failure() {
    for (script, succeeds) in [
      ("#!/bin/sh\nexit 0\n", true),
      ("#!/bin/sh\nexit 1\n", false),
    ] {
      let (root, mut supervisor, version) = php_ini_save_fixture(script);
      let result = supervisor
        .save_php_ini(&version, "memory_limit = 384M\n")
        .await;
      let managed = std::fs::read_to_string(managed_php_ini_path(&supervisor.paths, &version))
        .expect("read managed PHP settings");
      let generated =
        std::fs::read_to_string(php_service_path(&supervisor.paths, &version).join("php.ini"))
          .expect("read generated PHP settings");
      std::fs::remove_dir_all(root).expect("remove PHP settings fixture");

      assert_eq!(result.is_ok(), succeeds);
      assert_eq!(
        managed,
        if succeeds {
          "memory_limit = 384M\n"
        } else {
          "memory_limit = 256M\n"
        }
      );
      assert_eq!(generated, managed);
      assert!(!supervisor.expected_php_versions.contains(&version));
      assert!(!supervisor.php_fpm.contains_key(&version));
    }
  }

  #[test]
  fn creates_windows_nginx_work_directories_idempotently() {
    let root = std::env::temp_dir().join(format!("fabdev-nginx-work-{}", Uuid::new_v4()));
    let runtime = root.join("nginx/current");

    ensure_windows_nginx_work_directories(&runtime).expect("create Nginx work directories");
    ensure_windows_nginx_work_directories(&runtime).expect("reuse Nginx work directories");

    assert!(runtime.join("logs").is_dir());
    assert!(runtime.join("temp").is_dir());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn configures_the_windows_php_fastcgi_worker_pool() {
    assert_eq!(
      windows_php_fastcgi_environment(8),
      [
        ("PHP_FCGI_CHILDREN", "8".to_owned()),
        ("PHP_FCGI_MAX_REQUESTS", "500".to_owned()),
      ]
    );
  }

  #[cfg(unix)]
  #[test]
  fn persists_php_fpm_request_timeout_per_php_series() {
    let root = std::env::temp_dir().join(format!("fabdev-fpm-settings-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let php82: PhpVersion = "8.2".parse().expect("parse PHP version");
    let php84: PhpVersion = "8.4".parse().expect("parse PHP version");

    assert_eq!(
      load_php_fpm_request_timeout(&paths, &php82).expect("load default timeout"),
      180
    );
    save_php_fpm_request_timeout(&paths, &php82, 360).expect("save timeout");
    assert_eq!(
      load_php_fpm_request_timeout(&paths, &php82).expect("load saved timeout"),
      360
    );
    assert_eq!(
      load_php_fpm_request_timeout(&paths, &php84).expect("load other PHP timeout"),
      180
    );
    assert!(save_php_fpm_request_timeout(&paths, &php82, 0).is_err());
    assert!(save_php_fpm_request_timeout(&paths, &php82, 361).is_err());
    assert_eq!(
      load_php_fpm_request_timeout(&paths, &php82).expect("preserve saved timeout"),
      360
    );

    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn persists_windows_php_fastcgi_workers_per_php_series() {
    let root = std::env::temp_dir().join(format!("fabdev-fastcgi-settings-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let php82: PhpVersion = "8.2".parse().expect("parse PHP version");
    let php84: PhpVersion = "8.4".parse().expect("parse PHP version");

    assert_eq!(
      load_windows_php_fastcgi_workers(&paths, &php82).expect("load default workers"),
      4
    );
    save_windows_php_fastcgi_settings(&paths, &php82, 8).expect("save workers");
    assert_eq!(
      load_windows_php_fastcgi_workers(&paths, &php82).expect("load saved workers"),
      8
    );
    assert_eq!(
      load_windows_php_fastcgi_workers(&paths, &php84).expect("load other PHP workers"),
      4
    );
    assert!(save_windows_php_fastcgi_settings(&paths, &php82, 16).is_err());

    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn identifies_only_managed_windows_runtime_processes() {
    let runtimes = RuntimePaths {
      dnsmasq: PathBuf::from(r"C:\FabDev\data\runtimes\dnsmasq\current"),
      nginx: PathBuf::from(r"C:\FabDev\data\runtimes\nginx\current"),
      php: PathBuf::from(r"C:\FabDev\data\runtimes\php"),
      mariadb: PathBuf::from(r"C:\FabDev\data\runtimes\mariadb\current"),
    };

    assert!(is_managed_windows_web_executable(
      Path::new(r"\\?\C:\FABDEV\data\runtimes\nginx\current\nginx.exe"),
      &runtimes
    ));
    assert!(is_managed_windows_web_executable(
      Path::new(r"C:\FabDev\data\runtimes\php\8.2.33\php-cgi.exe"),
      &runtimes
    ));
    assert!(!is_managed_windows_web_executable(
      Path::new(r"C:\tools\nginx\nginx.exe"),
      &runtimes
    ));
    assert!(is_managed_windows_mariadb_executable(
      Path::new(r"C:\FabDev\data\runtimes\mariadb\11.8.3\bin\mariadbd.exe"),
      &runtimes
    ));
    assert!(!is_managed_windows_mariadb_executable(
      Path::new(r"C:\MariaDB\bin\mariadbd.exe"),
      &runtimes
    ));
  }

  #[cfg(windows)]
  #[test]
  fn generate_configs_recreates_missing_windows_nginx_work_directories() {
    let root = std::env::temp_dir().join(format!("fabdev-nginx-config-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(paths.runtimes.clone());
    let project = root.join("project");
    std::fs::create_dir_all(&project).expect("create project fixture");
    std::fs::create_dir_all(&runtimes.nginx).expect("create Nginx Runtime fixture");
    let site = Site {
      id: Uuid::new_v4(),
      name: "Windows Demo".to_owned(),
      domain: "windows-demo.test".to_owned(),
      project_path: project.clone(),
      document_root: project,
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };

    generate_configs(
      &paths,
      &runtimes,
      ServicePorts {
        dns: 53,
        http: 80,
        https: 443,
        mariadb: 3306,
      },
      &[site],
    )
    .expect("generate Windows service configs");

    assert!(runtimes.nginx.join("logs").is_dir());
    assert!(runtimes.nginx.join("temp").is_dir());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[test]
  fn identifies_only_managed_web_processes_after_agent_restart() {
    let paths = AppPaths::from_root("/tmp/fabDev Application Support");
    let runtimes = RuntimePaths::from_runtime_root(paths.runtimes.clone());
    let php_74_config = paths.services.join("php/7.4/php-fpm.conf");
    let php_82_config = paths.services.join("php/8.2/php-fpm.conf");
    let processes = format!(
      "  100 {} --keep-in-foreground --conf-file={}\n  101 {} -p {}/ -c {} -g daemon off;\n  102 {}/8.2.33/sbin/php-fpm -y {} -F\n  103 php-fpm: master process ({})\n  104 /usr/local/sbin/dnsmasq --conf-file={}\n  105 {} --conf-file=/tmp/unmanaged-dnsmasq.conf\n  106 /Applications/fabDev.app/Contents/MacOS/fabdev-agent\n  107 nginx: master process {} -p {}/ -c {} -g daemon off;\n  108 nginx: master process /usr/local/sbin/nginx -c {}\n",
      dnsmasq_binary(&runtimes.dnsmasq).display(),
      paths.services.join("dnsmasq.conf").display(),
      nginx_binary(&runtimes.nginx).display(),
      runtimes.nginx.display(),
      paths.services.join("nginx/nginx.conf").display(),
      runtimes.php.display(),
      php_82_config.display(),
      php_74_config.display(),
      paths.services.join("dnsmasq.conf").display(),
      dnsmasq_binary(&runtimes.dnsmasq).display(),
      nginx_binary(&runtimes.nginx).display(),
      runtimes.nginx.display(),
      paths.services.join("nginx/nginx.conf").display(),
      paths.services.join("nginx/nginx.conf").display(),
    );

    let pids = managed_process_ids_from_output(&processes, 999, |command| {
      is_managed_web_process(command, &paths, &runtimes)
    });

    assert_eq!(pids, vec![100, 101, 102, 103, 107]);
  }

  #[cfg(unix)]
  #[test]
  fn identifies_only_direct_nginx_workers() {
    let processes = "  100 1\n  101 100\n  102 100\n  103 101\n  104 999\n";

    assert_eq!(
      child_process_ids_from_ps_output(processes, 100),
      vec![101, 102]
    );
  }

  #[cfg(any(unix, windows))]
  #[tokio::test]
  async fn waits_for_previous_nginx_workers_before_retiring_php() {
    let running = wait_for_processes_to_exit(&[std::process::id()], Duration::from_millis(1)).await;
    let stopped = wait_for_processes_to_exit(&[u32::MAX], Duration::from_millis(100)).await;

    assert!(running.is_err());
    assert!(stopped.is_ok());
  }

  #[cfg(windows)]
  #[test]
  fn distinguishes_exited_windows_processes_from_unknown_or_inaccessible_processes() {
    use windows_sys::Win32::Foundation::{
      ERROR_ACCESS_DENIED, ERROR_INVALID_HANDLE, ERROR_INVALID_PARAMETER, WAIT_FAILED,
      WAIT_OBJECT_0, WAIT_TIMEOUT,
    };

    assert!(!windows_process_may_be_running(Err(
      ERROR_INVALID_PARAMETER
    )));
    assert!(windows_process_may_be_running(Err(ERROR_ACCESS_DENIED)));
    assert!(windows_process_may_be_running(Err(ERROR_INVALID_HANDLE)));
    assert!(!windows_process_may_be_running(Ok(WAIT_OBJECT_0)));
    assert!(windows_process_may_be_running(Ok(WAIT_TIMEOUT)));
    assert!(windows_process_may_be_running(Ok(WAIT_FAILED)));
    assert!(process_running(0));
  }

  #[cfg(windows)]
  #[test]
  fn windows_reload_process_fixture() {
    if std::env::var_os("FABDEV_RELOAD_PROCESS_FIXTURE").is_some() {
      let mut line = String::new();
      std::io::stdin()
        .read_line(&mut line)
        .expect("wait for fixture release");
    }
  }

  #[cfg(windows)]
  #[tokio::test]
  async fn retires_unused_windows_php_after_the_previous_worker_exits() {
    let spawn_fixture = || {
      Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", "tests::windows_reload_process_fixture"])
        .env("FABDEV_RELOAD_PROCESS_FIXTURE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn isolated process fixture")
    };
    let mut worker = spawn_fixture();
    let worker_pid = worker.id().expect("worker PID");
    assert!(process_running(worker_pid));
    let active = wait_for_processes_to_exit(&[worker_pid], Duration::from_millis(10)).await;
    assert!(
      active.is_err(),
      "running workers must retain their PHP pool"
    );
    drop(worker.stdin.take());
    tokio::time::timeout(Duration::from_secs(5), worker.wait())
      .await
      .expect("worker should exit")
      .expect("reap worker");
    assert!(!process_running(worker_pid));
    drop(worker);
    assert!(
      !process_running(worker_pid),
      "a released PID must not be considered alive"
    );

    let root = std::env::temp_dir().join(format!("fabdev-php-retire-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(paths.runtimes.clone());
    let version: PhpVersion = "8.2".parse().unwrap();
    let service = php_service_path(&paths, &version);
    std::fs::create_dir_all(&service).expect("create fixture service");
    let php = spawn_fixture();
    let php_pid = php.id().expect("PHP fixture PID");
    std::fs::write(service.join("php-fpm.pid"), php_pid.to_string()).unwrap();
    std::fs::write(service.join("php-fpm.sock"), "stale fixture").unwrap();
    let runtime = add_php_runtime(&runtimes.php, "8.2.33");
    let newer = add_php_runtime(&runtimes.php, "8.2.37");
    let mut supervisor = ServiceSupervisor::new(paths, runtimes, ServicePorts::system());
    supervisor.php_fpm.insert(
      version.clone(),
      PhpProcess {
        child: php,
        runtime: runtime.clone(),
      },
    );
    let usage = supervisor.php_runtime_usage(&[]).unwrap();
    assert!(usage.contains_key(&runtime));
    assert!(!usage.contains_key(&newer));
    supervisor.expected_php_versions.insert(version.clone());

    supervisor
      .stop_php_version_after_nginx_reload(&version, &NginxReloadDrain::Workers(vec![worker_pid]))
      .await
      .expect("retire unused PHP pool");

    assert!(!supervisor.php_fpm.contains_key(&version));
    assert!(!supervisor.expected_php_versions.contains(&version));
    assert!(supervisor.php_runtime_usage(&[]).unwrap().is_empty());
    assert!(!process_running(php_pid));
    assert!(!service.join("php-fpm.pid").exists());
    assert!(!service.join("php-fpm.sock").exists());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn stop_all_terminates_an_untracked_managed_dns_process() {
    use nix::sys::signal::{kill, Signal};
    use nix::unistd::Pid;

    let root = std::env::temp_dir().join(format!("fabdev-orphan-dns-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(paths.runtimes.clone());
    paths.ensure().expect("create app paths");
    std::fs::create_dir_all(runtimes.dnsmasq.join("sbin")).expect("create dnsmasq Runtime fixture");
    let dnsmasq = dnsmasq_binary(&runtimes.dnsmasq);
    std::fs::copy("/usr/bin/yes", &dnsmasq).expect("copy process fixture");
    let config = paths.services.join("dnsmasq.conf");
    std::fs::write(&config, "fixture").expect("write dnsmasq config fixture");
    let mut child = std::process::Command::new(&dnsmasq)
      .arg("--keep-in-foreground")
      .arg(format!("--conf-file={}", config.display()))
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .expect("start untracked dnsmasq fixture");
    let pid = child.id();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
      let result = child.wait();
      let _ = sender.send(result);
    });

    let mut supervisor = ServiceSupervisor::new(
      paths,
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    let stopped = supervisor.stop_all().await;
    if stopped.is_err() {
      let _ = kill(Pid::from_raw(pid as i32), Signal::SIGKILL);
    }
    let wait_result = receiver
      .recv_timeout(Duration::from_secs(2))
      .expect("untracked dnsmasq fixture exited");

    stopped.expect("stop untracked dnsmasq");
    wait_result.expect("reap untracked dnsmasq fixture");
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn removes_stale_web_pid_and_socket_files_for_every_php_series() {
    let root = std::env::temp_dir().join(format!("fabdev-stale-services-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    for path in [
      paths.services.join("dnsmasq.pid"),
      paths.services.join("nginx/nginx.pid"),
      paths.services.join("php/7.4/php-fpm.pid"),
      paths.services.join("php/7.4/php-fpm.sock"),
      paths.services.join("php/8.2/php-fpm.pid"),
      paths.services.join("php/8.2/php-fpm.sock"),
    ] {
      std::fs::create_dir_all(path.parent().expect("service artifact parent"))
        .expect("create service artifact parent");
      std::fs::write(path, "fixture").expect("write service artifact");
    }

    remove_web_service_artifacts(&paths).expect("remove stale service artifacts");

    assert!(!paths.services.join("dnsmasq.pid").exists());
    assert!(!paths.services.join("nginx/nginx.pid").exists());
    assert!(!paths.services.join("php/7.4/php-fpm.pid").exists());
    assert!(!paths.services.join("php/7.4/php-fpm.sock").exists());
    assert!(!paths.services.join("php/8.2/php-fpm.pid").exists());
    assert!(!paths.services.join("php/8.2/php-fpm.sock").exists());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn parses_php_fpm_status_metrics() {
    let response = concat!(
      "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n",
      r#"{"active processes":3,"idle processes":5,"total processes":8,"listen queue":1,"max listen queue":2,"max children reached":4,"slow requests":6}"#
    );

    let version = "8.2".parse::<PhpVersion>().expect("parse PHP version");
    let status =
      parse_php_fpm_status_response(response, &version).expect("parse PHP-FPM status response");

    assert_eq!(status.version, version);
    assert_eq!(status.active_processes, 3);
    assert_eq!(status.idle_processes, 5);
    assert_eq!(status.total_processes, 8);
    assert_eq!(status.listen_queue, 1);
    assert_eq!(status.max_listen_queue, 2);
    assert_eq!(status.max_children_reached, 4);
    assert_eq!(status.slow_requests, 6);
  }

  async fn php_fpm_status_fixture(
    versions: &[&str],
  ) -> (ServiceSupervisor, Vec<Site>, tokio::net::TcpListener) {
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
      .await
      .unwrap();
    let root = std::env::temp_dir().join(format!("fabdev-pool-status-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let mut supervisor = ServiceSupervisor::new(
      paths,
      RuntimePaths::from_runtime_root(root.join("runtimes")),
      ServicePorts {
        http: listener.local_addr().unwrap().port(),
        ..ServicePorts::system()
      },
    );
    let sites = versions
      .iter()
      .map(|version| {
        let version: PhpVersion = version.parse().unwrap();
        supervisor.expected_php_versions.insert(version.clone());
        Site {
          id: Uuid::new_v4(),
          name: format!("PHP {version}"),
          domain: format!("php-{}-{}.test", version.major, version.minor),
          project_path: root.clone(),
          document_root: root.clone(),
          php_version: Some(version),
          enabled: true,
          secured: false,
          upstream_response_timeout_seconds: 120,
        }
      })
      .collect();
    (supervisor, sites, listener)
  }

  async fn accept_php_fpm_status_request(
    listener: &tokio::net::TcpListener,
  ) -> (tokio::net::TcpStream, String) {
    let (mut stream, _) = listener.accept().await.unwrap();
    let mut request = Vec::new();
    let mut buffer = [0; 512];
    while !request.ends_with(b"\r\n\r\n") {
      let length = stream.read(&mut buffer).await.unwrap();
      assert!(length > 0, "status request must contain complete headers");
      request.extend_from_slice(&buffer[..length]);
    }
    (stream, String::from_utf8(request).unwrap())
  }

  fn php_fpm_status_response(active: usize) -> String {
    format!(
      "HTTP/1.0 200 OK\r\n\r\n{{\"active processes\":{active},\"idle processes\":5,\"total processes\":8,\"listen queue\":1,\"max listen queue\":2,\"max children reached\":4,\"slow requests\":6}}"
    )
  }

  #[tokio::test]
  async fn queries_php_fpm_pools_concurrently_and_keeps_version_order() {
    let (mut supervisor, mut sites, listener) =
      php_fpm_status_fixture(&["7.4", "8.2", "8.4", "8.5"]).await;
    let domains = sites
      .iter()
      .map(|site| site.domain.clone())
      .collect::<Vec<_>>();
    let mut disabled = sites[0].clone();
    disabled.enabled = false;
    disabled.domain = "disabled.test".to_owned();
    sites.insert(0, disabled);
    let mut duplicate = sites[2].clone();
    duplicate.domain = "duplicate.test".to_owned();
    sites.push(duplicate);
    supervisor
      .expected_php_versions
      .insert("8.3".parse().unwrap());
    let server = async {
      let mut connections = Vec::new();
      for _ in 0..4 {
        let (stream, request) = accept_php_fpm_status_request(&listener).await;
        assert!(request.starts_with("GET /__fabdev/php-fpm-status?json HTTP/1.0\r\n"));
        let index = domains
          .iter()
          .position(|domain| request.contains(&format!("Host: {domain}\r\n")))
          .expect("only the first enabled Site for each expected version is queried");
        connections.push((stream, index));
      }
      for (mut stream, index) in connections.into_iter().rev() {
        stream
          .write_all(php_fpm_status_response(index).as_bytes())
          .await
          .unwrap();
      }
    };
    let (statuses, ()) = tokio::time::timeout(Duration::from_secs(3), async {
      tokio::join!(supervisor.php_fpm_pool_statuses(&sites), server)
    })
    .await
    .expect("all pool requests should be sent before waiting for responses");
    assert_eq!(
      statuses
        .iter()
        .map(|status| status.version.to_string())
        .collect::<Vec<_>>(),
      ["7.4", "8.2", "8.4", "8.5"]
    );
    assert_eq!(
      statuses
        .iter()
        .map(|status| status.active_processes)
        .collect::<Vec<_>>(),
      [0, 1, 2, 3]
    );
    assert!(
      tokio::time::timeout(Duration::from_millis(20), listener.accept())
        .await
        .is_err()
    );
  }

  #[tokio::test]
  async fn php_fpm_pool_status_retains_healthy_pools_when_others_fail_or_time_out() {
    let (supervisor, sites, listener) =
      php_fpm_status_fixture(&["7.4", "8.1", "8.2", "8.4", "8.5"]).await;
    let server = async {
      let mut clients = tokio::task::JoinSet::new();
      for _ in 0..5 {
        let (mut stream, request) = accept_php_fpm_status_request(&listener).await;
        clients.spawn(async move {
          if request.contains("Host: php-8-5.test\r\n") {
            stream
              .write_all(php_fpm_status_response(3).as_bytes())
              .await
              .unwrap();
          } else if request.contains("Host: php-8-4.test\r\n") {
            stream
              .write_all(b"HTTP/1.0 200 OK\r\n\r\ninvalid JSON")
              .await
              .unwrap();
          } else {
            assert_eq!(stream.read(&mut [0]).await.unwrap(), 0);
          }
        });
      }
      while let Some(result) = clients.join_next().await {
        result.unwrap();
      }
    };
    let started = Instant::now();
    let (statuses, ()) = tokio::time::timeout(Duration::from_secs(5), async {
      tokio::join!(supervisor.php_fpm_pool_statuses(&sites), server)
    })
    .await
    .unwrap();
    eprintln!(
      "PHP-FPM status fixture with three stalled pools: {:?}",
      started.elapsed()
    );
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses[0].version, "8.5".parse().unwrap());
    assert_eq!(statuses[0].active_processes, 3);
  }

  #[tokio::test]
  async fn php_fpm_pool_status_limits_connections_and_cleans_up_on_cancellation() {
    let (supervisor, sites, listener) =
      php_fpm_status_fixture(&["8.0", "8.1", "8.2", "8.3", "8.4", "8.5"]).await;
    let mut queries = Box::pin(supervisor.php_fpm_pool_statuses(&sites));
    let mut connections = Vec::new();
    tokio::select! {
      _ = &mut queries => panic!("queries must wait for the fixture responses"),
      result = tokio::time::timeout(Duration::from_secs(3), async {
        for _ in 0..4 {
          connections.push(accept_php_fpm_status_request(&listener).await.0);
        }
        assert!(tokio::time::timeout(Duration::from_millis(20), listener.accept()).await.is_err());
      }) => result.expect("the first batch of status connections should be ready")
    }
    drop(queries);
    for mut stream in connections {
      assert_eq!(
        tokio::time::timeout(Duration::from_secs(1), stream.read(&mut [0]))
          .await
          .unwrap()
          .unwrap(),
        0,
        "cancelling a status request must close each in-flight connection"
      );
    }
    assert!(
      tokio::time::timeout(Duration::from_millis(20), listener.accept())
        .await
        .is_err()
    );
  }

  #[test]
  fn rotates_managed_logs_with_bounded_retention() {
    let root = std::env::temp_dir().join(format!("fabdev-log-rotation-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create log fixture directory");
    let log = root.join("nginx-access.log");

    std::fs::write(&log, "first").expect("write first log fixture");
    assert!(rotate_log_file(&log, 1, 2).expect("rotate first log fixture"));
    assert_eq!(
      std::fs::read_to_string(&log).expect("read truncated log"),
      ""
    );
    assert_eq!(
      std::fs::read_to_string(rotated_log_path(&log, 1)).expect("read first archive"),
      "first"
    );

    std::fs::write(&log, "second").expect("write second log fixture");
    assert!(rotate_log_file(&log, 1, 2).expect("rotate second log fixture"));
    assert_eq!(
      std::fs::read_to_string(rotated_log_path(&log, 1)).expect("read latest archive"),
      "second"
    );
    assert_eq!(
      std::fs::read_to_string(rotated_log_path(&log, 2)).expect("read retained archive"),
      "first"
    );

    std::fs::write(&log, "third").expect("write third log fixture");
    assert!(rotate_log_file(&log, 1, 2).expect("rotate third log fixture"));
    assert_eq!(
      std::fs::read_to_string(rotated_log_path(&log, 1)).expect("read newest archive"),
      "third"
    );
    assert_eq!(
      std::fs::read_to_string(rotated_log_path(&log, 2)).expect("read previous archive"),
      "second"
    );

    std::fs::remove_dir_all(root).expect("remove log fixture directory");
  }

  #[test]
  fn generates_isolated_mariadb_config() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-config-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtime = root.join("runtime/mariadb/12.3.2");

    let generated =
      generate_mariadb_config(&paths, &runtime, 3306).expect("generate MariaDB config");
    let contents = std::fs::read_to_string(&generated.config).expect("read MariaDB config");

    assert!(contents.contains("bind-address = 127.0.0.1"));
    assert!(contents.contains("port = 3306"));
    assert!(contents.contains(&format!(
      "# User configuration ({})\n[mariadbd]",
      mariadb_config_filename()
    )));
    assert!(!contents.contains("max_connections"));
    assert!(contents.contains(&format!(
      "basedir = \"{}\"",
      escape_mariadb_quoted_value(&runtime.to_string_lossy())
    )));
    assert!(contents.contains(&format!(
      "datadir = \"{}\"",
      escape_mariadb_quoted_value(&generated.data.to_string_lossy())
    )));
    assert!(!contents.contains("D:/mysql_data"));
    assert!(!contents.contains("innodb_thread_concurrency"));
    assert!(!contents.contains("innodb_flush_method"));
    assert!(!contents.contains("innodb_file_per_table"));
    assert!(contents.contains(&format!(
      "pid-file = \"{}\"",
      escape_mariadb_quoted_value(&generated.pid.to_string_lossy())
    )));
    assert!(!contents.contains("/opt/homebrew"));
    if cfg!(windows) {
      assert!(contents.contains("skip-ssl"));
    } else {
      assert!(!contents.contains("skip-ssl"));
    }
    assert!(generated.data.is_dir());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn merges_safe_custom_mariadb_options_before_managed_options() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-custom-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtime = root.join("runtime/mariadb/12.3.2");
    let custom_path = ensure_mariadb_custom_config(&paths).expect("create custom config");
    std::fs::write(
      custom_path,
      "[mariadbd]\nmax_connections = 250\ncharacter-set-server = utf8mb4\n",
    )
    .expect("write custom config");

    let generated =
      generate_mariadb_config(&paths, &runtime, 3306).expect("generate MariaDB config");
    let contents = std::fs::read_to_string(generated.config).expect("read MariaDB config");

    let custom_position = contents
      .find("max_connections = 250")
      .expect("custom option");
    let managed_position = contents
      .find("bind-address = 127.0.0.1")
      .expect("managed option");
    assert!(custom_position < managed_position);
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn creates_empty_mariadb_custom_config() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-empty-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let custom_path = ensure_mariadb_custom_config(&paths).expect("create custom config");
    let contents = std::fs::read_to_string(custom_path).expect("read custom config");

    assert_eq!(contents, "[mariadbd]\n\n");
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn rejects_managed_or_included_mariadb_options() {
    let managed =
      validate_mariadb_custom_config("[mariadbd]\nport = 3307\n").expect_err("reject managed port");
    assert!(managed.to_string().contains("fabDev-managed option: port"));

    let included = validate_mariadb_custom_config("[mariadbd]\n!includedir /tmp/options\n")
      .expect_err("reject included directory");
    assert!(included.to_string().contains("cannot include another file"));
  }

  #[cfg(unix)]
  #[test]
  fn validates_before_saving_custom_mariadb_config() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("fabdev-mariadb-validate-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(root.join("runtime"));
    std::fs::create_dir_all(runtimes.mariadb.join("bin")).expect("create MariaDB bin fixture");
    let server = mariadb_server_binary(&runtimes.mariadb);
    std::fs::write(&server, "#!/bin/sh\nexit 0\n").expect("write MariaDB fixture");
    std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755))
      .expect("make MariaDB fixture executable");
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    let saved = supervisor
      .save_mariadb_config("[mariadbd]\nmax_connections = 250\n")
      .expect("save validated config");

    assert_eq!(saved.0, mariadb_config_filename());
    assert_eq!(
      std::fs::read_to_string(mariadb_custom_config_path(&paths)).expect("read saved config"),
      saved.1
    );
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn escapes_mariadb_password_as_a_supported_string_literal() {
    let password = "p'a\\ss密碼";
    let statement = mariadb_password_statement(password);

    assert_eq!(
      statement,
      "SET SESSION sql_mode = 'NO_BACKSLASH_ESCAPES';\nALTER USER 'root'@'127.0.0.1' IDENTIFIED BY 'p''a\\ss密碼', 'root'@'localhost' IDENTIFIED BY 'p''a\\ss密碼';\n"
    );
  }

  #[test]
  fn removes_password_and_sql_text_from_mariadb_errors() {
    let syntax_error = b"--------------\nSET PASSWORD = PASSWORD('secret')\n--------------\nERROR 1064 (42000) at line 1: syntax error near 'secret'";
    let authentication_error = b"ERROR 1045 (28000): Access denied for user 'root'@'localhost'";

    let sanitized = mariadb_password_error(syntax_error);
    assert_eq!(
      sanitized,
      "MariaDB rejected the root password change (error 1064)"
    );
    assert!(!sanitized.contains("secret"));
    assert_eq!(
      mariadb_password_error(authentication_error),
      "unable to authenticate as MariaDB root; verify the current password"
    );
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn sends_mariadb_password_through_stdin_without_command_arguments() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("fabdev-mariadb-password-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(root.join("runtime"));
    std::fs::create_dir_all(runtimes.mariadb.join("bin")).expect("create MariaDB bin fixture");
    let client = mariadb_client_binary(&runtimes.mariadb);
    let arguments = root.join("arguments.txt");
    let environment = root.join("environment.txt");
    let input = root.join("input.txt");
    std::fs::write(
      &client,
      format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\nprintf '%s' \"$MYSQL_PWD\" > {}\ncat > {}\n",
        arguments.display(),
        environment.display(),
        input.display()
      ),
    )
    .expect("write MariaDB client fixture");
    std::fs::set_permissions(&client, std::fs::Permissions::from_mode(0o755))
      .expect("make MariaDB client fixture executable");
    let mut supervisor = ServiceSupervisor::new(
      paths,
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    supervisor.mariadb = Some(
      Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .expect("start running service fixture"),
    );

    supervisor
      .set_mariadb_root_password("current secret", "new secret")
      .await
      .expect("change root password");

    let captured_arguments = std::fs::read_to_string(arguments).expect("read client arguments");
    assert!(captured_arguments.contains("--protocol=tcp"));
    assert!(captured_arguments.contains("--host=127.0.0.1"));
    assert!(captured_arguments.contains("--port=3306"));
    assert!(!captured_arguments.contains("current secret"));
    assert!(!captured_arguments.contains("new secret"));
    assert_eq!(
      std::fs::read_to_string(environment).expect("read client environment"),
      "current secret"
    );
    assert_eq!(
      std::fs::read_to_string(input).expect("read client input"),
      mariadb_password_statement("new secret")
    );
    supervisor
      .stop_mariadb()
      .await
      .expect("stop service fixture");
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[tokio::test]
  #[ignore = "requires FABDEV_MARIADB_TEST_RUNTIME with an installed MariaDB Runtime"]
  async fn synchronizes_tcp_and_socket_root_passwords_with_installed_runtime() {
    let runtime = PathBuf::from(
      std::env::var("FABDEV_MARIADB_TEST_RUNTIME")
        .expect("set FABDEV_MARIADB_TEST_RUNTIME to an installed MariaDB Runtime"),
    );
    let root = PathBuf::from("/tmp").join(format!("fabdev-mdb-auth-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let data_dir = paths.services.join("mariadb/data");
    std::fs::create_dir_all(&data_dir).expect("create MariaDB data fixture");
    let port_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("reserve test port");
    let port = port_listener.local_addr().expect("read test port").port();
    drop(port_listener);
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtime/dnsmasq/current"),
      nginx: root.join("runtime/nginx/current"),
      php: root.join("runtime/php"),
      mariadb: runtime.clone(),
    };
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes.clone(),
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: port,
      },
    );
    supervisor
      .save_mariadb_settings(MariaDbSettings {
        port,
        data_dir,
        connection_mode: MariaDbConnectionMode::Managed,
        system_socket: default_mariadb_system_socket(),
      })
      .expect("save isolated MariaDB settings");
    supervisor
      .start_mariadb_and_remember()
      .await
      .expect("start isolated MariaDB");

    let password = "fixture'p\\ass密碼";
    supervisor
      .set_mariadb_root_password("", password)
      .await
      .expect("synchronize local root passwords");

    supervisor
      .stop_mariadb()
      .await
      .expect("simulate Agent shutdown");
    drop(supervisor);

    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: port,
      },
    );
    supervisor
      .restore_mariadb_last_state()
      .await
      .expect("restore remembered MariaDB state");
    let client = mariadb_client_binary(&runtime);
    let tcp = std::process::Command::new(&client)
      .args([
        "--no-defaults".to_owned(),
        "--protocol=tcp".to_owned(),
        "--host=127.0.0.1".to_owned(),
        format!("--port={port}"),
        "--user=root".to_owned(),
        "--execute=SELECT CURRENT_USER()".to_owned(),
      ])
      .env("MYSQL_PWD", password)
      .output()
      .expect("verify restored TCP root login");
    let socket = std::process::Command::new(&client)
      .args([
        "--no-defaults".to_owned(),
        "--protocol=socket".to_owned(),
        format!(
          "--socket={}",
          paths.services.join("mariadb/mariadb.sock").display()
        ),
        "--user=root".to_owned(),
        "--execute=SELECT CURRENT_USER()".to_owned(),
      ])
      .env("MYSQL_PWD", password)
      .output()
      .expect("verify restored Socket root login");
    assert!(
      tcp.status.success(),
      "TCP root login failed: {}",
      String::from_utf8_lossy(&tcp.stderr)
    );
    assert!(
      socket.status.success(),
      "Socket root login failed: {}",
      String::from_utf8_lossy(&socket.stderr)
    );
    assert_eq!(supervisor.status().mariadb, ServiceState::Running);
    supervisor
      .stop_mariadb_and_remember()
      .await
      .expect("stop restored MariaDB");
    assert!(!load_mariadb_desired_state(&paths).expect("load final stopped state"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn saves_and_applies_mariadb_console_settings() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-settings-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let database = root.join("custom database");
    std::fs::create_dir_all(&database).expect("create custom database directory");
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtime/dnsmasq/current"),
      nginx: root.join("runtime/nginx/current"),
      php: root.join("runtime/php"),
      mariadb: root.join("runtime/mariadb/current"),
    };
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes.clone(),
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    let saved = supervisor
      .save_mariadb_settings(MariaDbSettings {
        port: 3307,
        data_dir: database.clone(),
        connection_mode: MariaDbConnectionMode::Managed,
        system_socket: default_mariadb_system_socket(),
      })
      .expect("save MariaDB settings");
    assert_eq!(saved.port, 3307);
    assert_eq!(
      saved.data_dir,
      database.canonicalize().expect("resolve database")
    );
    assert_eq!(supervisor.mariadb_settings().expect("load settings"), saved);

    let generated = generate_mariadb_config_with_settings(&paths, &runtimes.mariadb, &saved)
      .expect("generate configured MariaDB settings");
    let contents = std::fs::read_to_string(generated.config).expect("read MariaDB config");
    assert!(contents.contains("port = 3307"));
    assert!(contents.contains(&format!(
      "datadir = \"{}\"",
      escape_mariadb_quoted_value(&saved.data_dir.to_string_lossy())
    )));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn restores_a_missing_default_mariadb_data_directory() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-restore-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let data_dir = default_mariadb_data_dir(&paths);
    std::fs::create_dir_all(&data_dir).expect("create default MariaDB data directory");
    save_mariadb_settings_file(
      &paths,
      &MariaDbSettings {
        port: 3306,
        data_dir: data_dir.clone(),
        connection_mode: MariaDbConnectionMode::Managed,
        system_socket: default_mariadb_system_socket(),
      },
    )
    .expect("save default MariaDB settings");
    std::fs::remove_dir_all(paths.services.join("mariadb"))
      .expect("simulate deleting the MariaDB service directory");

    let loaded = load_mariadb_settings(&paths, 3306)
      .expect("restore the missing default MariaDB data directory");

    assert!(data_dir.is_dir());
    assert_eq!(
      loaded.data_dir,
      data_dir
        .canonicalize()
        .expect("resolve restored data directory")
    );
    assert!(std::fs::read_dir(&data_dir)
      .expect("read restored data directory")
      .next()
      .is_none());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn does_not_restore_a_missing_custom_mariadb_data_directory() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-custom-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let custom_data_dir = root.join("external/mariadb-data");
    std::fs::create_dir_all(&custom_data_dir).expect("create custom MariaDB data directory");
    save_mariadb_settings_file(
      &paths,
      &MariaDbSettings {
        port: 3306,
        data_dir: custom_data_dir.clone(),
        connection_mode: MariaDbConnectionMode::Managed,
        system_socket: default_mariadb_system_socket(),
      },
    )
    .expect("save custom MariaDB settings");
    std::fs::remove_dir_all(&custom_data_dir)
      .expect("simulate an unavailable custom MariaDB data directory");

    let error = load_mariadb_settings(&paths, 3306)
      .expect_err("reject the missing custom MariaDB data directory");

    assert!(error
      .to_string()
      .contains("MariaDB data directory does not exist"));
    assert!(!custom_data_dir.exists());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn removes_only_a_known_incomplete_windows_mariadb_initialization_file() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-partial-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let data_dir = default_mariadb_data_dir(&paths);
    std::fs::create_dir_all(&data_dir).expect("create default MariaDB data directory");
    let partial = data_dir.join("my.ini");
    std::fs::write(
      &partial,
      format!(
        "[mysqld]\r\ndatadir={}\r\n[client]\r\nplugin-dir={}/lib/plugin\r\n",
        data_dir.display(),
        paths.runtimes.join("mariadb/12.3.2").display()
      ),
    )
    .expect("write incomplete MariaDB initialization file");
    let settings = default_mariadb_settings(&paths, 3306);

    restore_incomplete_default_mariadb_initialization(&paths, &settings, true)
      .expect("remove known incomplete MariaDB initialization file");

    assert!(!partial.exists());
    assert!(std::fs::read_dir(&data_dir)
      .expect("read recovered MariaDB data directory")
      .next()
      .is_none());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn preserves_unknown_or_nonexclusive_mariadb_data_directory_contents() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-preserve-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let data_dir = default_mariadb_data_dir(&paths);
    std::fs::create_dir_all(&data_dir).expect("create default MariaDB data directory");
    let partial = data_dir.join("my.ini");
    let generated_stub = format!(
      "[mysqld]\ndatadir={}\n[client]\nplugin-dir={}/lib/plugin\n",
      data_dir.display(),
      paths.runtimes.join("mariadb/12.3.2").display()
    );
    std::fs::write(&partial, &generated_stub).expect("write MariaDB initialization file");
    std::fs::write(data_dir.join("keep.txt"), "user data").expect("write unrelated user file");
    let settings = default_mariadb_settings(&paths, 3306);

    restore_incomplete_default_mariadb_initialization(&paths, &settings, true)
      .expect("preserve nonexclusive data directory");
    assert!(partial.is_file());

    std::fs::remove_file(data_dir.join("keep.txt")).expect("remove unrelated fixture");
    std::fs::write(&partial, "[mysqld]\nport=3307\n").expect("write custom MariaDB config");
    restore_incomplete_default_mariadb_initialization(&paths, &settings, true)
      .expect("preserve unknown my.ini");
    assert_eq!(
      std::fs::read_to_string(&partial).expect("read preserved custom config"),
      "[mysqld]\nport=3307\n"
    );
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn recognizes_the_windows_mariadb_installer_stub_from_the_failed_candidate() {
    let paths = AppPaths::from_root(PathBuf::from(
      r"C:\Users\jimmywon\AppData\Local\fabDev\data",
    ));
    let contents = "[mysqld]\n\
datadir=//?/C:/Users/jimmywon/AppData/Local/fabDev/data/services/mariadb/data\n\
[client]\n\
plugin-dir=C:\\Users\\jimmywon\\AppData\\Local\\FabDev\\data\\runtimes\\mariadb\\12.3.2/lib/plugin\n";

    assert!(is_windows_mariadb_install_db_stub(
      &paths,
      &default_mariadb_data_dir(&paths),
      contents
    ));
  }

  #[test]
  fn passes_a_normal_windows_path_to_the_mariadb_installer() {
    assert_eq!(
      mariadb_install_data_dir_argument(
        Path::new(r"\\?\C:\Users\jimmywon\AppData\Local\fabDev\data\services\mariadb\data"),
        true
      ),
      r"--datadir=C:\Users\jimmywon\AppData\Local\fabDev\data\services\mariadb\data"
    );
  }

  #[test]
  fn removes_windows_verbatim_prefixes_from_user_visible_paths() {
    assert_eq!(
      windows_path_without_verbatim_prefix(Path::new(
        r"\\?\C:\Users\jimmywon\AppData\Local\fabDev\data"
      )),
      r"C:\Users\jimmywon\AppData\Local\fabDev\data"
    );
    assert_eq!(
      windows_path_without_verbatim_prefix(Path::new(
        "//?/C:/Users/jimmywon/AppData/Local/fabDev/data"
      )),
      "C:/Users/jimmywon/AppData/Local/fabDev/data"
    );
    assert_eq!(
      windows_path_without_verbatim_prefix(Path::new(r"\\?\UNC\server\share\fabDev")),
      r"\\server\share\fabDev"
    );
  }

  #[test]
  fn persists_mariadb_desired_state_independently() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-state-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));

    assert!(!load_mariadb_desired_state(&paths).expect("load default state"));
    save_mariadb_desired_state(&paths, true).expect("remember running state");
    assert!(load_mariadb_desired_state(&paths).expect("load running state"));
    save_mariadb_desired_state(&paths, false).expect("remember stopped state");
    assert!(!load_mariadb_desired_state(&paths).expect("load stopped state"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn leaves_mariadb_stopped_without_a_running_desired_state() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-restore-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(root.join("runtime"));
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    supervisor
      .restore_mariadb_last_state()
      .await
      .expect("restore default stopped state");
    assert_eq!(supervisor.status().mariadb, ServiceState::NotInstalled);

    save_mariadb_desired_state(&paths, true).expect("remember running state");
    supervisor
      .restore_mariadb_last_state()
      .await
      .expect("skip unavailable Runtime");
    assert_eq!(supervisor.status().mariadb, ServiceState::NotInstalled);
    assert!(load_mariadb_desired_state(&paths).expect("preserve running state"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn rejects_non_database_directory_for_mariadb_settings() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-invalid-{}", Uuid::new_v4()));
    let database = root.join("documents");
    std::fs::create_dir_all(&database).expect("create directory fixture");
    std::fs::write(database.join("report.txt"), "fixture").expect("write unrelated fixture");

    let error = validate_mariadb_settings(MariaDbSettings {
      port: 3306,
      data_dir: database,
      connection_mode: MariaDbConnectionMode::Managed,
      system_socket: default_mariadb_system_socket(),
    })
    .expect_err("reject unrelated non-empty directory");

    assert!(error
      .to_string()
      .contains("must be empty or contain an existing MariaDB database"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[test]
  fn runs_mariadb_installer_relative_to_runtime_with_spaces() {
    let runtime = PathBuf::from("/tmp/fabDev Application Support/runtimes/mariadb/current");
    let installer = runtime.join("scripts/mariadb-install-db");
    let command = mariadb_install_command(&runtime, &installer).expect("build install command");
    let command = command.as_std();

    assert_eq!(command.get_program(), "/bin/sh");
    assert_eq!(command.get_current_dir(), Some(runtime.as_path()));
    assert_eq!(
      command.get_args().collect::<Vec<_>>(),
      vec![std::ffi::OsStr::new("scripts/mariadb-install-db")]
    );
  }

  #[cfg(windows)]
  #[test]
  fn runs_mariadb_windows_installer_without_unix_options() {
    let runtime =
      PathBuf::from(r"C:\Users\fabdev\AppData\Local\FabDev\data\runtimes\mariadb\12.3.2");
    let installer = runtime.join("bin/mariadb-install-db.exe");
    let command = mariadb_install_command(&runtime, &installer).expect("build install command");
    let command = command.as_std();

    assert_eq!(command.get_program(), installer.as_os_str());
    assert_eq!(command.get_current_dir(), Some(runtime.as_path()));
    assert_eq!(command.get_args().count(), 0);

    let config = GeneratedMariaDbConfig {
      config: PathBuf::from(r"C:\FabDev\services\mariadb\my.ini"),
      data: PathBuf::from(r"C:\FabDev\services\mariadb\data"),
      pid: PathBuf::from(r"C:\FabDev\services\mariadb\mariadb.pid"),
      socket: PathBuf::from(r"C:\FabDev\services\mariadb\mariadb.sock"),
    };
    let args = mariadb_install_args(&config);

    assert_eq!(
      args,
      vec![
        r"--datadir=C:\FabDev\services\mariadb\data".to_owned(),
        "--silent".to_owned(),
      ]
    );
    assert!(!args.iter().any(|arg| {
      arg == "--no-defaults"
        || arg.starts_with("--basedir=")
        || arg.starts_with("--auth-root-authentication-method=")
        || arg == "--skip-name-resolve"
        || arg == "--skip-test-db"
    }));
  }

  #[cfg(unix)]
  #[test]
  fn recovers_running_mariadb_after_agent_restart() {
    use std::os::unix::net::UnixListener;

    let root = PathBuf::from("/tmp").join(format!("fmd-r-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtime/dnsmasq/current"),
      nginx: root.join("runtime/nginx/current"),
      php: root.join("runtime/php"),
      mariadb: root.join("runtime/mariadb/current"),
    };
    std::fs::create_dir_all(runtimes.mariadb.join("bin")).expect("create MariaDB Runtime fixture");
    std::fs::write(mariadb_server_binary(&runtimes.mariadb), "fixture")
      .expect("write MariaDB server fixture");
    let service = paths.services.join("mariadb");
    std::fs::create_dir_all(&service).expect("create MariaDB service fixture");
    std::fs::write(service.join("mariadb.pid"), std::process::id().to_string())
      .expect("write MariaDB PID fixture");
    let listener =
      UnixListener::bind(service.join("mariadb.sock")).expect("bind MariaDB socket fixture");

    let mut supervisor = ServiceSupervisor::new(
      paths,
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    assert_eq!(supervisor.status().mariadb, ServiceState::Running);
    assert_eq!(supervisor.recovered_mariadb_pid, Some(std::process::id()));
    drop(listener);
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn windows_mariadb_recovery_requires_owned_live_process_and_saved_tcp_port() {
    let root = std::env::temp_dir().join(format!("fabdev-mdb-recovery-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let runtimes = RuntimePaths::from_runtime_root(paths.runtimes.clone());
    let server = runtimes.mariadb.join("bin/mariadbd.exe");
    std::fs::create_dir_all(server.parent().expect("server parent")).expect("create runtime");
    std::fs::write(&server, "fixture").expect("write server fixture");
    let pid_path = paths.services.join("mariadb/mariadb.pid");
    std::fs::create_dir_all(pid_path.parent().expect("PID parent")).expect("create service");
    std::fs::write(&pid_path, "42\n").expect("write PID");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind fixture");
    let port = listener.local_addr().expect("fixture address").port();
    let settings = default_mariadb_settings(&paths, port);
    save_mariadb_settings_file(&paths, &settings).expect("save custom port");

    assert_eq!(
      recover_windows_mariadb_pid(&paths, &runtimes, 1, |pid| {
        assert_eq!(pid, 42);
        Some(server.clone())
      }),
      Some(42)
    );
    assert_eq!(
      recover_windows_mariadb_pid(&paths, &runtimes, 1, |_| None),
      None
    );
    assert_eq!(
      recover_windows_mariadb_pid(&paths, &runtimes, 1, |_| {
        Some(root.join("external/bin/mariadbd.exe"))
      }),
      None
    );
    for invalid_pid in ["0", "not-a-pid", "4294967296"] {
      std::fs::write(&pid_path, invalid_pid).expect("write invalid PID");
      assert_eq!(
        recover_windows_mariadb_pid(&paths, &runtimes, 1, |_| panic!("invalid PID inspected")),
        None
      );
    }
    std::fs::write(&pid_path, "42").expect("restore PID");
    drop(listener);
    assert_eq!(
      recover_windows_mariadb_pid(&paths, &runtimes, 1, |_| Some(server.clone())),
      None
    );
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(windows)]
  #[test]
  fn windows_mariadb_process_fixture() {
    let Ok(root) = std::env::var("FABDEV_MARIADB_PROCESS_FIXTURE") else {
      return;
    };
    let paths = AppPaths::from_root(root);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind fixture");
    let settings = default_mariadb_settings(&paths, listener.local_addr().unwrap().port());
    save_mariadb_settings_file(&paths, &settings).expect("save fixture port");
    std::fs::create_dir_all(paths.services.join("mariadb")).expect("create fixture service");
    std::fs::write(
      paths.services.join("mariadb/mariadb.pid"),
      std::process::id().to_string(),
    )
    .expect("write fixture PID");
    for connection in listener.incoming() {
      drop(connection.expect("accept readiness probe"));
    }
  }

  #[cfg(windows)]
  #[tokio::test]
  async fn recovers_and_stops_windows_mariadb_after_agent_restart() {
    struct FixtureProcess(std::process::Child);
    impl Drop for FixtureProcess {
      fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
      }
    }

    let root = std::env::temp_dir().join(format!("fabdev-mdb-process-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let runtimes = RuntimePaths::from_runtime_root(paths.runtimes.clone());
    let server = mariadb_server_binary(&runtimes.mariadb);
    std::fs::create_dir_all(server.parent().expect("server parent")).expect("create runtime");
    std::fs::copy(std::env::current_exe().expect("test executable"), &server)
      .expect("copy isolated process fixture");
    let mut process = FixtureProcess(
      std::process::Command::new(&server)
        .args([
          "--exact",
          "tests::windows_mariadb_process_fixture",
          "--nocapture",
        ])
        .env("FABDEV_MARIADB_PROCESS_FIXTURE", &paths.root)
        .spawn()
        .expect("start process fixture"),
    );
    let started = Instant::now();
    while recover_mariadb_pid(&paths, &runtimes, 3306).is_none() {
      assert!(
        started.elapsed() < Duration::from_secs(10),
        "fixture did not become ready"
      );
      assert!(process.0.try_wait().expect("inspect fixture").is_none());
      tokio::time::sleep(Duration::from_millis(20)).await;
    }
    save_mariadb_desired_state(&paths, true).expect("remember running preference");
    let mut supervisor = ServiceSupervisor::new(paths.clone(), runtimes, ServicePorts::system());
    let settings = supervisor
      .mariadb_settings()
      .expect("read fixture settings");

    assert_eq!(supervisor.status().mariadb, ServiceState::Running);
    assert_eq!(supervisor.recovered_mariadb_pid, Some(process.0.id()));
    supervisor
      .restore_mariadb_last_state()
      .await
      .expect("reuse existing process");
    assert!(supervisor.mariadb.is_none());
    assert!(supervisor.save_mariadb_settings(settings.clone()).is_err());
    supervisor
      .stop_mariadb()
      .await
      .expect("stop recovered process");
    process.0.wait().expect("wait for fixture exit");
    assert!(running_windows_process_executable(process.0.id()).is_none());
    assert_eq!(supervisor.status().mariadb, ServiceState::Installed);
    assert!(load_mariadb_desired_state(&paths).expect("read saved preference"));
    assert!(!paths.services.join("mariadb/mariadb.pid").exists());
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, settings.port))
      .expect("recovered process released its port");
    drop(listener);
    drop(process);
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(windows)]
  #[test]
  fn windows_process_identity_rejects_missing_processes() {
    assert_eq!(running_windows_process_executable(0), None);
    assert_eq!(running_windows_process_executable(u32::MAX), None);
    let current =
      running_windows_process_executable(std::process::id()).expect("inspect current process");
    assert_eq!(
      normalize_windows_path(&current),
      normalize_windows_path(&std::env::current_exe().expect("current executable"))
    );
  }

  #[cfg(unix)]
  #[test]
  fn ignores_stale_mariadb_pid_after_agent_restart() {
    use std::os::unix::net::UnixListener;

    let root = PathBuf::from("/tmp").join(format!("fmd-s-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtime/dnsmasq/current"),
      nginx: root.join("runtime/nginx/current"),
      php: root.join("runtime/php"),
      mariadb: root.join("runtime/mariadb/current"),
    };
    std::fs::create_dir_all(runtimes.mariadb.join("bin")).expect("create MariaDB Runtime fixture");
    std::fs::write(mariadb_server_binary(&runtimes.mariadb), "fixture")
      .expect("write MariaDB server fixture");
    let service = paths.services.join("mariadb");
    std::fs::create_dir_all(&service).expect("create MariaDB service fixture");
    std::fs::write(service.join("mariadb.pid"), u32::MAX.to_string())
      .expect("write MariaDB PID fixture");
    let listener =
      UnixListener::bind(service.join("mariadb.sock")).expect("bind MariaDB socket fixture");

    let mut supervisor = ServiceSupervisor::new(
      paths,
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    assert_eq!(supervisor.status().mariadb, ServiceState::Installed);
    assert_eq!(supervisor.recovered_mariadb_pid, None);
    drop(listener);
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn reports_unavailable_mariadb_port() {
    let error = tcp_port_unavailable_error(
      std::io::Error::new(std::io::ErrorKind::AddrInUse, "fixture listener"),
      3306,
      "MariaDB",
    );

    assert_eq!(
      error.to_string(),
      "MariaDB cannot use 127.0.0.1:3306; the port is unavailable"
    );
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn stopping_mariadb_keeps_web_services_running() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-stop-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create app paths");
    let mut supervisor = ServiceSupervisor::new(
      paths,
      RuntimePaths {
        dnsmasq: root.join("runtime/dnsmasq/current"),
        nginx: root.join("runtime/nginx/current"),
        php: root.join("runtime/php"),
        mariadb: root.join("runtime/mariadb/current"),
      },
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    supervisor.nginx = Some(
      Command::new("sh")
        .args(["-c", "sleep 30"])
        .spawn()
        .expect("start web fixture"),
    );
    supervisor.mariadb = Some(
      Command::new("sh")
        .args(["-c", "sleep 30"])
        .spawn()
        .expect("start MariaDB fixture"),
    );

    let error = supervisor
      .save_mariadb_settings(MariaDbSettings {
        port: 3307,
        data_dir: root.join("database"),
        connection_mode: MariaDbConnectionMode::Managed,
        system_socket: default_mariadb_system_socket(),
      })
      .expect_err("reject settings while MariaDB is running");
    assert_eq!(
      error.to_string(),
      "stop MariaDB before changing its settings"
    );

    supervisor.stop_mariadb().await.expect("stop only MariaDB");

    assert!(supervisor.mariadb.is_none());
    assert!(supervisor
      .nginx
      .as_mut()
      .expect("web fixture remains tracked")
      .try_wait()
      .expect("read web fixture state")
      .is_none());
    supervisor.stop_all().await.expect("stop web fixture");
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn generates_isolated_service_configs() {
    let root = std::env::temp_dir().join(format!("fabdev-services-{}", Uuid::new_v4()));
    let project = root.join("project/public");
    std::fs::create_dir_all(&project).expect("create fixture");
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    add_php_runtime(&runtimes.php, "7.4.33");
    let mariadb_server = mariadb_server_binary(&runtimes.mariadb);
    std::fs::create_dir_all(mariadb_server.parent().expect("MariaDB binary parent"))
      .expect("create MariaDB Runtime fixture");
    std::fs::write(mariadb_server, "").expect("create MariaDB server fixture");
    let site = Site {
      id: Uuid::new_v4(),
      name: "ERP Demo".to_owned(),
      domain: "erp-demo.test".to_owned(),
      project_path: root.join("project"),
      document_root: project.clone(),
      php_version: Some(PhpVersion::new(7, 4)),
      enabled: true,
      secured: true,
      upstream_response_timeout_seconds: 180,
    };
    let second_site = Site {
      id: Uuid::new_v4(),
      name: "CRM Demo".to_owned(),
      domain: "crm-demo.test".to_owned(),
      project_path: root.join("project"),
      document_root: project,
      php_version: Some(PhpVersion::new(8, 2)),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };

    let generated = generate_configs(
      &paths,
      &runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
      &[site, second_site],
    )
    .expect("generate configs");
    let nginx_site =
      std::fs::read_to_string(paths.sites.join("erp-demo.test.conf")).expect("read site config");
    let second_nginx_site =
      std::fs::read_to_string(paths.sites.join("crm-demo.test.conf")).expect("read second config");
    let nginx_global =
      std::fs::read_to_string(paths.services.join("nginx/nginx.conf")).expect("read nginx config");
    let dnsmasq =
      std::fs::read_to_string(paths.services.join("dnsmasq.conf")).expect("read dnsmasq config");
    #[cfg(unix)]
    let php_pool = std::fs::read_to_string(paths.services.join("php/8.2/php-fpm.d/www.conf"))
      .expect("read pool config");
    let php_74_ini =
      std::fs::read_to_string(paths.config.join("php/7.4/php.ini")).expect("read PHP 7.4 ini");
    let php_82_ini =
      std::fs::read_to_string(paths.config.join("php/8.2/php.ini")).expect("read PHP 8.2 ini");
    assert!(nginx_site.contains("listen 127.0.0.1:8080;"));
    assert!(!nginx_site.contains("return 301"));
    assert_eq!(
      nginx_site
        .matches("try_files $uri $uri/ /index.php?$query_string;")
        .count(),
      2
    );
    assert!(nginx_site.contains("listen 127.0.0.1:8443 ssl;"));
    assert!(nginx_site.contains("ssl_certificate"));
    #[cfg(unix)]
    assert!(nginx_site.contains("services/php/7.4/php-fpm.sock"));
    #[cfg(windows)]
    assert!(nginx_site.contains("fastcgi_pass 127.0.0.1:19074;"));
    assert!(second_nginx_site.contains("server_name crm-demo.test;"));
    #[cfg(unix)]
    assert!(second_nginx_site.contains("services/php/8.2/php-fpm.sock"));
    #[cfg(windows)]
    assert!(second_nginx_site.contains("fastcgi_pass 127.0.0.1:19082;"));
    assert!(nginx_global.contains("listen 127.0.0.1:8080 default_server;"));
    assert!(nginx_global.contains("listen 127.0.0.1:8443 ssl default_server;"));
    assert!(nginx_global.contains("server_names_hash_bucket_size 512;"));
    assert!(nginx_global.contains("log_format fabdev_timing"));
    assert!(nginx_global.contains("host=$host"));
    assert!(nginx_global.contains("request_time=$request_time"));
    assert!(nginx_global.contains("upstream_response_time=$upstream_response_time"));
    assert!(nginx_global.contains("logs/nginx-access.log\" fabdev_timing;"));
    assert!(paths.config.join("tls/ca.crt").is_file());
    assert!(paths.config.join("tls/sites/erp-demo.test.crt").is_file());
    assert!(nginx_global.contains(&format!(
      "error_log \"{}/logs/nginx-error.log\" notice;",
      escape_nginx_quoted_value(&paths.root.to_string_lossy())
    )));
    assert!(nginx_global.contains(&format!(
      "include \"{}/sites/*.conf\";",
      escape_nginx_quoted_value(&paths.root.to_string_lossy())
    )));
    assert!(nginx_global.contains("add_header X-fabDev-Default 1 always;"));
    assert!(nginx_global.contains("return 404;"));
    assert!(dnsmasq.contains("no-resolv\nlocal=/.test/\naddress=/.test/127.0.0.1\n"));
    #[cfg(unix)]
    {
      assert!(php_pool.contains("services/php/8.2/php-fpm.sock"));
      assert!(php_pool.contains("pm.max_children = 16"));
      assert!(php_pool.contains("pm.start_servers = 4"));
      assert!(php_pool.contains("pm.min_spare_servers = 2"));
      assert!(php_pool.contains("pm.max_spare_servers = 6"));
      assert!(php_pool.contains("pm.max_requests = 500"));
      assert!(php_pool.contains("pm.status_path = /__fabdev/php-fpm-status"));
      assert!(php_pool.contains("request_slowlog_timeout = 10s"));
      assert!(php_pool.contains("request_terminate_timeout = 180s"));
      let php82: PhpVersion = "8.2".parse().expect("parse PHP version");
      save_php_fpm_request_timeout(&paths, &php82, 360).expect("save PHP-FPM timeout");
      generate_php_config(&paths, &runtimes, &php82).expect("regenerate PHP config");
      let updated_pool = std::fs::read_to_string(paths.services.join("php/8.2/php-fpm.d/www.conf"))
        .expect("read updated PHP-FPM pool");
      assert!(updated_pool.contains("request_terminate_timeout = 360s"));
      assert!(php_pool.contains(&format!(
        "slowlog = {}/services/php/8.2/logs/php-slow.log",
        paths.root.display()
      )));
      let mariadb_socket = default_mariadb_system_socket();
      assert!(php_pool.contains(&format!(
        "php_admin_value[mysqli.default_socket] = {}",
        mariadb_socket.display()
      )));
      assert!(php_pool.contains(&format!(
        "php_admin_value[pdo_mysql.default_socket] = {}",
        mariadb_socket.display()
      )));
      assert!(!php_pool.contains("services/mariadb/mariadb.sock"));
    }
    for php_ini in [php_74_ini, php_82_ini] {
      assert!(php_ini.contains("post_max_size = 64M"));
      assert!(php_ini.contains("upload_max_filesize = 64M"));
      assert!(php_ini.contains("date.timezone = \"Asia/Taipei\""));
      assert!(!php_ini.contains("/Users/example"));
    }
    #[cfg(unix)]
    assert!(paths.services.join("php/7.4/php-fpm.d/www.conf").is_file());
    assert_eq!(generated.php.len(), 2);
    assert!(generated.dnsmasq.is_file());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[test]
  fn preserves_system_socket_across_legacy_settings_rewrite() {
    let fixture_id = Uuid::new_v4().simple().to_string();
    let root = std::env::temp_dir().join(format!("fdms-{}", &fixture_id[..8]));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    let system_socket = root.join("homebrew/mysql.sock");
    #[cfg(unix)]
    std::fs::create_dir_all(system_socket.parent().expect("System Socket parent"))
      .expect("create System Socket directory");
    #[cfg(unix)]
    let _system_listener = std::os::unix::net::UnixListener::bind(&system_socket)
      .expect("bind selected System MariaDB Socket");
    let mut supervisor =
      ServiceSupervisor::new(paths.clone(), runtimes.clone(), ServicePorts::system());
    supervisor
      .save_mariadb_settings(MariaDbSettings {
        port: 3306,
        data_dir: root.join("unused-managed-data"),
        connection_mode: MariaDbConnectionMode::System,
        system_socket: system_socket.clone(),
      })
      .expect("save System MariaDB connection without managed data directory");
    let legacy_settings = serde_json::json!({
      "port": 3306,
      "dataDir": root.join("legacy-managed-data"),
    });
    std::fs::write(
      mariadb_settings_path(&paths),
      serde_json::to_vec_pretty(&legacy_settings).expect("serialize legacy MariaDB settings"),
    )
    .expect("simulate an older fabDev writing legacy MariaDB settings");

    let loaded = load_mariadb_settings(&paths, 3306)
      .expect("load separate System MariaDB connection settings");
    assert_eq!(loaded.connection_mode, MariaDbConnectionMode::System);
    assert_eq!(loaded.system_socket, system_socket);

    generate_php_config(
      &paths,
      &runtimes,
      &"8.2".parse().expect("parse PHP version"),
    )
    .expect("generate PHP config for System MariaDB");
    let php_pool = std::fs::read_to_string(paths.services.join("php/8.2/php-fpm.d/www.conf"))
      .expect("read PHP-FPM pool");

    assert!(php_pool.contains(&format!(
      "php_admin_value[mysqli.default_socket] = {}",
      system_socket.display()
    )));
    assert!(php_pool.contains(&format!(
      "php_admin_value[pdo_mysql.default_socket] = {}",
      system_socket.display()
    )));
    assert!(!php_pool.contains("services/mariadb/mariadb.sock"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[test]
  fn uses_managed_mariadb_socket_automatically_when_service_is_running() {
    let fixture_id = Uuid::new_v4().simple().to_string();
    let root = std::env::temp_dir().join(format!("fdmm-{}", &fixture_id[..8]));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    let mariadb_server = mariadb_server_binary(&runtimes.mariadb);
    std::fs::create_dir_all(mariadb_server.parent().expect("MariaDB binary parent"))
      .expect("create MariaDB Runtime fixture");
    std::fs::write(mariadb_server, "").expect("create MariaDB server fixture");
    let managed_socket = paths.services.join("mariadb/mariadb.sock");
    std::fs::create_dir_all(managed_socket.parent().expect("Managed Socket parent"))
      .expect("create Managed Socket directory");
    let _managed_listener = std::os::unix::net::UnixListener::bind(&managed_socket)
      .expect("bind running Managed MariaDB Socket");
    let mut supervisor =
      ServiceSupervisor::new(paths.clone(), runtimes.clone(), ServicePorts::system());
    supervisor
      .save_mariadb_settings(MariaDbSettings {
        port: 3306,
        data_dir: root.join("unused-managed-data"),
        connection_mode: MariaDbConnectionMode::System,
        system_socket: root.join("system/mysql.sock"),
      })
      .expect("save legacy System MariaDB preference");

    generate_php_config(
      &paths,
      &runtimes,
      &"8.2".parse().expect("parse PHP version"),
    )
    .expect("generate PHP config with Managed MariaDB Runtime");
    let php_pool = std::fs::read_to_string(paths.services.join("php/8.2/php-fpm.d/www.conf"))
      .expect("read PHP-FPM pool");
    assert!(php_pool.contains(&format!(
      "php_admin_value[mysqli.default_socket] = {}",
      managed_socket.display()
    )));
    assert!(php_pool.contains(&format!(
      "php_admin_value[pdo_mysql.default_socket] = {}",
      managed_socket.display()
    )));
    assert!(!php_pool.contains("system/mysql.sock"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn refreshes_inactive_installed_php_configs_when_mariadb_connection_changes() {
    let fixture_id = Uuid::new_v4().simple().to_string();
    let root = std::env::temp_dir().join(format!("fdmi-{}", &fixture_id[..8]));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.34");
    let unused_patch = add_php_runtime(&runtimes.php, "8.2.33");
    add_php_runtime(&runtimes.php, "8.2.35");
    add_php_runtime(&runtimes.php, "8.4.24");
    generate_php_config(&paths, &runtimes, &"8.2.34".parse().unwrap()).unwrap();
    for version in ["8.2", "8.2.34", "8.4"] {
      generate_php_config(
        &paths,
        &runtimes,
        &version.parse().expect("parse PHP version"),
      )
      .expect("generate stopped Managed MariaDB PHP config");
    }

    let managed_socket = paths.services.join("mariadb/mariadb.sock");
    std::fs::create_dir_all(managed_socket.parent().expect("Managed Socket parent"))
      .expect("create Managed Socket directory");
    let managed_listener = std::os::unix::net::UnixListener::bind(&managed_socket)
      .expect("bind running Managed MariaDB Socket");
    let mut supervisor =
      ServiceSupervisor::new(paths.clone(), runtimes.clone(), ServicePorts::system());
    let system_socket = root.join("system-mysql.sock");
    let system_listener = std::os::unix::net::UnixListener::bind(&system_socket)
      .expect("bind isolated System MariaDB Socket");
    supervisor
      .save_mariadb_settings(MariaDbSettings {
        port: 3306,
        data_dir: root.join("unused-managed-data"),
        connection_mode: MariaDbConnectionMode::System,
        system_socket: system_socket.clone(),
      })
      .expect("save the detected System Socket fixture");

    supervisor
      .refresh_php_mariadb_connection()
      .await
      .expect("refresh every installed PHP config");

    generate_php_config(&paths, &runtimes, &"8.2.34".parse().unwrap()).unwrap();
    for version in ["8.2", "8.2.34", "8.4"] {
      let php_pool = std::fs::read_to_string(
        paths
          .services
          .join(format!("php/{version}/php-fpm.d/www.conf")),
      )
      .expect("read refreshed inactive PHP-FPM pool");
      assert!(php_pool.contains(&format!(
        "php_admin_value[mysqli.default_socket] = {}",
        managed_socket.display()
      )));
      assert!(php_pool.contains(&format!(
        "php_admin_value[pdo_mysql.default_socket] = {}",
        managed_socket.display()
      )));
    }
    std::fs::remove_dir_all(unused_patch).expect("remove unused PHP patch");
    assert_eq!(
      runtimes.resolve_php(&"8.2".parse().unwrap()).unwrap(),
      runtimes.php.join("8.2.35")
    );
    drop(managed_listener);
    std::fs::remove_file(&managed_socket).expect("remove stopped Managed Socket");
    supervisor
      .refresh_php_mariadb_connection()
      .await
      .expect("restore System Socket after Managed MariaDB stops for rollback");
    generate_php_config(&paths, &runtimes, &"8.2.34".parse().unwrap()).unwrap();
    for version in ["8.2", "8.2.34", "8.4"] {
      let php_pool = std::fs::read_to_string(
        paths
          .services
          .join(format!("php/{version}/php-fpm.d/www.conf")),
      )
      .expect("read restored System Socket pool");
      for setting in ["mysqli.default_socket", "pdo_mysql.default_socket"] {
        assert!(php_pool.contains(&format!(
          "php_admin_value[{setting}] = {}",
          system_socket.display()
        )));
      }
      assert!(!php_pool.contains(managed_socket.to_string_lossy().as_ref()));
    }
    drop(system_listener);
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[test]
  fn uses_system_mariadb_socket_when_managed_service_is_not_running() {
    let root = std::env::temp_dir().join(format!("fabdev-no-managed-mariadb-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    let mariadb_server = mariadb_server_binary(&runtimes.mariadb);
    std::fs::create_dir_all(mariadb_server.parent().expect("MariaDB binary parent"))
      .expect("create installed MariaDB Runtime fixture");
    std::fs::write(mariadb_server, "").expect("create installed MariaDB server fixture");

    generate_php_config(
      &paths,
      &runtimes,
      &"8.2".parse().expect("parse PHP version"),
    )
    .expect("generate PHP config while Managed MariaDB is stopped");
    let php_pool = std::fs::read_to_string(paths.services.join("php/8.2/php-fpm.d/www.conf"))
      .expect("read PHP-FPM pool");
    let system_socket = default_mariadb_system_socket();

    assert!(php_pool.contains(&format!(
      "php_admin_value[mysqli.default_socket] = {}",
      system_socket.display()
    )));
    assert!(php_pool.contains(&format!(
      "php_admin_value[pdo_mysql.default_socket] = {}",
      system_socket.display()
    )));
    assert!(!php_pool.contains("services/mariadb/mariadb.sock"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[cfg(unix)]
  #[test]
  fn detects_the_first_running_system_mariadb_socket() {
    let fixture_id = Uuid::new_v4().simple().to_string();
    let root = std::env::temp_dir().join(format!("fdms-{}", &fixture_id[..8]));
    std::fs::create_dir_all(&root).expect("create System MariaDB Socket fixture");
    let socket = root.join("mysql.sock");
    let _listener =
      std::os::unix::net::UnixListener::bind(&socket).expect("bind System MariaDB Socket fixture");
    let candidates = [root.join("missing.sock"), socket.clone()];

    assert_eq!(first_existing_unix_socket(&candidates), Some(socket));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn generates_static_site_without_php_runtime() {
    let root = std::env::temp_dir().join(format!("fabdev-static-site-{}", Uuid::new_v4()));
    let project = root.join("project/public");
    std::fs::create_dir_all(&project).expect("create fixture");
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    let site = Site {
      id: Uuid::new_v4(),
      name: "Static Demo".to_owned(),
      domain: "static-demo.test".to_owned(),
      project_path: root.join("project"),
      document_root: project,
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };

    let generated = generate_configs(
      &paths,
      &runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
      &[site],
    )
    .expect("generate static config");
    let nginx_site = std::fs::read_to_string(paths.sites.join("static-demo.test.conf"))
      .expect("read static Site config");

    assert!(generated.php.is_empty());
    assert!(nginx_site.contains("index index.html;"));
    assert!(!nginx_site.contains("fastcgi_pass"));
    assert!(!paths.services.join("php").exists());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn applies_multiple_site_config_files_once() {
    let root = std::env::temp_dir().join(format!("fabdev-site-batch-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create batch fixture");
    let old_one = root.join("old-one.test.conf");
    let old_two = root.join("old-two.test.conf");
    let new_one = root.join("new-one.test.conf");
    let new_two = root.join("new-two.test.conf");
    std::fs::write(&old_one, "old one").expect("write first old config");
    std::fs::write(&old_two, "old two").expect("write second old config");
    let affected = [
      old_one.clone(),
      old_two.clone(),
      new_one.clone(),
      new_two.clone(),
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    let rendered = vec![
      (new_one.clone(), "new one".to_owned()),
      (new_two.clone(), "new two".to_owned()),
    ];
    let apply_count = Cell::new(0);

    apply_site_config_files(&affected, &rendered, true, || {
      apply_count.set(apply_count.get() + 1);
      Ok(())
    })
    .expect("apply Site config batch");

    assert_eq!(apply_count.get(), 1);
    assert!(!old_one.exists());
    assert!(!old_two.exists());
    assert_eq!(
      std::fs::read_to_string(new_one).expect("read first new config"),
      "new one"
    );
    assert_eq!(
      std::fs::read_to_string(new_two).expect("read second new config"),
      "new two"
    );
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn restores_site_config_batch_after_apply_failure() {
    let root = std::env::temp_dir().join(format!("fabdev-site-batch-rollback-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create rollback fixture");
    let existing = root.join("existing.test.conf");
    let added = root.join("added.test.conf");
    std::fs::write(&existing, "existing config").expect("write existing config");
    let affected = [existing.clone(), added.clone()]
      .into_iter()
      .collect::<BTreeSet<_>>();
    let rendered = vec![(added.clone(), "added config".to_owned())];
    let apply_count = Cell::new(0);

    let error = apply_site_config_files(&affected, &rendered, true, || {
      let count = apply_count.get() + 1;
      apply_count.set(count);
      if count == 1 {
        bail!("simulated Nginx reload failure");
      }
      Ok(())
    })
    .expect_err("reject failed Site config batch");

    assert!(error.to_string().contains("simulated Nginx reload failure"));
    assert_eq!(apply_count.get(), 2);
    assert_eq!(
      std::fs::read_to_string(existing).expect("read restored config"),
      "existing config"
    );
    assert!(!added.exists());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn waits_for_the_requested_proxy_revision_instead_of_an_older_reload() {
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
      .await
      .unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
      for revision in ["old", "current", "old"]
        .into_iter()
        .chain(std::iter::repeat("current"))
      {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buffer = [0; 1024];
        let length = stream.read(&mut buffer).await.unwrap();
        assert!(String::from_utf8_lossy(&buffer[..length]).contains("Host: 127.0.0.1"));
        stream.write_all(format!(
          "HTTP/1.1 404 Not Found\r\nX-fabDev-Proxy-Revision: {revision}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ).as_bytes()).await.unwrap();
      }
    });
    let started = tokio::time::Instant::now();
    wait_for_proxy_revision(port, "current").await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(350));
    task.abort();
    let _ = task.await;
    let first = (PathBuf::from("one.conf"), "first".to_owned());
    let second = (PathBuf::from("two.conf"), "second".to_owned());
    assert_eq!(
      proxy_config_revision(&[first.clone(), second.clone()]),
      proxy_config_revision(&[second, first.clone()])
    );
    assert_ne!(proxy_config_revision(&[first]), proxy_config_revision(&[]));
  }

  #[tokio::test]
  async fn separates_proxy_https_ports_from_sites_and_removes_disabled_routes() {
    let root = std::env::temp_dir().join(format!("fabdev-proxy-ingress-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().unwrap();
    let runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
    let connection = |id: &str, port| ProxyConnectionSettings {
      id: id.to_owned(),
      name: id.to_owned(),
      domain: format!("{id}.test"),
      listen_host: "127.0.0.1".to_owned(),
      listen_port: port,
      secured: true,
      https_port: Some(port + 40000),
      target: "https://remote.test".to_owned(),
      allowed_origins: vec![],
      upstream_response_timeout_seconds: 300,
    };
    let mut connections = vec![connection("one", 3010), connection("two", 3011)];
    for ingress in [8443, 443] {
      let mut supervisor = ServiceSupervisor::new(
        paths.clone(),
        runtimes.clone(),
        ServicePorts {
          https: ingress,
          ..ServicePorts::system()
        },
      );
      supervisor
        .sync_proxy_https(&connections, &["one".to_owned(), "two".to_owned()], &[])
        .await
        .unwrap();
      for connection in &connections {
        let config = std::fs::read_to_string(
          paths
            .services
            .join(format!("nginx/proxies/{}.conf", connection.domain)),
        )
        .unwrap();
        assert!(config.contains(&format!(
          "listen 127.0.0.1:{} ssl;",
          connection.https_port.unwrap()
        )));
        assert!(config.contains(&format!("server_name {};", connection.domain)));
        assert!(config.contains(&format!(
          "proxy_pass http://127.0.0.1:{};",
          connection.listen_port
        )));
        assert!(config.contains("proxy_read_timeout 300s;"));
        assert!(config.contains("proxy_request_buffering off;"));
        assert!(!config.contains("return 301"));
      }
    }
    let mut supervisor =
      ServiceSupervisor::new(paths.clone(), runtimes.clone(), ServicePorts::system());
    let first_path = paths.services.join("nginx/proxies/one.test.conf");
    let existing = std::fs::read(&first_path).unwrap();
    let conflict = Site {
      id: Uuid::new_v4(),
      name: "One".to_owned(),
      domain: "one.test".to_owned(),
      project_path: root.clone(),
      document_root: root.clone(),
      php_version: None,
      enabled: true,
      secured: true,
      upstream_response_timeout_seconds: 120,
    };
    supervisor
      .sync_proxy_https(
        &connections,
        &["one".to_owned(), "two".to_owned()],
        std::slice::from_ref(&conflict),
      )
      .await
      .unwrap();
    assert_eq!(std::fs::read(&first_path).unwrap(), existing);
    assert!(render_site_config(&paths, &runtimes, ServicePorts::system(), &conflict).is_ok());
    for port in [
      443,
      supervisor.ports.http,
      supervisor.ports.https,
      connections[1].listen_port,
      43011,
    ] {
      let mut invalid = connections.clone();
      invalid[0].https_port = Some(port);
      assert!(supervisor
        .sync_proxy_https(&invalid, &[], &[])
        .await
        .is_err());
      assert_eq!(std::fs::read(&first_path).unwrap(), existing);
    }
    let mut invalid = connections[0].clone();
    invalid.listen_host = "0.0.0.0".to_owned();
    assert!(supervisor
      .sync_proxy_https(&[invalid], &[], &[])
      .await
      .is_err());
    connections[0].secured = false;
    supervisor
      .sync_proxy_https(&connections, &[], &[])
      .await
      .unwrap();
    assert!(!first_path.exists());
    let stopped =
      std::fs::read_to_string(paths.services.join("nginx/proxies/two.test.conf")).unwrap();
    assert!(stopped.contains("return 503;"));
    assert!(!stopped.contains("proxy_pass"));
    supervisor.sync_proxy_https(&[], &[], &[]).await.unwrap();
    assert_eq!(
      std::fs::read_dir(paths.services.join("nginx/proxies"))
        .unwrap()
        .count(),
      0
    );
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn replaces_multiple_site_configs_before_services_start() {
    let root = std::env::temp_dir().join(format!("fabdev-site-batch-files-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create data directories");
    let old_project = root.join("old-project");
    let new_project = root.join("new-project");
    std::fs::create_dir_all(&old_project).expect("create old project");
    std::fs::create_dir_all(&new_project).expect("create new project");
    let old_site = Site {
      id: Uuid::new_v4(),
      name: "Old Site".to_owned(),
      domain: "old-site.test".to_owned(),
      project_path: old_project.clone(),
      document_root: old_project,
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let new_site = Site {
      id: old_site.id,
      name: "New Site".to_owned(),
      domain: "new-site.test".to_owned(),
      project_path: new_project.clone(),
      document_root: new_project,
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    std::fs::write(paths.sites.join("old-site.test.conf"), "old config")
      .expect("write old Site config");
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      RuntimePaths {
        dnsmasq: root.join("runtimes/dnsmasq"),
        nginx: root.join("runtimes/nginx"),
        php: root.join("runtimes/php"),
        mariadb: root.join("runtimes/mariadb"),
      },
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    supervisor
      .apply_site_config_batch(
        std::slice::from_ref(&old_site),
        std::slice::from_ref(&new_site),
        std::slice::from_ref(&old_site),
        std::slice::from_ref(&new_site),
      )
      .await
      .expect("replace Site config batch");

    assert!(!paths.sites.join("old-site.test.conf").exists());
    let config = std::fs::read_to_string(paths.sites.join("new-site.test.conf"))
      .expect("read new Site config");
    assert!(config.contains("server_name new-site.test;"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn writes_site_config_before_services_start() {
    let root = std::env::temp_dir().join(format!("fabdev-add-site-{}", Uuid::new_v4()));
    let project = root.join("project");
    std::fs::create_dir_all(&project).expect("create project");
    let paths = AppPaths::from_root(root.join("data"));
    let site = Site {
      id: Uuid::new_v4(),
      name: "Site One".to_owned(),
      domain: "site-one.test".to_owned(),
      project_path: project.clone(),
      document_root: project,
      php_version: Some(PhpVersion::new(8, 2)),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 180,
    };
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    supervisor
      .add_site_config(&site)
      .await
      .expect("write Site config");

    let config =
      std::fs::read_to_string(paths.sites.join("site-one.test.conf")).expect("read Site config");
    assert!(config.contains("server_name site-one.test;"));
    assert!(config.contains("listen 127.0.0.1:8080;"));
    assert!(config.contains("fastcgi_read_timeout 180s;"));
    let managed_php_ini = paths.config.join("php/8.2/php.ini");
    assert!(managed_php_ini.is_file());
    std::fs::write(&managed_php_ini, "[PHP]\nmemory_limit = 256M\n")
      .expect("write managed php.ini");
    supervisor
      .add_site_config(&site)
      .await
      .expect("regenerate Site config");
    let service = std::fs::read_to_string(paths.services.join("php/8.2/php.ini"))
      .expect("read service php.ini");
    #[cfg(unix)]
    assert_eq!(service, "[PHP]\nmemory_limit = 256M\n");
    #[cfg(windows)]
    assert!(service.starts_with("[PHP]\nmemory_limit = 256M\n"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn updates_site_domain_and_document_root_before_services_start() {
    let root = std::env::temp_dir().join(format!("fabdev-edit-site-{}", Uuid::new_v4()));
    let old_project = root.join("old-project");
    let new_project = root.join("new-project");
    std::fs::create_dir_all(old_project.join("public")).expect("create old project");
    std::fs::create_dir_all(new_project.join("web")).expect("create new project");
    let paths = AppPaths::from_root(root.join("data"));
    let previous = Site {
      id: Uuid::new_v4(),
      name: "Old ERP".to_owned(),
      domain: "old-erp.test".to_owned(),
      project_path: old_project.clone(),
      document_root: old_project.join("public"),
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let updated = Site {
      name: "New ERP".to_owned(),
      domain: "new-erp.test".to_owned(),
      project_path: new_project.clone(),
      document_root: new_project.join("web"),
      ..previous.clone()
    };
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      RuntimePaths {
        dnsmasq: root.join("runtimes/dnsmasq"),
        nginx: root.join("runtimes/nginx"),
        php: root.join("runtimes/php"),
        mariadb: root.join("runtimes/mariadb"),
      },
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    supervisor
      .add_site_config(&previous)
      .await
      .expect("write initial Site config");

    supervisor
      .update_site_config(&previous, &updated)
      .await
      .expect("update Site config");

    assert!(!paths.sites.join("old-erp.test.conf").exists());
    let config = std::fs::read_to_string(paths.sites.join("new-erp.test.conf"))
      .expect("read updated Site config");
    assert!(config.contains("server_name new-erp.test;"));
    assert!(config.contains(&new_project.join("web").to_string_lossy().replace('\\', "/")));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn switches_site_config_to_an_installed_php_version() {
    let root = std::env::temp_dir().join(format!("fabdev-switch-site-{}", Uuid::new_v4()));
    let project = root.join("project");
    std::fs::create_dir_all(&project).expect("create project");
    let paths = AppPaths::from_root(root.join("data"));
    let previous = Site {
      id: Uuid::new_v4(),
      name: "Site One".to_owned(),
      domain: "site-one.test".to_owned(),
      project_path: project.clone(),
      document_root: project,
      php_version: Some(PhpVersion::new(8, 2)),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let mut updated = previous.clone();
    updated.php_version = Some(PhpVersion::new(7, 4));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    add_php_runtime(&runtimes.php, "7.4.33");
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    supervisor
      .add_site_config(&previous)
      .await
      .expect("write initial Site config");

    supervisor
      .update_site_php_config(&previous, &updated, std::slice::from_ref(&updated))
      .await
      .expect("switch Site PHP config");

    let config =
      std::fs::read_to_string(paths.sites.join("site-one.test.conf")).expect("read Site config");
    #[cfg(unix)]
    {
      assert!(config.contains("services/php/7.4/php-fpm.sock"));
      assert!(!config.contains("services/php/8.2/php-fpm.sock"));
    }
    #[cfg(windows)]
    {
      assert!(config.contains("fastcgi_pass 127.0.0.1:19074;"));
      assert!(!config.contains("fastcgi_pass 127.0.0.1:19082;"));
    }
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn switches_site_config_to_no_php() {
    let root = std::env::temp_dir().join(format!("fabdev-disable-site-php-{}", Uuid::new_v4()));
    let project = root.join("project");
    std::fs::create_dir_all(&project).expect("create project");
    let paths = AppPaths::from_root(root.join("data"));
    let previous = Site {
      id: Uuid::new_v4(),
      name: "Static".to_owned(),
      domain: "static.test".to_owned(),
      project_path: project.clone(),
      document_root: project,
      php_version: Some(PhpVersion::new(8, 2)),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let mut updated = previous.clone();
    updated.php_version = None;
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      runtimes,
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    supervisor
      .add_site_config(&previous)
      .await
      .expect("write initial Site config");

    supervisor
      .update_site_php_config(&previous, &updated, std::slice::from_ref(&updated))
      .await
      .expect("disable Site PHP");

    let config =
      std::fs::read_to_string(paths.sites.join("static.test.conf")).expect("read Site config");
    assert!(config.contains("index index.html;"));
    assert!(!config.contains("fastcgi_pass"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn enables_and_disables_site_https_config() {
    let root = std::env::temp_dir().join(format!("fabdev-site-https-{}", Uuid::new_v4()));
    let project = root.join("project");
    std::fs::create_dir_all(&project).expect("create project");
    let paths = AppPaths::from_root(root.join("data"));
    let site = Site {
      id: Uuid::new_v4(),
      name: "Secure ERP".to_owned(),
      domain: "secure-erp.test".to_owned(),
      project_path: project.clone(),
      document_root: project,
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let mut supervisor = ServiceSupervisor::new(
      paths.clone(),
      RuntimePaths {
        dnsmasq: root.join("runtimes/dnsmasq"),
        nginx: root.join("runtimes/nginx"),
        php: root.join("runtimes/php"),
        mariadb: root.join("runtimes/mariadb"),
      },
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );
    supervisor
      .add_site_config(&site)
      .await
      .expect("write initial config");

    let mut secured = site.clone();
    secured.secured = true;
    supervisor
      .update_site_https_config(&site, &secured)
      .await
      .expect("enable HTTPS");
    let config_path = paths.sites.join("secure-erp.test.conf");
    let secure_config = std::fs::read_to_string(&config_path).expect("read secure config");
    assert!(secure_config.contains("listen 127.0.0.1:8443 ssl;"));
    assert!(paths.config.join("tls/sites/secure-erp.test.crt").is_file());
    assert!(paths.config.join("tls/sites/secure-erp.test.key").is_file());

    supervisor
      .update_site_https_config(&secured, &site)
      .await
      .expect("disable HTTPS");
    let insecure_config = std::fs::read_to_string(config_path).expect("read insecure config");
    assert!(!insecure_config.contains("ssl_certificate"));
    assert!(!paths.config.join("tls/sites/secure-erp.test.crt").exists());
    assert!(!paths.config.join("tls/sites/secure-erp.test.key").exists());
    assert!(paths.config.join("tls/ca.crt").is_file());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[tokio::test]
  async fn removes_only_the_site_config() {
    let root = std::env::temp_dir().join(format!("fabdev-remove-site-{}", Uuid::new_v4()));
    let project = root.join("project");
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create data directories");
    std::fs::create_dir_all(&project).expect("create project");
    std::fs::write(project.join("keep.txt"), "project data").expect("write project fixture");
    let site = Site {
      id: Uuid::new_v4(),
      name: "ERP Demo".to_owned(),
      domain: "erp-demo.test".to_owned(),
      project_path: project.clone(),
      document_root: project.clone(),
      php_version: Some(PhpVersion::new(8, 2)),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    let site_config = paths.sites.join("erp-demo.test.conf");
    std::fs::write(&site_config, "server {}").expect("write site config");
    let mut supervisor = ServiceSupervisor::new(
      paths,
      RuntimePaths {
        dnsmasq: root.join("runtimes/dnsmasq"),
        nginx: root.join("runtimes/nginx"),
        php: root.join("runtimes/php"),
        mariadb: root.join("runtimes/mariadb"),
      },
      ServicePorts {
        dns: 53535,
        http: 8080,
        https: 8443,
        mariadb: 3306,
      },
    );

    supervisor
      .remove_site_config(&site, &[])
      .await
      .expect("remove Site config");

    assert!(!site_config.exists());
    assert_eq!(
      std::fs::read_to_string(project.join("keep.txt")).expect("read project fixture"),
      "project data"
    );
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn pinned_php_pools_use_distinct_stable_windows_ports() {
    let root = std::env::temp_dir().join(format!("fd-ports-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let first = "8.2.33".parse().unwrap();
    let second = "8.2.35".parse().unwrap();
    let a = windows_php_port(&paths, &first).unwrap();
    let b = windows_php_port(&paths, &second).unwrap();
    assert_ne!(a, b);
    assert_eq!(windows_php_port(&paths, &first).unwrap(), a);
    assert_eq!(
      windows_php_port(&paths, &PhpVersion::new(8, 2)).unwrap(),
      19082
    );
    std::fs::remove_dir_all(root).unwrap();
  }

  #[test]
  fn resolves_highest_installed_patch_for_minor_version() {
    let root = std::env::temp_dir().join(format!("fabdev-runtime-resolve-{}", Uuid::new_v4()));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("dnsmasq/current"),
      nginx: root.join("nginx/current"),
      php: root.join("php"),
      mariadb: root.join("mariadb/current"),
    };
    add_php_runtime(&runtimes.php, "8.2.31");
    add_php_runtime(&runtimes.php, "8.2.33");
    assert_eq!(
      runtimes.resolve_php(&"8.2.31".parse().unwrap()).unwrap(),
      runtimes.php.join("8.2.31")
    );
    assert!(runtimes.resolve_php(&"8.2.32".parse().unwrap()).is_err());
    let latest = add_php_runtime(&runtimes.php, "8.2.35");
    add_php_runtime(&runtimes.php, "8.3.20");

    assert_eq!(
      runtimes
        .resolve_php(&PhpVersion::new(8, 2))
        .expect("resolve PHP 8.2"),
      latest
    );
    assert!(runtimes.resolve_php(&PhpVersion::new(7, 4)).is_err());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn accepts_successful_dns_answer_for_expected_transaction() {
    let response = [
      0xFA, 0xBD, 0x81, 0x80, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];

    assert!(dns_response_is_success(&response, [0xFA, 0xBD]));
    assert!(!dns_response_is_success(&response, [0x00, 0x01]));
  }

  #[test]
  fn uses_256m_memory_limit_for_every_erp_php_ini_template() {
    for template in [
      PHP_INI_TEMPLATE,
      PHP_74_INI_TEMPLATE,
      PHP_82_INI_TEMPLATE,
      PHP_85_INI_TEMPLATE,
      PHP_WINDOWS_INI_TEMPLATE,
      PHP_WINDOWS_85_INI_TEMPLATE,
    ] {
      assert!(template.contains("memory_limit = 256M"));
    }
    for version in ["8.4", "8.5"] {
      let version: PhpVersion = version.parse().expect("parse PHP version");
      let contents = php_ini_template(&version);
      assert!(contents.contains("memory_limit = 256M"));
      assert!(contents.contains("date.timezone = \"Asia/Taipei\""));
      assert!(contents.contains("upload_max_filesize = 64M"));
      assert!(contents.contains("post_max_size = 64M"));
    }
  }

  #[test]
  fn selects_the_platform_specific_php_85_opcache_template() {
    let version: PhpVersion = "8.5".parse().expect("parse PHP 8.5");
    let contents = php_ini_template(&version);

    assert!(contents.contains("opcache.enable = 1"));
    if cfg!(windows) {
      assert!(!contents.contains("zend_extension"));
      assert!(!contents.contains("imagick.so"));
    } else {
      assert!(!contents.contains("zend_extension"));
      assert!(contents.contains("@PHP_EXTENSION_API@/imagick.so"));
    }
  }

  #[test]
  fn windows_php_85_uses_builtin_opcache_without_changing_older_series_defaults() {
    for series in ["7.4", "8.2", "8.4", "8.5"] {
      let version: PhpVersion = series.parse().expect("parse PHP version");
      let contents = php_ini_template_for_platform(&version, true);
      assert_eq!(
        contents.contains("zend_extension = opcache"),
        series != "8.5"
      );
      assert!(contents.contains("opcache.enable = 1"));
      assert!(contents.contains("extension = @GD_EXTENSION@"));
      assert!(contents.contains("extension = mysqli"));
      assert!(contents.contains("extension = pdo_mysql"));
      assert!(!contents.contains("imagick.so"));
    }
  }

  #[test]
  fn renders_version_specific_erp_defaults_for_an_installed_php_series() {
    let root = std::env::temp_dir().join(format!("fabdev-erp-php-ini-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "7.4.33");
    let legacy_default = paths.config.join("php/default/php.ini");
    std::fs::create_dir_all(legacy_default.parent().expect("legacy default parent"))
      .expect("create legacy default parent");
    std::fs::write(&legacy_default, "memory_limit = 1M\n").expect("write legacy default php.ini");
    let supervisor = ServiceSupervisor::new(paths, runtimes, ServicePorts::system());
    let version: PhpVersion = "7.4".parse().expect("parse PHP 7.4");

    let contents = supervisor
      .read_erp_php_ini(Some(&version))
      .expect("render PHP 7.4 ERP defaults");

    assert!(contents.contains("date.timezone = \"Asia/Taipei\""));
    assert!(contents.contains("max_input_vars = 99999"));
    assert!(!contents.contains("memory_limit = 1M"));
    assert!(contents.replace('\\', "/").contains("runtimes/php/7.4.33"));
    assert!(!contents.contains("@RUNTIME_ROOT@"));
    std::fs::remove_dir_all(root).expect("remove ERP php.ini fixture");
  }

  #[test]
  fn initializes_an_empty_managed_php_ini_from_the_version_template() {
    let root = std::env::temp_dir().join(format!("fabdev-empty-php-ini-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    let version: PhpVersion = "8.2".parse().expect("parse PHP 8.2");
    let managed = managed_php_ini_path(&paths, &version);
    std::fs::create_dir_all(managed.parent().expect("managed php.ini parent"))
      .expect("create managed php.ini directory");
    std::fs::write(&managed, "").expect("write empty managed php.ini");

    let generated = generate_php_config(&paths, &runtimes, &version)
      .expect("generate service config with empty php.ini");
    let contents = std::fs::read_to_string(&managed).expect("read managed php.ini");
    let service_contents =
      std::fs::read_to_string(generated.php_ini).expect("read service php.ini");

    assert!(!contents.trim().is_empty());
    #[cfg(unix)]
    assert_eq!(service_contents, contents);
    #[cfg(windows)]
    {
      assert!(service_contents.starts_with(&contents));
      assert!(service_contents.contains("curl.cainfo = "));
      assert!(!contents.contains("curl.cainfo"));
    }
    assert!(contents.contains("opcache"));
    assert!(!contents.contains("@RUNTIME_ROOT@"));
    assert!(!contents.contains("@SERVICE_ROOT@"));
    std::fs::remove_dir_all(root).expect("remove empty php.ini fixture");
  }

  #[cfg(unix)]
  #[test]
  fn migrates_legacy_php_paths_without_overwriting_custom_settings() {
    let root = std::env::temp_dir().join(format!("fabdev-legacy-php-ini-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("FabDev"));
    let runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
    let runtime = add_php_runtime(&runtimes.php, "7.4.33");
    let version: PhpVersion = "7.4".parse().expect("parse PHP 7.4");
    let managed = managed_php_ini_path(&paths, &version);
    std::fs::create_dir_all(managed.parent().expect("managed php.ini parent"))
      .expect("create managed php.ini directory");
    let legacy_root = root.join("fabDev");
    std::fs::write(
      &managed,
      format!(
        "memory_limit = 384M\nerror_log = \"{}/services/php/8.2/logs/php-error.log\"\nsession.save_path = \"{}/services/php/8.2/session\"\nzend_extension = \"{}/runtimes/php/8.2.33/lib/php/extensions/no-debug-non-zts-20220829/opcache.so\"\nextension = \"{}/runtimes/php/8.2.33/lib/php/extensions/no-debug-non-zts-20220829/imagick.so\"\nextension = \"/opt/custom/php/custom.so\"\n",
        legacy_root.display(),
        legacy_root.display(),
        legacy_root.display(),
        legacy_root.display(),
      ),
    )
    .expect("write legacy PHP configuration");

    let generated =
      generate_php_config(&paths, &runtimes, &version).expect("migrate legacy PHP configuration");
    let contents = std::fs::read_to_string(&managed).expect("read migrated PHP configuration");
    let normalized = contents.replace('\\', "/");
    let expected_runtime = runtime.to_string_lossy().replace('\\', "/");
    let expected_service = php_service_path(&paths, &version)
      .to_string_lossy()
      .replace('\\', "/");

    assert!(normalized.contains("memory_limit = 384M"));
    assert!(normalized.contains("extension = \"/opt/custom/php/custom.so\""));
    assert!(normalized.contains(&format!(
      "error_log = \"{expected_service}/logs/php-error.log\""
    )));
    assert!(normalized.contains(&format!(
      "{expected_runtime}/lib/php/extensions/no-debug-non-zts-fixture/imagick.so"
    )));
    assert!(!normalized.contains("runtimes/php/8.2.33"));
    assert_eq!(
      std::fs::read_to_string(generated.php_ini).expect("read service PHP configuration"),
      contents
    );
    std::fs::remove_dir_all(root).expect("remove legacy PHP fixture");
  }

  #[cfg(unix)]
  fn assert_migrates_managed_extension_paths_after_php_patch_update(
    series: &str,
    previous_version: &str,
    installed_version: &str,
    previous_extension_api: &str,
  ) {
    let root = std::env::temp_dir().join(format!(
      "fabdev-updated-php-ini-{}-{}",
      series.replace('.', "-"),
      Uuid::new_v4()
    ));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
    let runtime = add_php_runtime(&runtimes.php, installed_version);
    let version: PhpVersion = series.parse().expect("parse PHP series");
    let managed = managed_php_ini_path(&paths, &version);
    std::fs::create_dir_all(managed.parent().expect("managed php.ini parent"))
      .expect("create managed php.ini directory");
    std::fs::write(
      &managed,
      format!(
        "memory_limit = 384M\nzend_extension = \"{}/runtimes/php/{previous_version}/lib/php/extensions/{previous_extension_api}/opcache.so\"\n",
        paths.root.display(),
      ),
    )
    .expect("write previous patch PHP configuration");

    generate_php_config(&paths, &runtimes, &version)
      .expect("migrate PHP configuration after patch update");
    let contents = std::fs::read_to_string(&managed)
      .expect("read migrated patch PHP configuration")
      .replace('\\', "/");
    let expected_runtime = runtime.to_string_lossy().replace('\\', "/");

    assert!(contents.contains("memory_limit = 384M"));
    assert!(contents.contains(&format!(
      "{expected_runtime}/lib/php/extensions/no-debug-non-zts-fixture/opcache.so"
    )));
    assert!(!contents.contains(&format!("runtimes/php/{previous_version}")));
    std::fs::remove_dir_all(root).expect("remove updated PHP fixture");
  }

  #[cfg(unix)]
  #[test]
  fn migrates_managed_php_82_extension_paths_after_a_patch_update() {
    assert_migrates_managed_extension_paths_after_php_patch_update(
      "8.2",
      "8.2.33",
      "8.2.35",
      "no-debug-non-zts-20220829",
    );
  }

  #[cfg(unix)]
  #[test]
  fn migrates_managed_php_84_extension_paths_after_a_patch_update() {
    assert_migrates_managed_extension_paths_after_php_patch_update(
      "8.4",
      "8.4.24",
      "8.4.25",
      "no-debug-non-zts-20240924",
    );
  }

  #[cfg(unix)]
  #[test]
  fn migrates_managed_php_85_extension_paths_after_a_patch_update() {
    assert_migrates_managed_extension_paths_after_php_patch_update(
      "8.5",
      "8.5.10",
      "8.5.11",
      "no-debug-non-zts-20250925",
    );
  }

  #[cfg(windows)]
  #[test]
  fn windows_php_follows_the_current_ca_across_versions_and_rebuilds() {
    let root = std::env::temp_dir().join(format!("fabdev trust {}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
    let versions = ["8.2", "7.4"].map(|v| v.parse::<PhpVersion>().unwrap());
    add_php_runtime(&runtimes.php, "8.2.35");
    add_php_runtime(&runtimes.php, "7.4.33");
    let bundle = |v| php_service_path(&paths, v).join("fabdev-curl-ca.pem");
    for v in &versions {
      let generated = generate_php_config(&paths, &runtimes, v).unwrap();
      let ini = std::fs::read_to_string(generated.php_ini).unwrap();
      assert!(ini.contains(&bundle(v).to_string_lossy().replace('\\', "/")));
      assert!(!ini.contains("openssl.cafile"));
      assert!(!std::fs::read_to_string(managed_php_ini_path(&paths, v))
        .unwrap()
        .contains("curl.cainfo"));
    }
    let first = ensure_local_ca(&paths).unwrap();
    let old_root = std::fs::read_to_string(&first.certificate_path).unwrap();
    for v in &versions {
      let before = std::fs::read_to_string(bundle(v)).unwrap();
      assert!(before.contains(old_root.trim()));
      assert!(before.matches("BEGIN CERTIFICATE").count() > 1);
    }
    let custom = root.join("custom roots.pem");
    let key = rcgen::KeyPair::generate().unwrap();
    let other = rcgen::CertificateParams::default()
      .self_signed(&key)
      .unwrap()
      .pem();
    let input = format!("{other}{old_root}{old_root}");
    std::fs::write(&custom, &input).unwrap();
    let managed = managed_php_ini_path(&paths, &versions[0]);
    let original = format!(
      ";curl.cainfo = missing\n[curl]\ncurl.cainfo = \"{}\" ; custom\n[PATH=/example]\ndisplay_errors=Off\n",
      custom.display()
    );
    std::fs::write(&managed, &original).unwrap();
    let config = generate_php_config(&paths, &runtimes, &versions[0]).unwrap();
    let ini = std::fs::read_to_string(config.php_ini).unwrap();
    assert!(ini.find("fabdev-curl-ca.pem").unwrap() < ini.find("[PATH=").unwrap());
    let text = std::fs::read_to_string(bundle(&versions[0])).unwrap();
    assert_eq!(text.matches("BEGIN CERTIFICATE").count(), 2);
    assert!(text.contains(other.trim()));
    std::fs::remove_file(first.certificate_path).unwrap();
    let second = ensure_local_ca(&paths).unwrap();
    let current = std::fs::read_to_string(second.certificate_path).unwrap();
    for v in &versions {
      let rotated = std::fs::read_to_string(bundle(v)).unwrap();
      assert!(!rotated.contains(old_root.trim()));
      assert_eq!(rotated.matches(current.trim()).count(), 1);
      generate_php_config(&paths, &runtimes, v).unwrap();
      assert_eq!(rotated, std::fs::read_to_string(bundle(v)).unwrap());
    }
    assert_eq!(std::fs::read_to_string(managed).unwrap(), original);
    assert_eq!(std::fs::read_to_string(custom).unwrap(), input);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(windows)]
  #[test]
  fn windows_php_trust_survives_managed_and_system_mariadb_switches() {
    let root = std::env::temp_dir().join(format!("fabdev-php-db-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
    add_php_runtime(&runtimes.php, "8.2.35");
    let v = "8.2".parse().unwrap();
    let ca = ensure_local_ca(&paths).unwrap();
    let cert = std::fs::read_to_string(ca.certificate_path).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let settings = default_mariadb_settings(&paths, listener.local_addr().unwrap().port());
    save_mariadb_settings_file(&paths, &settings).unwrap();
    let db = paths.services.join("mariadb");
    std::fs::create_dir_all(&db).unwrap();
    let pid = db.join("mariadb.pid");
    for managed in [false, true, false] {
      if managed {
        std::fs::write(&pid, std::process::id().to_string()).unwrap();
      } else if pid.exists() {
        std::fs::remove_file(&pid).unwrap();
      }
      let expected = if managed {
        db.join("mariadb.sock")
      } else {
        settings.system_socket.clone()
      };
      assert_eq!(effective_mariadb_php_socket(&paths, &settings), expected);
      generate_php_config(&paths, &runtimes, &v).unwrap();
      let bundle = php_service_path(&paths, &v).join("fabdev-curl-ca.pem");
      assert!(std::fs::read_to_string(bundle)
        .unwrap()
        .contains(cert.trim()));
    }
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(windows)]
  #[test]
  fn windows_php_validates_custom_trust_and_the_fabdev_fingerprint() {
    let root = std::env::temp_dir().join(format!("fabdev-trust-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
    let v = "8.2".parse().unwrap();
    add_php_runtime(&runtimes.php, "8.2.35");
    ensure_local_ca(&paths).unwrap();
    let custom = root.join("custom.pem");
    let managed = managed_php_ini_path(&paths, &v);
    std::fs::create_dir_all(managed.parent().unwrap()).unwrap();
    let pem = rcgen::CertificateParams::default()
      .self_signed(&rcgen::KeyPair::generate().unwrap())
      .unwrap()
      .pem();
    std::fs::write(
      &custom,
      format!("{pem}-----BEGIN PRIVATE KEY-----\nYWJj\n-----END PRIVATE KEY-----\n"),
    )
    .unwrap();
    let ini = format!("openssl.cafile = '{}'\n", custom.display());
    std::fs::write(&managed, &ini).unwrap();
    let config = generate_php_config(&paths, &runtimes, &v).unwrap();
    let service = std::fs::read_to_string(config.php_ini).unwrap();
    assert!(service.contains("openssl.cafile = \""));
    let bundle = php_service_path(&paths, &v).join("fabdev-curl-ca.pem");
    let before = std::fs::read_to_string(&bundle).unwrap();
    assert!(before.contains(pem.trim()));
    assert!(!before.contains("PRIVATE KEY"));
    std::fs::write(&custom, "not a CA").unwrap();
    assert!(generate_php_config(&paths, &runtimes, &v).is_err());
    let supervisor =
      ServiceSupervisor::new(paths.clone(), runtimes.clone(), ServicePorts::system());
    assert_eq!(supervisor.read_php_ini(&v).unwrap(), ini);
    std::fs::write(&custom, pem).unwrap();
    std::fs::write(paths.config.join("tls/ca.sha256"), "0".repeat(64)).unwrap();
    assert!(generate_php_config(&paths, &runtimes, &v).is_err());
    assert_eq!(std::fs::read_to_string(bundle).unwrap(), before);
    assert_eq!(std::fs::read_to_string(managed).unwrap(), ini);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[test]
  fn renders_windows_service_defaults_for_an_empty_managed_php_ini() {
    let rendered = effective_php_ini_contents("", true, &|template| {
      template
        .replace("@RUNTIME_ROOT@", "C:/fabdev/php/8.4.24")
        .replace("@SERVICE_ROOT@", "C:/fabdev/services/php/8.4")
        .replace("@GD_EXTENSION@", "gd")
        .replace("@MARIADB_SOCKET@", "")
        .replace("@PHP_EXTENSION_API@", "")
    });

    assert!(rendered.contains("extension_dir = \"C:/fabdev/php/8.4.24/ext\""));
    assert!(rendered.contains("extension = gd"));
    assert!(rendered.contains("extension = mysqli"));
    assert!(rendered.contains("extension = pdo_mysql"));
  }

  #[test]
  fn selects_the_windows_gd_extension_for_each_supported_php_major() {
    assert_eq!(
      php_gd_extension_name(&"7.4".parse().expect("parse PHP 7.4")),
      "gd2"
    );
    assert_eq!(
      php_gd_extension_name(&"8.2".parse().expect("parse PHP 8.2")),
      "gd"
    );
    assert_eq!(
      php_gd_extension_name(&"8.4".parse().expect("parse PHP 8.4")),
      "gd"
    );
  }

  #[test]
  fn preserves_nonempty_windows_managed_php_ini() {
    let managed = "memory_limit = 256M\n";
    let rendered = effective_php_ini_contents(managed, true, &|_| {
      panic!("the Windows template must not replace user contents")
    });

    assert_eq!(rendered, managed);
  }

  #[cfg(unix)]
  #[test]
  fn initializes_and_preserves_online_runtime_php_ini() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("fabdev-online-php-ini-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().expect("create App paths");
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    let runtime = add_php_runtime(&runtimes.php, "8.4.24");
    let cli = runtime.join("bin/php");
    std::fs::create_dir_all(cli.parent().expect("CLI parent")).expect("create CLI parent");
    for executable in [&cli, &runtime.join("sbin/php-fpm")] {
      std::fs::write(executable, "#!/bin/sh\nexit 0\n").expect("write PHP fixture");
      let mut permissions = std::fs::metadata(executable)
        .expect("read PHP fixture metadata")
        .permissions();
      permissions.set_mode(0o755);
      std::fs::set_permissions(executable, permissions).expect("make PHP fixture executable");
    }
    let supervisor = ServiceSupervisor::new(paths.clone(), runtimes, ServicePorts::system());
    let version: PhpVersion = "8.4".parse().expect("parse PHP 8.4");
    let managed = managed_php_ini_path(&paths, &version);

    supervisor
      .validate_php_runtime_install(&version, "8.4.24")
      .expect("initialize online Runtime php.ini");
    let initialized = std::fs::read_to_string(&managed).expect("read initialized php.ini");
    assert!(initialized.contains("opcache.so"));
    assert!(initialized
      .replace('\\', "/")
      .contains("runtimes/php/8.4.24"));
    assert!(!initialized.contains("@RUNTIME_ROOT@"));
    std::fs::write(&managed, "memory_limit = 256M\n").expect("customize php.ini");
    supervisor
      .validate_php_runtime_install(&version, "8.4.24")
      .expect("revalidate online Runtime php.ini");
    assert_eq!(
      std::fs::read_to_string(&managed).expect("read preserved php.ini"),
      "memory_limit = 256M\n"
    );
    std::fs::remove_dir_all(root).expect("remove online php.ini fixture");
  }

  #[test]
  fn initializes_php_from_its_version_template_and_ignores_the_legacy_default() {
    let root = std::env::temp_dir().join(format!("fabdev-default-php-ini-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    let runtimes = RuntimePaths {
      dnsmasq: root.join("runtimes/dnsmasq"),
      nginx: root.join("runtimes/nginx"),
      php: root.join("runtimes/php"),
      mariadb: root.join("runtimes/mariadb"),
    };
    add_php_runtime(&runtimes.php, "8.2.33");
    add_php_runtime(&runtimes.php, "8.4.24");
    let php_82: PhpVersion = "8.2".parse().expect("parse PHP 8.2");
    let php_84: PhpVersion = "8.4".parse().expect("parse PHP 8.4");

    generate_php_config(&paths, &runtimes, &php_82).expect("generate PHP 8.2 config");
    let php_82_ini = managed_php_ini_path(&paths, &php_82);
    let customized = std::fs::read_to_string(&php_82_ini)
      .expect("read PHP 8.2 config")
      .replace("memory_limit = 256M", "memory_limit = 384M");
    std::fs::write(&php_82_ini, customized).expect("customize PHP 8.2 config");
    let legacy_default = default_php_ini_path(&paths);
    std::fs::create_dir_all(legacy_default.parent().expect("legacy default parent"))
      .expect("create legacy default parent");
    std::fs::write(&legacy_default, "memory_limit = 512M\n")
      .expect("write legacy default template");

    let generated = generate_php_config(&paths, &runtimes, &php_84)
      .expect("generate PHP 8.4 config from its version template");
    let php_84_ini =
      std::fs::read_to_string(generated.php_ini).expect("read generated PHP 8.4 config");

    assert_eq!(
      std::fs::read_to_string(legacy_default).expect("read preserved legacy default"),
      "memory_limit = 512M\n"
    );
    assert!(php_84_ini.contains("memory_limit = 256M"));
    assert!(!php_84_ini.contains("memory_limit = 512M"));
    assert!(!php_84_ini.contains("memory_limit = 384M"));
    let normalized_php_84_ini = php_84_ini.replace('\\', "/");
    assert!(normalized_php_84_ini.contains("runtimes/php/8.4.24"));
    assert!(normalized_php_84_ini.contains("services/php/8.4"));
    assert!(std::fs::read_to_string(php_82_ini)
      .expect("read preserved PHP 8.2 config")
      .contains("memory_limit = 384M"));
    std::fs::remove_dir_all(root).expect("remove default PHP fixture");
  }
}
