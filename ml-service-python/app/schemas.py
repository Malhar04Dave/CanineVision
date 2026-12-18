from pydantic import BaseModel, Field


class BoundingBox(BaseModel):
    x1: float
    y1: float
    x2: float
    y2: float
    confidence: float


class DogDetectionResult(BaseModel):
    detected: bool
    dog_count: int
    primary_box: BoundingBox | None = None
    embedding: list[float] | None = Field(
        default=None,
        description="512-dimensional L2-normalized feature vector for pgvector cosine search",
    )
    cropped_image_base64: str | None = Field(
        default=None,
        description="Base64-encoded JPEG of the cropped dog for MinIO storage",
    )
    message: str
