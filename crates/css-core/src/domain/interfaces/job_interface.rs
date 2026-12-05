use std::time::Duration;

use crate::domain::{
    errors::RepositoryError,
    models::{ClaimedJob, CompleteIngest, OutboxEvent, ProcessingJobKind},
};

#[async_trait::async_trait]
pub trait JobInterface: Send + Sync {
    async fn enqueue(
        &self,
        file_id: uuid::Uuid,
        kind: ProcessingJobKind,
    ) -> Result<bool, RepositoryError>;

    async fn claim(
        &self,
        kinds: &[ProcessingJobKind],
        lease: Duration,
    ) -> Result<Option<ClaimedJob>, RepositoryError>;

    async fn retry_later(
        &self,
        job_id: i64,
        lease_id: uuid::Uuid,
        reason: &str,
        backoff: Duration,
    ) -> Result<bool, RepositoryError>;

    async fn mark_failed(
        &self,
        job_id: i64,
        lease_id: uuid::Uuid,
        reason: &str,
        event: Option<&OutboxEvent>,
    ) -> Result<bool, RepositoryError>;

    async fn complete(&self, job_id: i64, lease_id: uuid::Uuid) -> Result<bool, RepositoryError>;

    async fn complete_ingest(&self, params: CompleteIngest) -> Result<bool, RepositoryError>;

    fn clone_box(&self) -> Box<dyn JobInterface + Send + Sync>;
}
