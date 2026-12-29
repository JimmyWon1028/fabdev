use std::collections::{HashMap, HashSet};
#[cfg(test)]
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use anyhow::{bail, Context, Result};
use clap::Parser;
use fabdev_core::{
  create_site, default_site_domain, default_site_home, edit_site, AgentEndpoint, AgentRequest,
  AgentResponse, AgentStatus, AppPaths, LanShareInfo, LanShareSiteInfo, NodeRuntimeInfo,
  NodeRuntimeState, PhpRuntimeInfo, PhpRuntimeState, PhpVersion, RuntimeUpdateArtifact,
  RuntimeUpdateCheck, RuntimeUpdateOperation, RuntimeUpdateOperationStatus, ServiceState, Site,
  SiteHomeSettings, SiteInput, SiteRepository, TerminalNodeState, TerminalPhpState,
  PROTOCOL_VERSION,
};
use fabdev_platform::{
  disable_terminal_node, disable_terminal_php, enable_terminal_node, enable_terminal_php,
  terminal_node_state, terminal_php_state,
};
use fabdev_proxy::ProxyManager;
#[cfg(test)]
use fabdev_runtime::install_tar_gz_with_health_check;
use fabdev_runtime::{
  active_version, commit_runtime_install_transaction, deactivate_runtime,
  install_or_replace_tar_gz_with_health_check, install_tar_gz_with_activation,
  installed_runtime_package_sha256, list_installed_versions, mark_runtime_removed,
  record_runtime_package_receipt, remove_installed_version, rollback_runtime_install_transaction,
  set_active_version, RuntimeError, RuntimeInstallTransaction, RuntimePackageInstallInput,
  RuntimeRelease, ValidatedRuntimeCatalog, RUNTIME_CATALOG_SCHEMA_VERSION_V2,
};
use fabdev_services::{ensure_local_ca, RuntimePaths, ServicePorts, ServiceSupervisor};
use fabdev_share::ShareServer;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
#[cfg(windows)]
use tokio::net::windows::named_pipe::ServerOptions;
#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{watch, Mutex, Notify};

#[derive(Debug, Parser)]
#[command(
  name = "fabdev-agent",
  version,
  about = "fabDev background service agent"
)]
struct Arguments {
  #[cfg(unix)]
  #[arg(long)]
  socket: Option<PathBuf>,
  #[cfg(windows)]
  #[arg(long)]
  pipe: Option<String>,
  #[arg(long)]
  data_dir: Option<PathBuf>,
  #[arg(long)]
  dnsmasq_runtime: Option<PathBuf>,
  #[arg(long)]
  nginx_runtime: Option<PathBuf>,
  #[arg(long)]
  php_runtime: Option<PathBuf>,
  #[arg(long)]
  mariadb_runtime: Option<PathBuf>,
  #[arg(long, default_value_t = 53_535)]
  dns_port: u16,
  #[arg(long, default_value_t = default_http_port())]
  http_port: u16,
  #[arg(long, default_value_t = default_https_port())]
  https_port: u16,
  #[arg(long, default_value_t = 3_306)]
  mariadb_port: u16,
}

#[cfg(windows)]
const fn default_http_port() -> u16 {
  80
}

#[cfg(not(windows))]
const fn default_http_port() -> u16 {
  8_080
}

#[cfg(windows)]
const fn default_https_port() -> u16 {
  443
}

#[cfg(not(windows))]
const fn default_https_port() -> u16 {
  8_443
}

#[derive(Default)]
struct LifecycleOperationState {
  shutting_down: bool,
}

struct AgentState {
  paths: AppPaths,
  lifecycle_operations: Mutex<LifecycleOperationState>,
  sites: Mutex<SiteRepository>,
  services: Mutex<ServiceSupervisor>,
  lan_share: Mutex<LanShareState>,
  proxy_manager: Mutex<ProxyManager>,
  runtime_updates: RuntimeUpdateManager,
  shutdown: Arc<Notify>,
}

#[derive(Clone)]
struct RuntimeUpdateManager {
  operations: Arc<Mutex<HashMap<uuid::Uuid, Arc<RuntimeDownloadTask>>>>,
  shutting_down: watch::Sender<bool>,
}

impl Default for RuntimeUpdateManager {
  fn default() -> Self {
    Self {
      operations: Arc::default(),
      shutting_down: watch::channel(false).0,
    }
  }
}

struct RuntimeDownloadTask {
  snapshot: StdMutex<RuntimeUpdateOperation>,
  cancelled: AtomicBool,
  bytes_downloaded: AtomicU64,
  download_finished: watch::Sender<bool>,
}

struct RuntimeDownloadCompletion(Arc<RuntimeDownloadTask>);

impl Drop for RuntimeDownloadCompletion {
  fn drop(&mut self) {
    self.0.download_finished.send_replace(true);
  }
}

impl RuntimeDownloadTask {
  fn new(operation: RuntimeUpdateOperation) -> Self {
    let finished = !matches!(
      operation.status,
      RuntimeUpdateOperationStatus::Queued | RuntimeUpdateOperationStatus::Downloading
    );
    Self {
      download_finished: watch::channel(finished).0,
      bytes_downloaded: AtomicU64::new(operation.bytes_downloaded),
      snapshot: StdMutex::new(operation),
      cancelled: AtomicBool::new(false),
    }
  }

  fn snapshot(&self) -> RuntimeUpdateOperation {
    let mut snapshot = self
      .snapshot
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .clone();
    snapshot.bytes_downloaded = self.bytes_downloaded.load(Ordering::Relaxed);
    snapshot
  }

  fn begin_download(&self) -> bool {
    let mut snapshot = self
      .snapshot
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    if self.cancelled.load(Ordering::Acquire) {
      return false;
    }
    snapshot.status = RuntimeUpdateOperationStatus::Downloading;
    snapshot.error = None;
    true
  }

  fn set_progress(&self, downloaded: u64) {
    self.bytes_downloaded.store(downloaded, Ordering::Relaxed);
  }

  fn set_status(&self, status: RuntimeUpdateOperationStatus, error: Option<String>) {
    let mut snapshot = self
      .snapshot
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    snapshot.status = status;
    snapshot.error = error;
  }

  fn finish_download(&self, error: Option<String>) -> bool {
    let mut snapshot = self
      .snapshot
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    if self.is_cancelled() {
      snapshot.status = RuntimeUpdateOperationStatus::Cancelled;
      snapshot.error = None;
      return true;
    }
    snapshot.status = if error.is_some() {
      RuntimeUpdateOperationStatus::Failed
    } else {
      self.set_progress(snapshot.total_bytes);
      RuntimeUpdateOperationStatus::Verified
    };
    snapshot.error = error;
    false
  }

  fn begin_install(&self) -> Result<RuntimeUpdateOperation> {
    let mut snapshot = self
      .snapshot
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    if snapshot.status != RuntimeUpdateOperationStatus::Verified {
      bail!("Runtime package must be verified before installation");
    }
    snapshot.status = RuntimeUpdateOperationStatus::Installing;
    snapshot.error = None;
    drop(snapshot);
    Ok(self.snapshot())
  }

  fn cancel(&self) -> Result<RuntimeUpdateOperation> {
    let mut snapshot = self
      .snapshot
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !matches!(
      snapshot.status,
      RuntimeUpdateOperationStatus::Queued | RuntimeUpdateOperationStatus::Downloading
    ) {
      bail!("Runtime download can no longer be cancelled");
    }
    self.cancelled.store(true, Ordering::Release);
    snapshot.status = RuntimeUpdateOperationStatus::Cancelled;
    snapshot.error = None;
    drop(snapshot);
    Ok(self.snapshot())
  }

  fn is_cancelled(&self) -> bool {
    self.cancelled.load(Ordering::Acquire)
  }
}

impl RuntimeUpdateManager {
  async fn start(
    &self,
    cache_directory: PathBuf,
    artifact: RuntimeUpdateArtifact,
  ) -> Result<RuntimeUpdateOperation> {
    const MAX_RUNTIME_UPDATE_OPERATIONS: usize = 64;

    let operation_id = uuid::Uuid::new_v4();
    let operation = RuntimeUpdateOperation {
      operation_id,
      status: RuntimeUpdateOperationStatus::Queued,
      name: artifact.name,
      version: artifact.version,
      platform: artifact.platform,
      architecture: artifact.architecture,
      file_name: artifact.file_name,
      bytes_downloaded: 0,
      total_bytes: artifact.size,
      sha256: artifact.sha256,
      error: None,
    };
    let task = Arc::new(RuntimeDownloadTask::new(operation.clone()));
    let mut shutting_down = self.shutting_down.subscribe();
    loop {
      let mut operations = self.operations.lock().await;
      //2026.10.04 modify by codex, reason: synchronize admission with shutdown under the operation registry lock.
      if *shutting_down.borrow() {
        bail!("fabDev Agent is shutting down");
      }
      let pending_cleanup = operations.values().find_map(|existing| {
        let snapshot = existing.snapshot();
        (snapshot.name == operation.name
          && snapshot.version == operation.version
          && snapshot.platform == operation.platform
          && snapshot.architecture == operation.architecture
          && existing.is_cancelled()
          && !*existing.download_finished.borrow())
        .then(|| existing.download_finished.subscribe())
      });
      if let Some(mut finished) = pending_cleanup {
        drop(operations);
        tokio::select! {
          _ = shutting_down.changed() => bail!("fabDev Agent is shutting down"),
          result = finished.wait_for(|finished| *finished) => {
            result.context("unable to wait for cancelled Runtime download cleanup")?;
          }
        }
        continue;
      }
      let duplicate_active = operations.values().any(|existing| {
        let existing = existing.snapshot();
        existing.name == operation.name
          && existing.version == operation.version
          && existing.platform == operation.platform
          && existing.architecture == operation.architecture
          && matches!(
            existing.status,
            RuntimeUpdateOperationStatus::Queued | RuntimeUpdateOperationStatus::Downloading
          )
      });
      if duplicate_active {
        bail!("the requested Runtime is already downloading");
      }
      if operations.len() >= MAX_RUNTIME_UPDATE_OPERATIONS {
        operations.retain(|_, existing| {
          !*existing.download_finished.borrow()
            || matches!(
              existing.snapshot().status,
              RuntimeUpdateOperationStatus::Queued
                | RuntimeUpdateOperationStatus::Downloading
                | RuntimeUpdateOperationStatus::Verified
                | RuntimeUpdateOperationStatus::Installing
            )
        });
      }
      if operations.len() >= MAX_RUNTIME_UPDATE_OPERATIONS {
        bail!("too many Runtime downloads are active");
      }
      operations.insert(operation_id, Arc::clone(&task));
      break;
    }

    let background_operation = operation.clone();
    let completion = RuntimeDownloadCompletion(Arc::clone(&task));
    tokio::spawn(async move {
      let _completion = completion;
      if !task.begin_download() {
        return;
      }
      let progress_task = Arc::clone(&task);
      let cancellation_task = Arc::clone(&task);
      let result = fabdev_updater::download_cached_runtime_update(
        fabdev_updater::RuntimeDownloadRequest {
          cache_directory: &cache_directory,
          current_app_version: env!("CARGO_PKG_VERSION"),
          current_agent_protocol_version: PROTOCOL_VERSION,
          name: &background_operation.name,
          version: &background_operation.version,
          platform: &background_operation.platform,
          architecture: &background_operation.architecture,
        },
        move |downloaded, _| progress_task.set_progress(downloaded),
        move || cancellation_task.is_cancelled(),
      )
      .await;
      let result = result.and_then(|downloaded| {
        validate_runtime_operation_package(&background_operation, &downloaded)?;
        Ok(downloaded)
      });
      if task.finish_download(result.as_ref().err().map(|error| error.to_string())) {
        if let Ok(downloaded) = result {
          let _ = tokio::fs::remove_file(downloaded.path).await;
        }
      }
    });
    Ok(operation)
  }

  async fn get(&self, operation_id: uuid::Uuid) -> Result<RuntimeUpdateOperation> {
    self
      .operations
      .lock()
      .await
      .get(&operation_id)
      .map(|operation| operation.snapshot())
      .context("Runtime update operation was not found")
  }

  async fn cancel(&self, operation_id: uuid::Uuid) -> Result<RuntimeUpdateOperation> {
    let operation = self
      .operations
      .lock()
      .await
      .get(&operation_id)
      .cloned()
      .context("Runtime update operation was not found")?;
    operation.cancel()
  }

  async fn begin_install(&self, operation_id: uuid::Uuid) -> Result<RuntimeUpdateOperation> {
    let operations = self.operations.lock().await;
    let operation = operations
      .get(&operation_id)
      .context("Runtime update operation was not found")?;
    if operations
      .values()
      .any(|existing| existing.snapshot().status == RuntimeUpdateOperationStatus::Installing)
    {
      bail!("another Runtime installation is already in progress");
    }
    operation.begin_install()
  }

  async fn finish_install(
    &self,
    operation_id: uuid::Uuid,
    error: Option<String>,
  ) -> Result<RuntimeUpdateOperation> {
    let operation = self
      .operations
      .lock()
      .await
      .get(&operation_id)
      .cloned()
      .context("Runtime update operation was not found")?;
    let status = if error.is_some() {
      RuntimeUpdateOperationStatus::Failed
    } else {
      RuntimeUpdateOperationStatus::Completed
    };
    operation.set_status(status, error);
    Ok(operation.snapshot())
  }

  async fn shutdown(&self) {
    let operations = self.operations.lock().await;
    //2026.10.04 modify by codex, reason: close download admission and wake pending retries before cancelling registered workers.
    self.shutting_down.send_replace(true);
    for operation in operations.values() {
      let _ = operation.cancel();
    }
  }
}

struct LanShareState {
  server: Option<ShareServer>,
  info: Option<LanShareInfo>,
}

impl LanShareState {
  fn new() -> Self {
    Self {
      server: None,
      info: None,
    }
  }

  fn info(&self) -> Option<LanShareInfo> {
    self.info.clone()
  }

  fn contains(&self, site_id: uuid::Uuid) -> bool {
    self
      .info
      .as_ref()
      .is_some_and(|info| info.sites.iter().any(|site| site.site_id == site_id))
  }

  async fn stop_site(&mut self, site_id: uuid::Uuid) -> Result<Option<LanShareInfo>> {
    let Some(info) = self.info.as_mut() else {
      return Ok(None);
    };
    info.sites.retain(|site| site.site_id != site_id);
    if info.sites.is_empty() {
      self.stop().await?;
      return Ok(None);
    }
    let info = self.info.clone();
    if let (Some(server), Some(info)) = (self.server.as_ref(), info.as_ref()) {
      server
        .set_allowed_domains(info.sites.iter().map(|site| site.domain.clone()).collect())
        .await?;
    }
    Ok(info)
  }

  async fn update_site(&mut self, site: &Site) -> Result<()> {
    let Some(info) = self.info.as_mut() else {
      return Ok(());
    };
    let Some(shared) = info
      .sites
      .iter_mut()
      .find(|shared| shared.site_id == site.id)
    else {
      return Ok(());
    };
    if shared.domain == site.domain {
      return Ok(());
    }
    let previous_domain = std::mem::replace(&mut shared.domain, site.domain.clone());
    info
      .sites
      .sort_by(|left, right| left.domain.cmp(&right.domain));
    if let Some(server) = self.server.as_ref() {
      if let Err(error) = server
        .set_allowed_domains(info.sites.iter().map(|site| site.domain.clone()).collect())
        .await
      {
        if let Some(shared) = info
          .sites
          .iter_mut()
          .find(|shared| shared.site_id == site.id)
        {
          shared.domain = previous_domain;
        }
        info
          .sites
          .sort_by(|left, right| left.domain.cmp(&right.domain));
        return Err(error);
      }
    }
    Ok(())
  }

  async fn sync_sites(&mut self, sites: &[Site]) -> Result<()> {
    let Some(mut info) = self.info.clone() else {
      return Ok(());
    };
    // Preserve explicit sharing by Site ID, never by a reused domain.
    info.sites = info
      .sites
      .iter()
      .filter_map(|shared| {
        sites
          .iter()
          .find(|site| site.id == shared.site_id && site.enabled)
          .map(|site| LanShareSiteInfo {
            site_id: site.id,
            domain: site.domain.clone(),
          })
      })
      .collect();
    if info.sites.is_empty() {
      return self.stop().await;
    }
    info
      .sites
      .sort_by(|left, right| left.domain.cmp(&right.domain));
    if let Some(server) = self.server.as_ref() {
      server
        .set_allowed_domains(info.sites.iter().map(|site| site.domain.clone()).collect())
        .await?;
    }
    self.info = Some(info);
    Ok(())
  }

  async fn stop(&mut self) -> Result<()> {
    let server = self.server.take();
    self
      .stop_with(async move {
        if let Some(mut server) = server {
          server.stop().await?;
        }
        Ok(())
      })
      .await
  }

  async fn stop_with(&mut self, stop: impl std::future::Future<Output = Result<()>>) -> Result<()> {
    let result = stop.await;
    self.info = None;
    result
  }
}

#[tokio::main]
async fn main() -> Result<()> {
  let arguments = Arguments::parse();
  let paths = match &arguments.data_dir {
    Some(path) => AppPaths::from_root(path),
    None => AppPaths::discover().context("unable to locate fabDev application data")?,
  };
  paths
    .ensure()
    .context("unable to create fabDev application directories")?;
  fabdev_updater::cleanup_runtime_update_partials(&paths.cache)
    .await
    .context("unable to clean stale Runtime update partial files")?;
  let endpoint = default_agent_endpoint(&arguments, &paths);

  let repository =
    SiteRepository::open(paths.database()).context("unable to open site database")?;
  let proxy_running_ids = repository
    .proxy_running_ids()
    .context("unable to load Proxy Manager state")?;
  let proxy_connections = repository
    .proxy_connections()
    .context("unable to load Proxy Manager connections")?
    .unwrap_or_default();
  let mut default_runtimes = RuntimePaths::from_runtime_root(&paths.runtimes);
  default_runtimes.mariadb = active_mariadb_runtime_path(&paths.runtimes)?;
  let runtimes = RuntimePaths {
    dnsmasq: arguments
      .dnsmasq_runtime
      .unwrap_or(default_runtimes.dnsmasq),
    nginx: arguments.nginx_runtime.unwrap_or(default_runtimes.nginx),
    php: arguments.php_runtime.unwrap_or(default_runtimes.php),
    mariadb: arguments
      .mariadb_runtime
      .unwrap_or(default_runtimes.mariadb),
  };
  let supervisor = ServiceSupervisor::new(
    paths.clone(),
    runtimes,
    ServicePorts {
      dns: arguments.dns_port,
      http: arguments.http_port,
      https: arguments.https_port,
      mariadb: arguments.mariadb_port,
    },
  );
  let proxy_manager =
    ProxyManager::new(proxy_connections).context("unable to initialize Proxy Manager")?;
  let state = Arc::new(AgentState {
    paths,
    lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
    sites: Mutex::new(repository),
    services: Mutex::new(supervisor),
    lan_share: Mutex::new(LanShareState::new()),
    proxy_manager: Mutex::new(proxy_manager),
    runtime_updates: RuntimeUpdateManager::default(),
    shutdown: Arc::new(Notify::new()),
  });
  {
    let mut manager = state.proxy_manager.lock().await;
    for connection_id in proxy_running_ids {
      if let Err(error) = manager.start(&connection_id).await {
        eprintln!("unable to restore Proxy connection {connection_id}: {error:#}");
      }
    }
    if let Err(error) = sync_proxy_https_routes(&state, &manager).await {
      eprintln!("unable to restore Proxy routing: {error:#}");
    }
    if !manager.running_ids().is_empty() {
      if let Err(error) = sync_windows_proxy_domains(&manager).await {
        eprintln!("unable to restore Windows Proxy domains: {error:#}");
      }
    }
  }
  serve(endpoint, state).await
}

async fn sync_proxy_https_routes(state: &AgentState, manager: &ProxyManager) -> Result<()> {
  let sites = state.sites.lock().await.list()?;
  state
    .services
    .lock()
    .await
    .sync_proxy_https(&manager.connections(), &manager.running_ids(), &sites)
    .await
}

async fn sync_proxy_routing(state: &AgentState, manager: &ProxyManager) -> Result<()> {
  sync_proxy_https_routes(state, manager).await?;
  sync_windows_proxy_domains(manager).await
}

async fn sync_windows_proxy_domains(manager: &ProxyManager) -> Result<()> {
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
    let domains = manager
      .connections()
      .into_iter()
      .map(|connection| connection.domain)
      .collect::<Vec<_>>();
    let status = tokio::process::Command::new(&helper)
      .arg("sync-proxy-hosts")
      .args(domains)
      .status()
      .await
      .with_context(|| format!("unable to start Windows Helper: {}", helper.display()))?;
    if !status.success() {
      bail!("Windows Helper could not synchronize Proxy .test domains");
    }
  }
  #[cfg(not(windows))]
  let _ = manager;
  Ok(())
}

#[cfg(unix)]
fn default_agent_endpoint(arguments: &Arguments, paths: &AppPaths) -> AgentEndpoint {
  AgentEndpoint::UnixSocket(
    arguments
      .socket
      .clone()
      .unwrap_or_else(|| paths.agent_socket()),
  )
}

#[cfg(windows)]
fn default_agent_endpoint(arguments: &Arguments, paths: &AppPaths) -> AgentEndpoint {
  arguments
    .pipe
    .clone()
    .map(AgentEndpoint::NamedPipe)
    .unwrap_or_else(|| paths.agent_endpoint())
}

#[cfg(unix)]
async fn prepare_socket(path: &PathBuf) -> Result<()> {
  if let Some(parent) = path.parent() {
    tokio::fs::create_dir_all(parent).await?;
  }
  if !path.exists() {
    return Ok(());
  }
  if UnixStream::connect(path).await.is_ok() {
    bail!(
      "another fabDev Agent is already listening at {}",
      path.display()
    );
  }
  tokio::fs::remove_file(path)
    .await
    .with_context(|| format!("unable to remove stale socket at {}", path.display()))?;
  Ok(())
}

#[cfg(unix)]
struct AgentSocketGuard(PathBuf);

#[cfg(unix)]
impl Drop for AgentSocketGuard {
  fn drop(&mut self) {
    let _ = std::fs::remove_file(&self.0);
  }
}

async fn maintain_logs(state: &AgentState) {
  //2026.10.04 modify by codex, reason: rotate managed logs even when no Desktop page requests service status.
  let mut timer = tokio::time::interval(std::time::Duration::from_secs(60));
  timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
  loop {
    timer.tick().await;
    if let Err(error) = state.services.lock().await.rotate_logs_if_due() {
      eprintln!("unable to rotate managed logs: {error:#}");
    }
  }
}

#[cfg(unix)]
async fn serve(endpoint: AgentEndpoint, state: Arc<AgentState>) -> Result<()> {
  let AgentEndpoint::UnixSocket(socket_path) = endpoint;
  prepare_socket(&socket_path).await?;
  let listener = UnixListener::bind(&socket_path)
    .with_context(|| format!("unable to bind agent socket at {}", socket_path.display()))?;
  let _socket_guard = AgentSocketGuard(socket_path.clone());
  println!(
    "fabDev Agent {} listening at {}",
    env!("CARGO_PKG_VERSION"),
    socket_path.display()
  );
  let maintenance = maintain_logs(&state);
  tokio::pin!(maintenance);

  loop {
    tokio::select! {
      () = &mut maintenance => {}
      accepted = listener.accept() => {
        let (stream, _) = accepted?;
        let state = Arc::clone(&state);
        tokio::spawn(async move {
          if let Err(error) = handle_connection(stream, state).await {
            eprintln!("agent connection failed: {error:#}");
          }
        });
      }
      () = state.shutdown.notified() => return Ok(()),
    }
  }
}

#[cfg(windows)]
async fn serve(endpoint: AgentEndpoint, state: Arc<AgentState>) -> Result<()> {
  let AgentEndpoint::NamedPipe(pipe_name) = endpoint;
  let mut server = ServerOptions::new()
    .first_pipe_instance(true)
    .create(&pipe_name)
    .with_context(|| format!("unable to create Agent named pipe {pipe_name}"))?;
  println!(
    "fabDev Agent {} listening at {}",
    env!("CARGO_PKG_VERSION"),
    pipe_name
  );
  let maintenance = maintain_logs(&state);
  tokio::pin!(maintenance);

  loop {
    tokio::select! {
      () = &mut maintenance => {}
      connected = server.connect() => {
        connected?;
        let connected_client = server;
        server = ServerOptions::new().create(&pipe_name)?;
        let state = Arc::clone(&state);
        tokio::spawn(async move {
          if let Err(error) = handle_connection(connected_client, state).await {
            eprintln!("agent connection failed: {error:#}");
          }
        });
      }
      () = state.shutdown.notified() => return Ok(()),
    }
  }
}

async fn handle_connection<S>(stream: S, state: Arc<AgentState>) -> Result<()>
where
  S: AsyncRead + AsyncWrite + Unpin,
{
  let (reader, mut writer) = tokio::io::split(stream);
  let mut lines = BufReader::new(reader).lines();
  while let Some(line) = lines.next_line().await? {
    let response = match serde_json::from_str::<AgentRequest>(&line) {
      Ok(request) => handle_request(request, &state).await,
      Err(error) => AgentResponse::Error {
        code: "invalid_request".to_owned(),
        message: error.to_string(),
      },
    };
    writer
      .write_all(serde_json::to_string(&response)?.as_bytes())
      .await?;
    writer.write_all(b"\n").await?;
  }
  Ok(())
}

