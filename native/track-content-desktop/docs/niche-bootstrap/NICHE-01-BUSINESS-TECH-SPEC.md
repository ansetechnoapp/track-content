# Mission Exécutable — Bootstrap Niche #1 : Business & Tech — Enquêtes & Stratégies

Date : 2026-12-12  
Statut : **À exécuter par l'agent local (CLI Track Content Desktop uniquement)**  
Périmètre strict : **Configuration de données applicatives via CLI uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`).**

---

## 0. Règles d'exécution impératives

1. **Binaire à utiliser :** utiliser directement le binaire déjà compilé `native/track-content-desktop/target/debug/track-content-desktop.exe` (ou `target/release/track-content-desktop.exe` si plus récent). Ne recompiler avec `cargo` que si aucun binaire exécutable n'existe.
2. **Fichiers temporaires :** créer tous les fichiers JSON de requête dans un dossier temporaire isolé (ex. `$env:TEMP\tc-niche01-bootstrap\`) et **supprimer intégralement ce dossier temporaire** avant de terminer. Ne laisser aucun fichier temporaire dans le dépôt Git.
3. **Conformité stricte aux schémas :** lire les schémas JSON exacts du binaire avant toute écriture afin d'utiliser les noms de champs, enums et bornes numériques exacts.
4. **Conformité monétisation YouTube (règle non négociable) :** le style et les skills forgés doivent imposer une valeur éditoriale originale vérifiable (sources primaires, narration originale, visuels dynamiques synchronisés, zéro diaporama statique, zéro contenu réutilisé non transformé, zéro clone d'un seul créateur).

---

## 1. Étape 1 — Contexte Workspace & Lecture des Schémas

Exécuter séquentiellement :

1. Vérifier le compte actif et la liste des chaînes :
   - `track-content-desktop workspace status`
   - `track-content-desktop niche-forge summary`
   - Si le compte est verrouillé ou absent, signaler clairement le blocage dans le rapport sans contourner l'authentification.
2. Vérifier ou créer la chaîne pilote :
   - Nom cible : **`Business & Tech — Enquêtes & Stratégies`**
   - Promesse / description : *Décrypter en 10 à 14 minutes comment les géants de la tech, de la finance et de l'industrie bâtissent leur monopole — ou s'effondrent.*
   - Si une chaîne de ce nom existe déjà, l'activer. Sinon, lire `track-content-desktop agent schema workspace-channel-request.v1`, créer la chaîne via la commande CLI `workspace` correspondante (vérifier la syntaxe exacte avec `track-content-desktop workspace --help`) et la définir comme chaîne active.
3. Lire les 4 schémas JSON stricts de la Forge de Niche :
   - `track-content-desktop agent schema niche-forge-channels-batch.v1`
   - `track-content-desktop agent schema niche-forge-style-request.v1`
   - `track-content-desktop agent schema niche-forge-skill-request.v1`
   - `track-content-desktop agent schema niche-forge-template-request.v1`
4. Vérifier les IDs de Stage Worlds valides (ex. via `track-content-desktop agent search --query "stage world"` ou lecture en lecture seule de `native/track-content-desktop/src/editing_studio/stage_worlds.rs`) afin de renseigner un `defaultWorldId` réellement supporté par le moteur (ex. style archive/documentaire sombre ou éditorial papier).

---

## 2. Étape 2 — Import du Groupe de 6 Chaînes de Référence

Construire le JSON conforme à `niche-forge-channels-batch.v1` avec `syncAfter: true` et ces **6 chaînes exactes** (une par ligne dans `rawText`, ou tableau selon le schéma) :

```text
https://www.youtube.com/@MagnatesMedia
https://www.youtube.com/@ColdFusion
https://www.youtube.com/channel/UCkCGANrihzExmu9QiqZpPlQ
https://www.youtube.com/@PolyMatter
https://www.youtube.com/@Economie-Expliquee
https://www.youtube.com/@WendoverProductions
```

Exécuter :
- `track-content-desktop niche-forge channels import-batch <tmp>/channels-batch.json`

Vérifications attendues :
- Contrôler `addedCount`, `existingCount`, `failedCount` et `items[]`.
- Si une URL `@handle` échoue à la résolution réseau, réessayer une fois avec son URL de chaîne canonique si connue (`UCNCG2ocxOmGEJcUubtDKOxg` pour MagnatesMedia, `UCOgGduH3MgvNrey-rjsZI6g` pour ColdFusion, `UCHj7vxqgE8NSpuwjM19LAsg` pour L'Économie Expliquée) et journaliser exactement le résultat.
- Critère de passage : au moins **4 créateurs importés/suivis** (cible **6/6**) et `readyForMultiCreatorSynthesis: true`.

---

## 3. Étape 3 — Étude Croisée Multi-Créateurs (`study-pack`)

Exécuter :
- `track-content-desktop niche-forge study-pack --max-videos-per-creator 8`

Extraire du JSON retourné :
- Pour chaque créateur réellement présent dans le pack : son `creatorId` exact, son `creatorTitle`, son `youtubeChannelId` (si requis par le schéma), le nombre de vidéos étalons récupérées et les IDs de ses 2 à 3 meilleures vidéos (`studiedVideoIds` si présent dans le schéma).
- Vérifier que la synthèse croisée combine les forces distinctes de chaque créateur (zéro clonage) :
  - **MagnatesMedia** : hook narratif cinématique & mise en scène 2.5D / coupures de presse.
  - **ColdFusion** : ton enquêteur calme, crédibilité journalistique, mixage posé.
  - **How Money Works** : rigueur des sources économiques primaires & angles fort RPM.
  - **PolyMatter** : cartes animées et schémas vectoriels épurés en 10–14 min.
  - **L'Économie Expliquée** : vulgarisation francophone fluide sans jargon inutile.
  - **Wendover Productions** : architecture en actes et relances de rétention sur les business models.

---

## 4. Étape 4 — Enregistrement du Style Personnalisé (`niche-forge style save`)

Construire `<tmp>/style.json` strictement conforme à `niche-forge-style-request.v1` et exécuter :
- `track-content-desktop niche-forge style save <tmp>/style.json`

Valeurs cibles à respecter (adapter les noms exacts de clés au schéma lu à l'Étape 1) :
- `title` : `"Documentaire Business & Tech — Enquêtes & Stratégies"`
- `status` : `"ready"`
- `editorialIdentity` : `"Enquêtes documentaires faceless de 10 à 14 minutes décryptant les monopoles, stratégies financières et bascules tech à partir de sources primaires vérifiées, sur un ton enquêteur calme et visuel."`
- `sourceCreators` : **tous les créateurs réellement importés** (minimum 4) avec leurs vrais `creatorId`, `creatorTitle`, `adoptedStrengths` propres à chacun (jamais identiques) et `studiedVideoIds` issus du `study-pack`.
- `hookFormula` :
  - `targetDurationSec` : `18`
  - Promesse concrète + preuve chiffrée ou visuelle immédiate dès les 3 premières secondes, zéro intro générique (« Bonjour à tous… »).
- `pacingRules` :
  - `targetCutIntervalSec` : `3.5`
  - `maxStaticSpanSec` : `4.0`
  - `maxSilenceMs` : `400`
  - `chapterBeatIntervalSec` : `90` (si présent dans le schéma)
- `visualGrammar` :
  - `defaultWorldId` : ID exact vérifié à l'Étape 1 (style archive/enquête sombre ou éditorial documentaire)
  - Équilibre archives/B-roll sourcés + schémas vectoriels animés + scènes Plateau 2.5D (coupures de presse annotées, cartes, chiffres clés).
- `audioSignature` :
  - `targetLufs` : `-14.0`
  - `musicDuckingDb` : `-16.0` (si présent dans le schéma)
  - `sfxDensity` : `"medium"`
- `narrativeArc` :
  - `actStructure` : `["Acte 1 — Hook & Enjeu Chiffré", "Acte 2 — Origines & Mécanisme Caché", "Acte 3 — Point de Bascule & Preuves", "Acte 4 — Impact Économique & Leçon"]`
  - `rehookCadenceSec` : `75`
- `thumbnailFormula` :
  - `maxWords` : `4`
  - Sujet focal unique fort contraste + 1 chiffre ou élément de tension visuelle lisible en petit format 1280×720.
- `avoidRules` (garde-fous monétisation YouTube & anti-clone) :
  - `"Aucun plan statique ou diaporama fixe supérieur à 4,0 secondes."`
  - `"Aucun extrait tiers réutilisé sans transformation éditoriale et commentaire original."`
  - `"Aucune lecture mot à mot d'un article : script 100 % original appuyé par 3 à 5 sources primaires citées."`
  - `"Aucun clone d'un seul créateur de référence : synthèse multi-créateurs obligatoire."`
  - `"Déclarer le label contenu modifié/synthétique dans YouTube Studio si des séquences IA photoréalistes sont utilisées."`

---

## 5. Étape 5 — Création du Niche Skill Pack (7 Skills actifs)

Avant de créer les skills, vérifier les noms exacts des commandes CLI autorisées via `track-content-desktop agent search` (ou `agent capabilities`) afin que chaque `allowedCommands[]` référence de vraies commandes existantes.

Créer exactement **7 Niche Skills actifs** (`enabled: true`), un par phase `autopilot`, via `track-content-desktop niche-forge skills upsert <tmp>/skill-N.json` (conforme à `niche-forge-skill-request.v1`, 4 à 6 règles courtes et impératives par skill, budget compact pour Colis de Mission <= 6 Ko) :

| # | `phase` | `slug` | `title` | `priority` | `autoChecks` cibles (adapter exactement aux `kind` et `operator` du schéma) |
| :-: | :--- | :--- | :--- | :-: | :--- |
| 1 | `ideation` | `docu-angle-sources` | Angle Fort RPM & Sources Primaires | `90` | `non_empty_artifact` (`exists`, `true`) |
| 2 | `script` | `docu-hook-narrative-arc` | Hook 18s & Arc Documentaire 4 Actes | `90` | `non_empty_artifact` (`exists`, `true`), `min_word_count` (`gte`, `1400`) |
| 3 | `audio` | `docu-voice-lufs-mix` | Voix Enquêteur & Mixage -14 LUFS | `85` | `target_lufs_range` (vérifier format exact dans le schéma/verifier) |
| 4 | `visuals` | `docu-archives-shotlist` | Plan Visuel Anti-Diaporama & Archives | `85` | `non_empty_artifact` (`exists`, `true`) |
| 5 | `assembly` | `docu-stage-25d-pacing` | Montage 2.5D, Rythme <= 4s & Zéro Overlap | `95` | `max_static_span_sec` (`lte`, `4.0`), `zero_clip_overlap` (`exists`, `true`), `has_world_applied` (`exists`, `true`), `min_clip_count` (`gte`, `12`) |
| 6 | `benchmark_audit` | `docu-monetization-audit` | Auto-Audit Rythme & Monétisation YouTube | `80` | `max_static_span_sec` (`lte`, `4.0`), `zero_clip_overlap` (`exists`, `true`) |
| 7 | `delivery` | `docu-thumbnail-packaging` | Miniature <= 4 Mots & Packaging Sourcé | `80` | `non_empty_artifact` (`exists`, `true`) |

> **Important :** si un `kind` ou `operator` dans le tableau ci-dessus diffère du schéma `niche-forge-skill-request.v1` ou de `src/active_planner/verifier.rs`, **le schéma réel du dépôt fait foi** : utiliser uniquement des `kind` et `operator` strictement acceptés par le validateur Rust.

---

## 6. Étape 6 — Compilation du Gabarit 18 Étapes, Sync ADN & Contrôle Final

Exécuter séquentiellement :

1. `track-content-desktop niche-forge template compile` *(mode auto par défaut -> 18 micro-étapes)*
2. `track-content-desktop niche-forge sync-dna`
3. `track-content-desktop niche-forge pack export`
4. `track-content-desktop niche-forge summary`
5. Supprimer le dossier temporaire `$env:TEMP\tc-niche01-bootstrap\`.
6. Vérifier `git status --short` : **aucun fichier source modifié** (seul le rapport de l'Étape 7 peut être ajouté).

---

## 7. Étape 7 — Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu complet et concis dans :
`native/track-content-desktop/docs/niche-bootstrap/NICHE-01-BUSINESS-TECH-REPORT.md`

Le rapport doit contenir :
1. **Chaîne active :** `channelId`, `name`, `accountId` (masqué/court si besoin) et statut `sync-dna`.
2. **Import des 6 chaînes de référence :** tableau exact (`input`, `status`, `creatorId`, `title`, nombre de vidéos synchronisées, éventuels warnings).
3. **Style personnalisé (`niche_style_profile`) :** `profileId`, `version`, `status`, `defaultWorldId`, liste des `sourceCreators` retenus, et les 6 repères chiffrés.
4. **Niche Skill Pack :** tableau des 7 skills créés (`slug`, `phase`, `enabled`, nombre de règles, liste des `autoChecks`).
5. **Gabarit compilé (`niche_plan_template`) :** `templateId`, `version`, nombre total d'étapes (attendu : `18`) et nombre de points de validation humaine (`requiresHumanGate`).
6. **Contrôle propreté :** confirmation que `git status --short` ne montre aucune modification de code source et que le dossier temporaire a été supprimé.
