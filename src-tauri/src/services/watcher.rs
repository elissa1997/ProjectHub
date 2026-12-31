use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use tauri::{AppHandle, Emitter};

use crate::error::AppResult;
use crate::models::FsChangedPayload;

pub struct WatcherState {
    debouncer: Mutex<Option<Debouncer<RecommendedWatcher>>>,
    active_project_id: Mutex<Option<String>>,
}

impl Default for WatcherState {
    fn default() -> Self {
        Self {
            debouncer: Mutex::new(None),
            active_project_id: Mutex::new(None),
        }
    }
}

impl WatcherState {
    pub fn watch(&self, app: AppHandle, project_id: String, project_dir: &Path) -> AppResult<()> {
        let mut guard = self.debouncer.lock().expect("watcher mutex poisoned");
        let mut active = self
            .active_project_id
            .lock()
            .expect("active project mutex poisoned");

        // Replace any previous project watcher cleanly.
        *guard = None;
        *active = None;

        let emitted_project_id = project_id.clone();
        let mut debouncer = new_debouncer(
            Duration::from_millis(250),
            move |res: DebounceEventResult| {
                if let Ok(events) = res {
                    let paths: Vec<String> = events
                        .into_iter()
                        .map(|e| e.path.to_string_lossy().to_string())
                        .collect();
                    if !paths.is_empty() {
                        let _ = app.emit(
                            "fs:changed",
                            FsChangedPayload {
                                project_id: emitted_project_id.clone(),
                                paths,
                            },
                        );
                    }
                }
            },
        )?;

        debouncer
            .watcher()
            .watch(project_dir, RecursiveMode::Recursive)?;

        *guard = Some(debouncer);
        *active = Some(project_id);
        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.debouncer.lock() {
            *guard = None;
        }
        if let Ok(mut active) = self.active_project_id.lock() {
            *active = None;
        }
    }
}
