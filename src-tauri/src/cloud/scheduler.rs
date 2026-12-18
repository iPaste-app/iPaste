//! A single process-wide worker owns mutation of both bindings and sync cursors.
//! UI commands only enqueue work; async callers await a receipt, never a DB lock.
use super::repository::{self, Binding};
use super::{engine, AppSettings, AppState, CloudSettings, Outcome, Store};
use crate::{settings::emit_settings_changed, support::now};
use rusqlite::params;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc, Arc,
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

const INTERVAL: Duration = Duration::from_secs(180);
type Reply<T> = oneshot::Sender<Result<T, String>>;

enum Job {
    Wake,
    Sync(Reply<CloudSettings>),
    Change(u64, Setting, Reply<AppSettings>),
}

pub(super) enum Setting {
    Configure(engine::Configuration),
    SetEnabled(bool),
    Disconnect,
}

pub(super) struct Service {
    sender: mpsc::Sender<Job>,
    generation: Arc<AtomicU64>,
    queued: Arc<AtomicBool>,
}

impl Service {
    pub async fn change(&self, setting: Setting) -> Result<AppSettings, String> {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.send(|reply| Job::Change(generation, setting, reply))
            .await
    }
    pub async fn sync(&self) -> Result<CloudSettings, String> {
        self.send(Job::Sync).await
    }
    pub fn wake(&self) -> Result<(), String> {
        if !self.queued.swap(true, Ordering::SeqCst) {
            self.sender.send(Job::Wake).map_err(|_| "SYNC_FAILED")?;
        }
        Ok(())
    }
    async fn send<T>(&self, job: impl FnOnce(Reply<T>) -> Job) -> Result<T, String> {
        let (tx, rx) = oneshot::channel();
        self.sender.send(job(tx)).map_err(|_| "SYNC_FAILED")?;
        rx.await.map_err(|_| "SYNC_FAILED")?
    }
}

pub(crate) fn start(app: &AppHandle) {
    let (sender, receiver) = mpsc::channel();
    let generation = Arc::new(AtomicU64::new(0));
    let queued = Arc::new(AtomicBool::new(false));
    let worker = Worker {
        app: app.clone(),
        store: app.state::<AppState>().store.clone(),
        generation: generation.clone(),
        failures: 0,
        applied_generation: 0,
    };
    app.manage(Service {
        sender,
        generation,
        queued: queued.clone(),
    });
    std::thread::spawn(move || worker.run(receiver, queued));
}

struct Worker {
    app: AppHandle,
    store: Store,
    generation: Arc<AtomicU64>,
    failures: u32,
    applied_generation: u64,
}

fn retry_delay(attempt: u32) -> Duration {
    if attempt == 0 {
        return INTERVAL;
    }
    Duration::from_secs((5u64 << (attempt - 1).min(6)).min(300))
}

fn retryable(code: &str) -> bool {
    matches!(
        code,
        "NETWORK"
            | "SERVER_ERROR"
            | "TIMEOUT"
            | "RATE_LIMITED"
            | "DATABASE"
            | "KEYRING_UNAVAILABLE"
    )
}

