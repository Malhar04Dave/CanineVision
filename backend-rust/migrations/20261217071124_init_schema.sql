-- Add migration script here
-- Ensure extensions exist (idempotent)
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS vector;
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

-- 1. User Roles Enum
CREATE TYPE user_role AS ENUM ('standard', 'trusted', 'admin');

-- 2. Users Table (Auth, RBAC & Trust Score)
CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    email VARCHAR(255) NOT NULL UNIQUE,
    username VARCHAR(100) NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role user_role NOT NULL DEFAULT 'standard',
    trust_score INTEGER NOT NULL DEFAULT 10,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. Dogs Table (Re-ID Profiles & Centroid Embedding)
-- 512-dimensional normalized embedding vector from the PyTorch Re-ID backbone
CREATE TABLE dogs (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(100),                          -- Optional community-assigned nickname
    primary_embedding vector(512) NOT NULL,     -- L2-normalized feature vector
    embedding_count INTEGER NOT NULL DEFAULT 1, -- Used for running-average centroid updates
    health_status VARCHAR(50) NOT NULL DEFAULT 'healthy',
    is_neutered BOOLEAN NOT NULL DEFAULT FALSE,
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_known_location GEOGRAPHY(POINT, 4326),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 4. Sightings Table (Geospatial History & Anomaly Detection)
CREATE TABLE sightings (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    dog_id UUID NOT NULL REFERENCES dogs(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    image_key TEXT NOT NULL,                    -- Object key in MinIO/S3
    cropped_image_key TEXT,                     -- YOLO-cropped dog image key
    embedding vector(512) NOT NULL,
    similarity_score DOUBLE PRECISION,          -- Cosine similarity against matched dog
    location GEOGRAPHY(POINT, 4326) NOT NULL,   -- WGS84 (Longitude, Latitude)
    gps_accuracy_meters DOUBLE PRECISION,
    recorded_at TIMESTAMPTZ NOT NULL,
    is_verified BOOLEAN NOT NULL DEFAULT FALSE,
    verified_by UUID REFERENCES users(id) ON DELETE SET NULL,
    anomaly_flag BOOLEAN NOT NULL DEFAULT FALSE,
    anomaly_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 5. Feeding Stations & Community Feeding Logs
CREATE TABLE feeding_zones (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(150) NOT NULL,
    location GEOGRAPHY(POINT, 4326) NOT NULL,
    created_by UUID NOT NULL REFERENCES users(id),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE feeding_logs (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    dog_id UUID REFERENCES dogs(id) ON DELETE SET NULL,
    zone_id UUID REFERENCES feeding_zones(id) ON DELETE SET NULL,
    feeder_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    location GEOGRAPHY(POINT, 4326) NOT NULL,
    food_type VARCHAR(100),
    notes TEXT,
    proof_image_key TEXT,
    is_verified BOOLEAN NOT NULL DEFAULT FALSE,
    fed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 6. Spatial & Vector Indexes for Real-Time Queries
-- GIST spatial indexes for fast ST_DWithin radius searches and bounding-box map queries
CREATE INDEX idx_dogs_last_location ON dogs USING GIST (last_known_location);
CREATE INDEX idx_sightings_location ON sightings USING GIST (location);
CREATE INDEX idx_feeding_zones_location ON feeding_zones USING GIST (location);
CREATE INDEX idx_feeding_logs_location ON feeding_logs USING GIST (location);

-- Chronological index per dog for fast movement trail (ST_MakeLine) reconstruction
CREATE INDEX idx_sightings_dog_time ON sightings (dog_id, recorded_at DESC);

-- HNSW index for fast cosine distance (<=>) Re-ID similarity search
CREATE INDEX idx_dogs_embedding_hnsw ON dogs USING hnsw (primary_embedding vector_cosine_ops);
