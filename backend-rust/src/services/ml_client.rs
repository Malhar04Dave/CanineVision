use crate::error::AppError;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct BoundingBox {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub confidence: f64,
}

#[derive(Debug, Deserialize)]
pub struct MlInferenceResponse {
    pub detected: bool,
    pub dog_count: i32,
    pub primary_box: Option<BoundingBox>,
    pub embedding: Option<Vec<f32>>,
    pub cropped_image_base64: Option<String>,
    pub message: String,
}

pub async fn infer_dog_image(
    client: &reqwest::Client,
    ml_service_url: &str,
    image_bytes: Vec<u8>,
    filename: String,
) -> Result<MlInferenceResponse, AppError> {
    let part = Part::bytes(image_bytes)
        .file_name(filename)
        .mime_str("image/jpeg")
        .map_err(|e| AppError::Internal(e.into()))?;

    let form = Form::new().part("file", part);
    let url = format!("{}/infer", ml_service_url.trim_end_matches('/'));

    let resp = client
        .post(&url)
        .multipart(form)
        .send()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("ML service unreachable: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::BadRequest(format!(
            "ML inference rejected image ({status}): {body}"
        )));
    }

    resp.json::<MlInferenceResponse>()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Invalid ML JSON response: {e}")))
}
