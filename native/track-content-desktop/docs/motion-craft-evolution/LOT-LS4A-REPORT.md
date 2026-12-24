# LOT-LS4A-REPORT — Fiabilisation Moteur LiveScene (Sous-Lot A : Runtime & Preuve Navigateur)

- **Date :** 2026-12-24
- **Spec :** `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4A-SPEC.md`
- **Branche :** `main`, à `bfdbf784` au début et à `b146742b` à la fin. Ce commit (10:17, réparation du WebSocket) vient d'une autre session et ne contient aucun fichier de ce lot.
- **Commit Git par LS4-A :** aucun. Les fichiers du lot sont dans l'arbre de travail, non indexés.
- **Méthode :** les 5 fichiers ont été écrits et essayés dans un navigateur hors dépôt, puis installés en une fois à 10:14:53. Aucun `cargo` avant l'installation. La suite navigateur (§4.2) a tourné sur les fichiers installés.
- **Ajout hors spec :** à la demande de l'utilisateur, la version du cache de rendu est ensuite passée à `ls4a-v1` (§8.1). Clippy et tous les tests Rust ont été relancés sur ce code final : ce sont les sorties du §5. Aucun fichier utilisé par la suite navigateur n'a changé depuis le §4.2.

## 1. Résultat

Les 4 correctifs sont en place. La suite navigateur passe à 7/7 sur le nouveau moteur et donne 0/7 sur l'ancien : elle détecte bien les défauts visés.

| Contrôle | Résultat |
|---|---|
| Suite navigateur, commande de la spec | **7/7 PASS**, code 0, 31 s |
| Clippy, commande de la spec | **code 0, 0 warning** |
| `cargo test`, commande de la spec | code 0, 0 failed, mais **0 test exécuté** (§5.2) |
| Clippy sur tout le workspace (ajouté) | code 0, 0 warning |
| `cargo test -p tc-studio --lib motion_craft` (ajouté) | **6 passed, 0 failed** |
| `cargo test -p tc-studio --lib` complet (ajouté) | **1067 passed, 0 failed**, 0 ignorés |
| Recuisson réelle des 10 scènes du pilote (ajouté) | **10/10 acceptées** par l'audit (§8.1) |
| Fichiers protégés modifiés par LS4-A | 0 (§7) |

**Trois points à trancher par l'audit :**

1. J'ai ajouté trois instructions au code littéral de la spec (§3). Sans elles, la vidéo exportée de l'exemple `custom_html` de l'UI n'a pas d'animation, alors que les 7 assertions de la spec passent.
2. La commande `cargo test` de la spec ne lance aucun test de `motion_craft.rs` (§5.2). Il faut la remplacer dans les prochaines specs.
3. Hors périmètre, constaté pendant les essais : le navigateur du moteur se connecte parfois tout seul au compte Microsoft de l'utilisateur et copie des données personnelles dans un dossier temporaire (§8.2).

## 2. Les 4 correctifs

| Fichier | Avant | Après |
|---|---|---|
| `resources/motion-runtimes/motion-craft-stage.html` | 48 121 o | 50 531 o |
| `resources/motion-runtimes/live-scene-runtime.js` | 35 231 o | 37 081 o |
| `resources/motion-runtimes/studio-motion-craft-render.mjs` | 14 689 o | 17 312 o |
| `src/editing_studio/motion_craft.rs` | 87 508 o | 90 201 o |
| `tests/live-scene-engine-fidelity.test.mjs` | nouveau | 21 174 o |

### 2.1 Correctif 1 : `motion-craft-stage.html`

- Hors de sa fenêtre `data-tc-start` / `data-tc-duration`, un bloc est caché par l'attribut `data-tc-window-hidden` et une règle CSS. Le moteur n'écrit plus dans `style.opacity` : GSAP garde la main sur l'opacité.
- `applyAllStaticOffsets()` ignore les scènes `custom_html` et les éléments sans `boxOffsets`. Le `transform` posé par GSAP n'est plus effacé.
- `seekGsapTimeline()` force GSAP à recalculer l'image même si le même instant est demandé deux fois.
- `window.__tcErrors` collecte les erreurs de script, de seek, de fenêtre et les promesses rejetées.

