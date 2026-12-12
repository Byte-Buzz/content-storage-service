use css_core::domain::models::{OutboxEvent, ProcessingTask, RejectReason};
use prost::Message;

pub mod content_storage {
    tonic::include_proto!("content_storage.v1");
}

pub const FILE_RECEIVED: &str = "file.received";
pub const FILE_REJECTED: &str = "file.rejected";

pub struct Received {
    pub app: String,
    pub file_id: uuid::Uuid,
    pub size: u64,
    pub content_type: String,
    pub verified: bool,
    pub original_key: String,
    pub tasks: Vec<ProcessingTask>,
    pub skipped_tasks: Vec<ProcessingTask>,
    pub external_tasks: Vec<String>,
    pub info: Vec<u8>,
}

pub fn file_received(file: Received) -> OutboxEvent {
    let message = content_storage::FileReceived {
        app: file.app,
        file_id: file.file_id.to_string(),
        content_type: file.content_type,
        verified: file.verified,
        size: file.size,
        original_key: file.original_key,
        tasks: file.tasks.iter().cloned().map(processing_task).collect(),
        skipped_tasks: file
            .skipped_tasks
            .iter()
            .cloned()
            .map(processing_task)
            .collect(),
        external_tasks: file.external_tasks,
        info: file.info,
    };

    OutboxEvent {
        routing_key: FILE_RECEIVED.to_owned(),
        payload: message.encode_to_vec(),
    }
}

pub fn file_rejected(file_id: uuid::Uuid, reason: RejectReason) -> OutboxEvent {
    let message = content_storage::FileRejected {
        file_id: file_id.to_string(),
        reason: rejection_reason(reason),
        details: reason.to_string(),
    };

    OutboxEvent {
        routing_key: FILE_REJECTED.to_owned(),
        payload: message.encode_to_vec(),
    }
}

fn processing_task(task: ProcessingTask) -> i32 {
    let task = match task {
        ProcessingTask::Thumbnails => content_storage::ProcessingTask::Thumbnails,
        ProcessingTask::Frames => content_storage::ProcessingTask::Frames,
        ProcessingTask::Transcode => content_storage::ProcessingTask::Transcode,
    };
    task as i32
}

fn rejection_reason(reason: RejectReason) -> i32 {
    let reason = match reason {
        RejectReason::AppNotFound => content_storage::RejectReason::AppNotFound,
        RejectReason::MediaError => content_storage::RejectReason::MediaError,
        RejectReason::TooLarge => content_storage::RejectReason::TooLarge,
        RejectReason::TypeNotAccepted => content_storage::RejectReason::TypeNotAccepted,
        RejectReason::TypeUnverified => content_storage::RejectReason::TypeUnverified,
    };

    reason as i32
}
