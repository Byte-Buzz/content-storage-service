use std::time::Duration;

use crate::{
    domain::{
        errors::RepositoryError,
        interfaces::JobInterface,
        models::{ClaimedJob, CompleteIngest, OutboxEvent, ProcessingJobKind},
    },
    repository::map_sqlx_error,
};

pub struct JobRepository {
    pool: sqlx::PgPool,
}

impl JobRepository {
    #[inline(always)]
    pub fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl JobInterface for JobRepository {
    async fn enqueue(
        &self,
        file_id: uuid::Uuid,
        kind: ProcessingJobKind,
    ) -> Result<bool, RepositoryError> {
        sqlx::query!(
            r#"
                INSERT INTO processing_jobs (file_id, kind)
                    VALUES ($1, $2)
                ON CONFLICT (file_id, kind) DO NOTHING
            "#,
            file_id,
            kind as _
        )
        .execute(&self.pool)
        .await
        .map(|v| v.rows_affected() != 0)
        .map_err(map_sqlx_error)
    }

    async fn claim(
        &self,
        kinds: &[ProcessingJobKind],
        lease: Duration,
    ) -> Result<Option<ClaimedJob>, RepositoryError> {
        let lease_id = uuid::Uuid::new_v4();

        sqlx::query_as!(
            ClaimedJob,
            r#"
                UPDATE processing_jobs
                SET attempts = attempts + 1,
                    lease_id = $2,
                    run_after = now() + make_interval(secs => $3::double precision),
                    updated_at = now()
                WHERE id = (
                    SELECT id FROM processing_jobs
                    WHERE kind = ANY($1) AND failed_at IS NULL AND run_after <= now()
                    ORDER BY run_after, id
                    LIMIT 1
                    FOR UPDATE SKIP LOCKED
                )
                RETURNING id, file_id, kind as "kind!:_", attempts,
                    lease_id as "lease_id!"
            "#,
            kinds as _,
            lease_id,
            lease.as_secs_f64(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)
    }

    async fn retry_later(
        &self,
        job_id: i64,
        lease_id: uuid::Uuid,
        reason: &str,
        backoff: Duration,
    ) -> Result<bool, RepositoryError> {
        sqlx::query!(
            r#"
                UPDATE processing_jobs
                SET lease_id = NULL,
                    last_error = $1,
                    run_after = now() + make_interval(secs => $2::double precision),
                    updated_at = now()
                WHERE id = $3 AND lease_id = $4
            "#,
            reason,
            backoff.as_secs_f64(),
            job_id,
            lease_id,
        )
        .execute(&self.pool)
        .await
        .map(|v| v.rows_affected() != 0)
        .map_err(map_sqlx_error)
    }

    async fn mark_failed(
        &self,
        job_id: i64,
        lease_id: uuid::Uuid,
        reason: &str,
        event: Option<&OutboxEvent>,
    ) -> Result<bool, RepositoryError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx_error)?;

        let updated = sqlx::query!(
            r#"
                UPDATE processing_jobs
                SET failed_at = now(),
                    last_error = $1,
                    lease_id = NULL,
                    updated_at = now()
                WHERE id = $2 AND lease_id = $3
            "#,
            reason,
            job_id,
            lease_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?
        .rows_affected();

        if updated == 0 {
            return Ok(false);
        }

        if let Some(event) = event {
            insert_event(&mut tx, event).await.map_err(map_sqlx_error)?;
        }

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(true)
    }

    async fn complete(&self, job_id: i64, lease_id: uuid::Uuid) -> Result<bool, RepositoryError> {
        sqlx::query!(
            r#"
                DELETE FROM processing_jobs
                WHERE id = $1 AND lease_id = $2
            "#,
            job_id,
            lease_id,
        )
        .execute(&self.pool)
        .await
        .map(|v| v.rows_affected() != 0)
        .map_err(map_sqlx_error)
    }

    async fn complete_ingest(&self, params: CompleteIngest) -> Result<bool, RepositoryError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx_error)?;

        let deleted = sqlx::query!(
            r#"
                DELETE FROM processing_jobs
                WHERE id = $1 AND lease_id = $2
            "#,
            params.job_id,
            params.lease_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?
        .rows_affected();

        if deleted == 0 {
            return Ok(false);
        }

        sqlx::query!(
            r#"
                INSERT INTO files
                    (id, app_id, content_type, variants)
                VALUES ($1, $2, $3, $4)
            "#,
            params.file.id,
            params.file.app_id,
            params.file.content_type,
            &params.file.variants,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        for kind in &params.child_tasks {
            sqlx::query!(
                r#"
                    INSERT INTO processing_jobs
                        (file_id, kind)
                    VALUES ($1, $2)
                    ON CONFLICT (file_id, kind) DO NOTHING
                "#,
                params.file.id,
                kind as _,
            )
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        sqlx::query!("DELETE FROM uploads WHERE id = $1", params.file.id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

        insert_event(&mut tx, &params.event)
            .await
            .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(true)
    }

    fn clone_box(&self) -> Box<dyn JobInterface + Send + Sync> {
        Box::new(JobRepository {
            pool: self.pool.clone(),
        })
    }
}

async fn insert_event(tx: &mut sqlx::PgConnection, event: &OutboxEvent) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
            INSERT INTO outbox
                (routing_key, payload)
            VALUES ($1, $2)
        "#,
        event.routing_key,
        event.payload,
    )
    .execute(tx)
    .await?;
    Ok(())
}
