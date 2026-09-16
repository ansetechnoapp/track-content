# Détection et insertion des légendes CapCut sans `recognize_task_id`

## Faits observés

Le brouillon CapCut `0915 (1)` (`5BFB5724-EB5F-4d0e-B086-5AB0551A540C`) contient 13 éléments sur une piste texte : 11 matériaux `subtitle` avec un texte et 2 textes ordinaires « Texte par défaut ». Les 11 sous-titres possèdent des minutages `target_timerange` valides, mais `recognize_task_id` est vide.

## Cause confirmée

Le pré-contrôle et la conversion définissaient une légende automatique uniquement par `type: "subtitle"` et `recognize_task_id` non vide. Cette condition rejetait à tort les sous-titres conservés par CapCut après une copie ou un import, alors que leur texte et leurs minutages restaient présents.

## Résolution appliquée

Un matériau `subtitle` directement référencé par une piste texte et contenant un texte est maintenant considéré comme une légende convertible. `recognize_task_id` reste un indicateur d’origine native uniquement ; il n’est plus obligatoire pour compter ou convertir la légende. Les matériaux orphelins, les textes ordinaires et les templates propriétaires restent protégés.

Le comportement a ensuite été réaligné avec l’architecture actuelle : l’opération n’essaie plus de créer une copie CapCut. Elle ajoute une seule nouvelle piste `text` dans le brouillon lié, avec de nouveaux identifiants de segments et de matériaux, en conservant texte, durée, position et style. Les pistes et matériaux existants ne sont pas réécrits. L’ajout est déterministe et idempotent ; les miroirs `draft_content.json` / `template-2.tmp` sont écrits atomiquement, contrôlés ensemble et restaurés en cas d’échec.

L’audit senior a renforcé la vérification : un nom de piste correct ne suffit plus ; le service compare aussi les identifiants déterministes, textes, minutages, propriétés de segments et propriétés de matériaux. L’interface appelle désormais le pré-contrôle dédié pour confirmer l’identifiant de la piste, au lieu de présenter le simple rapport de légendes comme preuve d’insertion.

La lecture des matériaux accepte aussi `content` sous forme d’objet ou de chaîne JSON, afin de ne pas dépendre d’une seule sérialisation CapCut.

Pour éviter la superposition visuelle demandée ensuite, les 11 segments `subtitle` de la piste source sont maintenant marqués `visible: false`. Les 2 textes ordinaires de cette piste, les matériaux, les minutages et la nouvelle piste restent conservés. Cette action est idempotente et réversible en remettant ces 11 indicateurs à `true`.

## Prévention

- Détecter les légendes à partir du matériau réellement référencé et du texte présent.
- Conserver les minutages dans les segments CapCut et ajouter les textes standards dans une piste dédiée du même brouillon.
- Refuser les doublons par signature déterministe, vérifier tous les miroirs et utiliser le verrou CapCut avant toute écriture.
- Garder un test de régression pour les sous-titres dont le marqueur de reconnaissance est vide.

## Validation

- Pré-contrôle réel de `0915 (1)` : 11 légendes détectées, 13 textes au total, minutages récupérés.
- Conversion de données sans `recognize_task_id` validée.
- Suite ciblée `tests/capcut-export-contract.test.mjs` : 21/21 tests réussis, dont l’idempotence, le rejet d’une piste altérée et le contenu objet.
- Audit senior : 54 tests CapCut/outils ciblés réussis, lint ciblé et typecheck réussis ; pré-contrôle de conversion réel confirmé à 11 matériaux / 11 segments sur 4 miroirs, `ready: true`. Aucune copie CapCut n’a été créée.
- Application réelle autorisée sur `0915 (1)` : les 4 miroirs sont passés de 4 à 5 pistes avec la piste `E7324FE6-3E2E-55E5-AB2D-B46829ED776E`, 11 segments et 11 matériaux standards. L’audit après écriture confirme les miroirs synchronisés, les pistes existantes intactes et une seconde exécution idempotente (`created: false`).
- Audit structurel post-écriture : hash identique des 4 pistes d’origine et des 13 matériaux texte d’origine sur les 4 miroirs ; aucun écart détecté.
- Masquage réel appliqué sur les 4 miroirs : 11 segments sources cachés, 2 textes ordinaires toujours visibles, nouvelle piste visible, seconde exécution sans nouvelle écriture.
- Build final validé ; le typecheck global reste bloqué par une erreur préexistante dans `app/api/hyperframes/render/route.ts`, hors parcours CapCut.

