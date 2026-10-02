# Aperçu intégré des sources de comparaison vidéo

## Faits observés

- Le module natif de comparaison importe les médias vidéo dans le stockage Desktop, calcule leur SHA-256, mesure leur piste avec FFprobe et enregistre les inspections/imports dans l’historique du projet.
- Il n’avait pas de commande pour lire A ou B dans Desktop; les chemins d’origine pouvaient être sélectionnés, mais l’aperçu partagé des artefacts n’acceptait que des fichiers sous le stockage Desktop avec une empreinte vérifiable.
- Le lecteur FFmpeg egui existant accepte une vidéo dont le chemin et la durée sont contrôlés.

## Cause confirmée

Le module ne raccordait ni ses sources importées ni leur empreinte au worker d’accès aux artefacts et au lecteur intégré.

## Résolution

- Ajout de commandes de prévisualisation séparées pour les sources A et B importées.
- Construction d’une référence locale bornée au projet, avec chemin absolu, durée et SHA-256; le worker vérifie que le fichier canonique reste dans le stockage Desktop et recalcule son empreinte avant le décodage.
- Le chargement s’exécute en arrière-plan, peut être annulé et rejette un résultat tardif si le projet ou la source a changé.
- Mise à jour du catalogue de parité et de la matrice pour distinguer l’aperçu vidéo réalisé des intégrations encore manquantes.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 111 réussis, 0 échec, 1 ignoré, dont le contrôle de projet, chemin absolu et SHA-256 de la référence d’aperçu.
- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml` a été exécuté après installation du composant rustfmt gratuit pour le toolchain stable installé.
- L’aperçu doit encore être vérifié dans le binaire Release installé. Aucun projet CapCut réel n’a été ouvert ou modifié.

## Limites et prévention

L’aperçu intégré s’applique aux copies importées dans Track Content Desktop; une source référencée ailleurs doit d’abord être importée. Le code est inclus dans r16 et le smoke du paquet passe, mais il ne clique pas le bouton d’aperçu et ne remplace pas une inspection visuelle. La liaison au registre média, les aperçus audio/intro, le raccord CapCut et la parité complète restent ouverts.
