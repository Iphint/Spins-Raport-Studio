pub mod archive;
pub mod export;
pub mod report_meta;
pub mod workspace;

use crate::services::sync_manager::{SyncManager, WatcherController};
use std::sync::{Arc, Mutex};

pub struct AppRuntime {
    pub sync: Arc<Mutex<SyncManager>>,
    pub watcher: Arc<Mutex<WatcherController>>,
}

impl AppRuntime {
    pub fn restart_watcher(&self) {
        if let Ok(mut w) = self.watcher.lock() {
            w.restart(self.sync.clone());
        }
    }
}