## Limites / risques

La nouvelle piste est créée visible pour que le résultat soit immédiatement utilisable. La piste originale et ses matériaux restent présents ; seuls les 11 segments `subtitle` sources sont masqués. Les 2 textes ordinaires de la piste restent visibles.

## Correctif du 16 septembre 2026 : distinction texte simple / sous-titre Pro

### Contexte

Après la première conversion dans `0915 (1)`, CapCut affichait encore une alerte « Sous-titres bilingues » lors de l’export, alors que la nouvelle piste avait `type: "text"`.

### Symptôme observé

La piste générée contenait bien 11 segments et était visible dans la timeline, mais CapCut la classait encore comme fonctionnalité de sous-titres Pro/bilingues.

### Cause confirmée

La conversion changeait `type` et `recognize_task_id`, mais clonait encore quatre marqueurs propres aux sous-titres : `group_id: "en-US_1789510135045"`, `language: "en-US"`, `recognize_text` renseigné et `sub_type: 5`. Le simple changement de type ne suffisait donc pas à produire un texte CapCut ordinaire.

### Résolution

Les matériaux générés sont maintenant normalisés avec `type: "text"`, `recognize_task_id: ""`, `recognize_text: ""`, `group_id: ""`, `language: ""` et `sub_type: 0`, tout en conservant le contenu, le style, la position et le minutage source. Une piste déjà créée avec les anciens marqueurs est réparée sur place, sans nouvelle piste ni nouveau projet. Le pré-contrôle expose `needsSimpleTextRepair` pour permettre cette réparation depuis `/tools`.

### Validation

Les 22 tests ciblés passent. Le projet réel `0915 (1)` a été réparé dans ses quatre miroirs ; la piste `E7324FE6-3E2E-55E5-AB2D-B46829ED776E` conserve 11 segments, tous les marqueurs Pro sont neutralisés, les 11 segments sources restent masqués et les 2 textes ordinaires restent inchangés. L’audit de sortie confirme `mirrorsInSync: true`, `existingTracksPreserved: true` et `proMarkersCleared: true`.

### Limites / risques

CapCut doit être fermé puis rouvert pour recharger les fichiers modifiés. La vérification finale de l’export reste à refaire dans CapCut après ce rechargement ; l’alerte précédente était toutefois rattachée à des marqueurs désormais supprimés de la piste générée.

## Correctif du 16 septembre 2026 : cadrage explicite des textes simples

### Symptôme observé

Après la neutralisation des marqueurs Pro, certains textes simples pouvaient être recadrés ou revenir à la ligne différemment de la légende source, malgré la conservation du transform de segment.

### Cause confirmée

Les matériaux source utilisaient `fixed_width: -1` avec `line_max_width: 0.82`. Cette largeur automatique est interprétée différemment par le moteur de texte ordinaire de CapCut après le passage de `subtitle` à `text`.

### Résolution

Lorsqu’un canvas et un `line_max_width` normalisé sont disponibles, la conversion fixe maintenant `fixed_width` à `canvas_width × line_max_width`, tout en conservant `fixed_height`, alignement, styles, fond, `line_max_width` et transform X/Y du segment. Pour `0915 (1)`, la largeur explicite est `885.6` px (`1080 × 0.82`). Les matériaux existants sont réparés par la même voie idempotente.

### Validation

23 tests ciblés passent. Les quatre miroirs réels de `0915 (1)` contiennent 11 matériaux avec `fixed_width: 885.6`, `line_max_width: 0.82`, les transforms source et aucun marqueur Pro. La seconde exécution n’a créé aucune nouvelle piste et le pré-contrôle renvoie `needsSimpleTextRepair: false`.
