import os
import torch
import torch.nn as nn
import torch.nn.functional as F
from PIL import Image
from torchvision import models, transforms


class CanineReIDEmbedder:
    def __init__(self, checkpoint_path: str | None = "weights/canine_reid_512.pth"):
        self.device = torch.device("cuda" if torch.cuda.is_available() else "cpu")

        # ResNet18 outputs a 512-d pooled feature vector natively
        backbone = models.resnet18(weights=models.ResNet18_Weights.DEFAULT)
        backbone.fc = nn.Identity()
        self.model = backbone.to(self.device)

        if checkpoint_path and os.path.exists(checkpoint_path):
            state_dict = torch.load(checkpoint_path, map_location=self.device, weights_only=True)
            self.model.load_state_dict(state_dict)

        self.model.eval()

        self.preprocess = transforms.Compose([
            transforms.Resize((256, 256)),
            transforms.ToTensor(),
            transforms.Normalize(
                mean=[0.485, 0.456, 0.406],
                std=[0.229, 0.224, 0.225],
            ),
        ])

    @torch.inference_mode()
    def extract_embedding(self, cropped_dog: Image.Image) -> list[float]:
        tensor = self.preprocess(cropped_dog.convert("RGB")).unsqueeze(0).to(self.device)
        features = self.model(tensor)
        # L2-normalize so cosine similarity equals dot product in pgvector
        normalized = F.normalize(features, p=2, dim=1)
        return normalized.squeeze(0).cpu().tolist()
