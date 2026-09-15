# Option de voix française Henri — 2026-09-13

## Demande

Ajouter la voix française `fr-FR-HenriNeural` dans la page `/tools` comme choix supplémentaire, sans remplacer les voix Masculine et Féminine déjà présentes.

## Cause confirmée

Le composant client n’autorisait que `male` et `female`, et le serveur TTS rejetait toute autre valeur. La voix Henri avait été testée séparément mais n’était pas déclarée dans le parcours de l’application.

## Résolution appliquée

- Ajout du choix visible `Henri` dans le groupe des voix.
- Conservation de `Masculine` comme valeur initiale et de `Féminine` comme choix existant.
- Ajout du mapping serveur `fr-FR-HenriNeural`.
- Henri est limité au français ; les autres langues continuent d’utiliser leurs voix natives.
- La grille affiche les trois options ensemble sur écran large et reste responsive.

## Validation

- TypeScript : réussi.
- Lint ciblé : réussi.
- Contrats voix/TTS : 9 réussis.
- Santé du serveur vocal : Henri retourné dans les voix françaises.
- Génération HTTP réelle : `voice=henri`, `language=fr`, audio valide de 5,09 s.
- Le build global reste bloqué par trois imports préexistants introuvables dans `app/api/capcut/[...segments]/route.ts`, sans lien avec cette option.

## Limite

Le service du projet est local sur le port 8789, mais `edge-tts` obtient la voix en ligne. Cette option n’est donc pas une synthèse 100 % hors ligne.
