# Modèle local de détection humaine

`yolov8n.onnx` est utilisé par `tools/visual-human-detection.py` avec ONNX
Runtime CPU. Le fichier est chargé localement et aucune image n’est envoyée à
un service distant.

Source officielle du poids :
`https://github.com/ultralytics/assets/releases/download/v8.4.0/yolov8n.onnx`

Le modèle est volontairement léger et sert uniquement à repérer la classe
`person` dans les images échantillonnées. Vérifier les conditions de licence
Ultralytics avant toute redistribution du projet ou du modèle.