### 2.2 Correctif 2 : `live-scene-runtime.js`

- `restorePreOverrideInlineStyles()` remet les styles d'origine avant chaque image. Une retouche ne se multiplie plus par elle-même.
- L'opacité de base est lue dans le style en ligne, sinon dans le style calculé.
- Le `transform` de la feuille de style est conservé. Le décalage écran s'applique à sa gauche, la rotation et l'échelle à sa droite.
- Une fenêtre temporelle choisie par l'humain prime sur celle du HTML.
- `indexSceneElements()` respectait déjà le §2.4 de la spec : non modifié.

### 2.3 Correctif 3 : `studio-motion-craft-render.mjs` et `motion_craft.rs`

- Toute erreur de script arrête le rendu : code 3, étape `custom_html_script_error`, aucun MP4. Le contrôle a lieu après le chargement, puis après l'audit.
- Si la scène porte des retouches, `BOX_COLLISION`, `OUT_OF_FRAME` et `BOTTOM_SAFE_ZONE_INTRUSION` deviennent des avertissements. `BROKEN_IMAGE` bloque toujours.
- Côté Rust : fonction `has_human_scene_overrides()`, champ `has_human_overrides`, clé `allowHumanOverrideWarnings` dans le job et test unitaire demandé.
- Hors spec : `MOTION_CRAFT_GENERATOR_VERSION` passe de `ls1-v1` à `ls4a-v1` (§8.1).

### 2.4 Correctif 4 : `tests/live-scene-engine-fidelity.test.mjs`

La suite contient les 7 cas de la spec, avec leurs noms exacts, le vrai navigateur et les vrais fichiers du dépôt. Elle n'écrit que dans un dossier temporaire, supprimé dans un `finally`.

J'ai ajouté quelques assertions, sans ajouter de test :

- cas 1 : départ exact de l'animation, retour en arrière de 1,0 s à 0,25 s, et `gsap.to()` sur un bloc qui apparaît plus tard ;
- cas 3 et 4 : vérifiés sur deux composants, `custom_html` et `proportional_bar_duel` ;
- cas 5 : retour à la position d'origine quand la retouche est retirée ;
- cas 7 : une image cassée bloque toujours, même après une retouche humaine.

## 3. Trois ajouts au code littéral de la spec

Les trois ajouts sont dans la partie `custom_html` de `motion-craft-stage.html` (lignes 565 à 584). J'ai mesuré le code littéral de la spec dans un vrai navigateur. Les deux premiers défauts y apparaissent ; le troisième apparaît dès que le deuxième est corrigé.

| Ajout | Sans l'ajout | Avec l'ajout |
|---|---|---|
| **`globalTimeline.autoRemoveChildren = false`**. Par défaut, GSAP supprime une animation terminée. Or l'audit parcourt toute la scène avant la première image : l'export filme alors une scène déjà finie. | Retour à 0,25 s après 1,0 s : opacité 1,000 au lieu de 0,230. | Retour à 0,25 s : opacité 0,230. |
| **`globalTimeline.seek(0)` avant le script**. L'horloge de GSAP avance déjà pendant le chargement de la page. | Animations en retard de 8 à 57 ms à vitesse normale, et jusqu'à 1 244 ms avec un processeur ralenti (63 chargements). Le retard change à chaque chargement. | 0 ms sur 21 chargements, processeur ralenti compris. |
| **Masque de fenêtre levé avant le seek GSAP**. `gsap.to()` lit sa valeur de départ dans le style affiché, donc 0 si le bloc est encore caché. | Bloc visible dès 1,5 s, atténué de 1 à 0,4 : opacité 0,144 à 1,6 s. | 0,784 à 1,6 s, la valeur théorique. |

**Effet sur un vrai MP4.** J'ai exporté l'exemple `custom_html` de l'UI (`gsap.from` avec `y: 36` et `opacity: 0`) et mesuré la luminosité moyenne de chaque image, à 10 images par seconde :

