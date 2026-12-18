import io
import math
from fastapi.testclient import TestClient
from PIL import Image
from app.embedder import CanineReIDEmbedder
from app.main import app


def test_health_endpoint():
    with TestClient(app) as client:
        resp = client.get("/health")
        assert resp.status_code == 200
        assert resp.json() == {"status": "ok", "service": "caninevision-ml"}


def test_embedder_outputs_512d_unit_vector():
    embedder = CanineReIDEmbedder(checkpoint_path=None)
    dummy_crop = Image.new("RGB", (256, 256), color=(140, 110, 80))
    vec = embedder.extract_embedding(dummy_crop)

    assert len(vec) == 512
    l2_norm = math.sqrt(sum(x * x for x in vec))
    assert math.isclose(l2_norm, 1.0, rel_tol=1e-4)


def test_infer_rejects_corrupt_file():
    with TestClient(app) as client:
        resp = client.post(
            "/infer",
            files={"file": ("broken.jpg", b"not-an-image", "image/jpeg")},
        )
        assert resp.status_code == 400


def test_infer_handles_blank_image_without_dog():
    buf = io.BytesIO()
    Image.new("RGB", (320, 320), color=(255, 255, 255)).save(buf, format="JPEG")
    buf.seek(0)

    with TestClient(app) as client:
        resp = client.post(
            "/infer",
            files={"file": ("blank.jpg", buf.getvalue(), "image/jpeg")},
        )
        assert resp.status_code == 200
        body = resp.json()
        assert body["detected"] is False
        assert body["dog_count"] == 0
