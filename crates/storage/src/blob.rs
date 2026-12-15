//! Object storage for uploaded originals and rendered page images.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Error)]
pub enum BlobError {
    #[error("{0}")]
    Message(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type BlobResult<T> = Result<T, BlobError>;

#[async_trait]
pub trait BlobStore: Send + Sync {
    async fn get(&self, key: &str) -> BlobResult<Option<Vec<u8>>>;
    async fn put(&self, key: &str, bytes: &[u8]) -> BlobResult<()>;
    async fn exists(&self, key: &str) -> BlobResult<bool>;
    async fn remove_tree(&self, prefix: &str) -> BlobResult<()>;
}

pub fn sanitize_file_name(name: &str) -> String {
    let base = std::path::Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("upload.bin");
    base.chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect()
}

pub fn source_upload_key(source_id: &str, file_name: &str) -> String {
    format!("{}/{}", source_id, sanitize_file_name(file_name))
}

pub fn source_page_key(source_id: &str, page: u32) -> String {
    format!("{}/pages/{page:04}.png", source_id)
}

pub fn open_blob_store(files_dir: PathBuf) -> BlobResult<Arc<dyn BlobStore>> {
    let backend = std::env::var("BLOB_BACKEND").unwrap_or_else(|_| "local".into());
    match backend.as_str() {
        "local" => Ok(Arc::new(LocalBlobStore { root: files_dir })),
        "s3" => Ok(Arc::new(S3BlobStore)),
        other => Err(BlobError::Message(format!("unknown BLOB_BACKEND: {other}"))),
    }
}

#[derive(Debug, Clone)]
struct LocalBlobStore {
    root: PathBuf,
}

impl LocalBlobStore {
    fn path_for(&self, key: &str) -> PathBuf {
        self.root.join(key)
    }
}

#[async_trait]
impl BlobStore for LocalBlobStore {
    async fn get(&self, key: &str) -> BlobResult<Option<Vec<u8>>> {
        let path = self.path_for(key);
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> BlobResult<()> {
        let path = self.path_for(key);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut file = tokio::fs::File::create(&path).await?;
        file.write_all(bytes).await?;
        file.flush().await?;
        Ok(())
    }

    async fn exists(&self, key: &str) -> BlobResult<bool> {
        Ok(tokio::fs::try_exists(self.path_for(key)).await?)
    }

    async fn remove_tree(&self, prefix: &str) -> BlobResult<()> {
        let path = self.path_for(prefix);
        match tokio::fs::remove_dir_all(path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }
}

/// Placeholder until MinIO / S3 wiring ships.
struct S3BlobStore;

const S3_NOT_CONFIGURED: &str = "S3 blob backend is not configured";

#[async_trait]
impl BlobStore for S3BlobStore {
    async fn get(&self, _key: &str) -> BlobResult<Option<Vec<u8>>> {
        Err(BlobError::Message(S3_NOT_CONFIGURED.into()))
    }

    async fn put(&self, _key: &str, _bytes: &[u8]) -> BlobResult<()> {
        Err(BlobError::Message(S3_NOT_CONFIGURED.into()))
    }

    async fn exists(&self, _key: &str) -> BlobResult<bool> {
        Err(BlobError::Message(S3_NOT_CONFIGURED.into()))
    }

    async fn remove_tree(&self, _prefix: &str) -> BlobResult<()> {
        Err(BlobError::Message(S3_NOT_CONFIGURED.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_key_is_zero_padded() {
        assert_eq!(source_page_key("src-1", 7), "src-1/pages/0007.png");
    }
}