use std::{collections::HashMap, path::PathBuf};

use time::OffsetDateTime;

pub struct PresignedPostRequest {
    pub key: String,
    pub content_type: String,
    pub max_size: u64,
    pub expires_at: OffsetDateTime,
}

pub struct PresignedPost {
    pub url: String,
    pub fields: HashMap<String, String>,
    pub expires_at: OffsetDateTime,
}

pub struct DownloadUrlRequest {
    pub file_id: uuid::Uuid,
    pub variant: Option<String>,
    pub download_name: Option<String>,
}

pub struct PresignedGetRequest {
    pub key: String,
    pub download_name: Option<String>,
    pub signed_at: OffsetDateTime,
    pub expires_in: std::time::Duration,
}

pub struct PresignedGet {
    pub file_id: uuid::Uuid,
    pub variant: Option<String>,
    pub url: String,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub size: i64,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UploadObjectRequest {
    pub bucket: String,
    pub key: String,
    pub path: PathBuf,
    pub content_type: String,
    pub content_disposition: Option<String>,
}
