# Allègement des sections du rapport CapCut

## Contexte

Le 12 septembre 2026, l’interface de réutilisation CapCut de `/tools?tool=reuse` a été comparée à la capture fournie par l’utilisateur. La demande portait sur le retrait des sections détaillées du rapport visibles sous le pré-contrôle.

## Symptôme observé

La surface affichait une liste détaillée des éléments du rapport, avec des panneaux correspondant aux éléments portables, aux éléments laissés intacts et aux alertes à vérifier. Ces détails occupaient une grande partie de l’écran alors que le pré-contrôle et l’action de conversion suffisent au parcours principal.

## Cause confirmée

Le composant `app/components/capcut-reuse-studio.tsx` rendait une carte de détail supplémentaire pour les légendes détectées. Les anciennes variantes CSS contenaient encore les styles des listes portables et des deux colonnes de diagnostic, même si les données de classification restaient nécessaires au service.

## Résolution

La carte détaillée et la fonction de formatage associée ont été retirées du rendu. Les styles dédiés aux listes portables, aux éléments laissés intacts et aux diagnostics ont été supprimés de `app/globals.css`. Le pré-contrôle, les compteurs, la conversion en copie protégée et le résultat de conversion restent visibles. Les classifications et le manifeste restent inchangés côté service.

## Prévention

Conserver la séparation entre les données de diagnostic nécessaires à l’automatisation et les détails optionnels rendus dans l’interface. Toute future réduction visuelle doit retirer le rendu et les styles associés sans supprimer les contrats de service ou les garde-fous CapCut.

## Validation

- Contrat CapCut ciblé : 16/16 tests réussis.
- `pnpm run typecheck` réussi.
- ESLint ciblé réussi.
- `pnpm run build` réussi, routes `/tools` et `/v2/capcut` compilées.

## Limites / risques

Les détails retirés ne sont plus consultables directement dans cette surface. Le service local conserve toutefois les informations de classification et le manifeste pour les usages techniques et les contrôles existants.
