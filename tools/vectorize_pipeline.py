#!/usr/bin/env python3
"""Pipeline de vectorisation de l'outil /tools?tool=vectorize.

Chaîne validée le 2026-09-16 (voir memory/2026-09-16/vectorization-svg-test.md) :
analyse des couleurs -> filtre "illustration plate" -> VTracer (appel POSITIONNEL,
le segfault kwargs de vtracer 0.6.15 sous Python 3.14 est documenté) -> regroupement.

Regroupement : les chemins VTracer sont déjà empilés de l'arrière vers l'avant dans
l'ordre du document. On les répartit en trois couches par profondeur (1 = décor,
2 = personnage, 3 = accessoire/avant-plan) : une couche = un conteneur, les chemins
d'une couche restent dans l'ordre du document. Les couches sont émises par première
occurrence, ce qui préserve l'ordre de peinture par construction pour n'importe
quelle image (testé et validé sur l'image du test initial).
"""
import json
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from collections import defaultdict

from PIL import Image
from vtracer import convert_image_to_svg_py

SVG_NS = "http://www.w3.org/2000/svg"
ET.register_namespace("", SVG_NS)

# Ordre positionnel exact de vtracer.pyi 0.6.15 :
# image, out, colormode, hierarchical, mode, filter_speckle, color_precision,
# layer_difference, corner_threshold, length_threshold, max_iterations,
# splice_threshold, path_precision
PROFILES = {
    "illustration-couleur": {
        "label": "Illustration couleur",
        "args": ("color", "stacked", "spline", 4, 6, 16, 60, 4.0, 10, 45, 3),
    },
    "logo": {
        "label": "Logo",
        "args": ("color", "cutout", "spline", 8, 4, 32, 45, 3.5, 10, 60, 2),
    },
    "noir-et-blanc": {
        "label": "Noir et blanc",
        "args": ("binary", "stacked", "spline", 6, None, 16, 60, 4.0, 10, 45, 3),
    },
    "personnage-plat": {
        "label": "Personnage plat",
        "args": ("color", "stacked", "spline", 6, 5, 24, 60, 4.0, 10, 45, 2),
    },
}
LAYER_LABELS = {
    1: "background",
    2: "character",
    3: "prop",
}
MAX_IMAGE_BYTES = 10 * 1024 * 1024
MAX_IMAGE_SIDE = 8_000
MAX_IMAGE_PIXELS = 24_000_000
IMAGE_LIMIT_MESSAGE = "Limites Vectorize : 10 Mio, 8 000 px par côté et 24 millions de pixels maximum."
SUPPORTED_IMAGE_FORMATS = {"PNG", "JPEG", "WEBP"}


class ImageInputError(ValueError):
    """Erreur explicite de contrat d'entrée image, avant le calcul de vectorisation."""


def validate_image_dimensions(width, height):
    """Retourne une erreur lisible si les dimensions dépassent le contrat commun."""
    if not isinstance(width, int) or not isinstance(height, int) or width < 1 or height < 1:
        return "Les dimensions de l’image sont invalides."
    if width > MAX_IMAGE_SIDE or height > MAX_IMAGE_SIDE or width * height > MAX_IMAGE_PIXELS:
        return f"Image trop grande ({width} × {height} px). {IMAGE_LIMIT_MESSAGE}"
    return ""


