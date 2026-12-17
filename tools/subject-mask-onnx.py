#!/usr/bin/env python3
"""Internal ONNX subject mask & cutout worker for Track Content Desktop."""
import argparse
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
import onnxruntime as ort


def clamp(v, lo, hi):
    return max(lo, min(hi, v))


def make_elliptical_mask(w, h, bbox_norm):
    x0 = int(clamp(bbox_norm["x"], 0.0, 0.95) * w)
    y0 = int(clamp(bbox_norm["y"], 0.0, 0.95) * h)
    bw = max(4, int(clamp(bbox_norm["w"], 0.05, 1.0) * w))
    bh = max(4, int(clamp(bbox_norm["h"], 0.05, 1.0) * h))
    x1 = min(w, x0 + bw)
    y1 = min(h, y0 + bh)
    mask = Image.new("L", (w, h), 0)
    draw = ImageDraw.Draw(mask)
    draw.ellipse([x0, y0, x1, y1], fill=255)
    feather = max(2, int(min(w, h) * 0.015))
    return mask.filter(ImageFilter.GaussianBlur(radius=feather))


def run_segmentation_onnx(img, seg_model_path):
    sess = ort.InferenceSession(seg_model_path, providers=["CPUExecutionProvider"])
    inp = sess.get_inputs()[0]
    shape = inp.shape
    ih = shape[2] if len(shape) >= 4 and isinstance(shape[2], int) else 320
    iw = shape[3] if len(shape) >= 4 and isinstance(shape[3], int) else 320
    resized = img.convert("RGB").resize((iw, ih), Image.Resampling.BILINEAR)
    arr = np.asarray(resized, dtype=np.float32) / 255.0
    mean = np.array([0.485, 0.456, 0.406], dtype=np.float32)
    std = np.array([0.229, 0.224, 0.225], dtype=np.float32)
    arr = (arr - mean) / std
    arr = np.transpose(arr, (2, 0, 1))[None, ...]
    out = sess.run(None, {inp.name: arr})[0]
    pred = np.squeeze(out)
    if pred.ndim == 3:
        pred = pred[0]
    lo, hi = float(pred.min()), float(pred.max())
    if hi - lo > 1e-6:
        pred = (pred - lo) / (hi - lo)
    else:
        pred = np.zeros_like(pred)
    alpha_small = Image.fromarray((pred * 255.0).astype(np.uint8), mode="L")
    w, h = img.size
    mask = alpha_small.resize((w, h), Image.Resampling.BILINEAR)
    mask_arr = np.asarray(mask)
    ys, xs = np.where(mask_arr >= 128)
    if len(xs) > 0 and len(ys) > 0:
        x0, x1 = float(xs.min()) / w, float(xs.max() + 1) / w
        y0, y1 = float(ys.min()) / h, float(ys.max() + 1) / h
        bbox = {"x": x0, "y": y0, "w": max(0.05, x1 - x0), "h": max(0.05, y1 - y0)}
        conf = 0.92
    else:
        bbox = {"x": 0.25, "y": 0.12, "w": 0.50, "h": 0.78}
        conf = 0.45
    return mask, bbox, conf, "segmentation_onnx"


def run_yolo_bbox(img, det_model_path):
    sess = ort.InferenceSession(det_model_path, providers=["CPUExecutionProvider"])
    inp = sess.get_inputs()[0]
    w, h = img.size
    resized = img.convert("RGB").resize((640, 640), Image.Resampling.BILINEAR)
    arr = np.transpose(np.asarray(resized, dtype=np.float32) / 255.0, (2, 0, 1))[None, ...]
    out = sess.run(None, {inp.name: arr})[0]
    preds = np.squeeze(out)
    if preds.ndim == 2 and preds.shape[0] < preds.shape[1]:
        preds = preds.T
    best_person = None
    best_any = None
    for row in preds:
        if row.shape[0] < 6:
            continue
        cx, cy, bw, bh = float(row[0]), float(row[1]), float(row[2]), float(row[3])
        scores = row[4:]
        cls_id = int(np.argmax(scores))
        conf = float(scores[cls_id])
        if conf < 0.25:
            continue
        nx = clamp((cx - bw * 0.5) / 640.0, 0.0, 0.95)
        ny = clamp((cy - bh * 0.5) / 640.0, 0.0, 0.95)
        nw = clamp(bw / 640.0, 0.05, 1.0 - nx)
        nh = clamp(bh / 640.0, 0.05, 1.0 - ny)
        cand = (conf, {"x": nx, "y": ny, "w": nw, "h": nh})
        if cls_id == 0 and (best_person is None or conf > best_person[0]):
            best_person = cand
        if best_any is None or conf > best_any[0]:
            best_any = cand
    chosen = best_person or best_any
    if chosen is not None:
        conf, bbox = chosen
    else:
        conf, bbox = 0.40, {"x": 0.25, "y": 0.12, "w": 0.50, "h": 0.78}
    mask = make_elliptical_mask(w, h, bbox)
    return mask, bbox, conf, "yolo_bbox_embedded"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--mask-out", required=True)
    parser.add_argument("--cutout-out", required=True)
    parser.add_argument("--seg-model", default="")
    parser.add_argument("--det-model", default="")
    args = parser.parse_args()

    img = Image.open(args.input).convert("RGBA")
    w, h = img.size

    if args.seg_model and os.path.isfile(args.seg_model):
        mask, bbox, conf, backend = run_segmentation_onnx(img, args.seg_model)
    elif args.det_model and os.path.isfile(args.det_model):
        mask, bbox, conf, backend = run_yolo_bbox(img, args.det_model)
    else:
        bbox = {"x": 0.25, "y": 0.12, "w": 0.50, "h": 0.78}
        mask = make_elliptical_mask(w, h, bbox)
        conf, backend = 0.35, "fallback_geometric"

    os.makedirs(os.path.dirname(os.path.abspath(args.mask_out)), exist_ok=True)
    os.makedirs(os.path.dirname(os.path.abspath(args.cutout_out)), exist_ok=True)
    mask.save(args.mask_out, format="PNG")
    cutout = img.copy()
    cutout.putalpha(mask)
    cutout.save(args.cutout_out, format="PNG")

    result = {
        "ok": True,
        "backend": backend,
        "confidence": round(float(conf), 4),
        "bboxNorm": bbox,
        "subjectCenterX": round(bbox["x"] + bbox["w"] * 0.5, 4),
        "subjectCenterY": round(bbox["y"] + bbox["h"] * 0.5, 4),
        "width": w,
        "height": h,
        "maskPath": os.path.abspath(args.mask_out),
        "cutoutPath": os.path.abspath(args.cutout_out),
    }
    sys.stdout.write(json.dumps(result) + "\n")


if __name__ == "__main__":
    main()
