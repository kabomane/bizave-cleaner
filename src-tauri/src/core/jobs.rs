use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

use super::{AppError, AppResult};

/// Événement de progression émis vers l'interface (`job://progress`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub job_id: String,
    pub phase: String,
    pub current: u64,
    pub total: u64,
    pub bytes: u64,
    pub message: Option<String>,
}

type Emitter = Arc<dyn Fn(&JobProgress) + Send + Sync>;

/// Contexte d'une tâche : annulation coopérative et progression limitée en débit.
pub struct JobContext {
    pub job_id: String,
    cancel: Arc<AtomicBool>,
    emit: Emitter,
    last: Mutex<Instant>,
}

impl JobContext {
    pub fn new(job_id: String, cancel: Arc<AtomicBool>, emit: Emitter) -> Self {
        Self {
            job_id,
            cancel,
            emit,
            last: Mutex::new(Instant::now() - Duration::from_secs(1)),
        }
    }

    /// Contexte sans émetteur (tests, assistant élevé).
    pub fn detached() -> Self {
        Self::new(
            "detached".into(),
            Arc::new(AtomicBool::new(false)),
            Arc::new(|_: &JobProgress| {}),
        )
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn check(&self) -> AppResult<()> {
        if self.is_cancelled() {
            Err(AppError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn send(&self, phase: &str, current: u64, total: u64, bytes: u64, message: Option<String>) {
        (self.emit)(&JobProgress {
            job_id: self.job_id.clone(),
            phase: phase.to_string(),
            current,
            total,
            bytes,
            message,
        });
    }

    /// Progression limitée à ~12 événements par seconde.
    pub fn progress(&self, phase: &str, current: u64, total: u64, bytes: u64, message: Option<String>) {
        let mut last = self.last.lock();
        if last.elapsed() >= Duration::from_millis(80) {
            *last = Instant::now();
            drop(last);
            self.send(phase, current, total, bytes, message);
        }
    }

    /// Progression immédiate (changement de phase, fin).
    pub fn progress_now(&self, phase: &str, current: u64, total: u64, bytes: u64, message: Option<String>) {
        *self.last.lock() = Instant::now();
        self.send(phase, current, total, bytes, message);
    }
}

/// Registre des drapeaux d'annulation des tâches en cours.
#[derive(Default)]
pub struct JobRegistry {
    map: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl JobRegistry {
    pub fn register(&self, id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.map.lock().insert(id.to_string(), flag.clone());
        flag
    }

    pub fn cancel(&self, id: &str) -> bool {
        if let Some(flag) = self.map.lock().get(id) {
            flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub fn finish(&self, id: &str) {
        self.map.lock().remove(id);
    }
}
