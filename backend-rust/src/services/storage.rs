use crate::{config::AppConfig, error::AppError};
use s3::{Bucket, BucketConfiguration, Region, creds::Credentials};
use uuid::Uuid;

pub struct StorageService {
    bucket: Box<Bucket>,
    bucket_name: String,
    region: Region,
    credentials: Credentials,
}

impl StorageService {
    pub fn new(config: &AppConfig) -> Result<Self, AppError> {
        let region = Region::Custom {
            region: "us-east-1".to_owned(),
            endpoint: config.s3_endpoint.clone(),
        };
        let credentials = Credentials::new(
            Some(&config.s3_access_key),
            Some(&config.s3_secret_key),
            None,
            None,
            None,
        )
        .map_err(|e| AppError::Internal(anyhow::anyhow!("S3 credentials error: {e}")))?;

        let bucket = Bucket::new(
            &config.s3_bucket,
            region.clone(),
            credentials.clone(),
        )
        .map_err(|e| AppError::Internal(anyhow::anyhow!("S3 bucket init error: {e}")))?
        .with_path_style();

        Ok(Self {
            bucket,
            bucket_name: config.s3_bucket.clone(),
            region,
            credentials,
        })
    }

    pub async fn ensure_bucket_exists(&self) -> Result<(), AppError> {
        if !self.bucket.exists().await.unwrap_or(false) {
            Bucket::create_with_path_style(
                &self.bucket_name,
                self.region.clone(),
                self.credentials.clone(),
                BucketConfiguration::public(),
            )
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("Failed to create bucket: {e}")))?;
        }
        Ok(())
    }

    pub async fn upload_jpeg(&self, folder: &str, bytes: &[u8]) -> Result<String, AppError> {
        let key = format!("{}/{}.jpg", folder, Uuid::new_v4());
        self.bucket
            .put_object_with_content_type(&key, bytes, "image/jpeg")
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("MinIO upload failed: {e}")))?;
        Ok(key)
    }
}