| Version | Images 1 à 6 | Lecture |
|---|---|---|
| Code littéral de la spec | 22,89 · 22,89 · 22,89 · 22,73 · 22,73 · 22,73 | texte entièrement affiché dès la première image, pas de fondu |
| Version livrée | 19,82 · 21,33 · 22,21 · 22,46 · 22,60 · 22,63 | fondu présent |

**La suite livrée protège ces ajouts.** Sur le code littéral, elle donne 6/7 : le cas 1 échoue sur mes assertions ajoutées (opacité 0,191 au lieu de 0,230, puis 1,000 au retour). Les assertions d'origine du cas 1 restent, elles, satisfaites.

## 4. Suite navigateur

### 4.1 Ancien et nouveau moteur

| Cas | Ancien moteur (0/7) | Nouveau moteur (7/7) |
|---|---|---|
| 1. Bloc annoté animé, à 0,25 s | opacité 1,000, y 0 px | opacité 0,230, y 27,7 px |
| 2. Exemple de l'UI, à 0,05 s | y 0 px | y 25,4 px |
| 3. Opacité 0,9 : image 5, 1 s, 2 s | 0,478 · 0,034 · 0,001 | 0,9 · 0,9 · 0,9 |
| 4. Fondu d'entrée : 0 s, 0,15 s, 0,6 s | 0 · 0 · 0 | 0 · 0,813 · 1 |
| 5. `dx: 10` sur un bloc centré en CSS | (660, 440) → (970, 540) | (660, 440) → (670, 440) |
| 6. Script cassé | code 0, `ok: true`, MP4 écrit | code 3, aucun MP4 |
| 7. Collision après retouche humaine | code 2, aucun MP4 | code 0, avertissement, MP4 écrit |

### 4.2 Sortie complète

Commande lancée depuis la racine du dépôt :

```text
$ node --test native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs
TAP version 13
# Subtest: custom_html_annotated_preserves_gsap_opacity_and_transform
ok 1 - custom_html_annotated_preserves_gsap_opacity_and_transform
  ---
  duration_ms: 2794.7971
  type: 'test'
  ...
# t=0,10 s (hors fenêtre) : opacité 0.000, y 36.0 px, hidden
# t=0,25 s : opacité 0.230, y 27.7 px | t=1,00 s : opacité 1.000, y 0.0 px | retour à t=0,25 s : opacité 0.230, y 27.7 px
# gsap.to() 1 -> 0,4 dès 1,5 s : t=1,40 s hidden, t=1,60 s opacité 0.880 (attendu 0,880)
# Subtest: custom_html_ui_example_preserves_both_fade_and_translate
ok 2 - custom_html_ui_example_preserves_both_fade_and_translate
  ---
  duration_ms: 493.5375
  type: 'test'
  ...
# t=0,05 s : opacité 0.294, y 25.4 px | t=0,90 s : opacité 1.000, y 0.0 px
# Subtest: static_title_opacity_override_never_decays_over_time
ok 3 - static_title_opacity_override_never_decays_over_time
  ---
  duration_ms: 571.0979
  type: 'test'
  ...
# custom_html : image 5 = 0.9, 1 s = 0.9, 2 s = 0.9
# proportional_bar_duel : image 5 = 0.9, 1 s = 0.9, 2 s = 0.9
# Subtest: static_title_fade_enter_preset_becomes_visible
ok 4 - static_title_fade_enter_preset_becomes_visible
  ---
  duration_ms: 729.8654
  type: 'test'
  ...
# custom_html : t=0 -> 0, t=0,15 s -> 0.813, t=0,6 s -> 1
# proportional_bar_duel : t=0 -> 0, t=0,15 s -> 0.813, t=0,6 s -> 1
# Subtest: css_centered_block_dx_override_shifts_exactly_without_jump
ok 5 - css_centered_block_dx_override_shifts_exactly_without_jump
  ---
  duration_ms: 452.5298
  type: 'test'
  ...
# avant (660, 440) ; après dx=10 et 5 seeks (670, 440) ; retouche retirée (660, 440)
# Subtest: malformed_custom_html_script_fails_render_explicitly
ok 6 - malformed_custom_html_script_fails_render_explicitly
  ---
  duration_ms: 10156.2945
  type: 'test'
  ...
# code 3, étape custom_html_script_error, erreur « Unexpected end of input », MP4 0 o
# Subtest: dom_collision_blocks_agent_but_warns_after_human_override
ok 7 - dom_collision_blocks_agent_but_warns_after_human_override
  ---
  duration_ms: 12317.8007
  type: 'test'
  ...
# agent : code 2, bloquants [BOX_COLLISION], MP4 0 o
# humain : code 0, avertissements [BOX_COLLISION], MP4 7894 o
# image cassée après retouche : code 2, bloquants [BROKEN_IMAGE]
1..7
# tests 7
# suites 0
# pass 7
# fail 0
# cancelled 0
# skipped 0
# todo 0
# duration_ms 30944.3691
```

