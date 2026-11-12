# Retrait d’un skill de voix off externe — 12 novembre 2026

## Contexte

L’utilisateur a demandé le retrait complet d’un générateur externe de voix off et de son skill local.

## Symptôme observé

Le skill restait découvrable dans les consignes du dépôt et le catalogue de Montage vidéo du logiciel natif.

## Cause confirmée

La fiche locale, les ressources embarquées et le catalogue Rust inscrivaient ce skill dans le Studio. Des profils enregistrés pouvaient aussi conserver une personnalisation de cette entrée.

## Résolution

La fiche et les ressources embarquées ont été supprimées, les références de catalogue retirées et les anciennes personnalisations sont purgées au chargement du catalogue. Les labels d’exemple ont été rendus génériques. Les médias et audits de production existants ont été conservés.

## Prévention

Ne pas réintroduire cette fiche dans les index ou catalogues. Le nettoyage des profils sauvegardés reste assuré par la migration de catalogue.

## Validation

La recherche statique ne trouve plus de skill ni de ressource active; les seules références restantes sont la migration de nettoyage et des noms de médias dans des audits de production. Les tests et la compilation n’ont pas été lancés.

## Limites / risques

Le binaire Desktop déjà ouvert n’a pas été reconstruit. Les anciens médias de projets restent disponibles sous leurs noms actuels.
