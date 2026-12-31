//! La tâche d'un profil : un passage, une attente, et ainsi de suite.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::ports::cloud::CloudStore;
use domain::profile::ProfileId;
use platform::sync::lock;
use tokio::sync::Notify;
use tokio::task::AbortHandle;

use super::{CloudEngine, CloudState, CloudStatus};
use crate::error::{Error, Result};
use crate::sync::{CloudReport, CloudSession, blocking};

pub(super) struct Worker {
    status: Mutex<CloudStatus>,
    changed: Notify,
    woken: Notify,
    task: Mutex<Option<AbortHandle>>,
}

/// Quand reprendre après un passage.
enum Next {
    /// Après ce délai, ou plus tôt sur une modification locale.
    After(Duration),
    /// Après ce délai seulement : le serveur est en difficulté.
    Hold(Duration),
    /// Quand l'utilisateur le demande.
    Stay,
}

impl Worker {
    pub(super) fn start(engine: &CloudEngine, profile: &ProfileId) -> Arc<Self> {
        let worker = Arc::new(Self {
            status: Mutex::new(CloudStatus::new(CloudState::Syncing)),
            changed: Notify::new(),
            woken: Notify::new(),
            task: Mutex::new(None),
        });
        let run = run(engine.clone(), profile.clone(), Arc::clone(&worker));
        let task = engine.0.deps.runtime.spawn(run);
        *lock(&worker.task) = Some(task.abort_handle());
        worker
    }

    pub(super) fn stop(&self) {
        if let Some(task) = lock(&self.task).take() {
            task.abort();
        }
    }

    pub(super) fn changed(&self) {
        self.changed.notify_one();
    }

    pub(super) fn wake(&self) {
        self.woken.notify_one();
    }

    pub(super) fn status(&self) -> CloudStatus {
        lock(&self.status).clone()
    }

    async fn wait(&self, next: Next, debounce: Duration) {
        match next {
            Next::Stay => self.woken.notified().await,
            Next::Hold(delay) => {
                tokio::select! {
                    () = tokio::time::sleep(delay) => {}
                    () = self.woken.notified() => {}
                }
            }
            Next::After(delay) => {
                tokio::select! {
                    () = tokio::time::sleep(delay) => {}
                    () = self.woken.notified() => {}
                    () = self.changed.notified() => tokio::time::sleep(debounce).await,
                }
            }
        }
    }
}

async fn run(engine: CloudEngine, profile: ProfileId, worker: Arc<Worker>) {
    let mut session = None;
    let mut failures = 0;
    loop {
        if engine.is_paused() {
            publish(
                &engine,
                &profile,
                &worker,
                CloudStatus::new(CloudState::Paused),
            );
            worker.wait(Next::Stay, Duration::ZERO).await;
            continue;
        }
        // Un passage de routine n'agite pas l'interface
        if worker.status().state != CloudState::UpToDate {
            publish(
                &engine,
                &profile,
                &worker,
                CloudStatus::new(CloudState::Syncing),
            );
        }
        let outcome = pass(&engine, &profile, &mut session).await;
        failures = match &outcome {
            Ok(status) if status.state != CloudState::QuotaFull => 0,
            _ => failures + 1,
        };
        let next = next(&engine, &outcome, failures);
        let status = outcome.unwrap_or_else(|error| {
            tracing::warn!(%error, profile = profile.as_str(), "synchronisation cloud en échec");
            CloudStatus::failed(&error)
        });
        publish(&engine, &profile, &worker, status);
        worker.wait(next, engine.0.deps.timing.debounce).await;
    }
}

fn next(engine: &CloudEngine, outcome: &Result<CloudStatus>, failures: u32) -> Next {
    let timing = &engine.0.deps.timing;
    match outcome {
        Ok(status) if status.state == CloudState::QuotaFull => {
            // Renvoyer une grosse note toutes les 30 s ne ferait pas de place
            Next::Hold(timing.retry(failures))
        }
        Ok(_) if engine.is_focused() => Next::After(timing.active),
        Ok(_) => Next::After(timing.idle),
        Err(Error::Refused {
            retry_after: Some(delay),
            ..
        }) => Next::Hold((*delay).max(timing.retry(failures))),
        Err(error) if error.is_transient() => Next::Hold(timing.retry(failures)),
        Err(_) => Next::Stay,
    }
}

fn publish(engine: &CloudEngine, profile: &ProfileId, worker: &Worker, status: CloudStatus) {
    let changed = {
        let mut current = lock(&worker.status);
        let changed = *current != status;
        *current = status.clone();
        changed
    };
    if changed {
        engine.0.deps.events.status(profile, Some(&status));
    }
}

/// Un passage. Ce qui a été reçu est annoncé même si la suite échoue.
async fn pass(
    engine: &CloudEngine,
    profile: &ProfileId,
    session: &mut Option<CloudSession>,
) -> Result<CloudStatus> {
    let store = engine.store(profile).await?;
    if session.is_none() {
        *session = Some(open(engine, profile, &store).await?);
    }
    let Some(opened) = session else {
        return Err(Error::NotJoined);
    };
    let mut report = CloudReport::default();
    let result = opened.sync(&store, &mut report).await;
    if !report.applied.is_empty() {
        engine.0.deps.events.applied(profile, &report.applied);
    }
    if result.is_err() {
        // Limites et clés seront relues : le serveur a pu changer
        *session = None;
    }
    result?;

    let state = if report.quota_full {
        CloudState::QuotaFull
    } else {
        CloudState::UpToDate
    };
    Ok(CloudStatus {
        too_large: report.too_large.len(),
        unreadable: blocking(&store, |store| store.has_unreadable()).await?,
        ..CloudStatus::new(state)
    })
}

async fn open(
    engine: &CloudEngine,
    profile: &ProfileId,
    store: &Arc<dyn CloudStore>,
) -> Result<CloudSession> {
    let access = engine.access(profile, store).await?;
    CloudSession::open(access.client, access.recovery, store).await
}
