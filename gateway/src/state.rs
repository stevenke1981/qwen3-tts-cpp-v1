use std::sync::Arc;

use tokio::sync::Semaphore;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub jobs: Arc<Semaphore>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let jobs = Arc::new(Semaphore::new(config.max_concurrent_jobs));
        Self {
            config: Arc::new(config),
            jobs,
        }
    }
}
