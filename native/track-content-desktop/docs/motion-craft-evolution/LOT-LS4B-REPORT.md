# LOT-LS4B-REPORT — Recettes LiveScene dans `Composition`, Voie 1 non destructive et isolation Edge

- **Date :** 2026-12-24
- **Spec :** `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4B-SPEC.md`
- **Suite :** `PILOT-00000020-CLEANUP-RUNBOOK.md` (résultat au §8)
- **Branche :** `main`, à `2bb5d596` au début du lot.

## 1. Résultat

| Contrôle (Section 6, dans l'ordre, base isolée neuve) | Résultat |
|---|---|
| 1. `live-scene-engine-fidelity.test.mjs` | **8/8 réussis**, code 0, 83 s |
| 2. `pnpm check` | 0 erreur, **3 avertissements** (§5.1), code 0, 73 s |
| 3. `pnpm build` | réussi, code 0, 51 s |
| 4. `cargo clippy --workspace --bins --tests -- -D warnings` | **0 avertissement**, code 0, 241 s |
| 5. Tests `motion_craft` | **10 réussis, 0 échec**, code 0, 103 s |
| 6. Tests `timeline_edit` | **108 réussis, 0 échec**, code 0, 4 s |
| Ajout : `tc-studio` complet | **1071 réussis, 0 échec**, code 0, 92 s |
| Ajout : `tc-agent-cli` complet | **267 réussis, 0 échec**, code 0, 404 s |
| `motionCraftLive.svelte.ts` | **44 970 octets** (plafond 45 000) |

**À trancher ou à savoir :**

1. **`pnpm check` n'est pas à 0 avertissement : il en reste 3.** Ils viennent de trois fichiers hors du périmètre autorisé et identiques à HEAD (§5.1). Aucun ne vient de ce lot.
2. **La correction LS4-A.1 de la connexion Edge ne marchait pas.** Le test #8 l'a montré, le moteur est maintenant corrigé (§4).
3. **Écart avec la spec :** la recette garde deux champs de plus, sans lesquels un clip coupé se rejouait mal après une deuxième cuisson (§2.2).
4. **Voie 1 :** garder la scène source par défaut superpose les calques natifs à cette scène. Rien n'est perdu, mais l'image est doublée tant qu'on ne masque pas l'un des deux.

## 2. Recettes embarquées

### 2.1 Ce qui change

- `Composition.motion_craft_recipes` est la source de vérité. La recette suit la révision, l'annulation, les points de restauration et la duplication de chronologie.
- L'ordre de lecture est unique : composition, puis table SQLite, puis fichier `.recipe.json`. Les deux derniers ne sont plus que des replis.
- Couper un clip donne une recette à chaque moitié. Chacune garde seulement les bruitages placés de son côté. Dupliquer un clip copie la recette sans les bruitages, qui restent à l'original.
- Supprimer un clip supprime sa recette, et seulement la sienne.
- Enregistrer une recette crée une nouvelle révision et renvoie `revision` et `composition`. Le fichier `.recipe.json` n'est plus réécrit à cette occasion : deux chronologies qui partagent un MP4 ne s'abîment plus l'une l'autre.
- Si une autre écriture passe entre la lecture et l'enregistrement, l'opération repart de la dernière version, trois fois au maximum.

### 2.2 `source_in_us` à la cuisson : écart avec la spec

La spec cuit la fenêtre qui commence à `source_in_us`, puis remet cette valeur à 0 puisque le MP4 commence au bon endroit. Appliquée seule, cette règle a deux défauts :

- à la cuisson suivante, le décalage est perdu et la seconde moitié rejoue le début ;
- la scène est reconstruite à la durée de la moitié, donc ses animations sont accélérées.

La recette retient donc `source_in_sec` (instant de scène où commence le MP4) et `scene_duration_sec` (durée de la scène entière). Ces champs sont facultatifs. La clé de cache ne change que pour un clip partiel : les MP4 des scènes entières restent valides.

## 3. Voie 1 et cache de l'interface

- `keepSourceClip` vaut `true` par défaut, côté Rust et dans l'inspecteur.
- L'éclatement applique les retouches : élément masqué ignoré, texte, couleur, taille et décalage respectés, textes, badges et images ajoutés posés en calques natifs.
- Le cache de l'interface retient la révision de chaque scène. Une modification faite ailleurs est relue une seule fois par révision, et jamais pendant une saisie non enregistrée.

## 4. Isolation Edge

Mesure sur un vrai Edge 159.0.4402.78, profil neuf, ouvert 25 à 35 s. Seuls des nombres ont été lus ; les profils ont été supprimés.

| Drapeaux | Comptes | Jetons | Cookies | Adresses | Favoris |
|---|---|---|---|---|---|
| LS4-A.1 (4 essais sur 4) | 1 | 1 | 16 | 213 | 1 |
| `--guest` seul | présent | présent | non relevé | non relevé | non relevé |
| `msImplicitSignin` seul | 0 | 0 | 0 | 213 | 1 |
| **Livré : `msImplicitSignin` + `--guest` (4 essais sur 4)** | **0** | **0** | **0** | **0** | **0** |

Cause : LS4-A.1 désactivait `msImplicitSignIn`, alors qu'Edge attend `msImplicitSignin`. Le drapeau était sans effet.

**Le test #8 détecte bien le défaut :** relancé hors dépôt avec les anciens drapeaux, il échoue (1 compte, 1 jeton, 16 cookies, 214 adresses, 1 favori). Il reprend les fonctions du moteur livré, pas une copie, et attend 25 s, car la connexion d'Edge est tardive.

Il vérifie aussi `sourceInSec` sur l'image : la scène montre un bloc à gauche avant 1 s et à droite ensuite. La première image du MP4 cuit à 1 s a une luminosité de 4 à gauche et 195 à droite. Aucun dossier `tc-mc-cdp-*` ne reste après le rendu.

Limite : une future version d'Edge peut renommer ce drapeau. Le test #8 échouera alors.

## 5. Preuves de validation

### 5.1 Les 3 avertissements `pnpm check`

- `src/components/governance/GovernanceDecisionInbox.svelte:291` : Non-interactive element `<div>` should not be assigned mouse or keyboard event listeners Dernier commit : 3071cc0f du 2026-12-22.
- `src/components/studio/frame-design/FrameDesignCanvasStage.svelte:310` : Non-interactive element `<div>` should not be assigned mouse or keyboard event listeners Dernier commit : 045e56fc du 2026-12-19.
- `src/components/production/CreatorsRadarManageDrawer.svelte:109` : Non-interactive element `<aside>` cannot have interactive role 'dialog' Dernier commit : 045e56fc du 2026-12-19.

`git status` ne liste aucun de ces fichiers : ils sont identiques à HEAD. Leur dernier commit est antérieur à ce lot. Je ne les ai pas modifiés, la spec ne les autorise pas.

### 5.2 Tests ajoutés

- Rust : `composition_embeds_motion_craft_recipe_across_clone_split_and_prune`, `resolve_recipe_in_composition_prefers_embedded_over_legacy_sidecar`, `source_in_sec_changes_cache_key_for_split_half`, `unpack_respects_scene_overrides_and_keeps_source_by_default`.
- Navigateur : `isolated_edge_profile_blocks_signin_cleans_temp_and_supports_source_in_sec`.

### 5.3 Ajouts à la Section 6

Suites complètes `tc-studio` et `tc-agent-cli`, contre-essai du test #8 et `rustfmt` sur mes seules lignes. Les écarts de format plus anciens de ces fichiers sont inchangés.

## 6. Fichiers

| Fichier modifié (sous `native/track-content-desktop/`) | Taille finale |
|---|---|
| `resources/motion-runtimes/studio-motion-craft-render.mjs` | 21 532 o |
| `src/editing_studio/composition.rs` | 153 455 o |
| `src/editing_studio/timeline_edit.rs` | 137 202 o |
| `src/editing_studio/motion_craft_recipes.rs` | 21 943 o |
| `src/editing_studio/motion_craft.rs` | 96 020 o |
| `src/editing_studio/motion_craft_unpack.rs` | 57 363 o |
| `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` | 44 970 o |
| `resources/ui-v2/src/components/studio/inspector/InspectorMotionCraftTab.svelte` | 23 531 o |
| `tests/live-scene-engine-fidelity.test.mjs` | 25 841 o |

`resources/ui-v2/dist/` a été reconstruit sur ce code.

`src/storage/mod.rs`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml` et `scripts/bridge-watch.ps1` sont identiques à HEAD.

`Cargo.toml` et `.github/workflows/ci.yml` ont changé à 11:42:33 **pendant** le lot, du fait d'une autre session (membres par défaut du workspace et étapes de CI). Je n'y ai pas touché et ils ne sont pas dans mes commits.

## 7. Limites connues

- Copier-coller un clip et couper les silences ne copient pas encore la recette embarquée. Ces chemins passent par `operations_part2.rs` et `studio_timeline_ops.rs`, hors périmètre.
- Un clip déjà coupé avant ce lot n'a pas de recette embarquée : il utilise les anciens replis jusqu'à sa prochaine mise à jour.
- `native_playback/motion_cache.rs` inclut les recettes dans son empreinte : chaque retouche invalide ce cache.
- Pour un clip coupé, les barres du panneau LiveScene sont en temps de scène, pas en temps de clip.
- La cuisson ignore toujours une vitesse de lecture différente de 1 (déjà le cas avant ce lot).
- Une retouche pendant une longue cuisson peut faire échouer l'enregistrement de celle-ci. Les MP4 déjà cuits sont réutilisés à la relance.

## 8. Pilote `00000020` : résultat du runbook

### 8.1 Commits et compilation

| Étape | Résultat |
|---|---|
| Commit 1, moteur LS4 | `7928eeac` |
| Commit 2, EP01 et skills | `9ade0fcb` |
| `cargo build --bin track-content-desktop` (une seule fois, après les commits) | code 0, 301 s, 0 avertissement |

- Les trois sauvegardes de `medias/00000020/qa/` restent sur disque, non suivies.
- `docs/maintenance-gate-report.md` était indexé, mais aucun des deux commits du runbook ne le cite : il reste modifié, non commité.
- **Cette section et les 7 nouveaux fichiers `.recipe.json` du §8.3 sont postérieurs aux commits. Ils ne sont pas commités.**

### 8.2 Répétition sur une copie de la base

Tout a d'abord été joué sur une copie, sans toucher à la vraie base.

- **Image :** les 7 scènes recuites, comparées aux MP4 de la v3 sur une image chacune, ont le même contenu. Seule différence, dans P07 : l'étiquette « 129 $ / 10K » ne recouvre plus le prix voisin.
- **Clip coupé :** scène de 4,1 s coupée à 2 s, chaque moitié mise à jour deux fois. La seconde moitié garde son décalage de 2 s. Comparée à la scène entière, elle donne 46 et 49 dB (PSNR) sur deux images, soit une image quasi identique.
- **Application réelle :** une retouche au clavier produit un seul enregistrement et une seule révision, sans boucle ni erreur de console. Une modification faite par la CLI, scène ouverte, apparaît dans l'inspecteur.
- **Non essayé à l'écran :** l'annulation (Ctrl+Z) d'une retouche et l'export complet du montage.

### 8.3 Restauration sur la vraie base

Sauvegarde préalable : `%TEMP%\tc-pilot-backup-20261224\` (`track-content.db` et `workspace_leases.db`, intégrité vérifiée).

| Étape | Résultat |
|---|---|
| Archive de l'état actuel | « Archive rev179 avant restauration » (`b6f7b63b…`), contenu identique à la révision 179 |
| Restauration de `cp_53faec33a390499aa8a06c275d311cf9` | révision 128 remise en place, devenue révision 180 |
| P03 | ligne 1 de nouveau visible, « 16 $ chez Make… » / « Match déjà plié ? » |
| P01 et P07 | paramètres relus : aucune faute, aucune retouche d'essai |
| Embarquement des recettes | 7 sur 7, révision finale **188** |

| Plage (s) | Scène | Nouveau MP4 | Bruitages reliés |
|---|---|---|---|
| 0 → 1,8 | P01 `kinetic_stat_hero` | `52a1728c9497` | 2/2 |
| 1,8 → 6,4 | P02 `proportional_bar_duel` | `1484ba3dde79` | 4/4 |
| 6,4 → 10,333 | P03 `clean_typo_punch` | `fd334547f53d` | 1/1 |
| 10,333 → 17,7 | P04 `stacked_ui_cards` | `4c0635e5489c` | 3/3 |
| 17,7 → 21,8 | P05 `workflow_pipeline_flow` | `443417a25527` | 5/5 |
| 21,8 → 25,167 | P06 `clean_typo_punch` | `615912db5231` | 1/1 |
| 25,167 → 30,5 | P07 `ui_zoom_spotlight` | `98f1c86e9bc5` | 6/6 |

Contrôle final de « Montage principal » : exactement 7 clips vidéo, tous actifs, aucun trou de 0 à 30,5 s, `motion_craft_recipes` = 7, 0 clip « TITRE PRINCIPAL » ou « test », 0 calque éclaté, 22 bruitages, aucun média manquant. Sur les 15 chronologies de la base, seule celle-ci a changé ; l'archive s'y ajoute.

### 8.4 Écarts avec le runbook

- **Route d'enregistrement :** les recettes ont été embarquées par `editing-studio motion craft-update`, et non par `studio.motion.craft.save_recipe`. La première a une commande CLI, passe par le même stockage LS4-B et recuit aussi la scène avec le moteur corrigé. La seconde a été essayée depuis l'application sur la copie.
- **Bruitage de P03 :** la recette pointait vers un son absent du point de restauration. L'ancien son a été retiré puis reposé par la mise à jour, pour rétablir le lien.
- **Bandeau « Agent Timeline » :** l'application propose « Tout annuler » pour ce remplacement de son. **Ce bouton ramènerait à la révision 180, donc sans la réparation de P03 ni les recettes embarquées.** Choisir « Tout garder ». Le bandeau proposera ensuite des lots plus anciens (révision 120 et avant) : même réponse.

