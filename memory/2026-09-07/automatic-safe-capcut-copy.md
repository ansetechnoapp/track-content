# Copie de travail automatique CapCut

## Contexte

Le 7 septembre 2026, le parcours « Paroles et humains » devait analyser un projet CapCut déjà travaillé, puis produire automatiquement un résultat exploitable sans altérer la timeline originale.

## Symptôme observé

Le projet CapCut réellement inspecté en lecture seule contient deux pistes vidéo de 41 segments chacune et une piste d’effet couvrant toute la durée. Une écriture directe aurait pu modifier le travail existant et une séparation globale aurait pu désynchroniser les pistes non vidéo.

## Cause confirmée

L’analyse et l’écriture étaient trop proches dans le même parcours. Le format CapCut distingue plusieurs types de pistes ; la classification demandée concerne uniquement les pistes vidéo. La liaison Studio / CapCut impose en plus un titre strictement identique et une association un-à-un.

## Résolution

- Le serveur crée d’abord une copie complète du projet CapCut, avec un nouveau `draftId`, en conservant l’original intact.
- Le bouton unique lance automatiquement la copie, le contrôle préalable, la sauvegarde, l’écriture, la vérification et la liaison Studio / CapCut.
- Si le titre Studio diffère du titre exact nécessaire à la copie, une seule confirmation visible autorise le renommage ; le même titre est ensuite écrit dans CapCut.
- La séparation réécrit uniquement les pistes vidéo et crée trois pistes par piste vidéo : `PAROLE + HUMAIN`, `PAROLE + SANS HUMAIN`, `RESTE`, avec des noms comme `[V1 · 01] PAROLE + HUMAIN`.
- Les pistes audio, effet et texte restent inchangées. Le retrait direct est refusé sur les projets mixtes pour éviter une dérive entre pistes.

## Prévention

Toute écriture sur un projet existant doit passer par une copie de travail. Un état ancien ou non marqué reste `original-protected`. Aucun contournement par titre similaire, chemin ou identifiant seul n’est autorisé. Une analyse sans parole reste valide sans classification humaine : la copie reçoit tout de même trois pistes vidéo de classification, dont les segments sont classés dans `RESTE`.

## Validation

- Projet réel inspecté sans écriture : 2 pistes vidéo × 41 segments + 1 piste d’effet ; le plan de séparation produit 6 pistes vidéo et conserve la piste d’effet, soit 7 pistes au total.
- Projet neutre avec une vidéo sans parole : le plan prévoit 3 pistes vidéo.
- Le test de clonage confirme que le contenu et l’identité de l’original ne changent pas et qu’un nouveau projet est découvrable.
- 29 tests Python CapCut réussis, 21 tests Node ciblés réussis, typage TypeScript réussi, lint ciblé réussi et build de production réussi.

## Limites / risques

La confirmation du renommage reste volontairement visible pour respecter l’identité exacte Studio / CapCut. CapCut doit être fermé pendant la copie et l’écriture ; après l’opération, l’utilisateur ouvre uniquement la copie générée dans CapCut. Aucun service payant ni outil de montage externe n’est requis.
