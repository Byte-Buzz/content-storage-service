use std::{path::PathBuf, time::Duration};

use css_core::{
    domain::{
        errors::RepositoryError,
        interfaces::{AppInterface, JobInterface, S3Interface, UploadInterface},
        models::{
            App, ClaimedJob, CompleteIngest, CreateFile, OutboxEvent, ProcessingJobKind,
            ProcessingTask, RejectReason, Upload, UploadObjectRequest,
        },
        processing::is_supported,
        storage_keys::{ORIGINAL_VARIANT, temp_key, variant_key},
    },
    repository::Repositories,
};

use crate::{
    app::service::Outcome,
    media,
    transport::amqp::{Received, file_received, file_rejected},
};

pub struct IngestService {
    upload_repository: Box<dyn UploadInterface>,
    app_repository: Box<dyn AppInterface>,
    job_repository: Box<dyn JobInterface>,
    s3_repository: Box<dyn S3Interface>,
    settings: IngestSettings,
}

pub struct IngestSettings {
    pub temp_bucket: String,
    pub bucket: String,
    pub tmp_dir: PathBuf,
    pub type_sniff_bytes: usize,
    pub max_attempts: i32,
    pub retry_base: Duration,
}

struct Prepared {
    upload: Upload,
    app: App,
    temp_key: String,
    content_type: String,
    verified: bool,
    path: PathBuf,
    size: u64,
}

impl IngestService {
    pub fn new(repositories: Repositories, settings: IngestSettings) -> Self {
        Self {
            upload_repository: repositories.upload_repository,
            app_repository: repositories.app_repository,
            job_repository: repositories.job_repository,
            s3_repository: repositories.s3_repository,
            settings,
        }
    }

    pub async fn handle(&self, job: &ClaimedJob) {
        let outcome = match job.kind {
            ProcessingJobKind::Ingest => self.ingest(job).await,
            kind => {
                tracing::error!(?kind, file_id = %job.file_id, "unexpected job kind claimed");
                return self.fail(job, "unexpected job kind", None).await;
            }
        };

        match outcome {
            Outcome::Done => {}
            Outcome::Retry(reason) => self.schedule_retry(job, reason).await,
            Outcome::Reject(reason) => self.reject(job, reason).await,
        }
    }

    async fn ingest(&self, job: &ClaimedJob) -> Outcome {
        let prepared = match self.prepare(job).await {
            Ok(v) => v,
            Err(outcome) => return outcome,
        };

        let outcome = self.process(job, &prepared).await;

        let _ = tokio::fs::remove_file(&prepared.path).await;
        outcome
    }

