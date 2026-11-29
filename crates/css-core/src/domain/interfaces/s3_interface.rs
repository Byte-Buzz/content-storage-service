use std::path::Path;

use crate::domain::{
    errors::RepositoryError,
    models::{
        ObjectInfo, PresignedGetRequest, PresignedPost, PresignedPostRequest, UploadObjectRequest,
    },
};

#[async_trait::async_trait]
pub trait S3Interface: Send + Sync {
    fn create_presigned_post(
        &self,
        req: PresignedPostRequest,
    ) -> Result<PresignedPost, RepositoryError>;

    async fn head_object(
        &self,
        bucket: &str,
        key: &str,
    ) -> Result<Option<ObjectInfo>, RepositoryError>;

    async fn read_object_head(
        &self,
        bucket: &str,
        key: &str,
        len: usize,
    ) -> Result<Vec<u8>, RepositoryError>;

    async fn download_object(
        &self,
        bucket: &str,
        key: &str,
        path: &Path,
    ) -> Result<(), RepositoryError>;

    async fn presign_get(&self, req: PresignedGetRequest) -> Result<String, RepositoryError>;
    async fn upload_object(&self, req: UploadObjectRequest) -> Result<(), RepositoryError>;
    async fn delete_object(&self, bucket: &str, key: &str) -> Result<(), RepositoryError>;

    fn clone_box(&self) -> Box<dyn S3Interface + Send + Sync>;
}
