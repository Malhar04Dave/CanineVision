use crate::{
    db::AppState,
    error::{AppError, AppResult},
    middleware::auth::{AuthUser, TrustedUser},
    models::user::UserRole,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const TRUSTED_PROMOTION_THRESHOLD: i32 = 50;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/zones", post(create_feeding_zone))
        .route("/zones/nearby", get(get_nearby_feeding_zones))
        .route("/logs", post(log_feeding_event))
        .route("/sightings/{sighting_id}/verify", post(verify_sighting))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateFeedingZoneRequest {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedingZoneResponse {
    pub id: Uuid,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub distance_meters: Option<f64>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct NearbyZonesQuery {
    pub lat: f64,
    pub lon: f64,
    #[param(default = 3000.0)]
    pub radius_meters: Option<f64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateFeedingLogRequest {
    pub dog_id: Option<Uuid>,
    pub zone_id: Option<Uuid>,
    pub lat: f64,
    pub lon: f64,
    pub food_type: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedingLogResponse {
    pub id: Uuid,
    pub dog_id: Option<Uuid>,
    pub zone_id: Option<Uuid>,
    pub feeder_id: Uuid,
    pub is_verified: bool,
    pub fed_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifySightingRequest {
    pub is_valid: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VerifySightingResponse {
    pub sighting_id: Uuid,
    pub is_verified: bool,
    pub anomaly_flag: bool,
    pub submitter_new_trust_score: i32,
}

#[utoipa::path(
    post,
    path = "/api/v1/feeding/zones",
    security(("bearer_auth" = [])),
    request_body = CreateFeedingZoneRequest,
    responses(
        (status = 200, description = "Official feeding zone created", body = FeedingZoneResponse),
        (status = 403, description = "Requires trusted or admin role")
    ),
    tag = "Feeding & Verification"
)]
pub async fn create_feeding_zone(
    State(state): State<AppState>,
    TrustedUser(auth_user): TrustedUser,
    Json(payload): Json<CreateFeedingZoneRequest>,
) -> AppResult<Json<FeedingZoneResponse>> {
    if payload.name.trim().is_empty() {
        return Err(AppError::BadRequest("Zone name cannot be empty".into()));
    }

    let row = sqlx::query(
        r#"
        INSERT INTO feeding_zones (name, location, created_by)
        VALUES ($1, ST_SetSRID(ST_MakePoint($2, $3), 4326)::geography, $4)
        RETURNING id, name, created_at
        "#,
    )
    .bind(payload.name.trim())
    .bind(payload.lon)
    .bind(payload.lat)
    .bind(auth_user.user_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(FeedingZoneResponse {
        id: row.get("id"),
        name: row.get("name"),
        lat: payload.lat,
        lon: payload.lon,
        distance_meters: Some(0.0),
        created_at: row.get("created_at"),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/feeding/zones/nearby",
    params(NearbyZonesQuery),
    responses(
        (status = 200, description = "Active feeding zones within radius", body = Vec<FeedingZoneResponse>)
    ),
    tag = "Feeding & Verification"
)]
pub async fn get_nearby_feeding_zones(
    State(state): State<AppState>,
    Query(params): Query<NearbyZonesQuery>,
) -> AppResult<Json<Vec<FeedingZoneResponse>>> {
    let radius = params.radius_meters.unwrap_or(3000.0).min(25_000.0);

    let rows = sqlx::query(
        r#"
        SELECT
            id,
            name,
            ST_Y(location::geometry) AS lat,
            ST_X(location::geometry) AS lon,
            ST_Distance(
                location,
                ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography
            ) AS distance_meters,
            created_at
        FROM feeding_zones
        WHERE is_active = TRUE
          AND ST_DWithin(
                location,
                ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography,
                $3
              )
        ORDER BY distance_meters ASC
        "#,
    )
    .bind(params.lon)
    .bind(params.lat)
    .bind(radius)
    .fetch_all(&state.db)
    .await?;

    let zones = rows
        .into_iter()
        .map(|r| FeedingZoneResponse {
            id: r.get("id"),
            name: r.get("name"),
            lat: r.get("lat"),
            lon: r.get("lon"),
            distance_meters: Some(r.get("distance_meters")),
            created_at: r.get("created_at"),
        })
        .collect();

    Ok(Json(zones))
}

#[utoipa::path(
    post,
    path = "/api/v1/feeding/logs",
    security(("bearer_auth" = [])),
    request_body = CreateFeedingLogRequest,
    responses(
        (status = 200, description = "Feeding event logged", body = FeedingLogResponse)
    ),
    tag = "Feeding & Verification"
)]
pub async fn log_feeding_event(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<CreateFeedingLogRequest>,
) -> AppResult<Json<FeedingLogResponse>> {
    let auto_verified = matches!(auth_user.role, UserRole::Trusted | UserRole::Admin);

    let row = sqlx::query(
        r#"
        INSERT INTO feeding_logs (dog_id, zone_id, feeder_id, location, food_type, notes, is_verified)
        VALUES ($1, $2, $3, ST_SetSRID(ST_MakePoint($4, $5), 4326)::geography, $6, $7, $8)
        RETURNING id, dog_id, zone_id, feeder_id, is_verified, fed_at
        "#,
    )
    .bind(payload.dog_id)
    .bind(payload.zone_id)
    .bind(auth_user.user_id)
    .bind(payload.lon)
    .bind(payload.lat)
    .bind(payload.food_type)
    .bind(payload.notes)
    .bind(auto_verified)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(FeedingLogResponse {
        id: row.get("id"),
        dog_id: row.get("dog_id"),
        zone_id: row.get("zone_id"),
        feeder_id: row.get("feeder_id"),
        is_verified: row.get("is_verified"),
        fed_at: row.get("fed_at"),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/feeding/sightings/{sighting_id}/verify",
    security(("bearer_auth" = [])),
    params(("sighting_id" = Uuid, Path, description = "Sighting UUID to verify")),
    request_body = VerifySightingRequest,
    responses(
        (status = 200, description = "Sighting verified and submitter trust updated", body = VerifySightingResponse),
        (status = 403, description = "Requires trusted or admin role"),
        (status = 404, description = "Sighting not found")
    ),
    tag = "Feeding & Verification"
)]
pub async fn verify_sighting(
    State(state): State<AppState>,
    TrustedUser(verifier): TrustedUser,
    Path(sighting_id): Path<Uuid>,
    Json(payload): Json<VerifySightingRequest>,
) -> AppResult<Json<VerifySightingResponse>> {
    let mut tx = state.db.begin().await?;

    let sighting_row = sqlx::query(
        r#"
        UPDATE sightings
        SET is_verified = $1,
            verified_by = $2,
            anomaly_flag = CASE WHEN $1 = TRUE THEN FALSE ELSE TRUE END
        WHERE id = $3
        RETURNING user_id, is_verified, anomaly_flag
        "#,
    )
    .bind(payload.is_valid)
    .bind(verifier.user_id)
    .bind(sighting_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Sighting not found".into()))?;

    let submitter_id: Uuid = sighting_row.get("user_id");
    let delta = if payload.is_valid { 5 } else { -10 };

    let user_row = sqlx::query(
        r#"
        UPDATE users
        SET trust_score = GREATEST(0, trust_score + $1),
            role = CASE
                WHEN role = 'standard' AND (trust_score + $1) >= $2 THEN 'trusted'::user_role
                ELSE role
            END,
            updated_at = NOW()
        WHERE id = $3
        RETURNING trust_score
        "#,
    )
    .bind(delta)
    .bind(TRUSTED_PROMOTION_THRESHOLD)
    .bind(submitter_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(VerifySightingResponse {
        sighting_id,
        is_verified: sighting_row.get("is_verified"),
        anomaly_flag: sighting_row.get("anomaly_flag"),
        submitter_new_trust_score: user_row.get("trust_score"),
    }))
}
