//! Une liaison en cours, suivie par l'interface.

use tokio::sync::{mpsc, watch};
use tokio::task::AbortHandle;

/// Tâche d'une liaison : son état, et la réponse de l'utilisateur.
pub(super) struct Flow<S> {
    pub(super) state: watch::Receiver<S>,
    pub(super) answers: mpsc::Sender<bool>,
    pub(super) task: AbortHandle,
}

/// Fermer la liaison arrête sa tâche.
impl<S> Drop for Flow<S> {
    fn drop(&mut self) {
        self.task.abort();
    }
}