## 5. Clippy et `cargo test`

Commandes lancées l'une après l'autre sur le code final, sans limite de cœurs et avec une base isolée (`TRACK_CONTENT_DESKTOP_DATA_DIR`).

### 5.1 Clippy, commande de la spec (code 0)

La sortie est courte, car Cargo reprend l'analyse du §5.3, lancée juste avant.

```text
$ cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.58s
```

### 5.2 `cargo test`, commande de la spec (code 0, mais aucun test exécuté)

```text
$ cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop motion_craft -- --test-threads=1
   Compiling tc-studio v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop\crates\tc-studio)
   Compiling tc-agent-cli v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop\crates\tc-agent-cli)
   Compiling track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1m 15s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-79848d1c93f2fa71.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 353 filtered out; finished in 0.00s
```

`src/editing_studio/` est compilé par le crate `tc-studio` (`crates/tc-studio/src/lib.rs`, ligne 23), pas par le binaire. Le filtre `motion_craft` n'y trouve donc rien : ce « 0 failed » ne prouve rien. La commande Clippy du §5.1 a la même limite, car elle n'analyse pas le code de test de `tc-studio`.

### 5.3 Les mêmes contrôles sur le bon crate (code 0)

```text
$ cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings
    Checking tc-studio v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop\crates\tc-studio)
    Checking tc-agent-cli v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop\crates\tc-agent-cli)
    Checking track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 27s

$ cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib motion_craft -- --test-threads=1
   Compiling tc-studio v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop\crates\tc-studio)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 42.97s
     Running unittests src\lib.rs (native\track-content-desktop\target\debug\deps\tc_studio-66fae64ff6682211.exe)

running 6 tests
test editing_studio::motion_craft::tests::all_nine_components_including_custom_html_build_with_live_runtime_and_overrides_hash ... ok
test editing_studio::motion_craft::tests::has_human_scene_overrides_distinguishes_empty_and_edited_scenes ... ok
test editing_studio::motion_craft_recipes::tests::imported_motion_craft_clip_is_recognized_through_its_source_path ... ok
test editing_studio::motion_craft_recipes::tests::recipe_store_and_companion_sidecar_roundtrip_with_scene_overrides ... ok
test editing_studio::motion_craft_unpack::tests::unpack_generates_non_overlapping_tracks_and_fails_safely_on_missing_image ... ok
test editing_studio::retention_audit::tests::retention_audit_recognizes_motion_craft_clips_natively_without_fake_keyframes ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1061 filtered out; finished in 0.60s

$ cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.31s
     Running unittests src\lib.rs (native\track-content-desktop\target\debug\deps\tc_studio-66fae64ff6682211.exe)
running 1067 tests
[… une ligne « ok » par test, non reproduites ici …]
test result: ok. 1067 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 63.62s
```

## 6. Contrôles supplémentaires

Ces mesures viennent de scripts temporaires, hors dépôt et non livrés.

