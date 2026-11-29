use super::CreateFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "db", derive(sqlx::Type))]
#[cfg_attr(
    feature = "db",
    sqlx(type_name = "processing_job_kind", rename_all = "snake_case")
)]
pub enum ProcessingJobKind {
    Ingest,
    Thumbnails,
    Frames,
    Transcode,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "db", derive(sqlx::FromRow))]
pub struct ClaimedJob {
    pub id: i64,
    pub file_id: uuid::Uuid,
    pub kind: ProcessingJobKind,
    pub attempts: i32,
    pub lease_id: uuid::Uuid,
}

#[derive(Debug, Clone)]
pub struct CompleteIngest {
    pub job_id: i64,
    pub lease_id: uuid::Uuid,
    pub file: CreateFile,
    pub child_tasks: Vec<ProcessingJobKind>,
}
