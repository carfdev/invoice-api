use crate::domain::repositories::StorageClient;
use async_trait::async_trait;
use bytes::Bytes;

pub struct LocalStorageClient;

impl LocalStorageClient {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl StorageClient for LocalStorageClient {
    async fn upload_document(&self, key: &str, _content: Bytes, _content_type: &str) -> Result<String, String> {
        // Return a mock URL for now
        Ok(format!("https://storage.local/{}", key))
    }
}
