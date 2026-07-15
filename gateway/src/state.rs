use std::sync::Arc;

use tokio::sync::Semaphore;

use crate::{config::Config, worker::WorkerClient};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub worker: WorkerClient,
    pub admission: Arc<Semaphore>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let worker = WorkerClient::new(
            config.worker_socket.clone(),
            config.worker_connect_timeout,
            config.worker_max_frame_bytes,
        );
        let admission = Arc::new(Semaphore::new(config.worker_queue_capacity + 1));
        Self {
            config: Arc::new(config),
            worker,
            admission,
        }
    }
}
