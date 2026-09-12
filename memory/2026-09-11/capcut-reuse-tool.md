# Outil de réutilisation CapCut — lecture seule

## Contexte

Le projet doit remplacer la page d’export par un outil utilisable avec les futurs projets CapCut, sans budget et sans toucher aux brouillons locaux. Le projet réel `0911` a servi de cas de contrôle le 11 septembre 2026.

## Symptôme observé

L’ancienne page proposait un export MP4, alors que le moteur CapCut exact n’est pas disponible dans le service local. Pour `0911`, les médias et segments lisibles peuvent être décrits, mais les modèles de texte, effets, animations et autres paquets CapCut ne peuvent pas être reproduits fidèlement par un renderer générique.

## Cause confirmée

Les éléments propriétaires dépendent de ressources et de comportements internes CapCut (paquets, shaders, scènes, animations et métadonnées de catalogue). Un remplacement automatique risquerait de changer le rendu, le timing ou le comportement de l’élément. La conversion universelle exacte n’est donc pas garantie.

## Résolution

- Suppression du composant d’export MP4 de l’interface et remplacement de l’entrée `export` par l’outil `reuse`.
- Ajout d’un manifeste JSON en lecture seule et d’un SRT pour les légendes automatiques exploitables.
- Classification générique des plans vidéo, segments audio et textes ordinaires/légendes comme portables lorsque leurs données sont lisibles.
- Classification des effets, transitions, stickers, modèles, animations, groupes inconnus et pistes inconnues comme `left-intact` ou `unknown` ; aucune ressource propriétaire n’est copiée ou réécrite.
- Ajout des routes locales `/api/capcut/reuse/projects/:draftId/report`, `/captions.srt` et `/manifest.json`, consommées via RTK Query.
- Les anciennes URLs `tool=export` sont canonisées vers `tool=reuse`.

## Prévention

Toujours calculer l’empreinte du brouillon, lire la timeline et les médias sans écriture, signaler séparément les éléments portables, non portables et inconnus, puis laisser l’utilisateur récupérer le SRT/manifeste depuis l’interface. Ne jamais présenter un manifeste comme un export vidéo exact et ne jamais modifier le brouillon CapCut source.

## Validation

- Pré-contrôle réel de `0911` : statut `partial`, 31 entrées portables vérifiées (le sixième plan vidéo est exclu car son MP4 est illisible), 6 plans vidéo détectés, 1 audio, 25 légendes automatiques, 27 éléments laissés intacts (dont les pistes `effect` et `filter`) et 0 structure inconnue.
- `pnpm run typecheck` réussi.
- ESLint ciblé sur le service, le serveur, l’API, le shell, le composant et les contrats réussi.
- Contrats CapCut/routage ciblés : 50/50 réussis.

## Audit senior et corrections — 11 septembre 2026

L’audit a confirmé deux défauts de défense : les anciennes routes `/api/capcut/export/*` restaient appelables directement malgré la suppression de l’interface, et une piste qui pointait vers un matériau texte, vidéo ou audio absent pouvait disparaître du manifeste sans statut explicite.

Les routes d’export renvoient maintenant `410 CAPCUT_REUSE_REQUIRED` et aucune fonction d’export MP4 n’est atteignable par HTTP. Les références de matériaux non résolues sont ajoutées aux entrées `unknown` avec leur piste et leur élément, ce qui force un contrôle manuel au lieu d’une classification portable implicite.

Validation après correction : route export réelle vérifiée en `410`, rapport réel de `0911` en `200` (`31` portables, `27` laissés intacts, `0` inconnus), build réussi, lint complet réussi, typecheck réussi, 50 contrats ciblés réussis. La suite complète compte 237 tests : 235 réussis et 2 échecs préexistants liés à CapCut Desktop ouvert.

## Limites / risques

Le manifeste ne recrée pas le comportement exact d’un élément propriétaire et ne génère aucun MP4. Les chemins de médias restent locaux et ne sont pas copiés. Les éléments laissés intacts doivent être conservés ou recréés manuellement dans CapCut ; un projet au schéma inconnu produit uniquement un rapport sans pack interprétable.