async fn handle_request(request: AgentRequest, state: &AgentState) -> AgentResponse {
  //2026.10.04 modify by codex, reason: coordinate Runtime changes with Site updates and service recovery across IPC clients.
  let mut lifecycle_operation = match &request {
    AgentRequest::ListSites
    | AgentRequest::GetSiteHome
    | AgentRequest::SaveSiteHome(_)
    | AgentRequest::AddSite(_)
    | AgentRequest::UpdateSite { .. }
    | AgentRequest::RemoveSite { .. }
    | AgentRequest::SetSitePhp { .. }
    | AgentRequest::SetSiteHttps { .. }
    | AgentRequest::StartLanShare { .. }
    | AgentRequest::StopLanShareSite { .. }
    | AgentRequest::StopLanShare
    | AgentRequest::InstallDownloadedRuntime { .. }
    | AgentRequest::InstallPhpRuntime { .. }
    | AgentRequest::SetGlobalPhp { .. }
    | AgentRequest::RemovePhpRuntime { .. }
    | AgentRequest::EnableTerminalPhp
    | AgentRequest::DisableTerminalPhp
    | AgentRequest::GetPhpIni { .. }
    | AgentRequest::SavePhpIni { .. }
    | AgentRequest::SavePhpFpmSettings { .. }
    | AgentRequest::SavePhpFastCgiSettings { .. }
    | AgentRequest::GetDefaultPhpIni
    | AgentRequest::SaveDefaultPhpIni { .. }
    | AgentRequest::GetErpPhpIni { .. }
    | AgentRequest::InstallNodeRuntime { .. }
    | AgentRequest::SetGlobalNode { .. }
    | AgentRequest::RemoveNodeRuntime { .. }
    | AgentRequest::EnableTerminalNode
    | AgentRequest::DisableTerminalNode
    | AgentRequest::StartMariaDb
    | AgentRequest::StopMariaDb
    | AgentRequest::RestoreMariaDbLastState
    | AgentRequest::SaveMariaDbSettings(_)
    | AgentRequest::SaveMariaDbConfig { .. }
    | AgentRequest::SetMariaDbRootPassword { .. }
    | AgentRequest::InstallMariaDbRuntime { .. }
    | AgentRequest::RemoveMariaDbRuntime
    | AgentRequest::AddProxyConnection(_)
    | AgentRequest::UpdateProxyConnection { .. }
    | AgentRequest::RemoveProxyConnection { .. }
    | AgentRequest::StartProxyConnection { .. }
    | AgentRequest::StopProxyConnection { .. }
    | AgentRequest::StartAllProxyConnections
    | AgentRequest::StopAllProxyConnections
    | AgentRequest::StartAll
    | AgentRequest::StopAll
    | AgentRequest::Shutdown => Some(state.lifecycle_operations.lock().await),
    _ => None,
  };
  if lifecycle_operation
    .as_ref()
    .is_some_and(|operation| operation.shutting_down)
  {
    return if matches!(request, AgentRequest::Shutdown) {
      AgentResponse::Stopped
    } else {
      AgentResponse::Error {
        code: "agent_shutting_down".to_owned(),
        message: "fabDev Agent is shutting down".to_owned(),
      }
    };
  }
  match request {
    AgentRequest::Ping => AgentResponse::Pong {
      protocol_version: PROTOCOL_VERSION,
    },
    AgentRequest::GetStatus => {
      let sites = match state.sites.lock().await.list() {
        Ok(sites) => sites,
        Err(error) => {
          eprintln!("unable to list Sites for PHP-FPM status: {error}");
          Vec::new()
        }
      };
      let mut services = state.services.lock().await;
      if let Err(error) = services.rotate_logs_if_due() {
        eprintln!("unable to rotate managed logs: {error:#}");
      }
      let mut status = services.status();
      if status.php_fpm == ServiceState::Running && services.supports_php_fpm_pool_statuses() {
        status.php_fpm_pools = services.php_fpm_pool_statuses(&sites).await;
      }
      AgentResponse::Status(status)
    }
    AgentRequest::ListSites => match sync_home_sites(state).await {
      Ok(sites) => AgentResponse::Sites(sites),
      Err(error) => internal_error(error),
    },
    AgentRequest::DiagnoseSite { site_id } => {
      let site = match state.sites.lock().await.list() {
        Ok(sites) => sites.into_iter().find(|site| site.id == site_id),
        Err(error) => return internal_error(error),
      };
      let Some(site) = site else {
        return AgentResponse::Error {
          code: "site_not_found".to_owned(),
          message: "Site not found".to_owned(),
        };
      };
      let report = state.services.lock().await.diagnose_site(&site).await;
      AgentResponse::SiteDiagnostic(report)
    }
    AgentRequest::GetSiteHome => match load_site_home_settings(state).await {
      Ok(settings) => AgentResponse::SiteHomeSettings(settings),
      Err(error) => AgentResponse::Error {
        code: "site_home_read_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::SaveSiteHome(settings) => match save_site_home(state, &settings.path).await {
      Ok(settings) => AgentResponse::SiteHomeSettings(settings),
      Err(error) => AgentResponse::Error {
        code: "site_home_save_failed".to_owned(),
        message: format!("{error:#}"),
      },
    },
    AgentRequest::AddSite(input) => {
      let site = match create_site(input) {
        Ok(site) => site,
        Err(error) => {
          return AgentResponse::Error {
            code: "invalid_site".to_owned(),
            message: error.to_string(),
          };
        }
      };
      if let Err(error) = state.sites.lock().await.insert(&site) {
        return internal_error(error);
      }
      let sites_result = state.sites.lock().await.list();
      let sites_after_add = match sites_result {
        Ok(sites) => sites,
        Err(error) => {
          let _ = state.sites.lock().await.remove(&site.id);
          return internal_error(error);
        }
      };
      let result = {
        let mut services = state.services.lock().await;
        match services.sync_site_domains(&sites_after_add).await {
          Ok(()) => services.add_site_config(&site).await,
          Err(error) => Err(error),
        }
      };
      if let Err(error) = result {
        let rollback = state.sites.lock().await.remove(&site.id);
        if rollback.as_ref().is_ok_and(|site| site.is_some()) {
          let remaining_sites = state.sites.lock().await.list().unwrap_or_default();
          let _ = state
            .services
            .lock()
            .await
            .sync_site_domains(&remaining_sites)
            .await;
        }
        let message = match rollback {
          Ok(Some(_)) => error.to_string(),
          Ok(None) => format!("{error}; Site registry rollback found no matching entry"),
          Err(rollback_error) => {
            format!("{error}; unable to rollback Site registry entry: {rollback_error}")
          }
        };
        return AgentResponse::Error {
          code: "internal_error".to_owned(),
          message,
        };
      }
      AgentResponse::SiteAdded(site)
    }
    AgentRequest::UpdateSite { site_id, input } => {
      match state.sites.lock().await.is_home_site(&site_id) {
        Ok(true) => {
          return AgentResponse::Error {
            code: "home_site_managed".to_owned(),
            message: "Site Home projects are managed by their folder names".to_owned(),
          };
        }
        Ok(false) => {}
        Err(error) => return internal_error(error),
      }
      let previous = match state
        .sites
        .lock()
        .await
        .list()
        .map(|sites| sites.into_iter().find(|site| site.id == site_id))
      {
        Ok(Some(site)) => site,
        Ok(None) => {
          return AgentResponse::Error {
            code: "site_not_found".to_owned(),
            message: "Site not found".to_owned(),
          };
        }
        Err(error) => return internal_error(error),
      };
      let updated = match edit_site(&previous, input) {
        Ok(site) => site,
        Err(error) => {
          return AgentResponse::Error {
            code: "invalid_site".to_owned(),
            message: error.to_string(),
          };
        }
      };
      if previous == updated {
        return AgentResponse::SiteUpdated(updated);
      }
      if let Err(error) = state.sites.lock().await.update_site(&updated) {
        return AgentResponse::Error {
          code: "site_update_failed".to_owned(),
          message: error.to_string(),
        };
      }
      let sites_result = state.sites.lock().await.list();
      let sites_after_update = match sites_result {
        Ok(sites) => sites,
        Err(error) => {
          let _ = state.sites.lock().await.update_site(&previous);
          return internal_error(error);
        }
      };
      let config_result = {
        let mut services = state.services.lock().await;
        match services.sync_site_domains(&sites_after_update).await {
          Ok(()) => services.update_site_config(&previous, &updated).await,
          Err(error) => Err(error),
        }
      };
      if let Err(error) = config_result {
        let rollback = state.sites.lock().await.update_site(&previous);
        if rollback.as_ref().is_ok_and(|change| change.is_some()) {
          let restored_sites = state.sites.lock().await.list().unwrap_or_default();
          let _ = state
            .services
            .lock()
            .await
            .sync_site_domains(&restored_sites)
            .await;
        }
        let message = match rollback {
          Ok(Some(_)) => error.to_string(),
          Ok(None) => format!("{error}; Site registry rollback found no matching entry"),
          Err(rollback_error) => {
            format!("{error}; unable to rollback Site registry entry: {rollback_error}")
          }
        };
        return AgentResponse::Error {
          code: "site_update_failed".to_owned(),
          message,
        };
      }
      if let Err(error) = state.lan_share.lock().await.update_site(&updated).await {
        let rollback = state.sites.lock().await.update_site(&previous);
        if rollback.as_ref().is_ok_and(|change| change.is_some()) {
          let restored_sites = state.sites.lock().await.list().unwrap_or_default();
          let mut services = state.services.lock().await;
          let _ = services.sync_site_domains(&restored_sites).await;
          let _ = services.update_site_config(&updated, &previous).await;
        }
        let message = match rollback {
          Ok(Some(_)) => error.to_string(),
          Ok(None) => format!("{error}; Site registry rollback found no matching entry"),
          Err(rollback_error) => {
            format!("{error}; unable to rollback Site registry entry: {rollback_error}")
          }
        };
        return AgentResponse::Error {
          code: "site_update_failed".to_owned(),
          message,
        };
      }
      AgentResponse::SiteUpdated(updated)
    }
    AgentRequest::RemoveSite { site_id } => {
      match state.sites.lock().await.is_home_site(&site_id) {
        Ok(true) => {
          return AgentResponse::Error {
            code: "home_site_managed".to_owned(),
            message: "remove the project folder from the Site Home directory instead".to_owned(),
          };
        }
        Ok(false) => {}
        Err(error) => return internal_error(error),
      }
      let is_shared = state.lan_share.lock().await.contains(site_id);
      if is_shared {
        if let Err(error) = state.lan_share.lock().await.stop_site(site_id).await {
          return AgentResponse::Error {
            code: "lan_share_stop_failed".to_owned(),
            message: error.to_string(),
          };
        }
      }
      let site = match state.sites.lock().await.remove(&site_id) {
        Ok(Some(site)) => site,
        Ok(None) => {
          return AgentResponse::Error {
            code: "site_not_found".to_owned(),
            message: "Site not found".to_owned(),
          };
        }
        Err(error) => return internal_error(error),
      };
      let sites_result = state.sites.lock().await.list();
      let remaining_sites = match sites_result {
        Ok(sites) => sites,
        Err(error) => {
          let _ = state.sites.lock().await.insert(&site);
          return internal_error(error);
        }
      };
      if let Err(error) = state
        .services
        .lock()
        .await
        .sync_site_domains(&remaining_sites)
        .await
      {
        let _ = state.sites.lock().await.insert(&site);
        return internal_error(error);
      }
      let removal_result = state
        .services
        .lock()
        .await
        .remove_site_config(&site, &remaining_sites)
        .await;
      if let Err(error) = removal_result {
        let rollback = state.sites.lock().await.insert(&site);
        if rollback.is_ok() {
          let restored_sites = state.sites.lock().await.list().unwrap_or_default();
          let _ = state
            .services
            .lock()
            .await
            .sync_site_domains(&restored_sites)
            .await;
        }
        let message = match rollback {
          Ok(()) => error.to_string(),
          Err(rollback_error) => {
            format!("{error}; unable to restore Site registry entry: {rollback_error}")
          }
        };
        return AgentResponse::Error {
          code: "internal_error".to_owned(),
          message,
        };
      }
      AgentResponse::SiteRemoved(site)
    }
    AgentRequest::SetSitePhp {
      site_id,
      php_version,
    } => {
      let (previous, updated) = match state
        .sites
        .lock()
        .await
        .update_php_version(&site_id, php_version.as_ref())
      {
        Ok(Some(change)) => change,
        Ok(None) => {
          return AgentResponse::Error {
            code: "site_not_found".to_owned(),
            message: "Site not found".to_owned(),
          };
        }
        Err(error) => return internal_error(error),
      };
      let sites_result = state.sites.lock().await.list();
      let sites_after_update = match sites_result {
        Ok(sites) => sites,
        Err(error) => {
          let _ = state
            .sites
            .lock()
            .await
            .update_php_version(&site_id, previous.php_version.as_ref());
          return internal_error(error);
        }
      };
      if let Err(error) = state
        .services
        .lock()
        .await
        .update_site_php_config(&previous, &updated, &sites_after_update)
        .await
      {
        let rollback = state
          .sites
          .lock()
          .await
          .update_php_version(&site_id, previous.php_version.as_ref());
        let message = match rollback {
          Ok(Some(_)) => error.to_string(),
          Ok(None) => format!("{error}; Site registry rollback found no matching entry"),
          Err(rollback_error) => {
            format!("{error}; unable to rollback Site PHP version: {rollback_error}")
          }
        };
        return AgentResponse::Error {
          code: "site_php_switch_failed".to_owned(),
          message,
        };
      }
      AgentResponse::SitePhpChanged(updated)
    }
    AgentRequest::EnsureLocalCa => match ensure_local_ca(&state.paths) {
      Ok(info) => AgentResponse::LocalCaReady(info),
      Err(error) => AgentResponse::Error {
        code: "local_ca_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::SetSiteHttps { site_id, secured } => {
      if secured {
        if let Err(error) = ensure_local_ca(&state.paths) {
          return AgentResponse::Error {
            code: "local_ca_failed".to_owned(),
            message: error.to_string(),
          };
        }
      }
      let (previous, updated) = match state.sites.lock().await.update_https(&site_id, secured) {
        Ok(Some(change)) => change,
        Ok(None) => {
          return AgentResponse::Error {
            code: "site_not_found".to_owned(),
            message: "Site not found".to_owned(),
          };
        }
        Err(error) => return internal_error(error),
      };
      if let Err(error) = state
        .services
        .lock()
        .await
        .update_site_https_config(&previous, &updated)
        .await
      {
        let rollback = state
          .sites
          .lock()
          .await
          .update_https(&site_id, previous.secured);
        let message = match rollback {
          Ok(Some(_)) => error.to_string(),
          Ok(None) => format!("{error}; Site registry rollback found no matching entry"),
          Err(rollback_error) => {
            format!("{error}; unable to rollback Site HTTPS setting: {rollback_error}")
          }
        };
        return AgentResponse::Error {
          code: "site_https_change_failed".to_owned(),
          message,
        };
      }
      AgentResponse::SiteHttpsChanged(updated)
    }
    AgentRequest::GetLanShare => AgentResponse::LanShare(state.lan_share.lock().await.info()),
    //2026.10.19 by codex, reject retired sharing requests while preserving legacy status and cleanup commands.
    AgentRequest::StartLanShare { .. } => AgentResponse::Error {
      code: "lan_share_removed".to_owned(),
      message: "LAN Site Share is no longer available".to_owned(),
    },
    AgentRequest::StopLanShareSite { site_id } => {
      match state.lan_share.lock().await.stop_site(site_id).await {
        Ok(info) => AgentResponse::LanShare(info),
        Err(error) => AgentResponse::Error {
          code: "lan_share_stop_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::StopLanShare => match state.lan_share.lock().await.stop().await {
      Ok(()) => AgentResponse::LanShare(None),
      Err(error) => AgentResponse::Error {
        code: "lan_share_stop_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::CheckRuntimeUpdates => match check_runtime_updates(state).await {
      Ok(check) => AgentResponse::RuntimeUpdates(check),
      Err(error) => AgentResponse::Error {
        code: "runtime_update_check_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::StartRuntimeDownload { name, version } => {
      let artifact = match cached_runtime_update_artifact(state, &name, &version).await {
        Ok(artifact) => artifact,
        Err(error) => {
          return AgentResponse::Error {
            code: "runtime_download_invalid".to_owned(),
            message: error.to_string(),
          };
        }
      };
      match state
        .runtime_updates
        .start(state.paths.cache.clone(), artifact)
        .await
      {
        Ok(operation) => AgentResponse::RuntimeUpdateOperation(operation),
        Err(error) => AgentResponse::Error {
          code: "runtime_download_start_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetRuntimeUpdateOperation { operation_id } => {
      match state.runtime_updates.get(operation_id).await {
        Ok(operation) => AgentResponse::RuntimeUpdateOperation(operation),
        Err(error) => AgentResponse::Error {
          code: "runtime_update_operation_not_found".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::CancelRuntimeDownload { operation_id } => {
      match state.runtime_updates.cancel(operation_id).await {
        Ok(operation) => AgentResponse::RuntimeUpdateOperation(operation),
        Err(error) => AgentResponse::Error {
          code: "runtime_download_cancel_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::InstallDownloadedRuntime { operation_id } => {
      match install_downloaded_runtime(state, operation_id).await {
        Ok(operation) => AgentResponse::RuntimeUpdateOperation(operation),
        Err(error) => AgentResponse::Error {
          code: "runtime_install_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::ListPhpRuntimes => match php_runtime_state(state).await {
      Ok(runtime_state) => AgentResponse::PhpRuntimes(runtime_state),
      Err(error) => internal_error(error),
    },
    AgentRequest::InstallPhpRuntime {
      artifact_path,
      release_path,
    } => {
      let runtime_root = state.paths.runtimes.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<PhpVersion> {
        let release: RuntimeRelease =
          serde_json::from_reader(std::fs::File::open(&release_path).with_context(|| {
            format!(
              "unable to open Runtime release descriptor: {}",
              release_path.display()
            )
          })?)
          .context("invalid Runtime release descriptor")?;
        validate_php_release(&release, &artifact_path)?;
        let activate = active_version(&runtime_root, "php")?.is_none();
        install_tar_gz_with_activation(
          artifact_path,
          &release.sha256,
          &release.name,
          &release.version,
          runtime_root,
          activate,
        )?;
        php_series(&release.version)?
          .parse::<PhpVersion>()
          .context("invalid installed PHP Runtime series")
      })
      .await;
      match result {
        Ok(Ok(php_version)) => {
          if let Err(error) = state
            .services
            .lock()
            .await
            .initialize_empty_php_ini(&php_version)
          {
            return AgentResponse::Error {
              code: "php_ini_initialize_failed".to_owned(),
              message: error.to_string(),
            };
          }
          match php_runtime_state(state).await {
            Ok(runtime_state) => AgentResponse::PhpRuntimeInstalled(runtime_state),
            Err(error) => internal_error(error),
          }
        }
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_install_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::SetGlobalPhp { version } => {
      let runtime_root = state.paths.runtimes.clone();
      let result =
        tokio::task::spawn_blocking(move || set_active_version(runtime_root, "php", &version))
          .await;
      match result {
        Ok(Ok(())) => match php_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::GlobalPhpChanged(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_switch_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::GetTerminalPhp => terminal_php_response(&state.paths, TerminalPhpAction::Get),
    AgentRequest::EnableTerminalPhp => {
      terminal_php_response(&state.paths, TerminalPhpAction::Enable)
    }
    AgentRequest::DisableTerminalPhp => {
      terminal_php_response(&state.paths, TerminalPhpAction::Disable)
    }
    AgentRequest::RemovePhpRuntime { version } => {
      if let Err(error) = php_series(&version) {
        return AgentResponse::Error {
          code: "invalid_runtime_version".to_owned(),
          message: error.to_string(),
        };
      }
      let runtime_root = state.paths.runtimes.clone();
      let usage = match php_runtime_usage(state).await {
        Ok(usage) => usage,
        Err(error) => return internal_error(error),
      };
      if let Some(used_by) = usage.get(&runtime_root.join("php").join(&version)) {
        return AgentResponse::Error {
          code: "runtime_in_use".to_owned(),
          message: if used_by.is_empty() {
            format!("PHP {version} is still running")
          } else {
            format!("PHP {version} is used by Sites: {}", used_by.join(", "))
          },
        };
      }
      let result = tokio::task::spawn_blocking(move || -> Result<()> {
        mark_runtime_removed(&runtime_root, "php", &version)?;
        if let Err(error) = remove_installed_version(&runtime_root, "php", &version) {
          let _ = fabdev_runtime::clear_runtime_removal_marker(&runtime_root, "php", &version);
          return Err(error.into());
        }
        Ok(())
      })
      .await;
      match result {
        Ok(Ok(())) => match php_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::PhpRuntimeRemoved(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_remove_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::GetPhpIni { php_version } => {
      match state.services.lock().await.read_php_ini(&php_version) {
        Ok(contents) => AgentResponse::PhpIni {
          php_version,
          contents,
        },
        Err(error) => AgentResponse::Error {
          code: "php_ini_read_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::SavePhpIni {
      php_version,
      contents,
    } => {
      match state
        .services
        .lock()
        .await
        .save_php_ini(&php_version, &contents)
        .await
      {
        Ok(()) => AgentResponse::PhpIniSaved { php_version },
        Err(error) => AgentResponse::Error {
          code: "php_ini_save_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetPhpFpmSettings { php_version } => {
      match state
        .services
        .lock()
        .await
        .read_php_fpm_settings(&php_version)
      {
        Ok(request_terminate_timeout_seconds) => AgentResponse::PhpFpmSettings {
          php_version,
          request_terminate_timeout_seconds,
        },
        Err(error) => AgentResponse::Error {
          code: "php_fpm_settings_read_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::SavePhpFpmSettings {
      php_version,
      request_terminate_timeout_seconds,
    } => {
      match state
        .services
        .lock()
        .await
        .save_php_fpm_settings(&php_version, request_terminate_timeout_seconds)
        .await
      {
        Ok(()) => AgentResponse::PhpFpmSettingsSaved {
          php_version,
          request_terminate_timeout_seconds,
        },
        Err(error) => AgentResponse::Error {
          code: "php_fpm_settings_save_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetPhpFastCgiSettings { php_version } => {
      match state
        .services
        .lock()
        .await
        .read_php_fastcgi_settings(&php_version)
      {
        Ok(workers) => AgentResponse::PhpFastCgiSettings {
          php_version,
          workers,
        },
        Err(error) => AgentResponse::Error {
          code: "php_fastcgi_settings_read_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::SavePhpFastCgiSettings {
      php_version,
      workers,
    } => {
      match state
        .services
        .lock()
        .await
        .save_php_fastcgi_settings(&php_version, workers)
        .await
      {
        Ok(()) => AgentResponse::PhpFastCgiSettingsSaved {
          php_version,
          workers,
        },
        Err(error) => AgentResponse::Error {
          code: "php_fastcgi_settings_save_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetDefaultPhpIni => match state.services.lock().await.read_default_php_ini() {
      Ok(contents) => AgentResponse::DefaultPhpIni { contents },
      Err(error) => AgentResponse::Error {
        code: "php_ini_read_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::SaveDefaultPhpIni { contents } => {
      match state.services.lock().await.save_default_php_ini(&contents) {
        Ok(()) => AgentResponse::DefaultPhpIniSaved,
        Err(error) => AgentResponse::Error {
          code: "php_ini_save_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetErpPhpIni { php_version } => {
      match state
        .services
        .lock()
        .await
        .read_erp_php_ini(php_version.as_ref())
      {
        Ok(contents) => AgentResponse::ErpPhpIni {
          php_version,
          contents,
        },
        Err(error) => AgentResponse::Error {
          code: "php_ini_read_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetNodeRuntime => match node_runtime_state(state).await {
      Ok(runtime_state) => AgentResponse::NodeRuntime(runtime_state),
      Err(error) => internal_error(error),
    },
    AgentRequest::InstallNodeRuntime {
      artifact_path,
      release_path,
    } => {
      let runtime_root = state.paths.runtimes.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<()> {
        let release: RuntimeRelease =
          serde_json::from_reader(std::fs::File::open(&release_path).with_context(|| {
            format!(
              "unable to open Runtime release descriptor: {}",
              release_path.display()
            )
          })?)
          .context("invalid Runtime release descriptor")?;
        validate_node_release(&release, &artifact_path)?;
        install_tar_gz_with_activation(
          artifact_path,
          &release.sha256,
          &release.name,
          &release.version,
          runtime_root,
          false,
        )?;
        Ok(())
      })
      .await;
      match result {
        Ok(Ok(())) => match node_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::NodeRuntimeInstalled(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_install_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::SetGlobalNode { version } => {
      let runtime_root = state.paths.runtimes.clone();
      let data_root = state.paths.root.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<()> {
        if !node_runtime_binary(&runtime_root, &version).is_file() {
          bail!("Node.js Runtime {version} is not installed");
        }
        let active_before = active_version(&runtime_root, "node")?;
        set_active_version(&runtime_root, "node", &version)?;
        if let Err(error) = enable_terminal_node(&data_root) {
          restore_active_runtime(&runtime_root, "node", active_before.as_deref())?;
          return Err(error.into());
        }
        Ok(())
      })
      .await;
      match result {
        Ok(Ok(())) => match node_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::GlobalNodeChanged(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "global_node_change_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::EnableTerminalNode => {
      let runtime_root = state.paths.runtimes.clone();
      let data_root = state.paths.root.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<()> {
        let version = active_version(&runtime_root, "node")?
          .context("select a global Node.js version before enabling terminal integration")?;
        if !node_runtime_binary(&runtime_root, &version).is_file() {
          bail!("global Node.js Runtime {version} is missing node");
        }
        enable_terminal_node(data_root)?;
        Ok(())
      })
      .await;
      match result {
        Ok(Ok(())) => match node_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::TerminalNode(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "terminal_node_integration_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::DisableTerminalNode => {
      let data_root = state.paths.root.clone();
      let result = tokio::task::spawn_blocking(move || disable_terminal_node(data_root)).await;
      match result {
        Ok(Ok(_)) => match node_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::TerminalNode(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "terminal_node_integration_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::RemoveNodeRuntime { version } => {
      let runtime_root = state.paths.runtimes.clone();
      let data_root = state.paths.root.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<()> {
        if !node_runtime_binary(&runtime_root, &version).is_file() {
          bail!("installed Node.js Runtime is missing node: {version}");
        }
        let was_active = active_version(&runtime_root, "node")?.as_deref() == Some(&version);
        if was_active {
          deactivate_runtime(&runtime_root, "node")?;
          if let Err(error) = disable_terminal_node(&data_root) {
            set_active_version(&runtime_root, "node", &version)?;
            return Err(error.into());
          }
        }
        if let Err(error) = remove_installed_version(&runtime_root, "node", &version) {
          if was_active {
            set_active_version(&runtime_root, "node", &version).with_context(|| {
              format!("unable to restore Node.js Runtime {version} after removal failed")
            })?;
            enable_terminal_node(&data_root)?;
          }
          return Err(error.into());
        }
        Ok(())
      })
      .await;
      match result {
        Ok(Ok(())) => match node_runtime_state(state).await {
          Ok(runtime_state) => AgentResponse::NodeRuntimeRemoved(runtime_state),
          Err(error) => internal_error(error),
        },
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_remove_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::GetProxyManager => {
      AgentResponse::ProxyManager(state.proxy_manager.lock().await.state().await)
    }
    AgentRequest::AddProxyConnection(input) => {
      let mut manager = state.proxy_manager.lock().await;
      match manager.add(input) {
        Ok(connection_id) => {
          if let Err(error) = sync_proxy_https_routes(state, &manager).await {
            let _ = manager.remove(&connection_id).await;
            let _ = sync_proxy_https_routes(state, &manager).await;
            return AgentResponse::Error {
              code: "proxy_routing_failed".to_owned(),
              message: error.to_string(),
            };
          }
          let persistence_result = state
            .sites
            .lock()
            .await
            .save_proxy_connections(&manager.connections());
          if let Err(error) = persistence_result {
            let _ = manager.remove(&connection_id).await;
            let _ = sync_proxy_https_routes(state, &manager).await;
            return AgentResponse::Error {
              code: "proxy_save_failed".to_owned(),
              message: error.to_string(),
            };
          }
          AgentResponse::ProxyManager(manager.state().await)
        }
        Err(error) => AgentResponse::Error {
          code: "proxy_add_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::UpdateProxyConnection {
      connection_id,
      input,
    } => {
      let mut manager = state.proxy_manager.lock().await;
      match manager.update(&connection_id, input).await {
        Ok((previous, was_running)) => {
          if let Err(error) = sync_proxy_routing(state, &manager).await {
            let rollback = manager.restore_update(previous, was_running).await;
            let _ = sync_proxy_routing(state, &manager).await;
            let message = match rollback {
              Ok(()) => error.to_string(),
              Err(rollback_error) => {
                format!("{error}; unable to rollback Proxy connection: {rollback_error}")
              }
            };
            return AgentResponse::Error {
              code: "proxy_routing_failed".to_owned(),
              message,
            };
          }
          let persistence_result = {
            let repository = state.sites.lock().await;
            repository.save_proxy_state(&manager.connections(), &manager.running_ids())
          };
          if let Err(error) = persistence_result {
            let _ = manager.restore_update(previous, was_running).await;
            let _ = sync_proxy_routing(state, &manager).await;
            let repository = state.sites.lock().await;
            let _ = repository.save_proxy_state(&manager.connections(), &manager.running_ids());
            return AgentResponse::Error {
              code: "proxy_save_failed".to_owned(),
              message: error.to_string(),
            };
          }
          AgentResponse::ProxyManager(manager.state().await)
        }
        Err(error) => AgentResponse::Error {
          code: "proxy_update_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::RemoveProxyConnection { connection_id } => {
      let mut manager = state.proxy_manager.lock().await;
      let was_running = manager.running_ids().contains(&connection_id);
      match manager.remove(&connection_id).await {
        Ok(settings) => {
          if let Err(error) = sync_proxy_routing(state, &manager).await {
            let rollback = manager.restore(settings);
            if rollback.is_ok() && was_running {
              let _ = manager.start(&connection_id).await;
            }
            let _ = sync_proxy_routing(state, &manager).await;
            let message = match rollback {
              Ok(()) => error.to_string(),
              Err(rollback_error) => {
                format!("{error}; unable to rollback Proxy connection: {rollback_error}")
              }
            };
            return AgentResponse::Error {
              code: "proxy_routing_failed".to_owned(),
              message,
            };
          }
          let persistence_result = {
            let repository = state.sites.lock().await;
            repository.save_proxy_state(&manager.connections(), &manager.running_ids())
          };
          if let Err(error) = persistence_result {
            let _ = manager.restore(settings);
            if was_running {
              let _ = manager.start(&connection_id).await;
            }
            let _ = sync_proxy_routing(state, &manager).await;
            let repository = state.sites.lock().await;
            let _ = repository.save_proxy_state(&manager.connections(), &manager.running_ids());
            return AgentResponse::Error {
              code: "proxy_save_failed".to_owned(),
              message: error.to_string(),
            };
          }
          AgentResponse::ProxyManager(manager.state().await)
        }
        Err(error) => AgentResponse::Error {
          code: "proxy_remove_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::StartProxyConnection { connection_id } => {
      let mut manager = state.proxy_manager.lock().await;
      let was_running = manager.running_ids().contains(&connection_id);
      match manager.start(&connection_id).await {
        Ok(()) => {
          if manager.running_ids().contains(&connection_id) {
            if let Err(error) = sync_proxy_routing(state, &manager).await {
              if !was_running {
                let _ = manager.stop(&connection_id).await;
              }
              let _ = sync_proxy_routing(state, &manager).await;
              return AgentResponse::Error {
                code: "proxy_routing_failed".to_owned(),
                message: error.to_string(),
              };
            }
          }
          if let Err(error) = state
            .sites
            .lock()
            .await
            .save_proxy_running_ids(&manager.running_ids())
          {
            return AgentResponse::Error {
              code: "proxy_state_save_failed".to_owned(),
              message: error.to_string(),
            };
          }
          AgentResponse::ProxyManager(manager.state().await)
        }
        Err(error) => AgentResponse::Error {
          code: "proxy_start_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::StopProxyConnection { connection_id } => {
      let mut manager = state.proxy_manager.lock().await;
      let was_running = manager.running_ids().contains(&connection_id);
      match manager.stop(&connection_id).await {
        Ok(()) => {
          if let Err(error) = sync_proxy_https_routes(state, &manager).await {
            if was_running {
              let _ = manager.start(&connection_id).await;
            }
            let _ = sync_proxy_https_routes(state, &manager).await;
            return AgentResponse::Error {
              code: "proxy_routing_failed".to_owned(),
              message: error.to_string(),
            };
          }
          if let Err(error) = state
            .sites
            .lock()
            .await
            .save_proxy_running_ids(&manager.running_ids())
          {
            return AgentResponse::Error {
              code: "proxy_state_save_failed".to_owned(),
              message: error.to_string(),
            };
          }
          AgentResponse::ProxyManager(manager.state().await)
        }
        Err(error) => AgentResponse::Error {
          code: "proxy_stop_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::StartAllProxyConnections => {
      let mut manager = state.proxy_manager.lock().await;
      let proxy_state = manager.start_all().await;
      if !manager.running_ids().is_empty() {
        if let Err(error) = sync_proxy_routing(state, &manager).await {
          manager.stop_all().await;
          let _ = sync_proxy_routing(state, &manager).await;
          let _ = state.sites.lock().await.save_proxy_running_ids(&[]);
          return AgentResponse::Error {
            code: "proxy_routing_failed".to_owned(),
            message: error.to_string(),
          };
        }
      }
      if let Err(error) = state
        .sites
        .lock()
        .await
        .save_proxy_running_ids(&manager.running_ids())
      {
        return AgentResponse::Error {
          code: "proxy_state_save_failed".to_owned(),
          message: error.to_string(),
        };
      }
      AgentResponse::ProxyManager(proxy_state)
    }
    AgentRequest::StopAllProxyConnections => {
      let mut manager = state.proxy_manager.lock().await;
      let running_ids = manager.running_ids();
      let proxy_state = manager.stop_all().await;
      if let Err(error) = sync_proxy_https_routes(state, &manager).await {
        for id in running_ids {
          let _ = manager.start(&id).await;
        }
        let _ = sync_proxy_https_routes(state, &manager).await;
        return AgentResponse::Error {
          code: "proxy_routing_failed".to_owned(),
          message: error.to_string(),
        };
      }
      if let Err(error) = state.sites.lock().await.save_proxy_running_ids(&[]) {
        return AgentResponse::Error {
          code: "proxy_state_save_failed".to_owned(),
          message: error.to_string(),
        };
      }
      AgentResponse::ProxyManager(proxy_state)
    }
    AgentRequest::Shutdown => match stop_for_shutdown(state).await {
      Ok(()) => {
        //2026.10.04 modify by codex, reason: queued lifecycle operations must not restart work after shutdown has stopped services.
        if let Some(operation) = lifecycle_operation.as_mut() {
          operation.shutting_down = true;
        }
        state.runtime_updates.shutdown().await;
        let shutdown = Arc::clone(&state.shutdown);
        tokio::spawn(async move {
          tokio::time::sleep(std::time::Duration::from_millis(50)).await;
          shutdown.notify_one();
        });
        AgentResponse::Stopped
      }
      Err(error) => internal_error(error),
    },
    AgentRequest::StartAll => {
      let sites = match sync_home_sites(state).await {
        Ok(sites) => sites,
        Err(error) => return internal_error(error),
      };
      let sites = sites
        .into_iter()
        .filter(|site| site.enabled)
        .collect::<Vec<_>>();
      if sites.is_empty() {
        return AgentResponse::Error {
          code: "site_required".to_owned(),
          message: "add an enabled Site before starting services".to_owned(),
        };
      }
      let requires_php = sites.iter().any(|site| site.php_version.is_some());
      let mut services = state.services.lock().await;
      let status = services.status();
      if web_services_ready(&status, requires_php) {
        return AgentResponse::Started;
      }
      if web_services_need_cleanup(&status) {
        if let Err(error) = services.stop_all().await {
          return internal_error(error);
        }
      }
      match services.start_all(&sites).await {
        Ok(()) => AgentResponse::Started,
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::StopAll => match stop_all(state).await {
      Ok(()) => AgentResponse::Stopped,
      Err(error) => internal_error(error),
    },
    AgentRequest::StartMariaDb => match state
      .services
      .lock()
      .await
      .start_mariadb_and_remember()
      .await
    {
      Ok(()) => AgentResponse::MariaDbStarted,
      Err(error) => AgentResponse::Error {
        code: "mariadb_start_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::StopMariaDb => match state
      .services
      .lock()
      .await
      .stop_mariadb_and_remember()
      .await
    {
      Ok(()) => AgentResponse::MariaDbStopped,
      Err(error) => AgentResponse::Error {
        code: "mariadb_stop_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::RestoreMariaDbLastState => {
      match state
        .services
        .lock()
        .await
        .restore_mariadb_last_state()
        .await
      {
        Ok(()) => AgentResponse::MariaDbStateRestored,
        Err(error) => AgentResponse::Error {
          code: "mariadb_restore_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetMariaDbSettings => match state.services.lock().await.mariadb_settings() {
      Ok(settings) => AgentResponse::MariaDbSettings(settings),
      Err(error) => AgentResponse::Error {
        code: "mariadb_settings_read_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::SaveMariaDbSettings(settings) => {
      match state
        .services
        .lock()
        .await
        .save_mariadb_settings_and_apply(settings)
        .await
      {
        Ok(settings) => AgentResponse::MariaDbSettings(settings),
        Err(error) => AgentResponse::Error {
          code: "mariadb_settings_save_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::GetMariaDbConfig => match state.services.lock().await.read_mariadb_config() {
      Ok((filename, contents)) => AgentResponse::MariaDbConfig { filename, contents },
      Err(error) => AgentResponse::Error {
        code: "mariadb_config_read_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::SaveMariaDbConfig { contents } => {
      match state.services.lock().await.save_mariadb_config(&contents) {
        Ok((filename, contents)) => AgentResponse::MariaDbConfigSaved { filename, contents },
        Err(error) => AgentResponse::Error {
          code: "mariadb_config_save_failed".to_owned(),
          message: error.to_string(),
        },
      }
    }
    AgentRequest::SetMariaDbRootPassword {
      current_password,
      new_password,
    } => match state
      .services
      .lock()
      .await
      .set_mariadb_root_password(&current_password, &new_password)
      .await
    {
      Ok(()) => AgentResponse::MariaDbRootPasswordChanged,
      Err(error) => AgentResponse::Error {
        code: "mariadb_root_password_change_failed".to_owned(),
        message: error.to_string(),
      },
    },
    AgentRequest::InstallMariaDbRuntime {
      artifact_path,
      release_path,
    } => {
      if matches!(
        state.services.lock().await.status().mariadb,
        fabdev_core::ServiceState::Running
      ) {
        return AgentResponse::Error {
          code: "runtime_in_use".to_owned(),
          message: "stop MariaDB before installing its Runtime".to_owned(),
        };
      }
      let runtime_root = state.paths.runtimes.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<String> {
        let release: RuntimeRelease =
          serde_json::from_reader(std::fs::File::open(&release_path).with_context(|| {
            format!(
              "unable to open Runtime release descriptor: {}",
              release_path.display()
            )
          })?)
          .context("invalid Runtime release descriptor")?;
        validate_mariadb_release(&release, &artifact_path)?;
        install_tar_gz_with_activation(
          artifact_path,
          &release.sha256,
          &release.name,
          &release.version,
          runtime_root,
          true,
        )?;
        Ok(release.version)
      })
      .await;
      match result {
        Ok(Ok(version)) => {
          let runtime = state.paths.runtimes.join("mariadb").join(&version);
          let mut services = state.services.lock().await;
          services.set_mariadb_runtime(runtime);
          match services.refresh_php_mariadb_connection().await {
            Ok(()) => AgentResponse::MariaDbRuntimeInstalled { version },
            Err(error) => AgentResponse::Error {
              code: "mariadb_connection_apply_failed".to_owned(),
              message: error.to_string(),
            },
          }
        }
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_install_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
    AgentRequest::RemoveMariaDbRuntime => {
      if matches!(
        state.services.lock().await.status().mariadb,
        fabdev_core::ServiceState::Running
      ) {
        return AgentResponse::Error {
          code: "runtime_in_use".to_owned(),
          message: "stop MariaDB before removing its Runtime".to_owned(),
        };
      }
      if let Err(error) = state.services.lock().await.remember_mariadb_stopped() {
        return AgentResponse::Error {
          code: "mariadb_state_save_failed".to_owned(),
          message: error.to_string(),
        };
      }
      let runtime_root = state.paths.runtimes.clone();
      let result = tokio::task::spawn_blocking(move || -> Result<String> {
        let version = deactivate_runtime(&runtime_root, "mariadb")?
          .context("fabDev MariaDB Runtime is not installed")?;
        if let Err(error) = remove_installed_version(&runtime_root, "mariadb", &version) {
          set_active_version(&runtime_root, "mariadb", &version).with_context(|| {
            format!("unable to restore MariaDB Runtime {version} after removal failed")
          })?;
          return Err(error.into());
        }
        Ok(version)
      })
      .await;
      match result {
        Ok(Ok(version)) => {
          let mut services = state.services.lock().await;
          services.set_mariadb_runtime(state.paths.runtimes.join("mariadb/current"));
          match services.refresh_php_mariadb_connection().await {
            Ok(()) => AgentResponse::MariaDbRuntimeRemoved { version },
            Err(error) => AgentResponse::Error {
              code: "mariadb_connection_apply_failed".to_owned(),
              message: error.to_string(),
            },
          }
        }
        Ok(Err(error)) => AgentResponse::Error {
          code: "runtime_remove_failed".to_owned(),
          message: error.to_string(),
        },
        Err(error) => internal_error(error),
      }
    }
  }
}

async fn check_runtime_updates(state: &AgentState) -> Result<RuntimeUpdateCheck> {
  let online = fabdev_updater::check_for_runtime_updates(
    &state.paths.cache,
    env!("CARGO_PKG_VERSION"),
    PROTOCOL_VERSION,
  )
  .await;
  let catalog = match online {
    Ok(catalog) => catalog,
    Err(online_error) => fabdev_updater::cached_runtime_catalog(
      &state.paths.cache,
      env!("CARGO_PKG_VERSION"),
      PROTOCOL_VERSION,
    )
    .await
    .with_context(|| {
      format!(
        "unable to refresh the Runtime Catalog ({online_error:#}) and no valid cached Catalog is available"
      )
    })?,
  };
  build_runtime_update_check(&catalog, &state.paths.runtimes)
}

async fn install_downloaded_runtime(
  state: &AgentState,
  operation_id: uuid::Uuid,
) -> Result<RuntimeUpdateOperation> {
  let operation = state.runtime_updates.begin_install(operation_id).await?;
  let result = install_downloaded_runtime_inner(state, &operation).await;
  match result {
    Ok(()) => {
      state
        .runtime_updates
        .finish_install(operation_id, None)
        .await
    }
    Err(error) => {
      state
        .runtime_updates
        .finish_install(operation_id, Some(format!("{error:#}")))
        .await
    }
  }
}

async fn install_downloaded_runtime_inner(
  state: &AgentState,
  operation: &RuntimeUpdateOperation,
) -> Result<()> {
  if !online_runtime_supported(&operation.name, &operation.platform, &operation.version) {
    bail!(
      "online Runtime installation does not support {} {} for {}",
      operation.name,
      operation.version,
      operation.platform
    );
  }
  let downloaded = verified_runtime_for_operation(&state.paths.cache, operation).await?;

  match downloaded.name.as_str() {
    "php" => install_downloaded_php_runtime(state, &downloaded).await,
    "node" => install_downloaded_node_runtime(state, &downloaded).await,
    "mariadb" => install_downloaded_mariadb_runtime(state, &downloaded).await,
    _ => bail!("unsupported downloaded Runtime: {}", downloaded.name),
  }
}

async fn verified_runtime_for_operation(
  cache_directory: &Path,
  operation: &RuntimeUpdateOperation,
) -> Result<fabdev_updater::DownloadedRuntimeUpdate> {
  let downloaded =
    fabdev_updater::verified_cached_runtime_update(fabdev_updater::RuntimeDownloadRequest {
      cache_directory,
      current_app_version: env!("CARGO_PKG_VERSION"),
      current_agent_protocol_version: PROTOCOL_VERSION,
      name: &operation.name,
      version: &operation.version,
      platform: &operation.platform,
      architecture: &operation.architecture,
    })
    .await
    .context("Runtime package revalidation failed before installation")?;

  validate_runtime_operation_package(operation, &downloaded)?;
  Ok(downloaded)
}

fn validate_runtime_operation_package(
  operation: &RuntimeUpdateOperation,
  downloaded: &fabdev_updater::DownloadedRuntimeUpdate,
) -> Result<()> {
  if operation.name != downloaded.name
    || operation.version != downloaded.version
    || operation.platform != downloaded.platform
    || operation.architecture != downloaded.architecture
    || operation.file_name != downloaded.file_name
    || operation.total_bytes != downloaded.size
    || operation.sha256 != downloaded.sha256
  {
    bail!("Runtime package no longer matches the requested download; refresh the Runtime list and download it again");
  }
  Ok(())
}

fn php_install_service_version(runtime_root: &Path, exact: PhpVersion) -> PhpVersion {
  //2026.12.29 by codex, validate older patches separately without replacing the default pool.
  let series = exact.series();
  if RuntimePaths::from_runtime_root(runtime_root)
    .resolve_php(&series)
    .is_ok_and(|path| path == runtime_root.join("php").join(exact.to_string()))
  {
    series
  } else {
    exact
  }
}

async fn install_downloaded_php_runtime(
  state: &AgentState,
  downloaded: &fabdev_updater::DownloadedRuntimeUpdate,
) -> Result<()> {
  let exact = downloaded
    .version
    .parse::<PhpVersion>()
    .context("invalid PHP Runtime version")?;
  let series = exact.series();
  let runtime_root = state.paths.runtimes.clone();
  let active_before = active_version(&runtime_root, "php")?;
  let artifact_path = downloaded.path.clone();
  let expected_sha256 = downloaded.sha256.clone();
  let catalog_sequence = downloaded.catalog_sequence;
  let name = downloaded.name.clone();
  let version = downloaded.version.clone();
  let install_runtime_root = runtime_root.clone();
  let install_version = version.clone();
  let install_result = tokio::task::spawn_blocking(move || {
    install_or_replace_tar_gz_with_health_check(
      RuntimePackageInstallInput {
        artifact: &artifact_path,
        expected_sha256: &expected_sha256,
        catalog_sequence,
        name: &name,
        version: &install_version,
        base: &install_runtime_root,
        activate: false,
      },
      |staged| validate_staged_php_runtime(staged, &install_version),
    )
  })
  .await
  .context("Runtime installation task failed")?;
  let transaction = install_result?;

  let php_version = php_install_service_version(&runtime_root, exact);
  let config_directory = state.paths.config.join("php").join(series.to_string());
  let service_directory = state
    .paths
    .services
    .join("php")
    .join(php_version.to_string());
  let config_existed = config_directory.exists();
  let service_existed = service_directory.exists();
  let validation = state
    .services
    .lock()
    .await
    .validate_php_runtime_install(&php_version, &downloaded.version);
  if let Err(error) = validation {
    rollback_online_php_transaction(
      transaction,
      &state.paths.runtimes,
      active_before.as_deref(),
      &config_directory,
      config_existed,
      &service_directory,
      service_existed,
    )?;
    return Err(error.context("installed PHP Runtime failed its fixed health check"));
  }
  let active_after = match active_version(&state.paths.runtimes, "php") {
    Ok(active_after) => active_after,
    Err(error) => {
      rollback_online_php_transaction(
        transaction,
        &state.paths.runtimes,
        active_before.as_deref(),
        &config_directory,
        config_existed,
        &service_directory,
        service_existed,
      )?;
      return Err(error.into());
    }
  };
  if active_after != active_before {
    rollback_online_php_transaction(
      transaction,
      &state.paths.runtimes,
      active_before.as_deref(),
      &config_directory,
      config_existed,
      &service_directory,
      service_existed,
    )?;
    bail!("online Runtime installation changed the active PHP version");
  }
  commit_runtime_install_transaction(transaction)?;
  Ok(())
}

async fn install_downloaded_node_runtime(
  state: &AgentState,
  downloaded: &fabdev_updater::DownloadedRuntimeUpdate,
) -> Result<()> {
  let runtime_root = state.paths.runtimes.clone();
  let active_before = active_version(&runtime_root, "node")?;
  let artifact_path = downloaded.path.clone();
  let expected_sha256 = downloaded.sha256.clone();
  let catalog_sequence = downloaded.catalog_sequence;
  let version = downloaded.version.clone();
  let install_runtime_root = runtime_root.clone();
  let install_version = version.clone();
  let install_result = tokio::task::spawn_blocking(move || {
    install_or_replace_tar_gz_with_health_check(
      RuntimePackageInstallInput {
        artifact: &artifact_path,
        expected_sha256: &expected_sha256,
        catalog_sequence,
        name: "node",
        version: &install_version,
        base: &install_runtime_root,
        activate: false,
      },
      |staged| validate_staged_node_runtime(staged, &install_version),
    )
  })
  .await
  .context("Node.js Runtime installation task failed")?;
  let transaction = install_result?;
  if active_version(&runtime_root, "node")? != active_before {
    rollback_online_runtime_transaction(
      transaction,
      &runtime_root,
      "node",
      active_before.as_deref(),
    )?;
    bail!("online Node.js Runtime installation changed the selected global version");
  }
  commit_runtime_install_transaction(transaction)?;
  Ok(())
}

async fn install_downloaded_mariadb_runtime(
  state: &AgentState,
  downloaded: &fabdev_updater::DownloadedRuntimeUpdate,
) -> Result<()> {
  let active_before = active_version(&state.paths.runtimes, "mariadb")?;
  let was_running = matches!(
    state.services.lock().await.status().mariadb,
    fabdev_core::ServiceState::Running
  );
  if was_running {
    let stop_result = {
      let mut services = state.services.lock().await;
      match services.stop_mariadb().await {
        Ok(()) => services.refresh_php_mariadb_connection().await,
        Err(error) => Err(error),
      }
    };
    if let Err(error) = stop_result {
      let _ = restart_active_mariadb_runtime(state).await;
      return Err(error.context("unable to stop MariaDB safely before Runtime update"));
    }
  }

  let transaction = match install_downloaded_mariadb_runtime_while_stopped(state, downloaded).await
  {
    Ok(transaction) => transaction,
    Err(error) => {
      if was_running {
        restart_active_mariadb_runtime(state)
          .await
          .context("unable to restore MariaDB after Runtime update failed")?;
      }
      return Err(error);
    }
  };

  if was_running {
    if let Err(start_error) = restart_active_mariadb_runtime(state).await {
      let runtime_root = state.paths.runtimes.clone();
      restore_mariadb_after_failed_restart(
        async { state.services.lock().await.stop_mariadb().await },
        || {
          rollback_online_runtime_transaction(
            transaction,
            &runtime_root,
            "mariadb",
            active_before.as_deref(),
          )
        },
        restart_active_mariadb_runtime(state),
      )
      .await
      .with_context(|| format!("updated MariaDB Runtime failed to restart: {start_error:#}"))?;
      return Err(start_error.context("updated MariaDB Runtime failed to restart"));
    }
  }
  commit_runtime_install_transaction(transaction)?;
  Ok(())
}

async fn restore_mariadb_after_failed_restart(
  stop: impl std::future::Future<Output = Result<()>>,
  rollback: impl FnOnce() -> Result<()>,
  restart: impl std::future::Future<Output = Result<()>>,
) -> Result<()> {
  stop
    .await
    .context("unable to stop updated MariaDB before Runtime rollback")?;
  rollback().context("unable to roll back MariaDB after the updated Runtime failed to start")?;
  restart
    .await
    .context("unable to restart the previous MariaDB Runtime after update failed")
}

async fn install_downloaded_mariadb_runtime_while_stopped(
  state: &AgentState,
  downloaded: &fabdev_updater::DownloadedRuntimeUpdate,
) -> Result<RuntimeInstallTransaction> {
  let runtime_root = state.paths.runtimes.clone();
  let active_before = active_version(&runtime_root, "mariadb")?;
  let runtime_destination = runtime_root.join("mariadb").join(&downloaded.version);
  let artifact_path = downloaded.path.clone();
  let expected_sha256 = downloaded.sha256.clone();
  let catalog_sequence = downloaded.catalog_sequence;
  let version = downloaded.version.clone();
  let install_runtime_root = runtime_root.clone();
  let install_version = version.clone();
  let install_result = tokio::task::spawn_blocking(move || {
    install_or_replace_tar_gz_with_health_check(
      RuntimePackageInstallInput {
        artifact: &artifact_path,
        expected_sha256: &expected_sha256,
        catalog_sequence,
        name: "mariadb",
        version: &install_version,
        base: &install_runtime_root,
        activate: true,
      },
      |staged| validate_staged_mariadb_runtime(staged, &install_version),
    )
  })
  .await
  .context("MariaDB Runtime installation task failed")?;
  let transaction = install_result?;
  if active_version(&runtime_root, "mariadb")?.as_deref() != Some(version.as_str()) {
    rollback_online_runtime_transaction(
      transaction,
      &runtime_root,
      "mariadb",
      active_before.as_deref(),
    )?;
    bail!("online MariaDB Runtime installation did not activate the new version");
  }

  let apply_result = {
    let mut services = state.services.lock().await;
    services.set_mariadb_runtime(runtime_destination.clone());
    services.refresh_php_mariadb_connection().await
  };
  if let Err(error) = apply_result {
    rollback_online_runtime_transaction(
      transaction,
      &runtime_root,
      "mariadb",
      active_before.as_deref(),
    )?;
    let restored_runtime = match active_before.as_deref() {
      Some(previous) => runtime_root.join("mariadb").join(previous),
      None => runtime_root.join("mariadb/current"),
    };
    let mut services = state.services.lock().await;
    services.set_mariadb_runtime(restored_runtime);
    services
      .refresh_php_mariadb_connection()
      .await
      .context("unable to restore MariaDB connection after Runtime update failed")?;
    return Err(error.context("unable to apply the installed MariaDB Runtime"));
  }
  Ok(transaction)
}

async fn restart_active_mariadb_runtime(state: &AgentState) -> Result<()> {
  let runtime = active_mariadb_runtime_path(&state.paths.runtimes)?;
  let mut services = state.services.lock().await;
  services.set_mariadb_runtime(runtime);
  services.start_mariadb().await?;
  services.refresh_php_mariadb_connection().await
}

fn validate_staged_node_runtime(
  runtime: &Path,
  expected_version: &str,
) -> Result<(), RuntimeError> {
  let node = if cfg!(windows) {
    runtime.join("node.exe")
  } else {
    runtime.join("bin/node")
  };
  let npm = if cfg!(windows) {
    runtime.join("npm.cmd")
  } else {
    runtime.join("bin/npm")
  };
  if !node.is_file() || !npm.is_file() {
    return Err(RuntimeError::HealthCheckFailed(
      "required Node.js and npm launchers are missing".to_owned(),
    ));
  }
  let output = std::process::Command::new(&node)
    .arg("--version")
    .output()
    .map_err(|error| RuntimeError::HealthCheckFailed(error.to_string()))?;
  if !output.status.success()
    || String::from_utf8_lossy(&output.stdout).trim() != format!("v{expected_version}")
  {
    return Err(RuntimeError::HealthCheckFailed(format!(
      "Node.js did not report {expected_version}"
    )));
  }
  let output = std::process::Command::new(&npm)
    .arg("--version")
    .output()
    .map_err(|error| RuntimeError::HealthCheckFailed(error.to_string()))?;
  if !output.status.success() {
    return Err(RuntimeError::HealthCheckFailed(
      "npm health check failed".to_owned(),
    ));
  }
  Ok(())
}

fn validate_staged_mariadb_runtime(
  runtime: &Path,
  expected_version: &str,
) -> Result<(), RuntimeError> {
  let server = if cfg!(windows) {
    runtime.join("bin/mariadbd.exe")
  } else {
    runtime.join("bin/mariadbd")
  };
  let client = if cfg!(windows) {
    runtime.join("bin/mariadb.exe")
  } else {
    runtime.join("bin/mariadb")
  };
  for (label, binary) in [("MariaDB Server", server), ("MariaDB Client", client)] {
    if !binary.is_file() {
      return Err(RuntimeError::HealthCheckFailed(format!(
        "required {label} binary is missing"
      )));
    }
    let output = std::process::Command::new(&binary)
      .args(["--no-defaults", "--version"])
      .output()
      .map_err(|error| RuntimeError::HealthCheckFailed(error.to_string()))?;
    let reported = format!(
      "{}{}",
      String::from_utf8_lossy(&output.stdout),
      String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() || !reported.contains(expected_version) {
      return Err(RuntimeError::HealthCheckFailed(format!(
        "{label} did not report {expected_version}"
      )));
    }
  }
  Ok(())
}

#[cfg(test)]
fn rollback_online_runtime_install(
  runtime_root: &Path,
  name: &str,
  version: &str,
  active_before: Option<&str>,
) -> Result<()> {
  match active_before {
    Some(previous) => set_active_version(runtime_root, name, previous)?,
    None => {
      deactivate_runtime(runtime_root, name)?;
    }
  }
  let destination = runtime_root.join(name).join(version);
  if destination.exists() {
    remove_online_runtime_directory(&destination)?;
  }
  Ok(())
}

fn rollback_online_runtime_transaction(
  transaction: RuntimeInstallTransaction,
  runtime_root: &Path,
  name: &str,
  active_before: Option<&str>,
) -> Result<()> {
  rollback_runtime_install_transaction(transaction)?;
  restore_active_runtime(runtime_root, name, active_before)
}

fn restore_active_runtime(
  runtime_root: &Path,
  name: &str,
  active_before: Option<&str>,
) -> Result<()> {
  match active_before {
    Some(previous) => set_active_version(runtime_root, name, previous)?,
    None => {
      deactivate_runtime(runtime_root, name)?;
    }
  }
  Ok(())
}

fn validate_staged_php_runtime(runtime: &Path, expected_version: &str) -> Result<(), RuntimeError> {
  let cli = if cfg!(windows) {
    runtime.join("php.exe")
  } else {
    runtime.join("bin/php")
  };
  let server = if cfg!(windows) {
    runtime.join("php-cgi.exe")
  } else {
    runtime.join("sbin/php-fpm")
  };
  if !cli.is_file() || !server.is_file() {
    return Err(RuntimeError::HealthCheckFailed(
      "required PHP CLI and server binaries are missing".to_owned(),
    ));
  }
  let output = std::process::Command::new(&cli)
    .args(["-n", "--version"])
    .output()
    .map_err(|error| RuntimeError::HealthCheckFailed(error.to_string()))?;
  let version_prefix = format!("PHP {expected_version}");
  if !output.status.success()
    || !String::from_utf8_lossy(&output.stdout).starts_with(&version_prefix)
  {
    return Err(RuntimeError::HealthCheckFailed(format!(
      "PHP CLI did not report {expected_version}"
    )));
  }
  #[cfg(windows)]
  {
    let output = std::process::Command::new(&server)
      .args(["-n", "-v"])
      .output()
      .map_err(|error| RuntimeError::HealthCheckFailed(error.to_string()))?;
    if !output.status.success()
      || !String::from_utf8_lossy(&output.stdout).starts_with(&version_prefix)
    {
      return Err(RuntimeError::HealthCheckFailed(format!(
        "PHP CGI did not report {expected_version}"
      )));
    }
  }
  Ok(())
}

#[cfg(test)]
fn rollback_online_php_install(
  runtime_root: &Path,
  version: &str,
  active_before: Option<&str>,
  config_directory: &Path,
  config_existed: bool,
  service_directory: &Path,
  service_existed: bool,
) -> Result<()> {
  match active_before {
    Some(active_before) => set_active_version(runtime_root, "php", active_before)?,
    None => {
      deactivate_runtime(runtime_root, "php")?;
    }
  }
  remove_online_runtime_directory(&runtime_root.join("php").join(version))?;
  if !config_existed && config_directory.exists() {
    std::fs::remove_dir_all(config_directory)?;
  }
  if !service_existed && service_directory.exists() {
    std::fs::remove_dir_all(service_directory)?;
  }
  Ok(())
}

fn rollback_online_php_transaction(
  transaction: RuntimeInstallTransaction,
  runtime_root: &Path,
  active_before: Option<&str>,
  config_directory: &Path,
  config_existed: bool,
  service_directory: &Path,
  service_existed: bool,
) -> Result<()> {
  rollback_runtime_install_transaction(transaction)?;
  restore_active_runtime(runtime_root, "php", active_before)?;
  if !config_existed && config_directory.exists() {
    std::fs::remove_dir_all(config_directory)?;
  }
  if !service_existed && service_directory.exists() {
    std::fs::remove_dir_all(service_directory)?;
  }
  Ok(())
}

#[cfg(test)]
fn remove_online_runtime_directory(runtime: &Path) -> Result<()> {
  let metadata = std::fs::symlink_metadata(runtime)
    .with_context(|| format!("unable to inspect failed Runtime: {}", runtime.display()))?;
  if !metadata.is_dir() || metadata.file_type().is_symlink() {
    bail!(
      "failed Runtime path is not a directory: {}",
      runtime.display()
    );
  }
  std::fs::remove_dir_all(runtime)
    .with_context(|| format!("unable to remove failed Runtime: {}", runtime.display()))
}

async fn cached_runtime_update_artifact(
  state: &AgentState,
  name: &str,
  version: &str,
) -> Result<RuntimeUpdateArtifact> {
  let catalog = fabdev_updater::cached_runtime_catalog(
    &state.paths.cache,
    env!("CARGO_PKG_VERSION"),
    PROTOCOL_VERSION,
  )
  .await?;
  let artifact = runtime_update_artifacts(&catalog, &state.paths.runtimes)?
    .into_iter()
    .find(|artifact| artifact.name == name && artifact.version == version)
    .context("the verified Runtime Catalog does not contain the requested Runtime")?;
  if artifact.installed && !artifact.package_update_available {
    bail!(
      "Runtime {} {} is already installed",
      artifact.name,
      artifact.version
    );
  }
  Ok(artifact)
}

fn build_runtime_update_check(
  catalog: &ValidatedRuntimeCatalog,
  runtime_root: &Path,
) -> Result<RuntimeUpdateCheck> {
  Ok(RuntimeUpdateCheck {
    catalog_sequence: catalog.catalog.catalog_sequence,
    generated_at: catalog.catalog.generated_at.clone(),
    expires_at: catalog.catalog.expires_at.clone(),
    unsigned_community_build: catalog.catalog.unsigned_community_build,
    artifacts: runtime_update_artifacts(catalog, runtime_root)?,
  })
}

fn runtime_update_artifacts(
  catalog: &ValidatedRuntimeCatalog,
  runtime_root: &Path,
) -> Result<Vec<RuntimeUpdateArtifact>> {
  let (platform, architecture) = runtime_update_target()?;
  let current_os_version = current_runtime_os_version(platform)?;
  let mut installed_versions = HashMap::<String, HashSet<String>>::new();
  let mut active_versions = HashMap::<String, Option<String>>::new();
  let artifacts = catalog
    .catalog
    .runtimes
    .iter()
    .filter(|release| {
      release.platform == platform
        && release.architecture == architecture
        && current_os_version.as_ref().is_none_or(|current| {
          release
            .minimum_os_version
            .as_deref()
            .is_some_and(|minimum| runtime_os_version_supported(current, minimum))
        })
    })
    .map(|release| {
      if !installed_versions.contains_key(&release.name) {
        installed_versions.insert(
          release.name.clone(),
          list_installed_versions(runtime_root, &release.name)?
            .into_iter()
            .collect(),
        );
        active_versions.insert(
          release.name.clone(),
          active_version(runtime_root, &release.name)?,
        );
      }
      let installed = installed_versions
        .get(&release.name)
        .is_some_and(|versions| versions.contains(&release.version));
      let installed_package_sha256 = if installed {
        match installed_runtime_package_sha256(runtime_root, &release.name, &release.version)? {
          Some(sha256) => Some(sha256),
          None
            if catalog.catalog.schema_version == RUNTIME_CATALOG_SCHEMA_VERSION_V2
              && catalog.catalog.catalog_sequence == 1 =>
          {
            record_runtime_package_receipt(
              runtime_root,
              &release.name,
              &release.version,
              &release.sha256,
              catalog.catalog.catalog_sequence,
            )?;
            Some(release.sha256.clone())
          }
          None => None,
        }
      } else {
        None
      };
      Ok(RuntimeUpdateArtifact {
        name: release.name.clone(),
        version: release.version.clone(),
        platform: release.platform.clone(),
        architecture: release.architecture.clone(),
        minimum_os_version: release
          .minimum_os_version
          .clone()
          .context("validated Runtime entry is missing minimumOsVersion")?,
        file_name: release
          .file_name
          .clone()
          .context("validated Runtime entry is missing fileName")?,
        size: release.size,
        sha256: release.sha256.clone(),
        unsigned_community_build: catalog.catalog.unsigned_community_build,
        installed,
        package_update_available: installed
          && catalog.catalog.schema_version == RUNTIME_CATALOG_SCHEMA_VERSION_V2
          && installed_package_sha256.as_deref() != Some(release.sha256.as_str()),
        active_version: active_versions.get(&release.name).cloned().flatten(),
      })
    })
    .collect::<Result<Vec<_>>>()?;
  Ok(artifacts)
}

fn runtime_update_target() -> Result<(&'static str, &'static str)> {
  let platform = if cfg!(target_os = "macos") {
    "macos"
  } else if cfg!(target_os = "windows") {
    "windows"
  } else {
    bail!("Runtime online updates are not supported on this platform");
  };
  let architecture = if cfg!(target_arch = "aarch64") {
    "arm64"
  } else if cfg!(target_arch = "x86_64") {
    "x64"
  } else {
    bail!("Runtime online updates are not supported on this architecture");
  };
  Ok((platform, architecture))
}

fn current_runtime_os_version(platform: &str) -> Result<Option<Vec<u16>>> {
  if platform != "macos" {
    return Ok(None);
  }
  let output = std::process::Command::new("/usr/bin/sw_vers")
    .arg("-productVersion")
    .output()
    .context("unable to read the current macOS version")?;
  if !output.status.success() {
    bail!("unable to read the current macOS version");
  }
  let version =
    String::from_utf8(output.stdout).context("the current macOS version is not valid UTF-8")?;
  parse_numeric_os_version(version.trim())
    .map(Some)
    .context("the current macOS version is invalid")
}

fn parse_numeric_os_version(version: &str) -> Result<Vec<u16>> {
  let parts = version
    .split('.')
    .map(|part| {
      if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        bail!("OS version must contain only numeric components");
      }
      part
        .parse::<u16>()
        .context("OS version component is too large")
    })
    .collect::<Result<Vec<_>>>()?;
  if parts.len() < 2 || parts.len() > 3 {
    bail!("OS version must contain two or three components");
  }
  Ok(parts)
}

fn runtime_os_version_supported(current: &[u16], minimum: &str) -> bool {
  let Ok(minimum) = parse_numeric_os_version(minimum) else {
    return false;
  };
  let length = current.len().max(minimum.len());
  for index in 0..length {
    match (current.get(index).copied().unwrap_or(0)).cmp(&minimum.get(index).copied().unwrap_or(0))
    {
      std::cmp::Ordering::Greater => return true,
      std::cmp::Ordering::Less => return false,
      std::cmp::Ordering::Equal => {}
    }
  }
  true
}

async fn stop_all(state: &AgentState) -> Result<()> {
  stop_with_cleanup(async { state.lan_share.lock().await.stop().await }, async {
    state.services.lock().await.stop_all().await
  })
  .await
}

async fn stop_for_shutdown(state: &AgentState) -> Result<()> {
  stop_with_cleanup(async { state.lan_share.lock().await.stop().await }, async {
    let mut manager = state.proxy_manager.lock().await;
    manager.stop_all().await;
    let routing = sync_proxy_https_routes(state, &manager).await;
    let shutdown = state.services.lock().await.shutdown().await;
    routing.and(shutdown)
  })
  .await
}

async fn stop_with_cleanup(
  share: impl std::future::Future<Output = Result<()>>,
  services: impl std::future::Future<Output = Result<()>>,
) -> Result<()> {
  let share_result = share.await;
  let services_result = services.await;
  let mut errors = Vec::new();
  if let Err(error) = share_result {
    errors.push(format!("LAN Site Share: {error:#}"));
  }
  if let Err(error) = services_result {
    errors.push(format!("Services: {error:#}"));
  }
  if !errors.is_empty() {
    bail!(errors.join("; "));
  }
  Ok(())
}

async fn ensure_site_home(state: &AgentState) -> Result<PathBuf> {
  let configured = state.sites.lock().await.site_home()?;
  let path = configured
    .or_else(default_site_home)
    .context("unable to locate the user Home directory")?;
  if !path.is_absolute() {
    bail!("Site Home path must be absolute");
  }
  std::fs::create_dir_all(&path)
    .with_context(|| format!("unable to create Site Home directory: {}", path.display()))?;
  if !path.is_dir() {
    bail!("Site Home path is not a directory: {}", path.display());
  }
  let path = path
    .canonicalize()
    .with_context(|| format!("unable to resolve Site Home directory: {}", path.display()))?;
  state.sites.lock().await.save_site_home(&path)?;
  Ok(path)
}

async fn load_site_home_settings(state: &AgentState) -> Result<SiteHomeSettings> {
  let path = ensure_site_home(state).await?;
  sync_home_sites(state).await?;
  let home_sites = state.sites.lock().await.list_home_sites()?;
  let site_ids = home_sites.iter().map(|site| site.id).collect();
  let symbolic_link_site_ids = symbolic_link_site_ids(&path, &home_sites)?;
  Ok(SiteHomeSettings {
    path,
    site_ids,
    symbolic_link_site_ids,
  })
}

async fn save_site_home(state: &AgentState, path: &Path) -> Result<SiteHomeSettings> {
  if !path.is_absolute() {
    bail!("Site Home path must be absolute");
  }
  let previous = ensure_site_home(state).await?;
  std::fs::create_dir_all(path)
    .with_context(|| format!("unable to create Site Home directory: {}", path.display()))?;
  if !path.is_dir() {
    bail!("Site Home path is not a directory: {}", path.display());
  }
  let path = path
    .canonicalize()
    .with_context(|| format!("unable to resolve Site Home directory: {}", path.display()))?;
  state.sites.lock().await.save_site_home(&path)?;
  if let Err(error) = sync_home_sites(state).await {
    state.sites.lock().await.save_site_home(&previous)?;
    let _ = sync_home_sites(state).await;
    return Err(error.context("unable to apply Site Home directory"));
  }
  let home_sites = state.sites.lock().await.list_home_sites()?;
  let site_ids = home_sites.iter().map(|site| site.id).collect();
  let symbolic_link_site_ids = symbolic_link_site_ids(&path, &home_sites)?;
  Ok(SiteHomeSettings {
    path,
    site_ids,
    symbolic_link_site_ids,
  })
}

async fn sync_home_sites(state: &AgentState) -> Result<Vec<Site>> {
  let home = ensure_site_home(state).await?;
  let default_php = active_version(&state.paths.runtimes, "php")?
    .map(|version| php_series(&version))
    .transpose()?
    .map(|series| series.parse())
    .transpose()
    .context("invalid global PHP Runtime series")?;

  let (existing_home, linked_sites, sites_before_update) = {
    let repository = state.sites.lock().await;
    let existing_home = repository.list_home_sites()?;
    let home_ids = existing_home
      .iter()
      .map(|site| site.id)
      .collect::<HashSet<_>>();
    let sites = repository.list()?;
    let linked_sites = sites
      .iter()
      .filter(|site| !home_ids.contains(&site.id))
      .cloned()
      .collect::<Vec<_>>();
    (existing_home, linked_sites, sites)
  };
  let desired_home = discover_home_sites(&home, default_php, &linked_sites, &existing_home)?;
  //2026.10.04 modify by codex, reason: avoid rewriting unchanged Site Home rows while retaining LAN Share synchronization.
  if existing_home == desired_home {
    state
      .lan_share
      .lock()
      .await
      .sync_sites(&sites_before_update)
      .await?;
    return Ok(sites_before_update);
  }
  let sites = {
    let mut repository = state.sites.lock().await;
    repository.replace_home_sites(&desired_home)?;
    repository.list()?
  };
  let apply_result = {
    let mut services = state.services.lock().await;
    async {
      services.sync_site_domains(&sites).await?;
      services
        .apply_site_config_batch(&existing_home, &desired_home, &sites_before_update, &sites)
        .await?;
      Ok::<(), anyhow::Error>(())
    }
    .await
  };
  let Err(error) = apply_result else {
    state.lan_share.lock().await.sync_sites(&sites).await?;
    return Ok(sites);
  };

  let restored_sites = {
    let mut repository = state.sites.lock().await;
    repository
      .replace_home_sites(&existing_home)
      .context("unable to restore Site Home registry after service sync failed")?;
    repository.list()?
  };
  let rollback_result = {
    let services = state.services.lock().await;
    services.sync_site_domains(&restored_sites).await
  };
  match rollback_result {
    Ok(()) => Err(error),
    Err(rollback_error) => Err(error.context(format!(
      "Site Home service rollback also failed: {rollback_error}"
    ))),
  }
}

fn discover_home_sites(
  home: &Path,
  default_php: Option<fabdev_core::PhpVersion>,
  linked_sites: &[Site],
  existing_home: &[Site],
) -> Result<Vec<Site>> {
  let resolved_home = home
    .canonicalize()
    .with_context(|| format!("unable to resolve Site Home directory: {}", home.display()))?;
  let existing_by_path = existing_home
    .iter()
    .map(|site| (site.project_path.clone(), site))
    .collect::<HashMap<_, _>>();
  let mut reserved_domains = linked_sites
    .iter()
    .map(|site| site.domain.clone())
    .collect::<HashSet<_>>();
  let mut directories = std::fs::read_dir(home)
    .with_context(|| format!("unable to read Site Home directory: {}", home.display()))?
    .collect::<std::io::Result<Vec<_>>>()?;
  directories.sort_by_key(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase());

  let mut sites = Vec::new();
  let mut discovered_paths = HashSet::new();
  for entry in directories {
    let name = entry.file_name();
    if name.to_string_lossy().starts_with('.') {
      continue;
    }
    let entry_path = entry.path();
    let entry_type = entry.file_type()?;
    let (project_path, site_name, domain) = if entry_type.is_dir() {
      (entry_path.clone(), None, None)
    } else if entry_type.is_symlink() {
      let Ok(target) = entry_path.canonicalize() else {
        continue;
      };
      if target == resolved_home || !target.is_dir() {
        continue;
      }
      let site_name = name.to_string_lossy().into_owned();
      let domain = default_site_domain(&site_name);
      (target, Some(site_name), Some(domain))
    } else {
      continue;
    };
    let mut site = create_site(SiteInput {
      name: site_name,
      domain,
      project_path,
      document_root: None,
      php_version: default_php.clone(),
      upstream_response_timeout_seconds: None,
    })
    .with_context(|| format!("unable to create Home Site from {}", entry_path.display()))?;
    if reserved_domains.contains(&site.domain) {
      continue;
    }
    if !discovered_paths.insert(site.project_path.clone()) {
      continue;
    }
    if let Some(existing) = existing_by_path.get(&site.project_path) {
      site.id = existing.id;
      //2026.10.19 by codex, keep saved roots when rescanning existing Sites after changing the default.
      site.document_root = existing.document_root.clone();
      site.php_version = existing.php_version.clone();
      site.enabled = existing.enabled;
      site.secured = existing.secured;
      site.upstream_response_timeout_seconds = existing.upstream_response_timeout_seconds;
    }
    reserved_domains.insert(site.domain.clone());
    sites.push(site);
  }
  Ok(sites)
}

fn symbolic_link_site_ids(home: &Path, home_sites: &[Site]) -> Result<Vec<uuid::Uuid>> {
  let mut symbolic_links = HashSet::new();
  for entry in std::fs::read_dir(home)
    .with_context(|| format!("unable to read Site Home directory: {}", home.display()))?
  {
    let entry = entry?;
    let name = entry.file_name();
    if name.to_string_lossy().starts_with('.') || !entry.file_type()?.is_symlink() {
      continue;
    }
    let Ok(target) = entry.path().canonicalize() else {
      continue;
    };
    if !target.is_dir() {
      continue;
    }
    symbolic_links.insert((target, default_site_domain(&name.to_string_lossy())));
  }

  Ok(
    home_sites
      .iter()
      .filter(|site| symbolic_links.contains(&(site.project_path.clone(), site.domain.clone())))
      .map(|site| site.id)
      .collect(),
  )
}

#[derive(Clone, Copy)]
enum TerminalPhpAction {
  Get,
  Enable,
  Disable,
}

fn terminal_php_response(paths: &AppPaths, action: TerminalPhpAction) -> AgentResponse {
  let result = match action {
    TerminalPhpAction::Get => terminal_php_state(&paths.root),
    TerminalPhpAction::Enable => enable_terminal_php(&paths.root),
    TerminalPhpAction::Disable => disable_terminal_php(&paths.root),
  };
  match result {
    Ok(state) => AgentResponse::TerminalPhp(TerminalPhpState {
      enabled: state.enabled,
      bin_path: state.bin_path,
      shim_path: state.shim_path,
    }),
    Err(error) => AgentResponse::Error {
      code: "terminal_php_integration_failed".to_owned(),
      message: error.to_string(),
    },
  }
}

async fn php_runtime_usage(state: &AgentState) -> Result<HashMap<PathBuf, Vec<String>>> {
  let sites = state.sites.lock().await.list()?;
  state.services.lock().await.php_runtime_usage(&sites)
}

async fn php_runtime_state(state: &AgentState) -> Result<PhpRuntimeState> {
  let usage = php_runtime_usage(state).await?;
  let runtime_root = state.paths.runtimes.clone();
  tokio::task::spawn_blocking(move || build_php_runtime_state(&runtime_root, usage))
    .await
    .context("Runtime state task failed")?
}

async fn node_runtime_state(state: &AgentState) -> Result<NodeRuntimeState> {
  let runtime_root = state.paths.runtimes.clone();
  let data_root = state.paths.root.clone();
  tokio::task::spawn_blocking(move || build_node_runtime_state(&runtime_root, &data_root))
    .await
    .context("Node.js Runtime state task failed")?
}

fn build_node_runtime_state(runtime_root: &Path, data_root: &Path) -> Result<NodeRuntimeState> {
  let active_version = active_version(runtime_root, "node")?
    .filter(|version| node_runtime_binary(runtime_root, version).is_file());
  let installed = list_installed_versions(runtime_root, "node")?
    .into_iter()
    .filter(|version| node_runtime_binary(runtime_root, version).is_file())
    .map(|version| NodeRuntimeInfo {
      active: active_version.as_deref() == Some(version.as_str()),
      version,
    })
    .collect();
  let terminal = terminal_node_state(data_root)?;
  Ok(NodeRuntimeState {
    active_version,
    installed,
    terminal: TerminalNodeState {
      enabled: terminal.enabled,
      bin_path: terminal.bin_path,
      shim_paths: terminal.shim_paths,
    },
  })
}

fn node_runtime_binary(runtime_root: &Path, version: &str) -> PathBuf {
  let runtime = runtime_root.join("node").join(version);
  if cfg!(windows) {
    runtime.join("node.exe")
  } else {
    runtime.join("bin/node")
  }
}

fn build_php_runtime_state(
  runtime_root: &std::path::Path,
  mut usage: HashMap<PathBuf, Vec<String>>,
) -> Result<PhpRuntimeState> {
  let global_version = active_version(runtime_root, "php")?;
  let installed = list_installed_versions(runtime_root, "php")?
    .into_iter()
    .filter(|version| php_runtime_binary(runtime_root, version).is_file())
    .map(|version| {
      let series = php_series(&version)?;
      let runtime_sites = usage
        .remove(&runtime_root.join("php").join(&version))
        .unwrap_or_default();
      Ok(PhpRuntimeInfo {
        active: global_version.as_deref() == Some(&version),
        version,
        series,
        sites: runtime_sites,
      })
    })
    .collect::<Result<Vec<_>>>()?;
  Ok(PhpRuntimeState {
    global_version,
    installed,
  })
}

fn php_runtime_binary(runtime_root: &std::path::Path, version: &str) -> PathBuf {
  let runtime = runtime_root.join("php").join(version);
  if cfg!(windows) {
    runtime.join("php-cgi.exe")
  } else {
    runtime.join("sbin/php-fpm")
  }
}

fn active_mariadb_runtime_path(runtime_root: &Path) -> Result<PathBuf> {
  Ok(match active_version(runtime_root, "mariadb")? {
    Some(version) => runtime_root.join("mariadb").join(version),
    None => runtime_root.join("mariadb/current"),
  })
}

fn web_services_ready(status: &AgentStatus, requires_php: bool) -> bool {
  status.dns == ServiceState::Running
    && status.nginx == ServiceState::Running
    && (!requires_php || status.php_fpm == ServiceState::Running)
}

fn web_services_need_cleanup(status: &AgentStatus) -> bool {
  [&status.dns, &status.nginx, &status.php_fpm]
    .into_iter()
    .any(|state| {
      matches!(
        state,
        ServiceState::Starting
          | ServiceState::Running
          | ServiceState::Stopping
          | ServiceState::Failed
      )
    })
}

fn php_series(version: &str) -> Result<String> {
  let parts = version.split('.').collect::<Vec<_>>();
  if parts.len() != 3 || parts.iter().any(|part| part.parse::<u16>().is_err()) {
    bail!("invalid PHP Runtime version: {version}");
  }
  Ok(format!("{}.{}", parts[0], parts[1]))
}

//2026.12.29 by codex, keep catalog and local PHP installs on the same series policy.
fn php_series_supported(platform: &str, series: &str) -> bool {
  match platform {
    "windows" => series.parse::<PhpVersion>().is_ok(),
    "macos" => matches!(series, "7.4" | "8.2" | "8.3" | "8.4" | "8.5"),
    _ => false,
  }
}

fn online_runtime_supported(name: &str, platform: &str, version: &str) -> bool {
  match (name, platform) {
    ("php", _) => php_series(version).is_ok_and(|series| php_series_supported(platform, &series)),
    ("mariadb" | "node", "windows" | "macos") => {
      let parts = version.split('.').collect::<Vec<_>>();
      parts.len() == 3 && parts.iter().all(|part| part.parse::<u16>().is_ok())
    }
    _ => false,
  }
}

fn validate_php_release(release: &RuntimeRelease, artifact: &std::path::Path) -> Result<()> {
  if release.name != "php" {
    bail!("Runtime package must contain PHP, got {}", release.name);
  }
  let series = php_series(&release.version)?;
  if !php_series_supported(&release.platform, &series) {
    bail!("unsupported PHP Runtime series: {series}");
  }
  validate_release_target(release, artifact)
}

fn validate_mariadb_release(release: &RuntimeRelease, artifact: &std::path::Path) -> Result<()> {
  validate_versioned_service_release(release, artifact, "mariadb", "MariaDB")
}

fn validate_node_release(release: &RuntimeRelease, artifact: &Path) -> Result<()> {
  validate_versioned_service_release(release, artifact, "node", "Node.js")
}

fn validate_versioned_service_release(
  release: &RuntimeRelease,
  artifact: &Path,
  expected_name: &str,
  label: &str,
) -> Result<()> {
  if release.name != expected_name {
    bail!("Runtime package must contain {label}, got {}", release.name);
  }
  if !online_runtime_supported(expected_name, &release.platform, &release.version) {
    bail!("unsupported {label} Runtime version: {}", release.version);
  }
  validate_release_target(release, artifact)
}

fn validate_release_target(release: &RuntimeRelease, artifact: &std::path::Path) -> Result<()> {
  let platform = if cfg!(target_os = "macos") {
    "macos"
  } else if cfg!(target_os = "windows") {
    "windows"
  } else {
    "unsupported"
  };
  let architecture = if cfg!(target_arch = "aarch64") {
    "arm64"
  } else if cfg!(target_arch = "x86_64") {
    "x64"
  } else {
    "unsupported"
  };
  if release.platform != platform || release.architecture != architecture {
    bail!(
      "Runtime package targets {} {}, expected {platform} {architecture}",
      release.platform,
      release.architecture
    );
  }
  let size = std::fs::metadata(artifact)
    .with_context(|| format!("unable to read Runtime artifact: {}", artifact.display()))?
    .len();
  if size != release.size {
    bail!(
      "Runtime artifact size mismatch: expected {}, got {size}",
      release.size
    );
  }
  Ok(())
}

fn internal_error(error: impl std::fmt::Display) -> AgentResponse {
  AgentResponse::Error {
    code: "internal_error".to_owned(),
    message: error.to_string(),
  }
}

#[cfg(test)]
mod tests {
  use fabdev_core::PhpVersion;
  use uuid::Uuid;

  use super::*;

  fn isolated_agent_state() -> (PathBuf, Arc<AgentState>) {
    let root = std::env::temp_dir().join(format!(
      "fd-agent-{}",
      &Uuid::new_v4().simple().to_string()[..8]
    ));
    let paths = AppPaths::from_root(&root);
    paths.ensure().unwrap();
    let repository = SiteRepository::in_memory().unwrap();
    repository.save_site_home(&root.join("home")).unwrap();
    let state = Arc::new(AgentState {
      paths: paths.clone(),
      lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
      sites: Mutex::new(repository),
      services: Mutex::new(ServiceSupervisor::new(
        paths.clone(),
        RuntimePaths::from_runtime_root(&paths.runtimes),
        ServicePorts {
          dns: 53535,
          http: 8080,
          https: 8443,
          mariadb: 3306,
        },
      )),
      lan_share: Mutex::new(LanShareState::new()),
      proxy_manager: Mutex::new(ProxyManager::new(Vec::new()).unwrap()),
      runtime_updates: RuntimeUpdateManager::default(),
      shutdown: Arc::new(Notify::new()),
    });
    (root, state)
  }

  async fn poll_pending<F: std::future::Future>(mut future: std::pin::Pin<&mut F>) {
    std::future::poll_fn(|context| {
      assert!(
        future.as_mut().poll(context).is_pending(),
        "operation must wait for the held lock"
      );
      std::task::Poll::Ready(())
    })
    .await;
  }

  #[tokio::test]
  async fn retired_lan_share_requests_never_open_a_listener() {
    let (root, state) = isolated_agent_state();
    let site = Site {
      id: Uuid::new_v4(),
      name: "ERP".to_owned(),
      domain: "erp.test".to_owned(),
      project_path: root.clone(),
      document_root: root.clone(),
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };
    state.sites.lock().await.insert(&site).unwrap();
    for site_id in [site.id, Uuid::new_v4()] {
      for port in [80, 18080] {
        let response = handle_request(AgentRequest::StartLanShare { site_id, port }, &state).await;
        assert!(matches!(
          response,
          AgentResponse::Error { code, message }
            if code == "lan_share_removed" && message == "LAN Site Share is no longer available"
        ));
        let share = state.lan_share.lock().await;
        assert!(share.server.is_none());
        assert!(share.info().is_none());
      }
    }
    for request in [
      AgentRequest::GetLanShare,
      AgentRequest::StopLanShareSite { site_id: site.id },
      AgentRequest::StopLanShare,
    ] {
      assert!(matches!(
        handle_request(request, &state).await,
        AgentResponse::LanShare(None)
      ));
    }
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn unchanged_home_scans_do_not_rewrite_sites_or_settings() {
    let (root, state) = isolated_agent_state();
    let home = root.join("home");
    for index in 0..10 {
      std::fs::create_dir_all(home.join(format!("project-{index}"))).unwrap();
    }
    let repository = SiteRepository::open(state.paths.database()).unwrap();
    repository.save_site_home(&home).unwrap();
    let linked = create_site(SiteInput {
      name: Some("linked fixture".to_owned()),
      domain: Some("linked.test".to_owned()),
      project_path: root.clone(),
      document_root: None,
      php_version: None,
      upstream_response_timeout_seconds: None,
    })
    .unwrap();
    repository.insert(&linked).unwrap();
    *state.sites.lock().await = repository;
    let initial = sync_home_sites(&state).await.unwrap();
    let observer = rusqlite::Connection::open(state.paths.database()).unwrap();
    observer.execute_batch("CREATE TABLE scan_writes (operation TEXT NOT NULL);
      CREATE TRIGGER scan_insert AFTER INSERT ON sites BEGIN INSERT INTO scan_writes VALUES ('insert'); END;
      CREATE TRIGGER scan_delete AFTER DELETE ON sites BEGIN INSERT INTO scan_writes VALUES ('delete'); END;
      CREATE TRIGGER scan_setting AFTER UPDATE ON app_settings BEGIN INSERT INTO scan_writes VALUES ('setting'); END;")
      .unwrap();
    for _ in 0..10 {
      assert_eq!(sync_home_sites(&state).await.unwrap(), initial);
    }
    let writes: u64 = observer
      .query_row("SELECT COUNT(*) FROM scan_writes", [], |row| row.get(0))
      .unwrap();
    std::fs::create_dir(home.join("new-project")).unwrap();
    std::fs::remove_dir(home.join("project-0")).unwrap();
    let changed = sync_home_sites(&state).await.unwrap();
    assert!(changed.iter().any(|site| site == &linked));
    assert!(changed.iter().any(|site| site.domain == "new-project.test"));
    assert!(!changed.iter().any(|site| site.domain == "project-0.test"));
    let changes: u64 = observer
      .query_row("SELECT COUNT(*) FROM scan_writes", [], |row| row.get(0))
      .unwrap();
    assert!(changes > writes);
    drop(observer);
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(
      writes, 0,
      "unchanged Site Home scans must not rewrite persisted rows"
    );
  }

  #[test]
  fn reinstalling_an_older_php_patch_checks_its_own_service() {
    let (root, state) = isolated_agent_state();
    let runtimes = &state.paths.runtimes;
    for version in ["8.4.27", "8.4.29"] {
      let binary = php_runtime_binary(runtimes, version);
      std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
      std::fs::write(binary, "fixture").unwrap();
    }
    let service = |v: &str| php_install_service_version(runtimes, v.parse().unwrap()).to_string();
    assert_eq!(service("8.4.27"), "8.4.27");
    assert_eq!(service("8.4.29"), "8.4");
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn only_the_selected_php_patch_counts_sites_and_unused_patches_can_be_removed() {
    let (root, state) = isolated_agent_state();
    let runtimes = &state.paths.runtimes;
    for version in ["8.2.9", "8.2.33", "8.2.35", "8.2.37"] {
      let binary = php_runtime_binary(runtimes, version);
      std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
      std::fs::write(binary, "fixture").unwrap();
    }
    std::fs::create_dir_all(runtimes.join("php/8.2.99")).unwrap();
    set_active_version(runtimes, "php", "8.2.35").unwrap();
    let site = create_site(SiteInput {
      name: Some("patch".to_owned()),
      domain: Some("patch.test".to_owned()),
      project_path: root.clone(),
      document_root: None,
      php_version: Some("8.2".parse().unwrap()),
      upstream_response_timeout_seconds: None,
    })
    .unwrap();
    state.sites.lock().await.insert(&site).unwrap();
    let installed = php_runtime_state(&state).await.unwrap().installed;
    assert_eq!(installed.len(), 4);
    for runtime in installed {
      assert_eq!(runtime.active, runtime.version == "8.2.35");
      if runtime.version == "8.2.37" {
        assert_eq!(runtime.sites, ["patch.test"]);
      } else {
        assert!(runtime.sites.is_empty(), "{}", runtime.version);
      }
    }
    let remove = |version: &str| {
      handle_request(
        AgentRequest::RemovePhpRuntime {
          version: version.to_owned(),
        },
        &state,
      )
    };
    assert!(matches!(
      remove("8.2.33").await,
      AgentResponse::PhpRuntimeRemoved(_)
    ));
    assert!(!runtimes.join("php/8.2.33").exists());
    assert!(
      matches!(remove("8.2.35").await, AgentResponse::Error { code, .. } if code == "runtime_remove_failed")
    );
    assert!(
      matches!(remove("8.2.37").await, AgentResponse::Error { code, .. } if code == "runtime_in_use")
    );
    for version in ["8.2.35", "8.2.37"] {
      assert!(php_runtime_binary(runtimes, version).is_file());
    }
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn pinned_sites_protect_only_their_patch_and_reject_a_missing_target() {
    let (root, state) = isolated_agent_state();
    for version in ["8.2.33", "8.2.35", "8.2.37"] {
      let binary = php_runtime_binary(&state.paths.runtimes, version);
      std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
      std::fs::write(binary, "fixture").unwrap();
    }
    for (domain, version) in [("old.test", "8.2.33"), ("latest.test", "8.2")] {
      let site = create_site(SiteInput {
        name: Some(domain.into()),
        domain: Some(domain.into()),
        project_path: root.clone(),
        document_root: None,
        php_version: Some(version.parse().unwrap()),
        upstream_response_timeout_seconds: None,
      })
      .unwrap();
      state.sites.lock().await.insert(&site).unwrap();
    }
    let sites = state.sites.lock().await.list().unwrap();
    let id = sites
      .iter()
      .find(|site| site.domain == "old.test")
      .unwrap()
      .id;
    let result = handle_request(
      AgentRequest::SetSitePhp {
        site_id: id,
        php_version: Some("8.2.34".parse().unwrap()),
      },
      &state,
    )
    .await;
    assert!(matches!(result, AgentResponse::Error {code, ..} if code == "site_php_switch_failed"));
    assert_eq!(state.sites.lock().await.list().unwrap(), sites);
    let installed = php_runtime_state(&state).await.unwrap().installed;
    assert_eq!(installed[0].sites, ["latest.test"]);
    assert!(installed[1].sites.is_empty());
    assert_eq!(installed[2].sites, ["old.test"]);
    let result = handle_request(
      AgentRequest::RemovePhpRuntime {
        version: "8.2.33".into(),
      },
      &state,
    )
    .await;
    assert!(matches!(result, AgentResponse::Error {code, ..} if code == "runtime_in_use"));
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn runtime_removal_waits_for_a_failed_site_switch_to_restore_its_usage() {
    let (root, state) = isolated_agent_state();
    let runtime = state.paths.runtimes.join("php/8.2.33");
    let binary = php_runtime_binary(&state.paths.runtimes, "8.2.33");
    std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
    std::fs::write(binary, "fixture").unwrap();
    let site = create_site(SiteInput {
      name: Some("runtime race".to_owned()),
      domain: Some("runtime-race.test".to_owned()),
      project_path: root.clone(),
      document_root: None,
      php_version: Some("8.2".parse().unwrap()),
      upstream_response_timeout_seconds: None,
    })
    .unwrap();
    state.sites.lock().await.insert(&site).unwrap();
    std::fs::write(state.paths.sites.join("runtime-race.test.conf"), "original").unwrap();
    let services = state.services.lock().await;
    let change = handle_request(
      AgentRequest::SetSitePhp {
        site_id: site.id,
        php_version: Some("7.4".parse().unwrap()),
      },
      &state,
    );
    let removal = handle_request(
      AgentRequest::RemovePhpRuntime {
        version: "8.2.33".to_owned(),
      },
      &state,
    );
    tokio::pin!(change, removal);
    poll_pending(change.as_mut()).await;
    //2026.10.04 modify by codex, reason: let removal inspect the pending Site edit without depending on filesystem task timing.
    let early_removal = std::future::poll_fn(|context| {
      std::task::Poll::Ready(match std::future::Future::poll(removal.as_mut(), context) {
        std::task::Poll::Ready(response) => Some(response),
        std::task::Poll::Pending => None,
      })
    })
    .await;
    drop(services);
    let (changed, removed) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
      let changed = change.await;
      let removed = match early_removal {
        Some(response) => response,
        None => removal.await,
      };
      (changed, removed)
    })
    .await
    .unwrap();
    let registered = state.sites.lock().await.list().unwrap();
    let runtime_exists = runtime.is_dir();
    assert!(
      matches!(changed, AgentResponse::Error { code, .. } if code == "site_php_switch_failed")
    );
    assert_eq!(registered, vec![site.clone()]);
    assert!(
      runtime_exists,
      "rollback must not leave a Site pointing to a removed Runtime"
    );
    assert!(matches!(removed, AgentResponse::Error { code, .. } if code == "runtime_in_use"));
    assert!(matches!(
      handle_request(
        AgentRequest::SetSitePhp {
          site_id: site.id,
          php_version: None,
        },
        &state,
      )
      .await,
      AgentResponse::SitePhpChanged(_)
    ));
    assert!(matches!(
      handle_request(
        AgentRequest::RemovePhpRuntime {
          version: "8.2.33".to_owned(),
        },
        &state,
      )
      .await,
      AgentResponse::PhpRuntimeRemoved(_)
    ));
    assert!(!runtime.exists(), "an unused Runtime must remain removable");
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn shutdown_prevents_a_proxy_listener_from_restarting() {
    let (root, state) = isolated_agent_state();
    let upstream = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let reservation = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = reservation.local_addr().unwrap().port();
    drop(reservation);
    let connection_id = "shutdown-fixture".to_owned();
    let added = handle_request(
      AgentRequest::AddProxyConnection(fabdev_core::ProxyConnectionInput {
        secured: false,
        https_port: None,
        id: connection_id.clone(),
        domain: "shutdown-fixture.test".to_owned(),
        listen_port: port,
        target: format!("http://{}", upstream.local_addr().unwrap()),
        allowed_origins: Vec::new(),
        upstream_response_timeout_seconds: None,
      }),
      &state,
    )
    .await;
    assert!(matches!(added, AgentResponse::ProxyManager(_)));
    assert!(matches!(
      handle_request(
        AgentRequest::StartProxyConnection {
          connection_id: connection_id.clone(),
        },
        &state,
      )
      .await,
      AgentResponse::ProxyManager(_)
    ));
    let download = runtime_task_fixture(RuntimeUpdateOperationStatus::Downloading);
    let operation_id = download.snapshot().operation_id;
    state
      .runtime_updates
      .operations
      .lock()
      .await
      .insert(operation_id, Arc::clone(&download));
    let blocked_pid = state.paths.services.join("nginx/nginx.pid");
    std::fs::create_dir_all(&blocked_pid).unwrap();
    assert!(matches!(
      handle_request(AgentRequest::Shutdown, &state).await,
      AgentResponse::Error { .. }
    ));
    std::fs::remove_dir(&blocked_pid).unwrap();
    assert_eq!(
      download.snapshot().status,
      RuntimeUpdateOperationStatus::Downloading
    );
    assert!(!*state.runtime_updates.shutting_down.borrow());
    assert!(matches!(
      handle_request(
        AgentRequest::StartProxyConnection {
          connection_id: connection_id.clone(),
        },
        &state,
      )
      .await,
      AgentResponse::ProxyManager(_)
    ));
    assert_eq!(
      state.proxy_manager.lock().await.running_ids(),
      vec![connection_id.clone()]
    );
    assert!(matches!(
      handle_request(AgentRequest::Shutdown, &state).await,
      AgentResponse::Stopped
    ));
    assert_eq!(
      download.snapshot().status,
      RuntimeUpdateOperationStatus::Cancelled
    );
    let restarted = handle_request(
      AgentRequest::StartProxyConnection {
        connection_id: connection_id.clone(),
      },
      &state,
    )
    .await;
    let running = state.proxy_manager.lock().await.running_ids();
    let saved = state.sites.lock().await.proxy_running_ids().unwrap();
    state.proxy_manager.lock().await.stop_all().await;
    let reusable = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    drop(reusable);
    drop(upstream);
    std::fs::remove_dir_all(root).unwrap();
    assert!(
      running.is_empty(),
      "a stopped Agent must not restart its Proxy listener"
    );
    assert!(
      matches!(restarted, AgentResponse::Error { code, .. } if code == "agent_shutting_down")
    );
    assert_eq!(
      saved,
      vec![connection_id],
      "shutdown must retain the user's startup preference"
    );
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn runtime_selection_cannot_change_after_successful_shutdown() {
    let (root, state) = isolated_agent_state();
    for version in ["8.2.33", "8.4.24"] {
      std::fs::create_dir_all(state.paths.runtimes.join("php").join(version)).unwrap();
    }
    set_active_version(&state.paths.runtimes, "php", "8.2.33").unwrap();
    assert!(matches!(
      handle_request(AgentRequest::Shutdown, &state).await,
      AgentResponse::Stopped
    ));
    let switched = handle_request(
      AgentRequest::SetGlobalPhp {
        version: "8.4.24".to_owned(),
      },
      &state,
    )
    .await;
    let selected = active_version(&state.paths.runtimes, "php").unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(selected.as_deref(), Some("8.2.33"));
    assert!(matches!(switched, AgentResponse::Error { code, .. } if code == "agent_shutting_down"));
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn concurrent_site_changes_do_not_overwrite_a_successful_change_during_rollback() {
    let (root, state) = isolated_agent_state();
    let site = create_site(SiteInput {
      name: Some("concurrent fixture".to_owned()),
      domain: Some("concurrent.test".to_owned()),
      project_path: root.clone(),
      document_root: None,
      php_version: Some("8.2".parse().unwrap()),
      upstream_response_timeout_seconds: None,
    })
    .unwrap();
    state.sites.lock().await.insert(&site).unwrap();
    std::fs::write(
      state.paths.sites.join("concurrent.test.conf"),
      "original configuration",
    )
    .unwrap();
    let services = state.services.lock().await;
    let failed = handle_request(
      AgentRequest::SetSitePhp {
        site_id: site.id,
        php_version: Some("7.4".parse().unwrap()),
      },
      &state,
    );
    let successful = handle_request(
      AgentRequest::SetSitePhp {
        site_id: site.id,
        php_version: None,
      },
      &state,
    );
    tokio::pin!(failed, successful);
    //2026.10.04 modify by codex, reason: force both requests to overlap without scheduler timing or real services.
    poll_pending(failed.as_mut()).await;
    poll_pending(successful.as_mut()).await;
    drop(services);
    let (failed, successful) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
      tokio::join!(failed, successful)
    })
    .await
    .unwrap();
    assert!(
      matches!(failed, AgentResponse::Error { code, .. } if code == "site_php_switch_failed")
    );
    let AgentResponse::SitePhpChanged(updated) = successful else {
      panic!("expected static Site change to succeed: {successful:?}");
    };
    let registered = state.sites.lock().await.list().unwrap();
    let configuration =
      std::fs::read_to_string(state.paths.sites.join("concurrent.test.conf")).unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(updated.php_version.is_none());
    assert!(!configuration.contains("fastcgi_pass"));
    assert_eq!(registered, vec![updated]);
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn concurrent_site_edit_uses_the_committed_php_setting_after_a_failed_switch() {
    let (root, state) = isolated_agent_state();
    let response = handle_request(
      AgentRequest::AddSite(SiteInput {
        name: Some("static fixture".to_owned()),
        domain: Some("static.test".to_owned()),
        project_path: root.clone(),
        document_root: None,
        php_version: None,
        upstream_response_timeout_seconds: None,
      }),
      &state,
    )
    .await;
    let AgentResponse::SiteAdded(site) = response else {
      panic!("unable to create static fixture: {response:?}");
    };
    let services = state.services.lock().await;
    let failed = handle_request(
      AgentRequest::SetSitePhp {
        site_id: site.id,
        php_version: Some("7.4".parse().unwrap()),
      },
      &state,
    );
    let edited = handle_request(
      AgentRequest::UpdateSite {
        site_id: site.id,
        input: fabdev_core::SiteEditInput {
          name: "renamed fixture".to_owned(),
          domain: "renamed.test".to_owned(),
          project_path: root.clone(),
          document_root: None,
          upstream_response_timeout_seconds: Some(180),
        },
      },
      &state,
    );
    tokio::pin!(failed, edited);
    poll_pending(failed.as_mut()).await;
    poll_pending(edited.as_mut()).await;
    drop(services);
    let (failed, edited) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
      tokio::join!(failed, edited)
    })
    .await
    .unwrap();
    assert!(matches!(failed, AgentResponse::Error { .. }));
    let AgentResponse::SiteUpdated(updated) = edited else {
      panic!("unrelated edit must not inherit the rejected PHP version: {edited:?}");
    };
    assert!(updated.php_version.is_none());
    assert_eq!(state.sites.lock().await.list().unwrap(), vec![updated]);
    assert!(!state.paths.sites.join("static.test.conf").exists());
    let config = std::fs::read_to_string(state.paths.sites.join("renamed.test.conf")).unwrap();
    assert!(config.contains("server_name renamed.test;"));
    assert!(!config.contains("fastcgi_pass"));
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn lifecycle_operations_do_not_block_ping_status_or_download_cancellation() {
    let (root, state) = isolated_agent_state();
    let download = runtime_task_fixture(RuntimeUpdateOperationStatus::Downloading);
    let operation_id = download.snapshot().operation_id;
    state
      .runtime_updates
      .operations
      .lock()
      .await
      .insert(operation_id, Arc::clone(&download));
    let operation = state.lifecycle_operations.lock().await;
    for request in [
      AgentRequest::Ping,
      AgentRequest::GetStatus,
      AgentRequest::GetRuntimeUpdateOperation { operation_id },
      AgentRequest::CancelRuntimeDownload { operation_id },
    ] {
      let response = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        handle_request(request, &state),
      )
      .await
      .unwrap();
      assert!(matches!(
        response,
        AgentResponse::Pong { .. }
          | AgentResponse::Status(_)
          | AgentResponse::RuntimeUpdateOperation(_)
      ));
    }
    assert!(download.is_cancelled());
    assert_eq!(
      download.snapshot().status,
      RuntimeUpdateOperationStatus::Cancelled
    );
    drop(operation);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn failed_shutdown_keeps_site_operations_available_for_retry() {
    let (root, state) = isolated_agent_state();
    let blocked_pid = state.paths.services.join("nginx/nginx.pid");
    std::fs::create_dir_all(&blocked_pid).unwrap();
    let failed = handle_request(AgentRequest::Shutdown, &state).await;
    assert!(matches!(failed, AgentResponse::Error { .. }));
    std::fs::remove_dir(&blocked_pid).unwrap();
    let added = handle_request(
      AgentRequest::AddSite(SiteInput {
        name: Some("retry fixture".to_owned()),
        domain: Some("retry.test".to_owned()),
        project_path: root.clone(),
        document_root: None,
        php_version: None,
        upstream_response_timeout_seconds: None,
      }),
      &state,
    )
    .await;
    assert!(matches!(added, AgentResponse::SiteAdded(_)));
    assert!(matches!(
      handle_request(AgentRequest::Shutdown, &state).await,
      AgentResponse::Stopped
    ));
    assert!(matches!(
      handle_request(AgentRequest::Shutdown, &state).await,
      AgentResponse::Stopped
    ));
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn queued_site_changes_do_not_run_after_successful_shutdown() {
    let (root, state) = isolated_agent_state();
    let operation = state.lifecycle_operations.lock().await;
    let shutdown = handle_request(AgentRequest::Shutdown, &state);
    let addition = handle_request(
      AgentRequest::AddSite(SiteInput {
        name: Some("late fixture".to_owned()),
        domain: Some("late.test".to_owned()),
        project_path: root.clone(),
        document_root: None,
        php_version: None,
        upstream_response_timeout_seconds: None,
      }),
      &state,
    );
    tokio::pin!(shutdown, addition);
    poll_pending(shutdown.as_mut()).await;
    poll_pending(addition.as_mut()).await;
    drop(operation);
    let (shutdown, addition) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
      tokio::join!(shutdown, addition)
    })
    .await
    .unwrap();
    let sites = state.sites.lock().await.list().unwrap();
    let config_exists = state.paths.sites.join("late.test.conf").exists();
    std::fs::remove_dir_all(root).unwrap();
    assert!(matches!(shutdown, AgentResponse::Stopped));
    assert!(matches!(addition, AgentResponse::Error { code, .. } if code == "agent_shutting_down"));
    assert!(sites.is_empty());
    assert!(!config_exists);
  }

  #[tokio::test]
  async fn log_maintenance_survives_an_unreadable_log_directory() {
    let (root, state) = isolated_agent_state();
    std::fs::remove_dir(&state.paths.logs).unwrap();
    std::fs::write(&state.paths.logs, "not a directory").unwrap();
    {
      let maintenance = maintain_logs(&state);
      tokio::pin!(maintenance);
      tokio::select! {
        biased;
        () = &mut maintenance => panic!("a rotation error must not stop maintenance"),
        () = tokio::time::sleep(std::time::Duration::from_millis(10)) => {}
      }
      assert!(
        state.services.lock().await.rotate_logs_if_due().is_ok(),
        "maintenance must have attempted the initial rotation before the throttled check"
      );
      assert!(matches!(
        handle_request(AgentRequest::Ping, &state).await,
        AgentResponse::Pong { .. }
      ));
    }
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn waiting_log_maintenance_does_not_block_ipc_or_agent_shutdown() {
    let (root, state) = isolated_agent_state();
    let services = state.services.lock().await;
    let server = tokio::spawn(serve(state.paths.agent_endpoint(), Arc::clone(&state)));
    let response = tokio::time::timeout(std::time::Duration::from_secs(2), async {
      while !state.paths.agent_socket().exists() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
      }
      let mut client = UnixStream::connect(state.paths.agent_socket())
        .await
        .unwrap();
      client.write_all(b"{\"type\":\"ping\"}\n").await.unwrap();
      let mut lines = BufReader::new(client).lines();
      let response = lines.next_line().await.unwrap().unwrap();
      serde_json::from_str::<AgentResponse>(&response).unwrap()
    })
    .await;
    state.shutdown.notify_one();
    tokio::time::timeout(std::time::Duration::from_secs(2), server)
      .await
      .unwrap()
      .unwrap()
      .unwrap();
    drop(services);
    assert!(matches!(response.unwrap(), AgentResponse::Pong { .. }));
    assert!(!state.paths.agent_socket().exists());
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn idle_agent_rotates_logs_without_status_requests() {
    let (root, state) = isolated_agent_state();
    let log = state.paths.logs.join("nginx-access.log");
    let size = 20 * 1024 * 1024;
    std::fs::File::create(&log).unwrap().set_len(size).unwrap();
    let endpoint = state.paths.agent_endpoint();
    let server = tokio::spawn(serve(endpoint, Arc::clone(&state)));
    let rotated = tokio::time::timeout(std::time::Duration::from_secs(2), async {
      while std::fs::metadata(&log).unwrap().len() != 0 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
      }
    })
    .await;
    state.shutdown.notify_one();
    tokio::time::timeout(std::time::Duration::from_secs(2), server)
      .await
      .unwrap()
      .unwrap()
      .unwrap();
    let archive_size =
      std::fs::metadata(state.paths.logs.join("nginx-access.log.1")).map(|value| value.len());
    let socket_removed = !state.paths.agent_socket().exists();
    std::fs::remove_dir_all(root).unwrap();
    assert!(
      rotated.is_ok(),
      "an idle Agent must rotate logs without Desktop polling"
    );
    assert_eq!(archive_size.unwrap(), size);
    assert!(socket_removed);
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn static_site_lifecycle_preserves_config_after_rejected_php_switch() {
    async fn request(state: &AgentState, request: AgentRequest) -> AgentResponse {
      tokio::time::timeout(
        std::time::Duration::from_secs(2),
        handle_request(request, state),
      )
      .await
      .expect("Site operation must complete")
    }

    let root = std::env::temp_dir().join(format!("fabdev-static-site-flow-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    paths.ensure().unwrap();
    let project = root.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let index = project.join("index.html");
    std::fs::write(&index, "original project content").unwrap();
    let state = AgentState {
      paths: paths.clone(),
      lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
      sites: Mutex::new(SiteRepository::in_memory().unwrap()),
      services: Mutex::new(ServiceSupervisor::new(
        paths.clone(),
        RuntimePaths::from_runtime_root(&paths.runtimes),
        ServicePorts {
          dns: 53535,
          http: 8080,
          https: 8443,
          mariadb: 3306,
        },
      )),
      lan_share: Mutex::new(LanShareState::new()),
      proxy_manager: Mutex::new(ProxyManager::new(Vec::new()).unwrap()),
      runtime_updates: RuntimeUpdateManager::default(),
      shutdown: Arc::new(Notify::new()),
    };
    let added = request(
      &state,
      AgentRequest::AddSite(SiteInput {
        name: Some("static fixture".to_owned()),
        domain: Some("static-fixture.test".to_owned()),
        project_path: project.clone(),
        document_root: None,
        php_version: None,
        upstream_response_timeout_seconds: None,
      }),
    )
    .await;
    let AgentResponse::SiteAdded(site) = added else {
      panic!("static Site addition failed: {added:?}");
    };
    let original_config = paths.sites.join("static-fixture.test.conf");
    assert!(std::fs::read_to_string(&original_config)
      .unwrap()
      .contains("server_name static-fixture.test;"));

    let edited = request(
      &state,
      AgentRequest::UpdateSite {
        site_id: site.id,
        input: fabdev_core::SiteEditInput {
          name: "edited fixture".to_owned(),
          domain: "edited-fixture.test".to_owned(),
          project_path: project,
          document_root: None,
          upstream_response_timeout_seconds: Some(180),
        },
      },
    )
    .await;
    let AgentResponse::SiteUpdated(updated) = edited else {
      panic!("Site edit failed: {edited:?}");
    };
    assert_eq!(updated.id, site.id);
    assert_eq!(updated.upstream_response_timeout_seconds, 180);
    assert!(!original_config.exists());
    let config = paths.sites.join("edited-fixture.test.conf");
    let before = std::fs::read(&config).unwrap();
    assert!(String::from_utf8_lossy(&before).contains("server_name edited-fixture.test;"));

    let rejected = request(
      &state,
      AgentRequest::SetSitePhp {
        site_id: site.id,
        php_version: Some("8.2".parse().unwrap()),
      },
    )
    .await;
    assert!(
      matches!(rejected, AgentResponse::Error { code, .. } if code == "site_php_switch_failed")
    );
    assert_eq!(
      state.sites.lock().await.list().unwrap(),
      vec![updated.clone()]
    );
    assert_eq!(std::fs::read(&config).unwrap(), before);
    assert!(matches!(
      request(&state, AgentRequest::GetStatus).await,
      AgentResponse::Status(_)
    ));

    let removed = request(&state, AgentRequest::RemoveSite { site_id: site.id }).await;
    assert!(matches!(removed, AgentResponse::SiteRemoved(removed) if removed == updated));
    assert!(state.sites.lock().await.list().unwrap().is_empty());
    assert!(!config.exists());
    assert_eq!(
      std::fs::read_to_string(index).unwrap(),
      "original project content"
    );
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn proxy_save_failure_rolls_back_https_routes_without_holding_the_registry_lock() {
    let (root, state) = isolated_agent_state();
    *state.sites.lock().await = SiteRepository::open(state.paths.database()).unwrap();
    let observer = rusqlite::Connection::open(state.paths.database()).unwrap();
    observer
      .execute_batch(
        "CREATE TRIGGER deny_proxy_save BEFORE INSERT ON app_settings
       WHEN NEW.key = 'proxy_connections' BEGIN SELECT RAISE(FAIL, 'proxy write denied'); END;",
      )
      .unwrap();
    let input = fabdev_core::ProxyConnectionInput {
      id: "secure".to_owned(),
      domain: "secure.test".to_owned(),
      listen_port: 3010,
      target: "http://remote.test".to_owned(),
      allowed_origins: vec![],
      secured: true,
      https_port: None,
      upstream_response_timeout_seconds: None,
    };
    let response = tokio::time::timeout(
      std::time::Duration::from_secs(2),
      handle_request(AgentRequest::AddProxyConnection(input.clone()), &state),
    )
    .await
    .expect("Proxy persistence failure must not deadlock route rollback");
    assert!(matches!(response, AgentResponse::Error { code, .. } if code == "proxy_save_failed"));
    assert!(state.proxy_manager.lock().await.connections().is_empty());
    assert!(!state
      .paths
      .services
      .join("nginx/proxies/secure.test.conf")
      .exists());
    observer
      .execute_batch("DROP TRIGGER deny_proxy_save;")
      .unwrap();
    assert!(matches!(
      handle_request(AgentRequest::AddProxyConnection(input), &state).await,
      AgentResponse::ProxyManager(_)
    ));
    assert_eq!(
      state
        .sites
        .lock()
        .await
        .proxy_connections()
        .unwrap()
        .unwrap()[0]
        .https_port,
      Some(43010)
    );
    drop(observer);
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn site_registry_read_failures_return_without_holding_the_registry_lock() {
    let mut stalled = Vec::new();
    for action in ["add", "edit", "remove", "php"] {
      let root = std::env::temp_dir().join(format!("fabdev-site-read-error-{}", Uuid::new_v4()));
      let paths = AppPaths::from_root(&root);
      paths.ensure().unwrap();
      let project = root.join("project");
      std::fs::create_dir_all(&project).unwrap();
      let site = create_site(SiteInput {
        name: Some("target".to_owned()),
        domain: Some("target.test".to_owned()),
        project_path: project.clone(),
        document_root: None,
        php_version: None,
        upstream_response_timeout_seconds: None,
      })
      .unwrap();
      let mut other = site.clone();
      other.id = Uuid::new_v4();
      other.domain = "other.test".to_owned();
      let repository = SiteRepository::open(paths.database()).unwrap();
      repository.insert(&other).unwrap();
      if action != "add" {
        repository.insert(&site).unwrap();
      }
      let database = rusqlite::Connection::open(paths.database()).unwrap();
      let event = match action {
        "add" => "INSERT",
        "remove" => "DELETE",
        _ => "UPDATE",
      };
      let row = if action == "remove" { "OLD" } else { "NEW" };
      database
        .execute_batch(&format!(
          "CREATE TRIGGER invalidate_site_read AFTER {event} ON sites
         WHEN {row}.domain = 'target.test'
         BEGIN UPDATE sites SET php_version = 'invalid' WHERE domain = 'other.test'; END;"
        ))
        .unwrap();
      let state = AgentState {
        paths: paths.clone(),
        lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
        sites: Mutex::new(repository),
        services: Mutex::new(ServiceSupervisor::new(
          paths.clone(),
          RuntimePaths::from_runtime_root(&paths.runtimes),
          ServicePorts {
            dns: 53535,
            http: 8080,
            https: 8443,
            mariadb: 3306,
          },
        )),
        lan_share: Mutex::new(LanShareState::new()),
        proxy_manager: Mutex::new(ProxyManager::new(Vec::new()).unwrap()),
        runtime_updates: RuntimeUpdateManager::default(),
        shutdown: Arc::new(Notify::new()),
      };
      let request = match action {
        "add" => AgentRequest::AddSite(SiteInput {
          name: Some("target".to_owned()),
          domain: Some("target.test".to_owned()),
          project_path: project.clone(),
          document_root: None,
          php_version: None,
          upstream_response_timeout_seconds: None,
        }),
        "edit" => AgentRequest::UpdateSite {
          site_id: site.id,
          input: fabdev_core::SiteEditInput {
            name: "edited".to_owned(),
            domain: site.domain.clone(),
            project_path: project,
            document_root: None,
            upstream_response_timeout_seconds: None,
          },
        },
        "remove" => AgentRequest::RemoveSite { site_id: site.id },
        _ => AgentRequest::SetSitePhp {
          site_id: site.id,
          php_version: Some("8.2".parse().unwrap()),
        },
      };
      let response = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        handle_request(request, &state),
      )
      .await;
      match response {
        Err(_) => stalled.push(action),
        Ok(response) => {
          assert!(matches!(response, AgentResponse::Error { message, .. }
            if message.contains("invalid PHP version in database")));
        }
      }
      database.execute_batch("DROP TRIGGER invalidate_site_read; UPDATE sites SET php_version = '-' WHERE domain = 'other.test';").unwrap();
      let repository_access =
        tokio::time::timeout(std::time::Duration::from_secs(1), state.sites.lock())
          .await
          .unwrap();
      assert!(repository_access.list().is_ok());
      drop(repository_access);
      drop(state);
      drop(database);
      std::fs::remove_dir_all(root).unwrap();
    }
    assert!(
      stalled.is_empty(),
      "Site failure handlers stalled: {stalled:?}"
    );
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn site_removal_failure_returns_and_allows_retry() {
    let root = std::env::temp_dir().join(format!("fabdev-remove-site-error-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    paths.ensure().unwrap();
    let project = root.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let site = create_site(SiteInput {
      name: Some("removal fixture".to_owned()),
      domain: Some("removal-fixture.test".to_owned()),
      project_path: project,
      document_root: None,
      php_version: None,
      upstream_response_timeout_seconds: None,
    })
    .unwrap();
    let repository = SiteRepository::in_memory().unwrap();
    repository.insert(&site).unwrap();
    let state = AgentState {
      paths: paths.clone(),
      lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
      sites: Mutex::new(repository),
      services: Mutex::new(ServiceSupervisor::new(
        paths.clone(),
        RuntimePaths::from_runtime_root(&paths.runtimes),
        ServicePorts {
          dns: 53535,
          http: 8080,
          https: 8443,
          mariadb: 3306,
        },
      )),
      lan_share: Mutex::new(LanShareState::new()),
      proxy_manager: Mutex::new(ProxyManager::new(Vec::new()).unwrap()),
      runtime_updates: RuntimeUpdateManager::default(),
      shutdown: Arc::new(Notify::new()),
    };
    let config = paths.sites.join("removal-fixture.test.conf");
    std::fs::create_dir_all(&config).unwrap();
    let response = tokio::time::timeout(
      std::time::Duration::from_secs(2),
      handle_request(AgentRequest::RemoveSite { site_id: site.id }, &state),
    )
    .await;
    if response.is_err() {
      drop(state);
      std::fs::remove_dir_all(root).unwrap();
      panic!("Site removal failure must return instead of reacquiring the held services lock");
    }
    assert!(matches!(response.unwrap(), AgentResponse::Error { .. }));
    assert_eq!(state.sites.lock().await.list().unwrap(), vec![site.clone()]);
    let status = tokio::time::timeout(
      std::time::Duration::from_secs(2),
      handle_request(AgentRequest::GetStatus, &state),
    )
    .await
    .unwrap();
    assert!(matches!(status, AgentResponse::Status(_)));
    std::fs::remove_dir(&config).unwrap();
    std::fs::write(&config, "fixture config\n").unwrap();
    let retry = tokio::time::timeout(
      std::time::Duration::from_secs(2),
      handle_request(AgentRequest::RemoveSite { site_id: site.id }, &state),
    )
    .await
    .unwrap();
    assert!(matches!(retry, AgentResponse::SiteRemoved(_)));
    assert!(state.sites.lock().await.list().unwrap().is_empty());
    assert!(!config.exists());
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn continues_cleanup_when_share_stop_fails() {
    let cleaned = AtomicBool::new(false);
    let result = stop_with_cleanup(async { bail!("share task failed") }, async {
      cleaned.store(true, Ordering::SeqCst);
      Ok(())
    })
    .await;
    assert!(cleaned.load(Ordering::SeqCst));
    assert!(result
      .unwrap_err()
      .to_string()
      .contains("share task failed"));
  }

  #[tokio::test]
  async fn reports_both_stop_failures_after_attempting_cleanup() {
    let error = stop_with_cleanup(async { bail!("share task failed") }, async {
      bail!("PHP process failed to stop")
    })
    .await
    .unwrap_err();
    let message = error.to_string();
    assert!(message.contains("share task failed"));
    assert!(message.contains("PHP process failed to stop"));
  }

  #[tokio::test]
  async fn stops_in_order_and_reports_service_only_failure() {
    let shared_stopped = AtomicBool::new(false);
    let error = stop_with_cleanup(
      async {
        shared_stopped.store(true, Ordering::SeqCst);
        Ok(())
      },
      async {
        assert!(shared_stopped.load(Ordering::SeqCst));
        bail!("service stop failed")
      },
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("service stop failed"));
    stop_with_cleanup(async { Ok(()) }, async { Ok(()) })
      .await
      .unwrap();
  }

  fn runtime_task_fixture(status: RuntimeUpdateOperationStatus) -> Arc<RuntimeDownloadTask> {
    Arc::new(RuntimeDownloadTask::new(RuntimeUpdateOperation {
      operation_id: Uuid::new_v4(),
      status,
      name: "php".to_owned(),
      version: "8.4.24".to_owned(),
      platform: "macos".to_owned(),
      architecture: "arm64".to_owned(),
      file_name: "fixture.tar.gz".to_owned(),
      bytes_downloaded: 0,
      total_bytes: 100,
      sha256: "a".repeat(64),
      error: None,
    }))
  }

  fn runtime_artifact_fixture(task: &RuntimeDownloadTask) -> RuntimeUpdateArtifact {
    let operation = task.snapshot();
    RuntimeUpdateArtifact {
      name: operation.name,
      version: operation.version,
      platform: operation.platform,
      architecture: operation.architecture,
      file_name: operation.file_name,
      size: operation.total_bytes,
      sha256: operation.sha256,
      minimum_os_version: "13.0".to_owned(),
      unsigned_community_build: true,
      installed: false,
      package_update_available: false,
      active_version: None,
    }
  }

  #[tokio::test]
  async fn shutdown_rejects_download_admission_already_waiting_for_the_registry() {
    let manager = RuntimeUpdateManager::default();
    let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    let registry = manager.operations.lock().await;
    let stopping = manager.shutdown();
    let cache = std::env::temp_dir().join(format!("fabdev-admission-shutdown-{}", Uuid::new_v4()));
    let starting = manager.start(cache, runtime_artifact_fixture(&task));
    tokio::pin!(stopping, starting);
    poll_pending(stopping.as_mut()).await;
    poll_pending(starting.as_mut()).await;
    drop(registry);
    let ((), result) = tokio::time::timeout(std::time::Duration::from_secs(1), async {
      tokio::join!(stopping, starting)
    })
    .await
    .unwrap();
    assert!(result.unwrap_err().to_string().contains("shutting down"));
    assert!(manager.operations.lock().await.is_empty());
  }

  #[tokio::test]
  async fn shutdown_prevents_new_download_registration_across_manager_clones() {
    let manager = RuntimeUpdateManager::default();
    let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    manager.clone().shutdown().await;
    let cache = std::env::temp_dir().join(format!("fabdev-download-shutdown-{}", Uuid::new_v4()));
    let result = manager.start(cache, runtime_artifact_fixture(&task)).await;
    let registered = manager.operations.lock().await.len();
    assert!(
      result.is_err(),
      "shutdown must reject a new download instead of queuing it"
    );
    assert_eq!(registered, 0);
  }

  #[tokio::test]
  async fn shutdown_interrupts_download_retries_waiting_for_cancelled_cleanup() {
    let manager = RuntimeUpdateManager::default();
    let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    task.cancel().unwrap();
    let completion = RuntimeDownloadCompletion(Arc::clone(&task));
    manager
      .operations
      .lock()
      .await
      .insert(task.snapshot().operation_id, Arc::clone(&task));
    let cache = std::env::temp_dir().join(format!("fabdev-retry-shutdown-{}", Uuid::new_v4()));
    let retry = manager.start(cache, runtime_artifact_fixture(&task));
    tokio::pin!(retry);
    poll_pending(retry.as_mut()).await;
    manager.shutdown().await;
    let result = tokio::time::timeout(std::time::Duration::from_secs(1), &mut retry).await;
    let registered = manager.operations.lock().await.len();
    drop(completion);
    let error = result
      .expect("shutdown must wake a retry before download cleanup finishes")
      .expect_err("shutdown must not admit the waiting retry");
    assert!(error.to_string().contains("shutting down"));
    assert_eq!(registered, 1);
  }

  #[tokio::test]
  async fn waits_for_cancelled_download_cleanup_before_retrying() {
    let manager = RuntimeUpdateManager::default();
    let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    task.begin_download();
    task.cancel().unwrap();
    manager
      .operations
      .lock()
      .await
      .insert(task.snapshot().operation_id, Arc::clone(&task));
    let cache = std::env::temp_dir().join(format!("fabdev-cancel-retry-{}", Uuid::new_v4()));
    let retry = tokio::time::timeout(
      std::time::Duration::from_millis(30),
      manager.start(cache, runtime_artifact_fixture(&task)),
    )
    .await;
    assert!(
      retry.is_err(),
      "retry must wait while the old download still owns the cache files"
    );
  }

  #[tokio::test]
  async fn admits_retry_after_cleanup_without_blocking_other_runtime_versions() {
    let manager = RuntimeUpdateManager::default();
    let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    task.begin_download();
    task.cancel().unwrap();
    let completion = RuntimeDownloadCompletion(Arc::clone(&task));
    manager
      .operations
      .lock()
      .await
      .insert(task.snapshot().operation_id, Arc::clone(&task));
    let cache = std::env::temp_dir().join(format!("fabdev-retry-release-{}", Uuid::new_v4()));
    let retry = manager.start(cache.clone(), runtime_artifact_fixture(&task));
    tokio::pin!(retry);
    assert!(
      tokio::time::timeout(std::time::Duration::from_millis(30), &mut retry)
        .await
        .is_err()
    );
    let mut other = runtime_artifact_fixture(&task);
    other.version = "8.4.25".to_owned();
    tokio::time::timeout(
      std::time::Duration::from_secs(1),
      manager.start(cache.clone(), other),
    )
    .await
    .unwrap()
    .unwrap();
    drop(completion);
    let started = tokio::time::timeout(std::time::Duration::from_secs(1), retry)
      .await
      .unwrap()
      .unwrap();
    assert_ne!(started.operation_id, task.snapshot().operation_id);
    let mut finished = manager
      .operations
      .lock()
      .await
      .get(&started.operation_id)
      .unwrap()
      .download_finished
      .subscribe();
    tokio::time::timeout(
      std::time::Duration::from_secs(1),
      finished.wait_for(|done| *done),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
      manager.get(started.operation_id).await.unwrap().status,
      RuntimeUpdateOperationStatus::Failed
    );
    // A missing fixture Catalog fails normally and must not prevent another attempt.
    assert!(manager
      .start(cache, runtime_artifact_fixture(&task))
      .await
      .is_ok());
  }

  #[tokio::test]
  async fn keeps_cancelled_workers_registered_until_cleanup_finishes() {
    let manager = RuntimeUpdateManager::default();
    let cancelled = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    cancelled.cancel().unwrap();
    {
      let mut operations = manager.operations.lock().await;
      operations.insert(cancelled.snapshot().operation_id, Arc::clone(&cancelled));
      for _ in 0..63 {
        let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Completed);
        operations.insert(task.snapshot().operation_id, task);
      }
    }
    let mut other = runtime_artifact_fixture(&cancelled);
    other.version = "8.4.25".to_owned();
    let cache = std::env::temp_dir().join(format!("fabdev-prune-cleanup-{}", Uuid::new_v4()));
    manager.start(cache, other).await.unwrap();
    assert!(manager.get(cancelled.snapshot().operation_id).await.is_ok());
  }

  #[test]
  fn resolves_completion_and_cancellation_under_one_state_lock() {
    let cancelled = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    cancelled.begin_download();
    cancelled.cancel().unwrap();
    assert!(cancelled.finish_download(None));
    assert_eq!(
      cancelled.snapshot().status,
      RuntimeUpdateOperationStatus::Cancelled
    );
    let verified = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    verified.begin_download();
    assert!(!verified.finish_download(None));
    assert_eq!(
      verified.snapshot().status,
      RuntimeUpdateOperationStatus::Verified
    );
    assert_eq!(
      verified.snapshot().bytes_downloaded,
      verified.snapshot().total_bytes
    );
    assert!(verified.cancel().is_err());
    let failed = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    assert!(!failed.finish_download(Some("network failed".to_owned())));
    assert_eq!(
      failed.snapshot().status,
      RuntimeUpdateOperationStatus::Failed
    );
    assert_eq!(failed.snapshot().error.as_deref(), Some("network failed"));
  }

  #[tokio::test]
  async fn releases_cleanup_waiters_when_a_worker_is_aborted() {
    let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Queued);
    let completion = RuntimeDownloadCompletion(Arc::clone(&task));
    let worker = tokio::spawn(async move {
      let _completion = completion;
      std::future::pending::<()>().await;
    });
    worker.abort();
    assert!(worker.await.unwrap_err().is_cancelled());
    assert!(*task.download_finished.borrow());
  }

  #[tokio::test]
  async fn stopping_live_share_clears_state_and_releases_the_listener() {
    let server = ShareServer::start_restricted(
      "127.0.0.1:0".parse().unwrap(),
      "127.0.0.1:1".parse().unwrap(),
      vec!["demo.test".to_owned()],
    )
    .await
    .unwrap();
    let address = server.local_addr();
    let mut state = LanShareState::new();
    state.server = Some(server);
    state.info = Some(LanShareInfo {
      host: "127.0.0.1".to_owned(),
      port: address.port(),
      sites: vec![LanShareSiteInfo {
        site_id: Uuid::new_v4(),
        domain: "demo.test".to_owned(),
      }],
    });
    state.stop().await.unwrap();
    assert!(state.server.is_none());
    assert!(state.info().is_none());
    tokio::net::TcpListener::bind(address)
      .await
      .expect("the Share listener must be released");
  }

  #[tokio::test]
  async fn retains_verified_and_installing_operations_when_pruning_history() {
    let manager = RuntimeUpdateManager::default();
    let verified = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
    let installing = runtime_task_fixture(RuntimeUpdateOperationStatus::Installing);
    {
      let mut operations = manager.operations.lock().await;
      for task in [Arc::clone(&verified), Arc::clone(&installing)] {
        operations.insert(task.snapshot().operation_id, task);
      }
      for _ in 0..62 {
        let task = runtime_task_fixture(RuntimeUpdateOperationStatus::Completed);
        operations.insert(task.snapshot().operation_id, task);
      }
    }
    let mut next = runtime_artifact_fixture(&verified);
    next.version = "8.4.25".to_owned();
    let cache = std::env::temp_dir().join(format!("fabdev-runtime-prune-{}", Uuid::new_v4()));
    manager.start(cache, next).await.unwrap();
    assert!(
      manager.get(verified.snapshot().operation_id).await.is_ok(),
      "verified packages must remain installable"
    );
    assert!(
      manager
        .get(installing.snapshot().operation_id)
        .await
        .is_ok(),
      "install completion must retain its operation"
    );
  }

  #[tokio::test]
  async fn clears_share_info_even_when_stop_fails() {
    let mut state = LanShareState::new();
    state.info = Some(LanShareInfo {
      host: "127.0.0.1".to_owned(),
      port: 18080,
      sites: vec![LanShareSiteInfo {
        site_id: Uuid::new_v4(),
        domain: "demo.test".to_owned(),
      }],
    });
    let error = state
      .stop_with(async { bail!("share task failed") })
      .await
      .unwrap_err();
    assert!(error.to_string().contains("share task failed"));
    assert!(
      state.info().is_none(),
      "stopped sharing must not leave stale site state"
    );
    state.stop().await.unwrap();
  }

  #[tokio::test]
  async fn stops_updated_mariadb_before_restoring_the_previous_runtime() {
    let running = std::cell::Cell::new(true);
    let restored = std::cell::Cell::new(false);
    restore_mariadb_after_failed_restart(
      async {
        running.set(false);
        Ok(())
      },
      || {
        assert!(
          !running.get(),
          "rollback must not replace binaries belonging to a running server"
        );
        restored.set(true);
        Ok(())
      },
      async {
        assert!(restored.get());
        running.set(true);
        Ok(())
      },
    )
    .await
    .unwrap();
    assert!(running.get(), "the previous Runtime must be restarted");
  }

  #[tokio::test]
  async fn preserves_mariadb_runtime_files_when_stop_before_rollback_fails() {
    let rolled_back = std::cell::Cell::new(false);
    let restarted = std::cell::Cell::new(false);
    let result = restore_mariadb_after_failed_restart(
      async { bail!("fixture process is still running") },
      || {
        rolled_back.set(true);
        Ok(())
      },
      async {
        restarted.set(true);
        Ok(())
      },
    )
    .await;
    assert!(
      !rolled_back.get(),
      "failed stop must preserve current files and the rollback backup"
    );
    assert!(!restarted.get());
    assert!(format!("{:#}", result.unwrap_err()).contains("fixture process is still running"));
  }

  #[tokio::test]
  async fn does_not_restart_mariadb_when_restoring_runtime_files_fails() {
    let stopped = std::cell::Cell::new(false);
    let restarted = std::cell::Cell::new(false);
    let error = restore_mariadb_after_failed_restart(
      async {
        stopped.set(true);
        Ok(())
      },
      || Err(anyhow::anyhow!("fixture backup could not be restored")),
      async {
        restarted.set(true);
        Ok(())
      },
    )
    .await
    .unwrap_err();
    assert!(stopped.get());
    assert!(!restarted.get());
    assert!(format!("{error:#}").contains("fixture backup could not be restored"));
  }

  fn runtime_identity_cache_fixture() -> (PathBuf, RuntimeUpdateOperation) {
    use sha2::{Digest, Sha256};
    let root = std::env::temp_dir().join(format!("fabdev-runtime-identity-{}", Uuid::new_v4()));
    let payload = b"payload";
    let checksum = hex::encode(Sha256::digest(payload));
    let mut release = runtime_release_fixture("php", "8.4.24", "macos", "arm64");
    release.size = payload.len() as u64;
    release.sha256 = checksum.clone();
    release.url = format!(
      "https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.4/{}",
      release.file_name.as_ref().unwrap()
    );
    release.source_verification = Some(fabdev_runtime::RuntimeSourceVerification {
      method: "pgp".to_owned(),
      fingerprint: Some("9D7F99A0CB8F05C8A6958D6256A97AF7600A39A6".to_owned()),
      upstream_sha256: "a".repeat(64),
    });
    release.archive_format = Some("tar.gz".to_owned());
    release.install_mode = Some("side-by-side".to_owned());
    release.health_check_profile = Some("php-runtime-v1".to_owned());
    let mut catalog = runtime_catalog_fixture(vec![release.clone()]).catalog;
    catalog.catalog_sequence = 2;
    let contents = serde_json::to_vec(&catalog).unwrap();
    let pending = root.join("runtime-updates/pending");
    std::fs::create_dir_all(&pending).unwrap();
    std::fs::write(
      root.join("runtime-updates/fabdev-runtime-v1.json"),
      &contents,
    )
    .unwrap();
    std::fs::write(
      root.join("runtime-updates/accepted-catalog.json"),
      serde_json::to_vec(&serde_json::json!({
        "schemaVersion": 1, "sequence": 2, "sha256": hex::encode(Sha256::digest(&contents)),
      }))
      .unwrap(),
    )
    .unwrap();
    std::fs::write(pending.join(format!("{checksum}.tar.gz")), payload).unwrap();
    let operation = RuntimeUpdateOperation {
      operation_id: Uuid::new_v4(),
      status: RuntimeUpdateOperationStatus::Verified,
      name: release.name,
      version: release.version,
      platform: release.platform,
      architecture: release.architecture,
      file_name: release.file_name.unwrap(),
      bytes_downloaded: release.size,
      total_bytes: release.size,
      sha256: checksum,
      error: None,
    };
    (root, operation)
  }

  #[tokio::test]
  async fn rejects_changed_catalog_package_before_runtime_installation() {
    let (root, mut operation) = runtime_identity_cache_fixture();
    operation.sha256 = "a".repeat(64);
    let result = verified_runtime_for_operation(&root, &operation).await;
    std::fs::remove_dir_all(root).unwrap();
    let error = result.expect_err(
      "a verified package from a changed Catalog must not replace the selected operation",
    );
    assert!(error.to_string().contains("no longer matches"));
  }

  #[tokio::test]
  async fn rejects_changed_catalog_package_before_marking_download_verified() {
    let (root, mut operation) = runtime_identity_cache_fixture();
    operation.sha256 = "a".repeat(64);
    let task = RuntimeDownloadTask::new(operation);
    let manager = RuntimeUpdateManager::default();
    let started = manager
      .start(root.clone(), runtime_artifact_fixture(&task))
      .await
      .unwrap();
    let mut finished = manager
      .operations
      .lock()
      .await
      .get(&started.operation_id)
      .unwrap()
      .download_finished
      .subscribe();
    tokio::time::timeout(
      std::time::Duration::from_secs(2),
      finished.wait_for(|done| *done),
    )
    .await
    .unwrap()
    .unwrap();
    let result = manager.get(started.operation_id).await.unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(result.status, RuntimeUpdateOperationStatus::Failed);
    assert!(result.error.unwrap().contains("no longer matches"));
  }

  #[tokio::test]
  async fn allows_matching_runtime_package_after_catalog_sequence_changes() {
    let (root, operation) = runtime_identity_cache_fixture();
    let result = verified_runtime_for_operation(&root, &operation)
      .await
      .unwrap();
    assert_eq!(result.sha256, operation.sha256);
    assert_eq!(result.catalog_sequence, 2);
    let task = RuntimeDownloadTask::new(operation);
    let manager = RuntimeUpdateManager::default();
    let started = manager
      .start(root.clone(), runtime_artifact_fixture(&task))
      .await
      .unwrap();
    let mut finished = manager
      .operations
      .lock()
      .await
      .get(&started.operation_id)
      .unwrap()
      .download_finished
      .subscribe();
    tokio::time::timeout(
      std::time::Duration::from_secs(2),
      finished.wait_for(|done| *done),
    )
    .await
    .unwrap()
    .unwrap();
    let result = manager.get(started.operation_id).await.unwrap();
    assert_eq!(result.status, RuntimeUpdateOperationStatus::Verified);
    assert_eq!(result.bytes_downloaded, result.total_bytes);
    std::fs::remove_dir_all(root).unwrap();
  }

  #[tokio::test]
  async fn rejects_overlapping_runtime_installations() {
    for next_name in ["php", "mariadb", "node"] {
      let manager = RuntimeUpdateManager::default();
      let first = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
      let next = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
      next.snapshot.lock().unwrap().name = next_name.to_owned();
      let first_id = first.snapshot().operation_id;
      let next_id = next.snapshot().operation_id;
      manager
        .operations
        .lock()
        .await
        .extend([(first_id, first), (next_id, next)]);
      manager.begin_install(first_id).await.unwrap();
      assert!(
        manager.begin_install(next_id).await.is_err(),
        "another install must not mutate shared Runtime and service state concurrently"
      );
      assert_eq!(
        manager.get(next_id).await.unwrap().status,
        RuntimeUpdateOperationStatus::Verified
      );
    }
  }

  #[tokio::test]
  async fn allows_installation_after_the_previous_install_finishes_or_fails() {
    for error in [None, Some("fixture installation failed".to_owned())] {
      let manager = RuntimeUpdateManager::default();
      let first = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
      let next = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
      let first_id = first.snapshot().operation_id;
      let next_id = next.snapshot().operation_id;
      manager
        .operations
        .lock()
        .await
        .extend([(first_id, first), (next_id, next)]);
      manager.begin_install(first_id).await.unwrap();
      manager.finish_install(first_id, error).await.unwrap();
      assert_eq!(
        manager.begin_install(next_id).await.unwrap().status,
        RuntimeUpdateOperationStatus::Installing
      );
    }
  }

  #[tokio::test]
  async fn admits_only_one_of_two_concurrent_runtime_install_requests() {
    let manager = RuntimeUpdateManager::default();
    let first = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
    let second = runtime_task_fixture(RuntimeUpdateOperationStatus::Verified);
    let first_id = first.snapshot().operation_id;
    let second_id = second.snapshot().operation_id;
    manager
      .operations
      .lock()
      .await
      .extend([(first_id, first), (second_id, second)]);
    let (first, second) = tokio::join!(
      manager.begin_install(first_id),
      manager.begin_install(second_id)
    );
    assert_ne!(
      first.is_ok(),
      second.is_ok(),
      "exactly one installation may enter the shared mutation phase"
    );
  }

  #[test]
  fn tracks_runtime_download_progress_and_cancellation() {
    let operation_id = Uuid::new_v4();
    let task = RuntimeDownloadTask::new(RuntimeUpdateOperation {
      operation_id,
      status: RuntimeUpdateOperationStatus::Queued,
      name: "php".to_owned(),
      version: "8.4.24".to_owned(),
      platform: "macos".to_owned(),
      architecture: "arm64".to_owned(),
      file_name: "php-8.4.24-macos-arm64-community.tar.gz".to_owned(),
      bytes_downloaded: 0,
      total_bytes: 100,
      sha256: "a".repeat(64),
      error: None,
    });

    assert!(task.begin_download());
    task.set_progress(25);
    assert_eq!(task.snapshot().bytes_downloaded, 25);
    assert_eq!(
      task.cancel().expect("cancel Runtime download").status,
      RuntimeUpdateOperationStatus::Cancelled
    );
    assert!(task.is_cancelled());
    assert!(task.cancel().is_err());
  }

  #[test]
  fn installs_only_after_a_verified_download() {
    let operation_id = Uuid::new_v4();
    let task = RuntimeDownloadTask::new(RuntimeUpdateOperation {
      operation_id,
      status: RuntimeUpdateOperationStatus::Verified,
      name: "php".to_owned(),
      version: "8.4.24".to_owned(),
      platform: "macos".to_owned(),
      architecture: "arm64".to_owned(),
      file_name: "php-8.4.24-macos-arm64-community.tar.gz".to_owned(),
      bytes_downloaded: 100,
      total_bytes: 100,
      sha256: "a".repeat(64),
      error: None,
    });

    assert_eq!(
      task.begin_install().expect("begin Runtime install").status,
      RuntimeUpdateOperationStatus::Installing
    );
    assert!(task.begin_install().is_err());
  }

  fn runtime_catalog_fixture(runtimes: Vec<RuntimeRelease>) -> ValidatedRuntimeCatalog {
    ValidatedRuntimeCatalog {
      catalog: fabdev_runtime::RuntimeCatalog {
        schema_version: fabdev_runtime::RUNTIME_CATALOG_SCHEMA_VERSION,
        product: fabdev_runtime::RUNTIME_CATALOG_PRODUCT.to_owned(),
        channel: fabdev_runtime::RUNTIME_CATALOG_CHANNEL.to_owned(),
        catalog_sequence: 1,
        generated_at: "2026-08-31T00:00:00Z".to_owned(),
        expires_at: "2027-02-27T00:00:00Z".to_owned(),
        unsigned_community_build: true,
        integrity: "sha256".to_owned(),
        compatibility: fabdev_runtime::RuntimeCatalogCompatibility {
          minimum_app_version: "0.1.11".to_owned(),
          minimum_agent_protocol_version: PROTOCOL_VERSION,
        },
        signature: None,
        runtimes,
      },
      sha256: "a".repeat(64),
    }
  }

  fn runtime_release_fixture(
    name: &str,
    version: &str,
    platform: &str,
    architecture: &str,
  ) -> RuntimeRelease {
    RuntimeRelease {
      name: name.to_owned(),
      version: version.to_owned(),
      platform: platform.to_owned(),
      architecture: architecture.to_owned(),
      minimum_os_version: Some(if platform == "macos" { "13.0" } else { "11.0" }.to_owned()),
      file_name: Some(format!(
        "{name}-{version}-{platform}-{architecture}-community.tar.gz"
      )),
      size: 100,
      sha256: "b".repeat(64),
      ..RuntimeRelease::default()
    }
  }

  #[test]
  fn filters_runtime_catalog_artifacts_for_the_current_desktop_target() {
    let root = std::env::temp_dir().join(format!("fabdev-agent-catalog-{}", Uuid::new_v4()));
    let (platform, architecture) = runtime_update_target().expect("read current Runtime target");
    let other_platform = if platform == "macos" {
      "windows"
    } else {
      "macos"
    };
    let other_architecture = if architecture == "arm64" {
      "x64"
    } else {
      "arm64"
    };
    let mut runtimes = Vec::new();
    for (name, version) in [
      ("php", "8.4.24"),
      ("mariadb", "12.3.2"),
      ("node", "20.20.2"),
      ("node", "24.20.0"),
    ] {
      runtimes.push(runtime_release_fixture(
        name,
        version,
        platform,
        architecture,
      ));
      runtimes.push(runtime_release_fixture(
        name,
        version,
        other_platform,
        other_architecture,
      ));
    }
    std::fs::create_dir_all(root.join("node/24.20.0")).expect("create installed Node.js fixture");
    set_active_version(&root, "node", "24.20.0").expect("set active Node.js fixture");

    let artifacts = runtime_update_artifacts(&runtime_catalog_fixture(runtimes), &root)
      .expect("build target Runtime artifacts");

    assert_eq!(artifacts.len(), 4);
    assert!(artifacts
      .iter()
      .all(|artifact| artifact.platform == platform && artifact.architecture == architecture));
    assert!(artifacts
      .iter()
      .find(|artifact| artifact.name == "node" && artifact.version == "24.20.0")
      .is_some_and(
        |artifact| artifact.installed && artifact.active_version.as_deref() == Some("24.20.0")
      ));
    std::fs::remove_dir_all(root).expect("remove Runtime Catalog fixture");
  }

  #[test]
  fn detects_a_same_version_package_replacement_after_catalog_v2_migration() {
    let root = std::env::temp_dir().join(format!(
      "fabdev-agent-catalog-replacement-{}",
      Uuid::new_v4()
    ));
    let (platform, architecture) = runtime_update_target().expect("read current Runtime target");
    std::fs::create_dir_all(root.join("php/8.4.24")).expect("create installed PHP fixture");
    let release = runtime_release_fixture("php", "8.4.24", platform, architecture);
    let mut initial_catalog = runtime_catalog_fixture(vec![release.clone()]);
    initial_catalog.catalog.schema_version = RUNTIME_CATALOG_SCHEMA_VERSION_V2;

    let initial =
      runtime_update_artifacts(&initial_catalog, &root).expect("migrate installed Runtime receipt");
    assert!(initial[0].installed);
    assert!(!initial[0].package_update_available);
    assert_eq!(
      installed_runtime_package_sha256(&root, "php", "8.4.24").expect("read migrated receipt"),
      Some("b".repeat(64))
    );

    let mut replacement = release;
    replacement.sha256 = "c".repeat(64);
    let mut replacement_catalog = runtime_catalog_fixture(vec![replacement]);
    replacement_catalog.catalog.schema_version = RUNTIME_CATALOG_SCHEMA_VERSION_V2;
    replacement_catalog.catalog.catalog_sequence = 2;
    let replacement =
      runtime_update_artifacts(&replacement_catalog, &root).expect("detect replacement package");
    assert!(replacement[0].package_update_available);
    std::fs::remove_dir_all(root).expect("remove Runtime replacement fixture");
  }

  #[test]
  fn accepts_a_catalog_without_packages_for_the_current_target() {
    let root = std::env::temp_dir().join(format!("fabdev-agent-empty-catalog-{}", Uuid::new_v4()));
    let (platform, _) = runtime_update_target().expect("read current Runtime target");
    let release = if platform == "macos" {
      runtime_release_fixture("php", "8.4.24", "windows", "x64")
    } else {
      runtime_release_fixture("php", "8.4.24", "macos", "arm64")
    };

    let artifacts = runtime_update_artifacts(&runtime_catalog_fixture(vec![release]), &root)
      .expect("accept Catalog without current target packages");

    assert!(artifacts.is_empty());
  }

  #[cfg(unix)]
  #[test]
  fn validates_fixed_staged_php_binary_paths_and_version() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("fabdev-php-health-{}", Uuid::new_v4()));
    let cli = root.join("bin/php");
    let fpm = root.join("sbin/php-fpm");
    std::fs::create_dir_all(cli.parent().expect("CLI parent")).expect("create CLI parent");
    std::fs::create_dir_all(fpm.parent().expect("FPM parent")).expect("create FPM parent");
    std::fs::write(&cli, "#!/bin/sh\nprintf 'PHP 8.4.24 (cli)\\n'\n").expect("write CLI fixture");
    std::fs::write(&fpm, "fixture").expect("write FPM fixture");
    let mut permissions = std::fs::metadata(&cli)
      .expect("read CLI metadata")
      .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&cli, permissions).expect("make CLI executable");

    validate_staged_php_runtime(&root, "8.4.24").expect("validate staged PHP");
    let error = validate_staged_php_runtime(&root, "8.4.25").expect_err("reject wrong PHP");
    assert!(matches!(error, RuntimeError::HealthCheckFailed(_)));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn rolls_back_only_the_new_online_runtime_and_restores_active_php() {
    let root = std::env::temp_dir().join(format!("fabdev-php-rollback-{}", Uuid::new_v4()));
    let runtimes = root.join("runtimes");
    let config = root.join("config/php/8.4");
    let service = root.join("services/php/8.4");
    std::fs::create_dir_all(runtimes.join("php/8.2.33")).expect("create existing Runtime");
    std::fs::create_dir_all(runtimes.join("php/8.4.24")).expect("create new Runtime");
    std::fs::create_dir_all(&config).expect("create new config");
    std::fs::create_dir_all(&service).expect("create new service config");
    set_active_version(&runtimes, "php", "8.4.24").expect("simulate changed active Runtime");

    rollback_online_php_install(
      &runtimes,
      "8.4.24",
      Some("8.2.33"),
      &config,
      false,
      &service,
      false,
    )
    .expect("roll back online Runtime");

    assert_eq!(
      active_version(&runtimes, "php").expect("read restored active Runtime"),
      Some("8.2.33".to_owned())
    );
    assert!(runtimes.join("php/8.2.33").is_dir());
    assert!(!runtimes.join("php/8.4.24").exists());
    assert!(!config.exists());
    assert!(!service.exists());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn rolls_back_mariadb_runtime_without_touching_data_config_or_logs() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-rollback-{}", Uuid::new_v4()));
    let runtimes = root.join("runtimes");
    let data = root.join("services/mariadb/data/customer.ibd");
    let config = root.join("config/mariadb/my.cnf");
    let log = root.join("logs/mariadb-process.log");
    for path in [&data, &config, &log] {
      std::fs::create_dir_all(path.parent().expect("state parent"))
        .expect("create MariaDB state directory");
      std::fs::write(path, path.to_string_lossy().as_bytes()).expect("write MariaDB state fixture");
    }
    std::fs::create_dir_all(runtimes.join("mariadb/12.2.2"))
      .expect("create previous MariaDB Runtime");
    std::fs::create_dir_all(runtimes.join("mariadb/12.3.2"))
      .expect("create updated MariaDB Runtime");
    set_active_version(&runtimes, "mariadb", "12.3.2").expect("activate updated MariaDB Runtime");

    rollback_online_runtime_install(&runtimes, "mariadb", "12.3.2", Some("12.2.2"))
      .expect("roll back MariaDB Runtime");

    assert_eq!(
      active_version(&runtimes, "mariadb").expect("read restored MariaDB Runtime"),
      Some("12.2.2".to_owned())
    );
    assert!(!runtimes.join("mariadb/12.3.2").exists());
    for path in [&data, &config, &log] {
      assert_eq!(
        std::fs::read(path).expect("read preserved MariaDB state"),
        path.to_string_lossy().as_bytes()
      );
    }
    std::fs::remove_dir_all(root).expect("remove MariaDB rollback fixture");
  }

  #[tokio::test]
  async fn removes_one_shared_site_without_stopping_the_others() {
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    let mut state = LanShareState::new();
    state.info = Some(LanShareInfo {
      host: "192.168.1.10".to_owned(),
      port: 18080,
      sites: vec![
        LanShareSiteInfo {
          site_id: first,
          domain: "site-one.test".to_owned(),
        },
        LanShareSiteInfo {
          site_id: second,
          domain: "site-two.test".to_owned(),
        },
      ],
    });

    assert!(state.contains(first));
    assert!(state.contains(second));
    let remaining = state
      .stop_site(first)
      .await
      .expect("stop one shared Site")
      .expect("keep remaining share");
    assert_eq!(remaining.sites.len(), 1);
    assert_eq!(remaining.sites[0].site_id, second);
    assert!(!state.contains(first));
    assert!(state.contains(second));
    assert!(state
      .stop_site(second)
      .await
      .expect("stop final shared Site")
      .is_none());
    assert!(state.info().is_none());
  }

  #[tokio::test]
  async fn updates_the_domain_of_an_existing_shared_site() {
    let site_id = Uuid::new_v4();
    let mut state = LanShareState::new();
    state.info = Some(LanShareInfo {
      host: "192.168.1.10".to_owned(),
      port: 18080,
      sites: vec![LanShareSiteInfo {
        site_id,
        domain: "old.test".to_owned(),
      }],
    });
    let site = Site {
      id: site_id,
      name: "ERP".to_owned(),
      domain: "new.test".to_owned(),
      project_path: "/tmp/erp".into(),
      document_root: "/tmp/erp/public".into(),
      php_version: None,
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };

    state.update_site(&site).await.expect("update shared Site");

    let info = state.info().expect("keep LAN share");
    assert_eq!(info.sites[0].site_id, site_id);
    assert_eq!(info.sites[0].domain, "new.test");
  }

  #[cfg(unix)]
  async fn shared_home_fixture() -> (PathBuf, AgentState, Site, SocketAddr) {
    let root = std::env::temp_dir().join(format!("fabdev-shared-home-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.join("data"));
    paths.ensure().unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join("shared")).unwrap();
    let repository = SiteRepository::in_memory().unwrap();
    repository.save_site_home(&home).unwrap();
    let state = AgentState {
      paths: paths.clone(),
      lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
      sites: Mutex::new(repository),
      services: Mutex::new(ServiceSupervisor::new(
        paths.clone(),
        RuntimePaths::from_runtime_root(&paths.runtimes),
        ServicePorts {
          dns: 53535,
          http: 8080,
          https: 8443,
          mariadb: 3306,
        },
      )),
      lan_share: Mutex::new(LanShareState::new()),
      proxy_manager: Mutex::new(ProxyManager::new(Vec::new()).unwrap()),
      runtime_updates: RuntimeUpdateManager::default(),
      shutdown: Arc::new(Notify::new()),
    };
    let site = sync_home_sites(&state).await.unwrap().remove(0);
    let server = ShareServer::start_restricted(
      "127.0.0.1:0".parse().unwrap(),
      "127.0.0.1:9".parse().unwrap(),
      vec![site.domain.clone()],
    )
    .await
    .unwrap();
    let address = server.local_addr();
    {
      let mut share = state.lan_share.lock().await;
      share.server = Some(server);
      share.info = Some(LanShareInfo {
        host: address.ip().to_string(),
        port: address.port(),
        sites: vec![LanShareSiteInfo {
          site_id: site.id,
          domain: site.domain.clone(),
        }],
      });
    }
    (root, state, site, address)
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn home_sync_stops_the_last_share_and_does_not_share_a_reused_domain() {
    let (root, state, site, address) = shared_home_fixture().await;
    std::fs::remove_dir(&site.project_path).unwrap();
    assert!(sync_home_sites(&state).await.unwrap().is_empty());
    assert!(state.lan_share.lock().await.info().is_none());
    let released = tokio::net::TcpListener::bind(address)
      .await
      .expect("release share port");
    drop(released);

    std::fs::create_dir(&site.project_path).unwrap();
    let replacement = sync_home_sites(&state).await.unwrap().remove(0);
    assert_eq!(replacement.domain, site.domain);
    assert_ne!(replacement.id, site.id);
    assert!(state.lan_share.lock().await.info().is_none());
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn switching_home_keeps_linked_shares_and_revokes_old_home_domains() {
    use tokio::io::AsyncReadExt;

    let (root, state, home_site, address) = shared_home_fixture().await;
    let mut linked = home_site.clone();
    linked.id = Uuid::new_v4();
    linked.domain = "linked.test".to_owned();
    linked.project_path = root.join("linked");
    linked.document_root = linked.project_path.clone();
    std::fs::create_dir(&linked.project_path).unwrap();
    state.sites.lock().await.insert(&linked).unwrap();
    {
      let mut share = state.lan_share.lock().await;
      share.info.as_mut().unwrap().sites.push(LanShareSiteInfo {
        site_id: linked.id,
        domain: linked.domain.clone(),
      });
      share
        .sync_sites(&[home_site.clone(), linked.clone()])
        .await
        .unwrap();
    }
    let new_home = root.join("new-home");
    std::fs::create_dir_all(new_home.join("shared")).unwrap();
    state.sites.lock().await.save_site_home(&new_home).unwrap();
    let sites = sync_home_sites(&state).await.unwrap();
    assert!(sites
      .iter()
      .any(|site| site.domain == home_site.domain && site.id != home_site.id));
    let share = state.lan_share.lock().await.info().unwrap();
    assert_eq!(share.port, address.port());
    assert_eq!(share.sites.len(), 1);
    assert_eq!(share.sites[0].site_id, linked.id);

    let mut client = tokio::net::TcpStream::connect(address).await.unwrap();
    client
      .write_all(
        format!(
          "GET / HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
          home_site.domain
        )
        .as_bytes(),
      )
      .await
      .unwrap();
    let mut response = String::new();
    tokio::time::timeout(
      std::time::Duration::from_secs(2),
      client.read_to_string(&mut response),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(response.starts_with("HTTP/1.1 403"));
    state.lan_share.lock().await.stop().await.unwrap();
    tokio::net::TcpListener::bind(address)
      .await
      .expect("release remaining share port");
    std::fs::remove_dir_all(root).unwrap();
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn failed_home_sync_preserves_the_previous_registry_and_share() {
    let (root, state, site, address) = shared_home_fixture().await;
    std::fs::remove_dir(&site.project_path).unwrap();
    // Force configuration preparation to fail without starting real services.
    std::fs::remove_dir_all(&state.paths.sites).unwrap();
    std::fs::write(&state.paths.sites, "not a directory").unwrap();
    assert!(sync_home_sites(&state).await.is_err());
    assert_eq!(state.sites.lock().await.list().unwrap(), vec![site.clone()]);
    let info = state.lan_share.lock().await.info().unwrap();
    assert_eq!(info.sites[0].site_id, site.id);
    assert_eq!(info.port, address.port());
    state.lan_share.lock().await.stop().await.unwrap();
    tokio::net::TcpListener::bind(address)
      .await
      .expect("release unchanged share port");
    std::fs::remove_dir_all(root).unwrap();
  }

  #[test]
  fn reports_installed_global_and_site_runtime_state() {
    let root = std::env::temp_dir().join(format!("fabdev-agent-runtime-{}", Uuid::new_v4()));
    for version in ["7.4.33", "8.2.33"] {
      let binary = php_runtime_binary(&root, version);
      std::fs::create_dir_all(binary.parent().expect("PHP binary parent"))
        .expect("create PHP fixture");
      std::fs::write(binary, "fixture").expect("write PHP fixture");
    }
    set_active_version(&root, "php", "8.2.33").expect("set active PHP");
    let sites = vec![Site {
      id: Uuid::new_v4(),
      name: "ERP".to_owned(),
      domain: "erp.test".to_owned(),
      project_path: "/tmp/erp".into(),
      document_root: "/tmp/erp/public".into(),
      php_version: Some(PhpVersion::new(8, 2)),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    }];

    let mut services = ServiceSupervisor::new(
      AppPaths::from_root(root.join("data")),
      RuntimePaths::from_runtime_root(&root),
      ServicePorts::system(),
    );
    let usage = services.php_runtime_usage(&sites).unwrap();
    let state = build_php_runtime_state(&root, usage).expect("build Runtime state");
    assert_eq!(state.global_version.as_deref(), Some("8.2.33"));
    assert_eq!(state.installed.len(), 2);
    assert_eq!(state.installed[0].sites, vec!["erp.test"]);
    assert!(state.installed[0].active);
    assert!(state.installed[1].sites.is_empty());
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn reports_optional_node_runtime_state() {
    let data_root = std::env::temp_dir().join(format!("fabdev-agent-node-{}", Uuid::new_v4()));
    let runtime_root = data_root.join("runtimes");
    let empty =
      build_node_runtime_state(&runtime_root, &data_root).expect("build empty Node.js state");
    assert_eq!(empty.active_version, None);
    assert!(empty.installed.is_empty());

    let versions = ["20.20.2", "24.20.0", "26.1.3"];
    for version in versions {
      let binary = node_runtime_binary(&runtime_root, version);
      std::fs::create_dir_all(binary.parent().expect("Node.js binary parent"))
        .expect("create Node.js fixture");
      std::fs::write(binary, "fixture").expect("write Node.js fixture");
    }
    set_active_version(&runtime_root, "node", versions[1]).expect("activate Node.js fixture");
    let installed =
      build_node_runtime_state(&runtime_root, &data_root).expect("build Node.js state");
    assert_eq!(installed.active_version.as_deref(), Some(versions[1]));
    assert_eq!(installed.installed.len(), versions.len());
    assert!(installed
      .installed
      .iter()
      .any(|runtime| { runtime.version == versions[1] && runtime.active }));
    assert!(installed
      .installed
      .iter()
      .any(|runtime| { runtime.version == versions[0] && !runtime.active }));
    std::fs::remove_dir_all(data_root).expect("remove fixture");
  }

  #[test]
  fn rejects_non_php_runtime_release() {
    let root = std::env::temp_dir().join(format!("fabdev-agent-release-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create fixture");
    let artifact = root.join("runtime.tar.gz");
    std::fs::write(&artifact, "fixture").expect("write artifact");
    let release = RuntimeRelease {
      name: "nginx".to_owned(),
      version: "1.30.4".to_owned(),
      platform: "macos".to_owned(),
      architecture: "arm64".to_owned(),
      url: "runtime.tar.gz".to_owned(),
      size: 7,
      sha256: "fixture".to_owned(),
      signature: Some("development-ad-hoc".to_owned()),
      ..RuntimeRelease::default()
    };

    let error = validate_php_release(&release, &artifact).expect_err("reject Nginx package");
    assert!(error.to_string().contains("must contain PHP"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn validates_supported_php_runtime_releases() {
    let root = std::env::temp_dir().join(format!("fabdev-php-release-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create fixture");
    let artifact = root.join("runtime.tar.gz");
    std::fs::write(&artifact, "fixture").expect("write artifact");
    for version in ["8.2.37", "8.4.24", "8.4.29", "8.5.10"] {
      let release = RuntimeRelease {
        name: "php".to_owned(),
        version: version.to_owned(),
        platform: if cfg!(target_os = "macos") {
          "macos".to_owned()
        } else {
          "windows".to_owned()
        },
        architecture: if cfg!(target_arch = "aarch64") {
          "arm64".to_owned()
        } else {
          "x64".to_owned()
        },
        url: "runtime.tar.gz".to_owned(),
        size: 7,
        sha256: "fixture".to_owned(),
        signature: Some("development-ad-hoc".to_owned()),
        ..RuntimeRelease::default()
      };

      validate_php_release(&release, &artifact).expect("accept supported PHP package");
    }
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn accepts_macos_php_patch_updates_only_for_supported_series() {
    for version in ["7.4.33", "8.2.37", "8.3.1", "8.4.29", "8.5.12"] {
      assert!(
        online_runtime_supported("php", "macos", version),
        "{version}"
      );
    }
    for version in ["8.1.1", "8.6.0", "8.2", "8.4.x", "8.4.29RC1", "8.2.37.1"] {
      assert!(
        !online_runtime_supported("php", "macos", version),
        "{version}"
      );
    }
    assert!(!online_runtime_supported("php", "linux", "8.2.37"));
  }

  #[test]
  fn supports_online_runtimes_for_both_desktop_platforms() {
    assert!(online_runtime_supported("php", "windows", "7.4.33"));
    assert!(online_runtime_supported("php", "windows", "8.2.34"));
    assert!(online_runtime_supported("php", "windows", "9.1.2"));
    assert!(!online_runtime_supported("php", "windows", "6.4.1"));
    assert!(online_runtime_supported("php", "macos", "8.4.24"));
    assert!(online_runtime_supported("php", "macos", "8.5.10"));
    assert!(!online_runtime_supported("php", "macos", "9.1.2"));
    assert!(!online_runtime_supported("php", "macos", "6.4.1"));
    assert!(online_runtime_supported("mariadb", "windows", "12.3.2"));
    assert!(online_runtime_supported("node", "windows", "20.20.2"));
    assert!(online_runtime_supported("node", "windows", "24.20.0"));
    assert!(online_runtime_supported("mariadb", "macos", "12.3.2"));
    assert!(online_runtime_supported("node", "macos", "20.20.2"));
    assert!(online_runtime_supported("node", "macos", "24.20.0"));
    assert!(!online_runtime_supported("node", "windows", "24.19"));
    assert!(!online_runtime_supported("node", "linux", "24.20.0"));
  }

  #[test]
  fn compares_runtime_minimum_macos_versions_numerically() {
    assert!(!runtime_os_version_supported(&[13, 4], "13.5"));
    assert!(runtime_os_version_supported(&[13, 5], "13.5"));
    assert!(runtime_os_version_supported(&[13, 5, 1], "13.5"));
    assert!(runtime_os_version_supported(&[14, 0], "13.5"));
    assert!(!runtime_os_version_supported(&[13, 5], "13.5.1"));
    assert!(!runtime_os_version_supported(&[13, 5], "13.x"));
  }

  #[test]
  fn rejects_invalid_numeric_os_versions() {
    assert!(parse_numeric_os_version("13.5").is_ok());
    assert!(parse_numeric_os_version("13.5.1").is_ok());
    assert!(parse_numeric_os_version("13").is_err());
    assert!(parse_numeric_os_version("13.5.1.2").is_err());
    assert!(parse_numeric_os_version("13.5-beta").is_err());
  }

  #[cfg(windows)]
  #[test]
  #[ignore = "requires the verified Windows Runtime packages built by the release workflow"]
  fn installs_real_windows_online_service_runtime_archives() {
    use sha2::{Digest, Sha256};

    let manifest_path = PathBuf::from(
      std::env::var("FABDEV_WINDOWS_RUNTIME_PACKAGE_MANIFEST")
        .expect("FABDEV_WINDOWS_RUNTIME_PACKAGE_MANIFEST must identify the package manifest"),
    );
    let package_directory = PathBuf::from(
      std::env::var("FABDEV_WINDOWS_RUNTIME_PACKAGE_DIR")
        .expect("FABDEV_WINDOWS_RUNTIME_PACKAGE_DIR must identify the package directory"),
    );
    let manifest = fabdev_runtime::read_runtime_package_manifest(&manifest_path)
      .expect("read Windows package manifest");
    let node_packages = manifest
      .packages
      .iter()
      .filter(|package| package.name == "node")
      .collect::<Vec<_>>();
    assert!(!node_packages.is_empty());
    let data_root =
      std::env::temp_dir().join(format!("fabdev-online-service-runtimes-{}", Uuid::new_v4()));
    let root = data_root.join("runtimes");

    for package in &node_packages {
      let version = package.version.as_str();
      let artifact = package_directory.join(format!(
        "{}-{}-{}-{}-community.tar.gz",
        package.name, package.version, manifest.platform, manifest.architecture
      ));
      let checksum = hex::encode(Sha256::digest(
        std::fs::read(&artifact).expect("read Windows Node.js Runtime package"),
      ));
      install_tar_gz_with_health_check(
        &artifact,
        &checksum,
        "node",
        version,
        &root,
        false,
        |staged| validate_staged_node_runtime(staged, version),
      )
      .expect("install and validate packaged Windows Node.js Runtime");
    }
    assert_eq!(
      active_version(&root, "node").expect("read inactive Node.js Runtime"),
      None
    );
    let first_node_version = node_packages
      .first()
      .expect("first Node.js package")
      .version
      .as_str();
    let last_node_version = node_packages
      .last()
      .expect("last Node.js package")
      .version
      .as_str();
    set_active_version(&root, "node", first_node_version).expect("select first Node.js package");
    let terminal = enable_terminal_node(&data_root).expect("enable terminal Node.js");
    let node_shim = terminal.bin_path.join("node.cmd");
    let first_node = std::process::Command::new("cmd.exe")
      .args(["/d", "/c"])
      .arg(&node_shim)
      .arg("--version")
      .output()
      .expect("run first Node.js shim");
    assert!(String::from_utf8_lossy(&first_node.stdout).contains(&format!("v{first_node_version}")));
    set_active_version(&root, "node", last_node_version).expect("switch Node.js package");
    let last_node = std::process::Command::new("cmd.exe")
      .args(["/d", "/c"])
      .arg(&node_shim)
      .arg("--version")
      .output()
      .expect("run last Node.js shim");
    assert!(String::from_utf8_lossy(&last_node.stdout).contains(&format!("v{last_node_version}")));
    assert_eq!(
      active_version(&root, "node").expect("read active Node.js Runtime"),
      Some(last_node_version.to_owned())
    );

    for package in manifest
      .packages
      .iter()
      .filter(|package| package.name == "mariadb")
    {
      let version = package.version.as_str();
      let mariadb_artifact = package_directory.join(format!(
        "{}-{}-{}-{}-community.tar.gz",
        package.name, package.version, manifest.platform, manifest.architecture
      ));
      let mariadb_checksum = hex::encode(Sha256::digest(
        std::fs::read(&mariadb_artifact).expect("read Windows MariaDB Runtime package"),
      ));
      install_tar_gz_with_health_check(
        &mariadb_artifact,
        &mariadb_checksum,
        "mariadb",
        version,
        &root,
        true,
        |staged| validate_staged_mariadb_runtime(staged, version),
      )
      .expect("install and validate packaged Windows MariaDB Runtime");
      assert_eq!(
        active_version(&root, "mariadb").expect("read active MariaDB Runtime"),
        Some(version.to_owned())
      );
    }
    disable_terminal_node(&data_root).expect("disable terminal Node.js");
    std::fs::remove_dir_all(data_root).expect("remove Windows Runtime fixture");
  }

  #[cfg(target_os = "macos")]
  #[test]
  #[ignore = "requires verified macOS Runtime packages built by the release preparation script"]
  fn installs_real_macos_online_runtime_archives() {
    use sha2::{Digest, Sha256};

    let packages = [
      ("php", "8.4.24", "FABDEV_MACOS_PHP_RUNTIME_PACKAGE", false),
      (
        "node",
        "20.20.2",
        "FABDEV_MACOS_NODE20_RUNTIME_PACKAGE",
        false,
      ),
      (
        "node",
        "24.20.0",
        "FABDEV_MACOS_NODE24_RUNTIME_PACKAGE",
        false,
      ),
      (
        "mariadb",
        "12.3.2",
        "FABDEV_MACOS_MARIADB_RUNTIME_PACKAGE",
        true,
      ),
    ];
    let data_root =
      std::env::temp_dir().join(format!("fabdev-online-macos-runtimes-{}", Uuid::new_v4()));
    let runtime_root = data_root.join("runtimes");

    for (name, version, variable, activate) in packages {
      let artifact = PathBuf::from(
        std::env::var(variable)
          .unwrap_or_else(|_| panic!("{variable} must identify the release package")),
      );
      let checksum = hex::encode(Sha256::digest(
        std::fs::read(&artifact).expect("read macOS Runtime package"),
      ));
      install_tar_gz_with_health_check(
        &artifact,
        &checksum,
        name,
        version,
        &runtime_root,
        activate,
        |staged| match name {
          "php" => validate_staged_php_runtime(staged, version),
          "node" => validate_staged_node_runtime(staged, version),
          "mariadb" => validate_staged_mariadb_runtime(staged, version),
          _ => unreachable!("fixed macOS Runtime fixture"),
        },
      )
      .unwrap_or_else(|error| panic!("install and validate macOS {name} {version}: {error}"));
    }

    assert_eq!(
      active_version(&runtime_root, "php").expect("read inactive PHP Runtime"),
      None
    );
    assert_eq!(
      active_version(&runtime_root, "node").expect("read inactive Node.js Runtime"),
      None
    );
    assert_eq!(
      active_version(&runtime_root, "mariadb").expect("read active MariaDB Runtime"),
      Some("12.3.2".to_owned())
    );
    std::fs::remove_dir_all(data_root).expect("remove macOS Runtime fixture");
  }

  #[cfg(target_os = "macos")]
  #[tokio::test]
  #[ignore = "requires a verified macOS PHP Runtime package"]
  async fn installs_real_macos_php_through_the_online_agent_protocol() {
    use sha2::{Digest, Sha256};

    struct FixtureDirectory(PathBuf);

    impl Drop for FixtureDirectory {
      fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
      }
    }

    let artifact = PathBuf::from(
      std::env::var("FABDEV_MACOS_PHP_RUNTIME_PACKAGE")
        .expect("FABDEV_MACOS_PHP_RUNTIME_PACKAGE must identify the release package"),
    );
    let fixture = FixtureDirectory(
      PathBuf::from("/private/tmp").join(format!("fabdev-online-php-{}", Uuid::new_v4())),
    );
    let paths = AppPaths::from_root(&fixture.0);
    paths.ensure().expect("create online PHP fixture paths");
    let file_name = artifact
      .file_name()
      .and_then(|name| name.to_str())
      .expect("PHP Runtime package must have a UTF-8 filename");
    let package_directory = artifact
      .parent()
      .expect("PHP Runtime package must have a parent directory");
    let source_manifest_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
      .join("../../resources/runtime-packages/macos-arm64.json");
    let mut package_manifest = fabdev_runtime::read_runtime_package_manifest(&source_manifest_path)
      .expect("read macOS Runtime package manifest");
    package_manifest.packages.retain(|runtime_package| {
      runtime_package.name == "php"
        && file_name
          == format!(
            "php-{}-macos-arm64-community.tar.gz",
            runtime_package.version
          )
    });
    assert_eq!(
      package_manifest.packages.len(),
      1,
      "PHP Runtime package must be declared by the macOS package manifest"
    );
    let php_version = package_manifest.packages[0].version.clone();
    let package_manifest_path = fixture.0.join("macos-arm64.json");
    std::fs::write(
      &package_manifest_path,
      serde_json::to_vec_pretty(&package_manifest).expect("serialize PHP package manifest"),
    )
    .expect("write PHP package manifest fixture");

    let catalog_contents = fabdev_runtime::generate_community_macos_catalog(
      &fabdev_runtime::CommunityMacosCatalogInput {
        release_version: "0.1.11",
        catalog_sequence: 902,
        generated_at: "2026-01-01T00:00:00Z",
        expires_at: "2099-01-01T00:00:00Z",
        minimum_app_version: env!("CARGO_PKG_VERSION"),
        package_manifest: &package_manifest_path,
        package_directory,
        now_unix_seconds: std::time::SystemTime::now()
          .duration_since(std::time::UNIX_EPOCH)
          .expect("read current time")
          .as_secs() as i64,
      },
    )
    .expect("generate real PHP Runtime Catalog");
    let catalog_sha256 = hex::encode(Sha256::digest(&catalog_contents));
    let update_root = paths.cache.join("runtime-updates");
    let pending_root = update_root.join("pending");
    std::fs::create_dir_all(&pending_root).expect("create Runtime pending cache");
    std::fs::write(
      update_root.join("fabdev-runtime-v1.json"),
      &catalog_contents,
    )
    .expect("cache accepted Runtime Catalog");
    std::fs::write(
      update_root.join("accepted-catalog.json"),
      format!("{{\n  \"sequence\": 902,\n  \"sha256\": \"{catalog_sha256}\"\n}}\n"),
    )
    .expect("cache accepted Runtime Catalog state");
    let package_sha256 = hex::encode(Sha256::digest(
      std::fs::read(&artifact).expect("read macOS PHP Runtime package"),
    ));
    let pending_package = pending_root.join(format!("{package_sha256}.tar.gz"));
    std::fs::copy(&artifact, &pending_package).expect("stage verified PHP Runtime package");

    std::fs::create_dir_all(paths.runtimes.join("php/8.2.33"))
      .expect("create existing active PHP fixture");
    set_active_version(&paths.runtimes, "php", "8.2.33").expect("set existing active PHP fixture");

    let repository = SiteRepository::open(paths.database()).expect("open Site fixture database");
    let state = AgentState {
      paths: paths.clone(),
      lifecycle_operations: Mutex::new(LifecycleOperationState::default()),
      sites: Mutex::new(repository),
      services: Mutex::new(ServiceSupervisor::new(
        paths.clone(),
        RuntimePaths::from_runtime_root(&paths.runtimes),
        ServicePorts {
          dns: 53_535,
          http: 8_080,
          https: 8_443,
          mariadb: 3_306,
        },
      )),
      lan_share: Mutex::new(LanShareState::new()),
      proxy_manager: Mutex::new(ProxyManager::new(Vec::new()).expect("create Proxy fixture")),
      runtime_updates: RuntimeUpdateManager::default(),
      shutdown: Arc::new(Notify::new()),
    };
    let artifact = cached_runtime_update_artifact(&state, "php", &php_version)
      .await
      .expect("load accepted PHP Runtime artifact");
    let operation = state
      .runtime_updates
      .start(paths.cache.clone(), artifact.clone())
      .await
      .expect("start cached PHP Runtime verification");
    let mut verified = None;
    for _ in 0..200 {
      let snapshot = state
        .runtime_updates
        .get(operation.operation_id)
        .await
        .expect("read Runtime verification progress");
      if snapshot.status == RuntimeUpdateOperationStatus::Verified {
        verified = Some(snapshot);
        break;
      }
      if snapshot.status == RuntimeUpdateOperationStatus::Failed {
        panic!("real PHP Runtime verification failed: {:?}", snapshot.error);
      }
      tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let verified = verified.expect("real PHP Runtime verification timed out");
    assert_eq!(verified.bytes_downloaded, verified.total_bytes);

    let response = handle_request(
      AgentRequest::InstallDownloadedRuntime {
        operation_id: operation.operation_id,
      },
      &state,
    )
    .await;
    let AgentResponse::RuntimeUpdateOperation(installed) = response else {
      panic!("unexpected online PHP install response: {response:?}");
    };
    assert_eq!(
      installed.status,
      RuntimeUpdateOperationStatus::Completed,
      "online PHP install failed: {:?}",
      installed.error
    );
    assert_eq!(installed.error, None);
    assert!(paths
      .runtimes
      .join("php")
      .join(&php_version)
      .join("bin/php")
      .is_file());
    assert_eq!(
      active_version(&paths.runtimes, "php").expect("read preserved active PHP"),
      Some("8.2.33".to_owned())
    );

    remove_installed_version(&paths.runtimes, "php", &php_version)
      .expect("remove successful PHP fixture before failure path");
    std::fs::write(&pending_package, b"tampered").expect("tamper cached PHP Runtime package");
    let tampered_operation_id = Uuid::new_v4();
    let tampered_task = Arc::new(RuntimeDownloadTask::new(RuntimeUpdateOperation {
      operation_id: tampered_operation_id,
      status: RuntimeUpdateOperationStatus::Verified,
      name: artifact.name,
      version: artifact.version,
      platform: artifact.platform,
      architecture: artifact.architecture,
      file_name: artifact.file_name,
      bytes_downloaded: artifact.size,
      total_bytes: artifact.size,
      sha256: artifact.sha256,
      error: None,
    }));
    state
      .runtime_updates
      .operations
      .lock()
      .await
      .insert(tampered_operation_id, tampered_task);
    let response = handle_request(
      AgentRequest::InstallDownloadedRuntime {
        operation_id: tampered_operation_id,
      },
      &state,
    )
    .await;
    let AgentResponse::RuntimeUpdateOperation(rejected) = response else {
      panic!("unexpected tampered PHP install response: {response:?}");
    };
    assert_eq!(rejected.status, RuntimeUpdateOperationStatus::Failed);
    assert!(rejected
      .error
      .as_deref()
      .is_some_and(|error| error.contains("size does not match")));
    assert!(!paths.runtimes.join("php").join(&php_version).exists());
    assert_eq!(
      active_version(&paths.runtimes, "php").expect("read active PHP after rejection"),
      Some("8.2.33".to_owned())
    );

    drop(state);
  }

  #[test]
  fn accepts_stable_node_runtime_versions_without_an_app_version_list() {
    let root = std::env::temp_dir().join(format!("fabdev-node-release-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create fixture");
    let artifact = root.join("runtime.tar.gz");
    std::fs::write(&artifact, "fixture").expect("write artifact");
    let mut release = RuntimeRelease {
      name: "node".to_owned(),
      version: "20.20.2".to_owned(),
      platform: if cfg!(target_os = "macos") {
        "macos".to_owned()
      } else {
        "windows".to_owned()
      },
      architecture: if cfg!(target_arch = "aarch64") {
        "arm64".to_owned()
      } else {
        "x64".to_owned()
      },
      url: "runtime.tar.gz".to_owned(),
      size: 7,
      sha256: "fixture".to_owned(),
      signature: Some("development-ad-hoc".to_owned()),
      ..RuntimeRelease::default()
    };

    validate_node_release(&release, &artifact).expect("accept Node.js 20 package");
    release.version = "24.18.0".to_owned();
    validate_node_release(&release, &artifact).expect("accept Node.js 24 package");
    release.version = "26.1.3".to_owned();
    validate_node_release(&release, &artifact).expect("accept a future Node.js package");
    release.version = "24.18".to_owned();
    let error = validate_node_release(&release, &artifact).expect_err("reject invalid Node.js");
    assert!(error.to_string().contains("unsupported Node.js Runtime"));
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn discovers_first_level_home_sites_and_ignores_hidden_and_nested_folders() {
    let home = std::env::temp_dir().join(format!("fabdev-site-home-{}", Uuid::new_v4()));
    std::fs::create_dir_all(home.join("site1/public")).expect("create Site Home project");
    std::fs::write(home.join("site1/public/index.php"), "<?php echo 'site1';")
      .expect("write Site Home fixture");
    std::fs::create_dir_all(home.join("group/site2")).expect("create nested project");
    std::fs::create_dir_all(home.join(".hidden")).expect("create hidden project");

    let sites = discover_home_sites(&home, Some("8.2".parse().expect("parse PHP")), &[], &[])
      .expect("discover Home Sites");

    assert_eq!(sites.len(), 2);
    assert_eq!(sites[0].domain, "group.test");
    assert_eq!(
      sites[0].document_root,
      home.join("group").canonicalize().expect("resolve group")
    );
    assert_eq!(sites[1].domain, "site1.test");
    assert_eq!(
      sites[1].document_root,
      home.join("site1").canonicalize().expect("resolve project")
    );
    assert!(sites.iter().all(|site| site.domain != "site2.test"));
    assert!(symbolic_link_site_ids(&home, &sites)
      .expect("derive symbolic link Site IDs")
      .is_empty());
    std::fs::remove_dir_all(home).expect("remove Site Home fixture");
  }

  #[cfg(unix)]
  #[test]
  fn discovers_first_level_directory_symlinks_and_ignores_invalid_targets() {
    use std::os::unix::fs::symlink;

    let root = std::env::temp_dir().join(format!("fabdev-site-home-link-{}", Uuid::new_v4()));
    let home = root.join("home");
    let target = root.join("projects/site-one/app");
    std::fs::create_dir_all(target.join("public")).expect("create linked Site project");
    std::fs::write(target.join("public/index.php"), "<?php echo 'site-one';")
      .expect("write linked Site fixture");
    std::fs::create_dir_all(&home).expect("create Site Home fixture");
    symlink(&target, home.join("site-one")).expect("create Site Home directory symlink");
    symlink(&target, home.join("site-one-copy")).expect("create duplicate Site Home symlink");
    symlink(root.join("missing"), home.join("broken")).expect("create broken Site Home symlink");
    symlink(&home, home.join("self")).expect("create self-referencing Site Home symlink");
    symlink(home.join("cycle-b"), home.join("cycle-a")).expect("create first cyclic symlink");
    symlink(home.join("cycle-a"), home.join("cycle-b")).expect("create second cyclic symlink");

    let sites = discover_home_sites(&home, Some("8.2".parse().expect("parse PHP")), &[], &[])
      .expect("discover symlinked Home Sites");

    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].name, "site-one");
    assert_eq!(sites[0].domain, "site-one.test");
    assert_eq!(
      sites[0].project_path,
      target.canonicalize().expect("resolve linked Site project")
    );
    assert_eq!(
      sites[0].document_root,
      target.canonicalize().expect("resolve linked Site project")
    );
    assert_eq!(
      symbolic_link_site_ids(&home, &sites).expect("derive symbolic link Site IDs"),
      vec![sites[0].id]
    );
    std::fs::remove_dir_all(root).expect("remove Site Home symlink fixture");
  }

  #[test]
  fn preserves_home_site_settings_and_gives_linked_sites_domain_priority() {
    let home = std::env::temp_dir().join(format!("fabdev-site-home-{}", Uuid::new_v4()));
    std::fs::create_dir_all(home.join("erp")).expect("create ERP project");
    std::fs::create_dir_all(home.join("site1/public")).expect("create Site project");
    let existing = create_site(SiteInput {
      name: None,
      domain: None,
      project_path: home.join("site1"),
      document_root: Some(home.join("site1/public")),
      php_version: Some("7.4".parse().expect("parse PHP")),
      upstream_response_timeout_seconds: None,
    })
    .expect("create existing Home Site");
    let linked = Site {
      id: Uuid::new_v4(),
      name: "Linked ERP".to_owned(),
      domain: "erp.test".to_owned(),
      project_path: "/tmp/linked-erp".into(),
      document_root: "/tmp/linked-erp/public".into(),
      php_version: Some("8.2".parse().expect("parse PHP")),
      enabled: true,
      secured: false,
      upstream_response_timeout_seconds: 120,
    };

    let sites = discover_home_sites(
      &home,
      Some("8.2".parse().expect("parse PHP")),
      &[linked],
      std::slice::from_ref(&existing),
    )
    .expect("discover Home Sites");

    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].id, existing.id);
    assert_eq!(sites[0].php_version, existing.php_version);
    assert_eq!(sites[0].document_root, existing.document_root);
    assert_eq!(sites[0].domain, "site1.test");
    std::fs::remove_dir_all(home).expect("remove Site Home fixture");
  }

  #[test]
  fn makes_web_service_start_idempotent_and_repairs_partial_state() {
    let mut status = AgentStatus::development();
    status.dns = ServiceState::Running;
    status.nginx = ServiceState::Running;
    status.php_fpm = ServiceState::Running;
    assert!(web_services_ready(&status, true));
    assert!(web_services_ready(&status, false));

    status.php_fpm = ServiceState::Installed;
    assert!(!web_services_ready(&status, true));
    assert!(web_services_ready(&status, false));

    status.nginx = ServiceState::Failed;
    assert!(!web_services_ready(&status, false));
    assert!(web_services_need_cleanup(&status));

    status.dns = ServiceState::Installed;
    status.nginx = ServiceState::Installed;
    assert!(!web_services_need_cleanup(&status));
  }

  #[test]
  fn validates_supported_mariadb_runtime_release() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-release-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create fixture");
    let artifact = root.join("runtime.tar.gz");
    std::fs::write(&artifact, "fixture").expect("write artifact");
    let release = RuntimeRelease {
      name: "mariadb".to_owned(),
      version: "12.3.2".to_owned(),
      platform: if cfg!(target_os = "macos") {
        "macos".to_owned()
      } else {
        "windows".to_owned()
      },
      architecture: if cfg!(target_arch = "aarch64") {
        "arm64".to_owned()
      } else {
        "x64".to_owned()
      },
      url: "runtime.tar.gz".to_owned(),
      size: 7,
      sha256: "fixture".to_owned(),
      signature: Some("development-ad-hoc".to_owned()),
      ..RuntimeRelease::default()
    };

    validate_mariadb_release(&release, &artifact).expect("accept MariaDB package");
    std::fs::remove_dir_all(root).expect("remove fixture");
  }

  #[test]
  fn resolves_the_active_mariadb_runtime_version() {
    let root = std::env::temp_dir().join(format!("fabdev-mariadb-active-{}", Uuid::new_v4()));
    let runtime = root.join("mariadb/12.3.2");
    std::fs::create_dir_all(&runtime).expect("create MariaDB Runtime fixture");
    set_active_version(&root, "mariadb", "12.3.2").expect("activate MariaDB fixture");

    assert_eq!(
      active_mariadb_runtime_path(&root).expect("resolve active MariaDB Runtime"),
      runtime
    );
    std::fs::remove_dir_all(root).expect("remove fixture");
  }
}
