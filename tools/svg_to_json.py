#!/usr/bin/env python3
"""Convertit un SVG en arbre JSON (tag/attrs/children) sur stdout.

Utilisé par tools/vectorize-render-job.mjs pour embarquer l'arbre du SVG
optimisé dans le module Remotion du job (contrat SvgNode identique à celui
du test validé du 2026-09-16).

Usage :
    python svg_to_json.py <input.svg>

Sortie : JSON unique sur stdout, ou "null" si le SVG est vide.
"""
import json
import sys
import xml.etree.ElementTree as ET

SVG_NS = "http://www.w3.org/2000/svg"


def node_to_json(element):
    tag = element.tag.split("}", 1)[-1]
    attrs = {k: v for k, v in element.attrib.items()}
    children = []
    if element.text and element.text.strip():
        children.append({"tag": "#text", "attrs": {"value": element.text.strip()}, "children": []})
    for child in element:
        children.append(node_to_json(child))
        if child.tail and child.tail.strip():
            children.append({"tag": "#text", "attrs": {"value": child.tail.strip()}, "children": []})
    return {"tag": tag, "attrs": attrs, "children": children}


def main():
    if len(sys.argv) != 2:
        print("usage: svg_to_json.py <input.svg>", file=sys.stderr)
        return 2
    tree = ET.parse(sys.argv[1])
    root = tree.getroot()
    print(json.dumps(node_to_json(root), separators=(",", ":")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