    #[tracing::instrument(skip(self), fields(file_id = %job.file_id))]
    async fn prepare(&self, job: &ClaimedJob) -> Result<Prepared, Outcome> {
        let upload = match self.upload_repository.get_by_id(job.file_id).await {
            Ok(v) => v,
            Err(RepositoryError::NotFound) => {
                if let Ok(false) = self.job_repository.complete(job.id, job.lease_id).await {
                    tracing::debug!(job_id = job.id, lease_id = %job.lease_id, "lease does not match");
                }
                return Err(Outcome::Done);
            }
            Err(e) => {
                tracing::warn!(error = %e, "failed to load the upload");
                return Err(Outcome::Retry("failed to load the upload"));
            }
        };

        let app = match self.app_repository.get_by_id(upload.app_id).await {
            Ok(v) => v,
            Err(RepositoryError::NotFound) => {
                return Err(Outcome::Reject(RejectReason::AppNotFound));
            }
            Err(e) => {
                tracing::warn!(error = %e, "failed to load the app");
                return Err(Outcome::Retry("failed to load the app"));
            }
        };

        let temp_bucket = &self.settings.temp_bucket;
        let key = temp_key(&app.name, upload.id);

        let head = match self.s3_repository.head_object(temp_bucket, &key).await {
            Ok(Some(v)) => v,
            Ok(None) => {
                tracing::warn!("temp object not found");
                return Err(Outcome::Retry("temp object not found"));
            }
            Err(e) => {
                tracing::warn!(error = %e, "failed to get the object head");
                return Err(Outcome::Retry("failed to get the object head"));
            }
        };

        let file_size = head.size;

        if file_size > upload.max_size {
            return Err(Outcome::Reject(RejectReason::TooLarge));
        }

        let prefix = match self
            .s3_repository
            .read_object_head(temp_bucket, &key, self.settings.type_sniff_bytes)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(error = %e, "failed to read the object prefix");
                return Err(Outcome::Retry("failed to read the object prefix"));
            }
        };

        let file_type = infer::get(&prefix);
        let declared = upload.content_type.trim().to_ascii_lowercase();

        let (content_type, verified) = match file_type {
            Some(t) => {
                let ct = t.mime_type();

                let accepted = if upload.accepted_content_types.is_empty() {
                    declared.eq(ct)
                } else {
                    upload
                        .accepted_content_types
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(ct))
                };

                if !accepted {
                    return Err(Outcome::Reject(RejectReason::TypeNotAccepted));
                }

                (ct.to_string(), true)
            }
            None => {
                if declared.starts_with("image/")
                    || declared.starts_with("video/")
                    || declared.starts_with("audio/")
                {
                    return Err(Outcome::Reject(RejectReason::TypeUnverified));
                }
                (declared, false)
            }
        };

        let path = match file_type {
            Some(t) => self
                .settings
                .tmp_dir
                .join(format!("{}.{}", job.file_id, t.extension())),
            None => self.settings.tmp_dir.join(job.file_id.to_string()),
        };

        Ok(Prepared {
            app,
            content_type,
            path,
            temp_key: key,
            upload,
            verified,
            size: file_size as u64,
        })
    }

    #[tracing::instrument(skip_all, fields(file_id = %job.file_id))]
    async fn process(&self, job: &ClaimedJob, prepared: &Prepared) -> Outcome {
        let temp_bucket = &self.settings.temp_bucket;
        let Prepared {
            temp_key: key,
            path,
            content_type,
            app,
            upload,
            verified,
            size,
        } = prepared;

        if let Err(e) = self
            .s3_repository
            .download_object(temp_bucket, key, path)
            .await
        {
            tracing::warn!(error = %e, "failed to download the object");
            return Outcome::Retry("failed to download the object");
        }

        match media::strip_metadata(path, content_type).await {
            Ok(()) => {}
            Err(media::StripError::Invalid { .. }) => {
                return Outcome::Reject(RejectReason::MediaError);
            }
            Err(e) => {
                tracing::warn!(error = %e, "metadata stripping failed");
                return Outcome::Retry("metadata stripping failed");
            }
        }

        let original_key = variant_key(&app.name, ORIGINAL_VARIANT, job.file_id);

        if let Err(e) = self
            .s3_repository
            .upload_object(UploadObjectRequest {
                bucket: self.settings.bucket.clone(),
                key: original_key.clone(),
                path: path.clone(),
                content_type: content_type.clone(),
                content_disposition: Some(
                    if *verified { "inline" } else { "attachment" }.to_string(),
                ),
            })
            .await
        {
            tracing::warn!(error = %e, "failed to upload the object");
            return Outcome::Retry("failed to upload the object");
        }

        let (enqueued, skipped): (Vec<ProcessingTask>, Vec<ProcessingTask>) = upload
            .tasks
            .iter()
            .partition(|task| is_supported(ProcessingJobKind::from(*task), content_type));

        if !skipped.is_empty() {
            tracing::debug!(?skipped, content_type = %content_type, "tasks skipped for this type");
        }

        let child_tasks = enqueued.iter().map(ProcessingJobKind::from).collect();

        let event = file_received(Received {
            original_key,
            app: app.name.clone(),
            content_type: content_type.clone(),
            verified: *verified,
            size: *size,
            tasks: enqueued,
            skipped_tasks: skipped,
            external_tasks: upload.external_tasks.clone(),
            file_id: upload.id,
            info: upload.info.clone().unwrap_or_default(),
        });

        let result = self
            .job_repository
            .complete_ingest(CompleteIngest {
                job_id: job.id,
                lease_id: job.lease_id,
                file: CreateFile {
                    id: job.file_id,
                    app_id: upload.app_id,
                    content_type: content_type.clone(),
                    variants: vec![ORIGINAL_VARIANT.to_string()],
                },
                child_tasks,
                event,
            })
            .await;

        match result {
            Ok(true) => {
                if let Err(e) = self.s3_repository.delete_object(temp_bucket, key).await {
                    tracing::warn!(error = %e, "failed to delete the temp object");
                }
                tracing::info!(content_type = %content_type, size, "file ingested");
                Outcome::Done
            }
            Ok(false) => {
                tracing::warn!("lease lost, another worker finished this job");
                Outcome::Done
            }
            Err(e) => {
                tracing::warn!(error = %e, "failed to complete the ingest");
                Outcome::Retry("failed to complete the ingest")
            }
        }
    }

    async fn schedule_retry(&self, job: &ClaimedJob, reason: &str) {
        if job.attempts >= self.settings.max_attempts {
            tracing::warn!(reason, attempts = job.attempts, "attempts exhausted");
            return self.fail(job, reason, None).await;
        }

        let backoff = self.backoff(job.attempts);

        match self
            .job_repository
            .retry_later(job.id, job.lease_id, reason, backoff)
            .await
        {
            Ok(true) => tracing::warn!(
                reason,
                retry_in_secs = backoff.as_secs(),
                attempts = job.attempts,
                "job rescheduled"
            ),
            Ok(false) => tracing::warn!(reason, "lease lost, the job is owned by another worker"),
            Err(e) => tracing::error!(error = %e, reason, "failed to reschedule the job"),
        }
    }

    async fn reject(&self, job: &ClaimedJob, reason: RejectReason) {
        let event = file_rejected(job.file_id, reason);
        self.fail(job, reason.as_str(), Some(&event)).await;
    }

    async fn fail(&self, job: &ClaimedJob, reason: &str, event: Option<&OutboxEvent>) {
        match self
            .job_repository
            .mark_failed(job.id, job.lease_id, reason, event)
            .await
        {
            Ok(true) => tracing::warn!(reason, "job marked as failed"),
            Ok(false) => tracing::warn!(reason, "lease lost, the job is owned by another worker"),
            Err(e) => tracing::error!(error = %e, reason, "failed to mark the job as failed"),
        }
    }

    fn backoff(&self, attempts: i32) -> Duration {
        let shift = (attempts.clamp(1, 10) as u32) - 1;
        (self.settings.retry_base * (1u32 << shift)).min(Duration::from_secs(3600))
    }
}