- **L'image ne dépend que de l'instant demandé.** J'ai lu 15 scènes de quatre façons : dans l'ordre, après un audit, dans un ordre aléatoire et en ouvrant à 1,2 s. Résultat : 15/15 identiques sur le nouveau moteur, 8/15 sur l'ancien.
- **Pas de changement visible sur les scènes existantes.** J'ai comparé, à recette égale, 40 captures (les 10 recettes du pilote `00000020`, à 4 instants) entre l'ancien et le nouveau moteur. 36 sont identiques à l'octet près. Les 4 autres viennent des deux scènes `ui_zoom_spotlight` : leur DOM calculé est identique, et l'écart mesuré (62 pixels, 3/255 au plus) apparaît aussi entre deux passages d'un même moteur.
- **Erreurs tardives.** Une exception asynchrone, une promesse rejetée et une erreur dans un callback GSAP à 1 s donnent toutes le code 3, sans MP4. Un script sain donne le code 0.

## 7. Fichiers modifiés et fichiers protégés

```text
$ git diff --name-only
native/track-content-desktop/resources/motion-runtimes/live-scene-runtime.js
native/track-content-desktop/resources/motion-runtimes/motion-craft-stage.html
native/track-content-desktop/resources/motion-runtimes/studio-motion-craft-render.mjs
native/track-content-desktop/src/editing_studio/motion_craft.rs

$ git ls-files --others --exclude-standard
native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4A-REPORT.md
native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs
```

