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

## 8. Pilote `00000020`

À compléter après la restauration : les hashes de commits et l'état final ne peuvent pas figurer dans le commit qui contient ce rapport.

