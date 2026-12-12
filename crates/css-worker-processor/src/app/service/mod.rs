mod ingest_service;

use css_core::{domain::models::RejectReason, repository::Repositories};
pub use ingest_service::{IngestService, IngestSettings};

use crate::config::Config;

pub enum Outcome {
    Done,
    Retry(&'static str),
    Reject(RejectReason),
}

pub struct Services {
    pub ingest_service: IngestService,
}

impl Services {
    pub fn new(repositories: Repositories, config: &Config) -> Services {
        let ingest_settings = IngestSettings {
            temp_bucket: config.s3.temp_bucket.clone(),
            bucket: config.s3.bucket.clone(),
            max_attempts: config.worker.max_attempts,
            retry_base: config.worker.retry_base,
            tmp_dir: config.worker.tmp_dir.clone(),
            type_sniff_bytes: config.worker.type_sniff_bytes,
        };

        Services {
            ingest_service: IngestService::new(repositories, ingest_settings),
        }
    }
}