- **Empreintes :** j'ai relevé les SHA-256 de 710 fichiers protégés à 09:48:29, avant toute écriture, et je les ai recomparés à la fin. 635 sont identiques et 75 diffèrent.
- **Les 75 différences ne viennent pas de ce lot.** Elles sont toutes dans `resources/ui-v2/dist/`. Une autre session a reconstruit l'interface à 09:49:04, 25 minutes avant ma première écriture dans le dépôt (10:14:53), puis l'a commitée dans `b146742b`. LS4-A n'a lancé aucun build de l'interface.
- **Identiques :** les 5 fichiers Rust réservés, `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `storage/mod.rs`, `bridge-watch.ps1`, `ui-v2/src/**`, `medias/00000020/**`, `project/00000020/**` et `.agents/skills/**`.
- **Base SQLite de l'utilisateur :** la validation finale du §5 utilise une base isolée, et la vraie base n'a pas bougé. Lors d'une première passe, en revanche, la suite complète `tc-studio`, que j'avais ajoutée, l'a ouverte à 10:30:18. SQLite a alors fusionné dans le fichier le journal laissé par l'application à sa fermeture (10:17:17).
  - Aucune ligne n'est datée d'après cette fermeture et le contrôle d'intégrité est bon. Sur une base isolée, les tests ne créent que le compte, la chaîne et les réglages par défaut, déjà présents et inchangés dans la vraie base.
  - **Recommandation :** toujours lancer les tests Rust avec `TRACK_CONTENT_DESKTOP_DATA_DIR`.
- **Index Git :** il contenait déjà des fichiers préparés avant ce lot (docs, recettes du pilote, skills). Je n'y ai pas touché ; à vérifier avant de commiter LS4-A.

## 8. Limites et décisions à prendre

### 8.1 Cache de rendu : version passée à `ls4a-v1`

La clé de cache contient la version du moteur et les données de la scène, pas le code du moteur. Sans changement de version, une vidéo cuite par l'ancien moteur serait restée considérée comme à jour, même avec un ancien défaut. À la demande de l'utilisateur, `MOTION_CRAFT_GENERATOR_VERSION` passe donc à `ls4a-v1` (`motion_craft.rs:27`).

- **Effet :** après recompilation, chaque scène est recuite une fois, au prochain export ou au prochain aperçu rapide.
- **Pour le pilote, rien de plus à recuire.** Ses scènes ont été cuites le 23 décembre entre 5 h 52 et 9 h 12, avant l'arrivée de `ls1-v1` (commit `f43e3ef3`, 10 h 59). Leur clé était déjà périmée : j'ai recalculé les 10 clés avec l'ancienne version, aucune ne correspond à celle enregistrée.
- **Risque vérifié :** une scène refusée à la recuisson arrête l'export. J'ai donc fait passer les 10 recettes du pilote par la vraie fonction de rendu de l'application (Rust, audit, images, FFmpeg), avec les réglages de la chaîne et des sorties hors dépôt. Résultat : 10/10 acceptées, sans blocage ni avertissement (1311 images).
- **Durée :** 23 s pour une scène de 54 images et 49 s pour une scène de 123 images, une à la fois. Pour les 7 scènes de la composition du pilote (915 images), cela fait environ 6 minutes au premier export (valeur calculée).
- **Une scène du pilote va changer d'aspect.** `clean_typo_punch_7101e2eabf1b` perdra sa première ligne, « 16 $ chez Make… ». Une retouche enregistrée le 23 décembre à 12 h 07 la masque, et la vidéo n'a pas été recuite depuis. Le texte enregistré de cette ligne est aussi abîmé (« 16 $ chez Makets dep… »). Cela ne vient pas de LS4-A, mais il faut corriger la scène dans l'éditeur avant l'export. Les 6 autres scènes restent identiques à l'œil (SSIM moyen d'au moins 0,9998 avec les vidéos actuelles).

### 8.2 Données personnelles copiées dans `%TEMP%` par le navigateur du moteur

Ce comportement existait avant LS4-A et n'a pas été modifié.

- Le moteur ouvre Edge avec un profil neuf dans `%TEMP%\tc-mc-cdp-*`. Edge s'y connecte parfois de lui-même au compte Microsoft de l'utilisateur, puis y importe et synchronise ses données.
- Le moteur supprime ce dossier à la fin du rendu, mais abandonne après 6 essais, soit environ 3 s. Pendant mes essais en parallèle, 20 dossiers sont restés. La suite officielle et les rendus lancés un par un n'en ont laissé aucun.
- Le plus rempli contenait 1 compte connecté, 1 jeton de connexion, 15 cookies, 89 saisies automatiques, 801 adresses visitées et 9 favoris. Il ne contenait ni mot de passe ni carte bancaire.
- J'ai compté ces lignes sans en afficher le contenu, puis supprimé les 20 dossiers.

**Recommandation :** un lot dédié, à faire en priorité, pour empêcher cette connexion et fiabiliser la suppression.

### 8.3 Recompilation nécessaire

`motion-craft-stage.html` et `live-scene-runtime.js` sont embarqués dans l'exe : les correctifs 1 et 2 n'arrivent dans l'application qu'après recompilation. `studio-motion-craft-render.mjs` est lu sur disque, donc déjà actif pour une application lancée depuis ce dépôt. J'ai vérifié cette situation intermédiaire (ancien HTML, nouveau moteur de rendu) : code 0, MP4 écrit.

### 8.4 Autres limites

- **Fin de scène :** l'audit s'arrête à 95 % de la durée. Une erreur de script qui ne survient qu'après n'est pas détectée.
- **Origine des retouches :** `has_human_overrides` signale que des retouches existent, pas qui les a faites. Un agent qui écrit `sceneOverrides` obtient aussi l'audit assoupli, et un patch sans effet comme `{ "dx": 0, "dy": 0 }` compte.
- **Avertissements invisibles à l'export :** `ensure_dirty_live_scenes_baked_for_composition` ignore le rapport du moteur (`motion_craft.rs:2087`). L'utilisateur ne voit donc pas les avertissements lors d'un export de timeline.
- **Position de certains éléments déjà retouchés :** avec le nouvel ordre de composition (§2.3 de la spec), un élément ajouté puis tourné ou agrandi, ou un élément incliné à échelle non uniforme, peut se déplacer. Aucune des 10 recettes n'est concernée.
- **Identifiants en double :** si deux éléments portent le même `data-tc-id`, seul le premier retrouve son style d'origine avant chaque image.
- **Porte de maintenance :** elle ne lance pas les tests Node. Cette suite doit être lancée à part.