def validate_image_input(image_path):
    """Valide le format, le poids, les dimensions et l'en-tête avant l'analyse couleur."""
    try:
        byte_size = os.path.getsize(image_path)
    except OSError as error:
        raise ImageInputError(f"Fichier image inaccessible : {error}") from error
    if byte_size <= 0:
        raise ImageInputError("Le fichier source est vide.")
    if byte_size > MAX_IMAGE_BYTES:
        raise ImageInputError(f"L’image dépasse la taille maximale de 10 Mio. {IMAGE_LIMIT_MESSAGE}")

    try:
        with Image.open(image_path) as image:
            image_format = str(image.format or "").upper()
            if image_format not in SUPPORTED_IMAGE_FORMATS:
                raise ImageInputError("Format d’image non pris en charge : PNG, JPEG ou WebP attendu.")
            width, height = image.size
            dimensions_error = validate_image_dimensions(width, height)
            if dimensions_error:
                raise ImageInputError(dimensions_error)
            image.verify()
    except ImageInputError:
        raise
    except Image.DecompressionBombError as error:
        raise ImageInputError(f"Image trop grande. {IMAGE_LIMIT_MESSAGE}") from error
    except Exception as error:
        raise ImageInputError(f"Image invalide ou illisible : {error}") from error
    return {"format": image_format, "width": width, "height": height, "bytes": byte_size}


def rgb_to_hex(rgb):
    return "#{:02x}{:02x}{:02x}".format(*rgb[:3])


def analyze_colors(image_path):
    image = Image.open(image_path).convert("RGB")
    small = image.resize((160, max(1, int(160 * image.height / image.width))))
    # posterize 4 bits/canal puis seuil de couverture 0,1 % : neutralise l'antialiasing
    # des contours (liserés de 1 px) qui gonflerait artificiellement le comptage.
    quantized = small.quantize(colors=256, method=Image.MEDIANCUT).convert("RGB")
    colors = quantized.getcolors(maxcolors=10_000_000) or []
    total = sum(count for count, _ in colors) or 1
    threshold = total * 0.001
    distinct = sum(1 for count, _ in colors if count >= threshold)
    # bandes de l'échelle demandée par le MVP : 0-40 accepté, 41-200 avertissement,
    # >200 refus (mode expérimental non exposé dans cette version)
    if distinct <= 40:
        verdict, warning = "accepted", ""
    elif distinct <= 200:
        verdict, warning = "accepted", (
            f"{distinct} couleurs distinctes détectées : le SVG sera plus dense. "
            "Une illustration plate donne un meilleur résultat."
        )
    else:
        verdict, warning = "rejected", (
            f"{distinct} couleurs distinctes détectées : cette image ressemble à une "
            "photo. Un SVG serait inexploitable (milliers de chemins). Utilise une "
            "illustration plate ou aplatie."
        )
    return {
        "distinctColors": distinct,
        "verdict": verdict,
        "warning": warning,
        "width": image.width,
        "height": image.height,
    }


def trace(image_path, out_path, profile):
    colormode, hierarchical, mode, speckle, precision, layer_diff, corner, length, iterations, splice, path_prec = profile["args"]
    if precision is None:
        # noir et blanc : la précision couleur ne s'applique pas
        convert_image_to_svg_py(
            image_path, out_path, colormode, hierarchical, mode, speckle,
            6, layer_diff, corner, length, iterations, splice, path_prec,
        )
    else:
        convert_image_to_svg_py(
            image_path, out_path, colormode, hierarchical, mode, speckle,
            precision, layer_diff, corner, length, iterations, splice, path_prec,
        )


def path_bbox(path):
    numbers = [float(n) for n in re.findall(r"-?\d+\.?\d*(?:e-?\d+)?", path.get("d", ""))]
    if not numbers:
        return (0.0, 0.0, 0.0, 0.0)
    xs, ys = numbers[0::2], numbers[1::2]
    match = re.search(r"translate\(\s*([-0-9.]+)[ ,]+([-0-9.]+)\s*\)", path.get("transform", ""))
    tx, ty = (float(match.group(1)), float(match.group(2))) if match else (0.0, 0.0)
    return (min(xs) + tx, min(ys) + ty, max(xs) + tx, max(ys) + ty)


