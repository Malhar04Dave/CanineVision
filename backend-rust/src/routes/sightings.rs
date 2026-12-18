use crate::{
    db::AppState,
    error::{AppError, AppResult},
    middleware::auth::AuthUser,
    services::{
        anomaly::evaluate_sighting_kinematics, ml_client::infer_dog_image, storage::StorageService,
    },
};
use axum::{
    Json, Router,
    extract::{Multipart, Path, Query, State},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const SIMILARITY_THRESHOLD: f64 = 0.78;
const SEARCH_RADIUS_METERS: f64 = 25000.0;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", post(create_sighting))
        .route("/nearby", get(get_nearby_sightings))
        .route("/dogs/{dog_id}/trail", get(get_dog_movement_trail))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SightingResponse {
    pub sighting_id: Uuid,
    pub dog_id: Uuid,
    pub is_new_dog: bool,
    pub similarity_score: Option<f64>,
    pub anomaly_flag: bool,
    pub anomaly_reason: Option<String>,
    pub image_key: String,
    pub cropped_image_key: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct NearbyQuery {
    pub lat: f64,
    pub lon: f64,
    #[param(default = 2000.0)]
    pub radius_meters: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NearbySightingItem {
    pub sighting_id: Uuid,
    pub dog_id: Uuid,
    pub dog_name: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub distance_meters: f64,
    pub recorded_at: DateTime<Utc>,
    pub anomaly_flag: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DogTrailResponse {
    pub dog_id: Uuid,
    pub point_count: i64,
    pub geojson_linestring: Option<serde_json::Value>,
}

/// Formats a Vec<f32> into pgvector's '[0.1,0.2,...]' literal format
fn to_pgvector_literal(vec: &[f32]) -> String {
    let inner: Vec<String> = vec.iter().map(|v| format!("{v:.6}")).collect();
    format!("[{}]", inner.join(","))
}

#[utoipa::path(
    post,
    path = "/api/v1/sightings",
    security(("bearer_auth" = [])),
    request_body(content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Sighting processed, dog identified/created", body = SightingResponse),
        (status = 400, description = "No dog detected or invalid metadata")
    ),
    tag = "Sightings"
)]
pub async fn create_sighting(
    State(state): State<AppState>,
    auth_user: AuthUser,
    mut multipart: Multipart,
) -> AppResult<Json<SightingResponse>> {
    let mut image_bytes: Option<Vec<u8>> = None;
    let mut filename = "sighting.jpg".to_string();
    let mut lat: Option<f64> = None;
    let mut lon: Option<f64> = None;
    let mut gps_accuracy: Option<f64> = None;
    let mut recorded_at: DateTime<Utc> = Utc::now();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart error: {e}")))?
    {
        match field.name().unwrap_or_default() {
            "image" => {
                if let Some(fname) = field.file_name() {
                    filename = fname.to_string();
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("Failed reading image: {e}")))?;
                image_bytes = Some(data.to_vec());
            }
            "lat" => {
                let text = field.text().await.unwrap_or_default();
                lat = text.parse().ok();
            }
            "lon" => {
                let text = field.text().await.unwrap_or_default();
                lon = text.parse().ok();
            }
            "gps_accuracy_meters" => {
                let text = field.text().await.unwrap_or_default();
                gps_accuracy = text.parse().ok();
            }
            "recorded_at" => {
                let text = field.text().await.unwrap_or_default();
                if let Ok(dt) = DateTime::parse_from_rfc3339(&text) {
                    recorded_at = dt.with_timezone(&Utc);
                }
            }
            _ => {}
        }
    }

    let raw_bytes = image_bytes.ok_or_else(|| AppError::BadRequest("Missing 'image' field".into()))?;
    let lat = lat.ok_or_else(|| AppError::BadRequest("Missing or invalid 'lat'".into()))?;
    let lon = lon.ok_or_else(|| AppError::BadRequest("Missing or invalid 'lon'".into()))?;

    // 1. Run YOLO detection + 512-d Re-ID embedding via Python ML service
    let ml_result = infer_dog_image(
        &state.http_client,
        &state.config.ml_service_url,
        raw_bytes.clone(),
        filename,
    )
    .await?;

    if !ml_result.detected {
        return Err(AppError::BadRequest(ml_result.message));
    }

    let embedding = ml_result
        .embedding
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("ML returned detected=true without embedding")))?;
    let vec_literal = to_pgvector_literal(&embedding);

    // 2. Upload original & cropped images to MinIO
    let storage = StorageService::new(&state.config)?;
    storage.ensure_bucket_exists().await?;
    let image_key = storage.upload_jpeg("raw", &raw_bytes).await?;

    let cropped_image_key = if let Some(b64) = ml_result.cropped_image_base64 {
        if let Ok(crop_bytes) = BASE64.decode(b64) {
            Some(storage.upload_jpeg("cropped", &crop_bytes).await?)
        } else {
            None
        }
    } else {
        None
    };

    // 3. Re-ID Vector + PostGIS Spatial Candidate Search (within 5km)
    // Cosine similarity = 1.0 - cosine_distance (<=>)
    let candidate = sqlx::query(
        r#"
        SELECT
            id,
            1.0 - (primary_embedding <=> $1::vector) AS similarity,
            ST_Distance(
                last_known_location,
                ST_SetSRID(ST_MakePoint($2, $3), 4326)::geography
            ) AS distance_meters,
            last_seen_at
        FROM dogs
        WHERE last_known_location IS NULL
           OR ST_DWithin(
                last_known_location,
                ST_SetSRID(ST_MakePoint($2, $3), 4326)::geography,
                $4
              )
        ORDER BY primary_embedding <=> $1::vector ASC
        LIMIT 1
        "#,
    )
    .bind(&vec_literal)
    .bind(lon)
    .bind(lat)
    .bind(SEARCH_RADIUS_METERS)
    .fetch_optional(&state.db)
    .await?;

    let (dog_id, is_new_dog, similarity_score, prev_dist, prev_time) = match candidate {
        Some(row) => {
            let sim: f64 = row.get("similarity");
            if sim >= SIMILARITY_THRESHOLD {
                let id: Uuid = row.get("id");
                let dist: Option<f64> = row.get("distance_meters");
                let seen: Option<DateTime<Utc>> = row.get("last_seen_at");
                (id, false, Some(sim), dist, seen)
            } else {
                let new_id = create_new_dog(&state.db, &vec_literal, lon, lat, recorded_at).await?;
                (new_id, true, Some(sim), None, None)
            }
        }
        None => {
            let new_id = create_new_dog(&state.db, &vec_literal, lon, lat, recorded_at).await?;
            (new_id, true, None, None, None)
        }
    };

    // 4. Kinematic Anomaly Validation
    let anomaly = evaluate_sighting_kinematics(
        lat,
        lon,
        gps_accuracy,
        recorded_at,
        prev_dist,
        prev_time,
    )
    .map_err(AppError::BadRequest)?;

    // 5. Insert Sighting Record
    let sighting_id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO sightings (
            id, dog_id, user_id, image_key, cropped_image_key,
            embedding, similarity_score, location, gps_accuracy_meters,
            recorded_at, anomaly_flag, anomaly_reason
        )
        VALUES (
            $1, $2, $3, $4, $5,
            $6::vector, $7, ST_SetSRID(ST_MakePoint($8, $9), 4326)::geography, $10,
            $11, $12, $13
        )
        "#,
    )
    .bind(sighting_id)
    .bind(dog_id)
    .bind(auth_user.user_id)
    .bind(&image_key)
    .bind(&cropped_image_key)
    .bind(&vec_literal)
    .bind(similarity_score)
    .bind(lon)
    .bind(lat)
    .bind(gps_accuracy)
    .bind(recorded_at)
    .bind(anomaly.is_anomaly)
    .bind(&anomaly.reason)
    .execute(&state.db)
    .await?;

    // 6. Update Dog's Last Known Location if Matched & Not Anomalous
    if !is_new_dog && !anomaly.is_anomaly {
        sqlx::query(
            r#"
            UPDATE dogs
            SET last_known_location = ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography,
                last_seen_at = GREATEST(last_seen_at, $3),
                embedding_count = embedding_count + 1
            WHERE id = $4
            "#,
        )
        .bind(lon)
        .bind(lat)
        .bind(recorded_at)
        .bind(dog_id)
        .execute(&state.db)
        .await?;
    }

    Ok(Json(SightingResponse {
        sighting_id,
        dog_id,
        is_new_dog,
        similarity_score,
        anomaly_flag: anomaly.is_anomaly,
        anomaly_reason: anomaly.reason,
        image_key,
        cropped_image_key,
    }))
}

