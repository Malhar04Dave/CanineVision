mod config;
mod db;
mod error;
mod middleware;
mod models;
mod routes;
mod services;

use axum::{Json, Router, routing::get};
use serde_json::{Value, json};
use std::net::SocketAddr;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    config::AppConfig,
    db::{AppState, init_pool},
    models::user::{AuthResponse, LoginRequest, RegisterRequest, UserResponse, UserRole},
    routes::sightings::{DogTrailResponse, NearbySightingItem, SightingResponse}, // <-- ADD THIS
};

use crate::routes::feeding::{
    CreateFeedingLogRequest, CreateFeedingZoneRequest, FeedingLogResponse,
    FeedingZoneResponse, VerifySightingRequest, VerifySightingResponse,
};


struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(
        routes::auth::register,
        routes::auth::login,
        routes::auth::me,
        routes::sightings::create_sighting,          
        routes::sightings::get_nearby_sightings,     
        routes::sightings::get_dog_movement_trail,
        routes::feeding::create_feeding_zone,
        routes::feeding::get_nearby_feeding_zones, 
        routes::feeding::log_feeding_event, 
        routes::feeding::verify_sighting   
    ),
    components(schemas(
        UserRole,
        UserResponse,
        RegisterRequest,
        LoginRequest,
        AuthResponse,
        SightingResponse,
        NearbySightingItem,
        DogTrailResponse,
        CreateFeedingZoneRequest, 
        FeedingZoneResponse, 
        CreateFeedingLogRequest, 
        FeedingLogResponse, 
        VerifySightingRequest, 
        VerifySightingResponse
    )),
    modifiers(&SecurityAddon),
    tags(
        (name = "Auth", description = "Authentication & Role-Based Access Control"),
        (name = "Sightings", description = "Dog Identification, Geospatial Tracking & Trails"),
        (name = "Feeding & Verification", description = "Community Feeding Zones, Logs & RBAC Verification")
    ),
    info(
        title = "CanineVision API",
        version = "0.1.0",
        description = "Crowdsourced Stray Dog Identification & Geospatial Intelligence System"
    )
)]
struct ApiDoc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,caninevision_backend=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = AppConfig::from_env()?;
    let pool = init_pool(&config.database_url).await?;

    let state = AppState {
        db: pool,
        config: config.clone(),
        http_client: reqwest::Client::new(),
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .nest("/api/v1/auth", routes::auth::router())
        .nest("/api/v1/sightings", routes::sightings::router())
        .nest("/api/v1/feeding", routes::feeding::router())
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!("CanineVision API listening on http://{}", addr);
    tracing::info!("Swagger UI available at http://localhost:{}/swagger-ui", config.port);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn health_check() -> Json<Value> {
    Json(json!({ "status": "ok", "service": "caninevision-backend" }))
}
