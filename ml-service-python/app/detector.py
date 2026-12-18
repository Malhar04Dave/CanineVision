from PIL import Image
from ultralytics import YOLO
from app.schemas import BoundingBox

COCO_DOG_CLASS_ID = 16


class DogDetector:
    def __init__(self, weights_path: str = "weights/yolo26n.pt", conf_threshold: float = 0.45):
        # Automatically downloads yolo26n.pt (~5.3 MB) on first run if not cached
        self.model = YOLO(weights_path)
        self.conf_threshold = conf_threshold

    def detect_and_crop(self, image: Image.Image) -> tuple[Image.Image | None, BoundingBox | None, int]:
        results = self.model.predict(
            source=image,
            classes=[COCO_DOG_CLASS_ID],
            conf=self.conf_threshold,
            verbose=False,
        )

        boxes = results[0].boxes
        if boxes is None or len(boxes) == 0:
            return None, None, 0

        dog_count = len(boxes)

        # Pick the detection with the highest confidence * area score (targets primary subject)
        best_idx = 0
        best_score = -1.0
        for i in range(dog_count):
            x1, y1, x2, y2 = boxes.xyxy[i].tolist()
            conf = float(boxes.conf[i].item())
            area = (x2 - x1) * (y2 - y1)
            score = conf * (area ** 0.5)
            if score > best_score:
                best_score = score
                best_idx = i

        x1, y1, x2, y2 = boxes.xyxy[best_idx].tolist()
        conf = float(boxes.conf[best_idx].item())

        # Add 5% padding around the bounding box clamped to image bounds
        w, h = image.size
        pad_x = (x2 - x1) * 0.05
        pad_y = (y2 - y1) * 0.05
        cx1 = max(0.0, x1 - pad_x)
        cy1 = max(0.0, y1 - pad_y)
        cx2 = min(float(w), x2 + pad_x)
        cy2 = min(float(h), y2 + pad_y)

        cropped = image.crop((int(cx1), int(cy1), int(cx2), int(cy2)))
        bbox = BoundingBox(x1=cx1, y1=cy1, x2=cx2, y2=cy2, confidence=round(conf, 4))

        return cropped, bbox, dog_count
