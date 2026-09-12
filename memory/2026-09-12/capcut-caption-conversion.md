# Conversion protégée des légendes CapCut

## Contexte

Le 12 septembre 2026, la surface `/tools?tool=reuse` a été transformée en parcours d’action pour les projets CapCut locaux. L’objectif retenu est de convertir automatiquement les légendes issues de la reconnaissance en textes standards réutilisables, sans promettre la conversion universelle des fonctions propriétaires.

## Symptôme observé

L’ancienne page contrôlait l’export exact et restait bloquée dès qu’un brouillon contenait des légendes automatiques ou d’autres éléments liés à CapCut Pro. Elle n’apportait pas de copie exploitable pour le cas le plus fréquent.

## Cause confirmée

Sur le projet local `0911` (schéma `360000`), les 25 légendes directement référencées par une piste texte portent `type: "subtitle"` et un `recognize_task_id`. Le changement localement vérifié qui retire l’empreinte de légende automatique est le passage à `type: "text"` avec `recognize_task_id` vide. Les autres propriétés du matériau (contenu, minutage porté par les segments, style, position et données de mots) sont conservées. Les matériaux de modèle, effets et animations propriétaires ne peuvent pas être généralisés de manière sûre.

## Résolution

Le service `tools/capcut-caption-conversion-service.mjs` réalise un pré-contrôle, refuse les schémas inconnus, clone le projet avant écriture, modifie uniquement les matériaux de légendes directement référencés, vérifie les miroirs de timeline et supprime la copie en cas d’erreur ou de changement concurrent de la source. Une clé d’opération et un verrou évitent les doubles clics. La route locale est exposée par `tools/speech-removal-server.mjs`, et l’interface `/tools?tool=reuse` ainsi que RTK Query sont reliés dans `app/components/capcut-reuse-studio.tsx` et `app/store/api.ts`.

## Prévention

- Ne jamais écrire dans le brouillon source ; toujours créer une copie nommée.
- Exiger que CapCut soit fermé pendant la copie et refuser tout schéma non prouvé.
- Ne convertir que les légendes automatiques directement utilisées par une piste texte ; laisser les modèles, effets, filtres et animations intacts.
- Après conversion, ouvrir la copie dans CapCut, vérifier le rendu, puis lancer l’export manuellement depuis CapCut.
- Ne pas présenter cette opération comme un contournement universel des droits ni comme une garantie d’identité pixel-par-pixel.

## Validation

- Conversion pure sur `0911` : 25 matériaux et 25 segments convertis en mémoire, source inchangée, aucune légende automatique restante.
- Contrats ciblés : 56/56 tests réussis.
- `pnpm run typecheck` réussi.
- ESLint ciblé réussi.
- `pnpm run build` réussi ; les routes `/tools` et `/v2/capcut` sont compilées.

## Limites / risques

La conversion automatisée couvre actuellement les légendes automatiques du schéma CapCut `360000`. Elle ne transforme pas de façon fiable les templates, effets, filtres, animations ou autres fonctions propriétaires ; ces éléments restent dans la copie et peuvent encore empêcher l’export. L’utilisateur doit fermer CapCut avant l’opération et contrôler la copie avant l’export natif.
