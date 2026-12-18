import base64
import io
from contextlib import asynccontextmanager
from fastapi import FastAPI, File, HTTPException, UploadFile
from PIL import Image, UnidentifiedImageError

from app.detector import DogDetector
from app.embedder import CanineReIDEmbedder
from app.schemas import DogDetectionResult

ml_models: dict = {}


@asynccontextmanager
async def lifespan(app: FastAPI):
    ml_models["detector"] = DogDetector(weights_path="weights/yolo26n.pt")
    ml_models["embedder"] = CanineReIDEmbedder()
    yield
    ml_models.clear()


app = FastAPI(
    title="CanineVision ML Inference Service",
    version="0.1.0",
    lifespan=lifespan,
)


@app.get("/health")
def health_check():
    return {"status": "ok", "service": "caninevision-ml"}


@app.post("/infer", response_model=DogDetectionResult)
async def infer_dog(file: UploadFile = File(...)):
    raw_bytes = await file.read()
    try:
        image = Image.open(io.BytesIO(raw_bytes)).convert("RGB")
    except UnidentifiedImageError:
        raise HTTPException(status_code=400, detail="Invalid or corrupted image file")

    detector: DogDetector = ml_models["detector"]
    embedder: CanineReIDEmbedder = ml_models["embedder"]

    cropped, bbox, dog_count = detector.detect_and_crop(image)

    if cropped is None or bbox is None:
        return DogDetectionResult(
            detected=False,
            dog_count=0,
            message="No dog detected in submitted image",
        )

    embedding = embedder.extract_embedding(cropped)

    # Encode cropped dog image as JPEG base64 for Rust backend to store in MinIO
    buf = io.BytesIO()
    cropped.save(buf, format="JPEG", quality=90)
    cropped_b64 = base64.b64encode(buf.getvalue()).decode("utf-8")

    return DogDetectionResult(
        detected=True,
        dog_count=dog_count,
        primary_box=bbox,
        embedding=embedding,
        cropped_image_base64=cropped_b64,
        message=f"Detected {dog_count} dog(s); extracted 512-d Re-ID embedding",
    )