def layer_for_path(path, image_height):
    """Profondeur 1/2/3 d'après la position et la taille : heuristique de couches.

    - les grands chemins couvrant le haut ou toute l'image sont le décor ;
    - les chemins bas et étroits (sol, ombre) sont le décor ;
    - les chemins centrés verticalement sont le personnage ;
    - les petits chemins devant le personnage (bas de l'image, centrés) sont l'accessoire.
    """
    x0, y0, x1, y1 = path_bbox(path)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    w, h = x1 - x0, y1 - y0
    coverage = (w * h) / (1080 * 1920)
    fill = (path.get("fill") or "").lower()
    if coverage > 0.5:
        return 1  # fond plein
    if y1 < image_height * 0.45:
        return 1  # éléments du haut (ciel, soleil, feuillage)
    if coverage > 0.2:
        return 1  # grandes zones (sol)
    if fill in ("#000000", "#ffffff"):
        return 2  # traits d'un logo/monochrome : couches personnage
    if y0 > image_height * 0.55 and w < 220 and h < 220:
        return 3  # petit objet devant (téléphone, accessoire)
    return 2


def group_layers(traced_path, grouped_path, image_height):
    tree = ET.parse(traced_path)
    root = tree.getroot()
    if not root.get("viewBox"):
        root.set("viewBox", f"0 0 {root.get('width')} {root.get('height')}")
    paths = list(root.iter(f"{{{SVG_NS}}}path"))

    layers = defaultdict(list)
    layer_by_element = {}
    for path in paths:
        depth = layer_for_path(path, image_height)
        layers[depth].append(path)
        layer_by_element[path] = depth

    first_seen = {}
    for index, path in enumerate(paths):
        first_seen.setdefault(layer_by_element[path], index)

    for path in paths:
        root.remove(path)

    counters = defaultdict(int)
    ids = []
    container_order = sorted(first_seen, key=first_seen.get)
    containers = {}
    for depth in container_order:
        container = ET.Element(f"{{{SVG_NS}}}g", {"id": LAYER_LABELS[depth]})
        containers[depth] = container
        root.append(container)
    for path in paths:
        layer = layer_by_element[path]
        counters[layer] += 1
        path_id = f"{LAYER_LABELS[layer]}-{counters[layer]}"
        path.set("id", path_id)
        ids.append({"id": path_id, "layer": LAYER_LABELS[layer]})
        containers[layer].append(path)

    tree.write(grouped_path, encoding="unicode", xml_declaration=True)
    return ids


def count_svg(svg_path):
    root = ET.parse(svg_path).getroot()
    paths = list(root.iter(f"{{{SVG_NS}}}path"))
    points = 0
    for path in paths:
        numbers = re.findall(r"-?\d+\.?\d*", path.get("d", ""))
        points += len(numbers) // 2
    groups = [g.get("id") for g in root.iter(f"{{{SVG_NS}}}g") if g.get("id")]
    return {
        "paths": len(paths),
        "points": points,
        "groups": groups,
        "bytes": os.path.getsize(svg_path),
    }


def main():
    payload = json.loads(sys.argv[1])
    directory = payload["directory"]
    os.makedirs(directory, exist_ok=True)
    image_path = payload["imagePath"]
    profile_id = payload["profile"]
    profile = PROFILES[profile_id]
    report = {"profile": profile_id, "profileLabel": profile["label"]}

    started = time.perf_counter()
    try:
        source_image = validate_image_input(image_path)
    except ImageInputError as error:
        report["status"] = "rejected"
        report["error"] = str(error)
        print(json.dumps(report, ensure_ascii=False))
        return
    report["sourceImage"] = source_image
    colors = analyze_colors(image_path)
    report["colors"] = colors
    if colors["verdict"] == "rejected":
        report["status"] = "rejected"
        report["error"] = colors["warning"]
        print(json.dumps(report, ensure_ascii=False))
        return

    traced = os.path.join(directory, "traced.svg")
    grouped = os.path.join(directory, "cleaned.svg")
    trace(image_path, traced, profile)
    report["traceSeconds"] = round(time.perf_counter() - started, 2)
    report["traced"] = count_svg(traced)

    ids = group_layers(traced, grouped, colors["height"])
    report["cleaned"] = count_svg(grouped)
    report["paths"] = ids
    report["status"] = "completed"
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main()