async fn create_new_dog(
    db: &sqlx::PgPool,
    vec_literal: &str,
    lon: f64,
    lat: f64,
    recorded_at: DateTime<Utc>,
) -> AppResult<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO dogs (id, primary_embedding, last_seen_at, last_known_location)
        VALUES ($1, $2::vector, $3, ST_SetSRID(ST_MakePoint($4, $5), 4326)::geography)
        "#,
    )
    .bind(id)
    .bind(vec_literal)
    .bind(recorded_at)
    .bind(lon)
    .bind(lat)
    .execute(db)
    .await?;
    Ok(id)
}

#[utoipa::path(
    get,
    path = "/api/v1/sightings/nearby",
    params(NearbyQuery),
    responses(
        (status = 200, description = "Sightings within radius", body = Vec<NearbySightingItem>)
    ),
    tag = "Sightings"
)]
pub async fn get_nearby_sightings(
    State(state): State<AppState>,
    Query(params): Query<NearbyQuery>,
) -> AppResult<Json<Vec<NearbySightingItem>>> {
    let radius = params.radius_meters.unwrap_or(2000.0).min(25_000.0);

    let rows = sqlx::query(
        r#"
        SELECT
            s.id AS sighting_id,
            s.dog_id,
            d.name AS dog_name,
            ST_Y(s.location::geometry) AS lat,
            ST_X(s.location::geometry) AS lon,
            ST_Distance(
                s.location,
                ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography
            ) AS distance_meters,
            s.recorded_at,
            s.anomaly_flag
        FROM sightings s
        JOIN dogs d ON d.id = s.dog_id
        WHERE ST_DWithin(
            s.location,
            ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography,
            $3
        )
        ORDER BY s.recorded_at DESC
        LIMIT 100
        "#,
    )
    .bind(params.lon)
    .bind(params.lat)
    .bind(radius)
    .fetch_all(&state.db)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| NearbySightingItem {
            sighting_id: r.get("sighting_id"),
            dog_id: r.get("dog_id"),
            dog_name: r.get("dog_name"),
            lat: r.get("lat"),
            lon: r.get("lon"),
            distance_meters: r.get("distance_meters"),
            recorded_at: r.get("recorded_at"),
            anomaly_flag: r.get("anomaly_flag"),
        })
        .collect();

    Ok(Json(items))
}

#[utoipa::path(
    get,
    path = "/api/v1/sightings/dogs/{dog_id}/trail",
    params(("dog_id" = Uuid, Path, description = "Dog UUID")),
    responses(
        (status = 200, description = "GeoJSON LineString movement trail", body = DogTrailResponse)
    ),
    tag = "Sightings"
)]
pub async fn get_dog_movement_trail(
    State(state): State<AppState>,
    Path(dog_id): Path<Uuid>,
) -> AppResult<Json<DogTrailResponse>> {
    let row = sqlx::query(
        r#"
        SELECT
            COUNT(*) AS point_count,
            CASE
                WHEN COUNT(*) >= 2 THEN
                    ST_AsGeoJSON(
                        ST_MakeLine(location::geometry ORDER BY recorded_at ASC)
                    )::jsonb
                ELSE NULL
            END AS geojson_linestring
        FROM sightings
        WHERE dog_id = $1 AND anomaly_flag = FALSE
        "#,
    )
    .bind(dog_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(DogTrailResponse {
        dog_id,
        point_count: row.get("point_count"),
        geojson_linestring: row.get("geojson_linestring"),
    }))
}