impl Worker {
    fn run(mut self, receiver: mpsc::Receiver<Job>, queued: Arc<AtomicBool>) {
        let mut polling = !matches!(self.synchronize(), Err(e) if e.0 == "DISCONNECTED");
        loop {
            // An unconfigured or paused client sleeps until the next explicit command.
            let next = if polling {
                receiver.recv_timeout(retry_delay(self.failures))
            } else {
                receiver
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            };
            match next {
                Ok(Job::Change(generation, setting, reply)) => {
                    if self.superseded(generation) {
                        let _ = reply.send(Err("CANCELLED".into()));
                        continue;
                    }
                    self.applied_generation = generation;
                    self.failures = 0;
                    let result = self.apply_setting(setting);
                    if let Ok(settings) = &result {
                        polling = settings.cloud.enabled && settings.cloud.has_api_key;
                    }
                    let resume = polling && result.is_ok();
                    // A settings change is complete once persisted. A slow transfer
                    // must not block the switch or turn success into a setup error.
                    let _ = reply.send(result);
                    if resume {
                        let _ = self.synchronize();
                    }
                }
                Ok(Job::Sync(reply)) => {
                    let _ = reply.send(self.synchronize().map_err(|e| e.0));
                }
                Ok(Job::Wake) => {
                    queued.store(false, Ordering::SeqCst);
                    let _ = self.synchronize();
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let _ = self.synchronize();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn apply_setting(&self, setting: Setting) -> Result<AppSettings, String> {
        match setting {
            Setting::Configure(config) => engine::configure(&self.store, config, || {
                self.superseded(self.applied_generation)
            })
            .map_err(|e| e.0)?,
            Setting::SetEnabled(enabled) => {
                let db = self.store.connect().map_err(|_| "DATABASE")?;
                repository::set_enabled(&db, enabled).map_err(|e| e.0)?;
            }
            Setting::Disconnect => {
                // Refresh all windows even if deletion from the keyring must be retried.
                let result = engine::disconnect(&self.store).map_err(|e| e.0);
                let settings = self.settings()?;
                if let Err(code) = result {
                    let _ = self.app.emit("ipaste://cloud-status", &settings.cloud);
                    return Err(code);
                }
                return Ok(settings);
            }
        }
        self.settings()
    }

    fn settings(&self) -> Result<AppSettings, String> {
        let settings = self.store.settings().map_err(|_| "DATABASE")?;
        emit_settings_changed(&self.app, &settings);
        Ok(settings)
    }

    fn status(&self, status: &str, error: Option<&str>) -> Outcome<CloudSettings> {
        let db = self.store.connect()?;
        repository::set_status(&db, status, error)?;
        let settings = self.store.cloud_settings_with_conn(&db)?;
        let _ = self.app.emit("ipaste://cloud-status", &settings);
        Ok(settings)
    }

    fn synchronize(&mut self) -> Outcome<CloudSettings> {
        match self.transfer() {
            Ok(Some(settings)) => {
                self.failures = 0;
                Ok(settings)
            }
            Ok(None) => {
                self.failures = 0;
                Err("DISCONNECTED".into())
            }
            Err(e) => {
                self.failures = if retryable(&e.0) {
                    self.failures.saturating_add(1)
                } else {
                    0
                };
                if e.0 != "CANCELLED" {
                    self.status(
                        if self.failures > 0 {
                            "retrying"
                        } else {
                            "error"
                        },
                        Some(&e.0),
                    )?;
                }
                Err(e)
            }
        }
    }

    fn superseded(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) != generation
    }

    fn transfer(&self) -> Outcome<Option<CloudSettings>> {
        // A wake already in the queue must not start a transfer while the user
        // is disconnecting or replacing the pending target.
        if self.superseded(self.applied_generation) {
            return Err("CANCELLED".into());
        }
        let db = self.store.connect()?;
        let _ = engine::cleanup_credentials(&db);
        let Some(binding) = Binding::read(&db)? else {
            return Ok(None);
        };
        // A mismatched target must be re-probed and explicitly approved before
        // any further payload leaves this device, including after a restart.
        if self.store.cloud_settings_with_conn(&db)?.error.as_deref() == Some("WORKSPACE_MISMATCH")
        {
            return Err("WORKSPACE_MISMATCH".into());
        }
        self.status("syncing", None)?;
        let mut changed = false;
        let result = engine::run(
            &self.store,
            &binding,
            || self.superseded(self.applied_generation),
            || changed = true,
        );
        // Refresh only once, including when an earlier page committed before
        // a later network error. Never reload the full library per feed page.
        if changed {
            let _ = self.app.emit("ipaste://categories-changed", ());
        }
        if self.superseded(self.applied_generation) {
            // A failed attempt to replace the target must not leave the old
            // connection stuck in the syncing state.
            self.status("idle", None)?;
            return Err("CANCELLED".into());
        }
        result?;
        db.execute(
            "UPDATE cloud_spaces SET last_synced_at=?2 WHERE scope=?1",
            params![binding.scope, now()],
        )?;
        self.status("idle", None).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retries_are_bounded_and_reset_on_success() {
        assert_eq!(retry_delay(0), INTERVAL);
        assert_eq!(retry_delay(1).as_secs(), 5);
        assert_eq!(retry_delay(2).as_secs(), 10);
        assert_eq!(retry_delay(500).as_secs(), 300);
        assert!(!retryable("AUTH_FAILED"));
        assert!(retryable("NETWORK"));
    }
}
