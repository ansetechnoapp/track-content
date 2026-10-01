# Aperçu intégré des images d’artefacts

## Contexte

Le 1 octobre 2026, Track Content Desktop a ajouté la consultation des images PNG/JPEG de ses artefacts depuis l’historique Opérations et résultats.

## Symptôme observé

Après l’ajout du lecteur MP4/WebM, les images générées restaient consultables uniquement en ouvrant leur fichier dans une autre application.

## Cause confirmée

Le registre d’artefacts conservait bien le chemin d’image et son type MIME, mais l’historique ne décodait pas les images ni ne les affichait dans egui.

## Résolution

- Ajout d’une action « Aperçu image » sur les artefacts de type image.
- Décodage PNG/JPEG dans la fenêtre Desktop après validation du chemin canonique, vérification du SHA-256 enregistré et contrôle de taille.
- Lecture de l’en-tête et contrôle des dimensions avant décodage des pixels; lecture du fichier bornée à 20 Mio même si la source change pendant son inspection.
- Limites d’aperçu fixées à 20 Mio de fichier et 24 mégapixels pour borner la mémoire de décodage.
- Mise à jour de la matrice de parité et du README.

## Prévention

Avant de charger un artefact, revalider son chemin dans le stockage Desktop et limiter taille/ dimensions. Ajouter chaque nouveau format explicitement au contrat de décodage et à ses tests.

## Validation

- Suite Rust : 85 tests réussis, aucun échec; test du décodage d’un PNG intégré et du refus d’octets qui ne forment pas une image.
- `pnpm run scripts:doctor` : 76 scripts, 5 raccourcis et 60 commandes pnpm valides.
- `git diff --check` sans erreur de whitespace; seuls les avertissements LF/CRLF sont rapportés.

## Limites / risques techniques

Les formats SVG, WebP, GIF et l’audio n’ont pas encore de lecteur intégré générique. La parité complète des interfaces `/tools` et le contrôle visuel depuis l’installateur Release restent à valider.
