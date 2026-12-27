# Avis local indépendant — Les 3 piliers face au code et au terrain

- **Relevé :** 2026-12-24, de 08:45 à 09:20 · `main` @ `adc04b19`, soit deux commits après la base `cc354fbb` du brief. Une autre session modifiait le dépôt en parallèle (§5).
- **Méthode :** lecture du code et des rapports EP01, lecture d'une copie de la base SQLite, essais du vrai moteur LiveScene (Edge sans fenêtre) dans un dossier temporaire. Aucun fichier source modifié, aucun build, aucun commit. Je n'ai pas lancé l'application.
- **Preuves :** **[E]** exécuté · **[B]** lu en base ou sur disque · **[C]** lu dans le code, non exécuté · **[R]** rapport EP01 · **[K]** calculé. Chemins relatifs à `native/track-content-desktop/`, sauf mention contraire.

---

## 0. Verdict global franc (Accord / Désaccord avec le Cloud)

**D'accord sur la direction, pas sur l'état des lieux.** L'architecture est la bonne. Mais LiveScene n'est pas prêt pour la production : ce que l'humain voit n'est pas toujours ce que l'export produit, et aucun rapport EP01 ne l'a testé.

**Je confirme :** `sceneOverrides` séparés des `params`, contrôle de révision atomique (`composition_store.rs::save_composition_with_transaction`), baux SQLite libérés automatiquement, surface `<canvas>` réellement partagée, trop de moteurs visibles pour un agent.

**Je contredis :**

| Le brief dit | Je constate |
| :--- | :--- |
| Preuve terrain déjà active sur EP01 | Le dernier rapport (V3, 23/12 06:07) précède LS1–LS3 (`f43e3ef3`, 10:59). EP01 valide Motion Craft, pas LiveScene. [R] |
| Coût de cuisson « mitigé par cache SHA-256 » | Un export lancé par un agent ne cuit rien. Un export lancé par l'UI expire à 25 s, ce qui couvre au mieux 3 s de scène à recuire sur cette machine. [C][K] |
| `composition_bake.rs` = cuisson export | Il gère le cache de lecture. La cuisson est dans `motion_craft.rs::ensure_dirty_live_scenes_baked_for_composition` (l. 1985). [C] |
| `EffectiveStepSkill <= 6 000 o` | Ce plafond est celui du `MissionPacket` (`active_planner/mod.rs:54`, `mission.rs::fit_budget`). [C] |
| 142 fichiers non commités | 212, puis 39, puis 196 entrées en 35 minutes, dont 38 stables et sans code (§5). [B] |
| 45 Ko = plafond bloquant | Simple avertissement (`packaging/Invoke-MaintenanceGate.ps1:171`). Le seul test bloquant à 46 080 o couvre 14 fichiers du planner, ni `motionCraftLive.svelte.ts` ni `StudioFrameReviewView.svelte`. [C] |
| Porte PASS sur `cc354fbb` | Le rapport date de 02:36:39, avant quatre commits, dont `cc354fbb` (07:13). [B] |
| `creative_system.rs` et `hyperframes-lab/` sont des moteurs parallèles | L'un est un catalogue Texte & audio, l'autre une démo de 5 fichiers. Les vrais doublons ne sont pas cités : `code_motion.rs` et l'ancien éditeur natif (693 Ko). [C] |

---

## 1. Pilier 1 — État réel, fragilités & moteurs créatifs

**Solide [C] :** les 8 composants structurés, l'animation pilotée image par image, les surcharges persistées (SQLite et fichier compagnon `<mp4>.recipe.json`, aller-retour testé), l'iframe isolée, l'erreur de cuisson explicite à l'export UI. Le double-clic fonctionne au zoom par défaut. En vue d'ensemble, un clip de moins de 12 px n'est plus que deux poignées (`timelineHitTest.ts`, `TRIM_HANDLE_PX = 6`) et ne s'ouvre pas.

**Défauts confirmés par exécution [E]**, avec les vrais `motion-craft-stage.html`, `live-scene-runtime.js` et `studio-motion-craft-render.mjs` :

| Essai | Résultat | Cause |
| :--- | :--- | :--- |
| Bloc `custom_html` annoté comme le skill l'impose (`data-tc-start` + `data-tc-duration`), animé par `gsap.from(… y: 36, opacity: 0)` | **Aucune animation** : opacité 1 et y 0 dès t = 0. Le témoin non annoté s'anime. | `motion-craft-stage.html:545` réécrit l'opacité, puis `applyAllStaticOffsets()` (l. 555) efface le `transform` |
| Exemple `custom_html` proposé par l'UI | Fondu conservé, déplacement perdu | l. 555 |
| Opacité 0,9 sur un titre statique | 0,48 à l'image 5, 0,03 après 1 s, ≈ 0 après 3 s | `live-scene-runtime.js:326` relit l'opacité qu'il vient d'écrire et la remultiplie |
| Entrée `fade` seule sur un titre statique | Titre invisible, sans retour | même cause, en partant de 0 |
| Bloc centré en CSS, déplacé de 10 px en x | Saut de 310 px en x et de 100 px en y | le `transform` en ligne remplace celui de la feuille de style |
| Ligne remontée de 70 px | Code 2, `BOX_COLLISION` : cuisson refusée, donc export UI refusé | `runDomPreRenderAudit`, sans dérogation humaine |
| Script GSAP mal formé | `ok: true`, audit réussi, vidéo figée | erreur écrite seulement en console (l. 527) |

Le test Rust de `custom_html` utilise ce même motif GSAP, mais ne compare que des chaînes (`motion_craft.rs:2221`) : il reste vert. Contournement vérifié : animer un enfant non annoté du bloc.

**La cuisson n'est pas transparente.** Coût médian : 1,04 s par image pour la scène P03 (photo floutée), 0,27 s pour du texte seul, sur une machine déjà chargée à 50–65 % [E]. Recuire les 30,5 s du hook prendrait donc de 4 à 16 minutes [K]. Or `studio.composition.export` cuit de façon synchrone et expire à 25 s, car la méthode manque dans `LONG_METHODS` (`ipc.ts:25-39`). Ce délai couvre au mieux 3 s de texte seul, moins d'une seconde avec photo [K]. Au-delà, l'utilisateur lira « Délai dépassé » pendant que la cuisson continue, sans progression ni annulation. À l'inverse, l'export agent (`agent_live_studio.rs::dispatch_render`), le sous-rendu de zone et la commande `preview` ne cuisent rien : ils sortent l'ancien MP4 sans alerte. [C]

**Cause racine : la recette vit hors de la `Composition`.** La table `motion_craft_clip_recipes` n'a ni révision, ni historique [C] :
- l'annulation du montage, les points de restauration et les sauvegardes ne la contiennent pas ;
- couper un clip ne copie pas la recette, et la cuisson remet `source_in_us = 0` (`motion_craft.rs:2074`) : les deux moitiés rejouent le début ;
- dupliquer une chronologie ne la copie pas non plus : la copie lit le fichier compagnon, que chaque retouche de l'original réécrit ;
- si un agent la modifie, l'UI garde son cache (`loadClip` n'est jamais appelé avec `force`) et le geste humain suivant écrase l'agent sans alerte.

Le pilote le montre déjà : la recette validée de P03 n'existe plus. Ses trois fichiers restants portent chacun une faute laissée par des essais (« Makets dep… », « pliés », « PIÈGES »). [B]

**La « Voie 1 » est destructive.** `motion_craft_unpack.rs` ne lit jamais `sceneOverrides` et supprime le clip source par défaut (l. 683). [C]

**Parité.** Trois rendus coexistent : l'aperçu WebView2, `fast_preview.rs` (vidéos, images et son seulement) et l'export final. Le skill impose `fast-preview` comme contrôle : on y valide une image sans textes, légendes ni images clés. [C]

**Moteurs : mon tri.**

| Moteur | Rôle réel | Décision |
| :--- | :--- | :--- |
| LiveScene / Motion Craft | Scènes animées | **Conserver**, moteur par défaut |
| `code_motion.rs` (16 Ko) | HTML/CSS et GSAP 3.14.2 sur un `GraphicClip` : la promesse de `custom_html` | **Fusionner** dans `custom_html`, plus aucun nouvel usage |
| `template_macro.rs` (112 Ko) | 15 manifestes, quiz, clips natifs | **Conserver, geler** : tout nouveau motif devient une recette LiveScene |
| `frame_studio/` | Images fixes, parallaxe, fonds nettoyés | **Conserver**, hors animation |
| `stage_director.rs` | Caméra et profondeur 2.5D | **Conserver** |
| `creative_system.rs` (54 Ko) | Catalogue de traitements Texte & audio | **Conserver**, ce n'est pas un concurrent |
| `workspace/composition_editor*` | Ancien éditeur natif | **Déprécier**, premier grand nettoyage (§2) |

**La confusion des agents est déjà réelle.** La matrice de routage des moteurs (`memory/agents/12-echelle-creative-agents.md`, à la racine du dépôt, 28/11) ne cite ni Motion Craft ni LiveScene. Sur 55 dossiers de skills, un seul les cite. EP01 a utilisé quatre chaînes de fabrication en deux jours pour les mêmes 30 secondes. [C][R]

---

## 2. Pilier 2 — État réel des timelines & synchronisation

*Tout ce paragraphe vient de la lecture du code [C] : je n'ai pas lancé l'application.*

**L'unification est réelle.** Montage, Audio, Texte et Visuels partagent `TimelineCanvasSurface.svelte`, un moteur de dessin, un test de clic et une barre d'outils. `StudioTimelineStrip.svelte` n'est pas un reliquat : il porte les gestes de montage dans 5 vues.

**Ce qui reste à part :**
- la règle du montage (`TimelineRuler`) diffère de celle des trois autres (`UnifiedTimelineRuler`) ;
- quatre timelines DOM subsistent : `LiveSceneTimelinePanel` et trois panneaux Motion. C'est acceptable, leurs besoins diffèrent. Il manque surtout l'aimant sur les mots dans l'atelier Scène, alors qu'EP01 a tout calé sur `*_word_timings.json` ;
- `timelineViewportVirtualizer.ts`, pièce clé selon le brief, n'est importé nulle part. La virtualisation réelle est dans `renderTimelineCanvas` ;
- **le vrai reliquat est l'ancien éditeur natif**, `workspace/composition_editor*` : 11 fichiers, 692 857 octets, 169 tests. Une bonne partie n'est compilée que pour les tests, et aucune des 8 opérations d'édition que j'ai cherchées n'est appelée ailleurs.

**Sous-timeline et durée globale : le risque est inverse.** La sous-timeline ne modifie jamais la durée du bloc. C'est rogner ou couper le bloc qui fait recuire la scène avec une autre durée.

**Angles morts, du plus gênant au moins gênant :**
1. **L'écran change de chronologie tout seul.** `studio.svelte.ts::replaceComposition` active toujours la composition reçue, sans comparer les révisions. Un agent qui écrit dans une autre chronologie du projet y emporte l'utilisateur, qui perd sa sélection de scène.
2. **Le verrou de glisser peut rester bloqué.** `TimelineCanvasSurface.handlePointerCancel` (l. 167) ne prévient pas son parent. Dans Audio, Texte et Visuels, `timelineDragActive` reste alors vrai : les mises à jour de l'agent attendent le prochain geste complet, et `#resync` (`studioLiveSync.svelte.ts`) abandonne sans se reprogrammer.
3. **Les baux sont partiels.** 10 des 14 fichiers CLI qui enregistrent une composition n'en prennent aucun (`audio_captions`, `audio_ops`, `motion_studio`, `quiz`, `recap`, `stage_director`, `subject_reframe`, `supervision`, `template`, `visual_fx`). `motion_craft.rs` non plus. Le contrôle de révision protège les données, mais l'utilisateur ne voit aucun bouclier.
4. **Coût en lecture.** `textAudioTimelineAdapter.ts` dépend de la tête de lecture : les pistes texte sont reconstruites à chaque tick. La fluidité au-delà de 15 min reste à mesurer.

---

## 3. Pilier 3 — Retour terrain EP01 BenchLab & limites Skills/Plans

**Où en est vraiment l'épisode [B] :** 30,5 s montées sur 558,9 s (5,5 %), 9 étapes closes sur 19. Le plan attend `broll_and_archive_sourcing`, alors que cinq itérations ont porté sur les 30 premières secondes. Le dossier HOOK30 contient 5 rapports et 2 specs, pas 7 rapports.

**Ce qui a marché [R] :** 7 clips Motion Craft calés au mot, de vraies captures officielles, des sauvegardes avant modification, et des rapports honnêtes sur leurs propres défauts.

**Ce qui a coincé [R] :**

| Itération | Score rétention | Problème |
| :--- | :---: | :--- |
| 1. Textes animés natifs | 90 | Aucun visuel ; planche contact refaite à la main, l'outil n'affichant aucun texte |
| 2. 12 images PNG | 96 | Diaporama |
| 3. 6 MP4 par scripts jetables | 96 | Non modifiables, surligneur décalé |
| 4. v2 Motion Craft | 96 | 10 passages perdus en supprimant des légendes ; chemin d'image relatif = panneau vide sans erreur |
| 5. v3 « human » | 96 | Notes manuscrites sur des prix voisins, P04 presque vide pendant 1,7 s, validation à l'œil jamais consignée |

**Le score de rétention ne départage rien ici.** `retention_audit.rs` (l. 334-342 et 627) fait la moyenne de quatre notes, dont l'audio plafonné à 95 et les légendes à 92. **Le maximum possible est donc 96** [K], et la formule redonne exactement les 90, 73 et 96 des rapports. Un diaporama a obtenu ce maximum (une pénalité a été ajoutée depuis, `5354b89a`). La v2 est passée de 73 à 96 en ajoutant 28 images clés d'échelle presque invisibles (1,00 → 1,025), retirées en v3. C'est pourtant un contrôle du planner (`min_retention_score`).

**Le contrôle visuel est aveugle [C].** `preview_capture.rs::overlay_video_placeholder` (l. 548) dessine « VIDEO: nom » à la place de chaque vidéo. `verifier/composition.rs::audit_composition_visual_frames` (l. 328) vérifie la présence des fichiers et la couverture, jamais les pixels. En v3, l'audit DOM est « réussi » malgré les notes qui recouvrent des prix [R].

**Limites des skills et des plans :**
- **Budget de 6 000 octets : défaut réel, sans effet notable aujourd'hui.** `fit_budget` coupe sans rien signaler [C]. Mais sur les 117 règles en base, une seule dépasse les 160 caractères conservés, et aucun skill n'a plus de 12 règles [B]. Un champ `truncated` suffit.
- **Export `SKILL.md` : à sens unique.** Toute retouche manuelle est écrasée par le catalogue Rust (39 skills, pas 38). Dix skills existent en double, avec et sans préfixe `tc-`. [C][B]
- **Registre : solide**, au moins 195 commandes CLI et 305 entrées garanties par test [C]. Le problème est le contenu : `tc-visual-production-director` impose le contrat qui neutralise GSAP (§1).

---

## 4. Arbitrage Marché 2026 (Tableau A / B / C / D)

| Piste | Verdict | Pourquoi, d'après le code |
| :--- | :--- | :--- |
| **A.** Façade MCP | **Plus tard** | Aucun code MCP aujourd'hui. Le registre et les 114 schémas servent déjà les agents locaux. Une façade exposerait à des tiers des commandes sans bail et un export qui ne cuit pas. À rouvrir quand un client externe précis existe. |
| **B.** Bidirectionnel code <-> canevas | **À rejeter** | `sceneOverrides` est le seul format où une retouche humaine survit à un script régénéré. Réécrire du GSAP depuis la souris serait fragile. Le vrai défaut est l'endroit où la recette est stockée, pas son format. |
| **C.** Recettes paramétrées + vérification visuelle | **À faire maintenant**, vérification d'abord | Sans vraies images contrôlées, une bibliothèque multiplierait des défauts invisibles. Ensuite, partir des 7 scènes d'EP01, avec des chemins relatifs : les recettes contiennent aujourd'hui des `\\?\C:\Users\…` non portables. |
| **D.** Rationaliser les moteurs + modularité | **En partie maintenant** | Maintenant : matrice de routage à jour, gel de CodeMotion, retrait du code mort. Plus tard : `composition.rs` (153 Ko), `timeline_edit.rs` (137 Ko). `motionCraftLive.svelte.ts` (42 767 o) ne se découpe que si on le modifie. |

---

## 5. État sanitaire (142 fichiers dirty, plafonds, prêt pour LS3.1 ?)

**Le chiffre de 142 est une photo, pas un état.** Plusieurs sessions partagent le même arbre, qui a bougé trois fois pendant cette consultation [B] :

| Heure | Entrées `git status` | Contenu |
| :--- | :---: | :--- |
| 08:45 | 212 | Production EP01, 16 fichiers de code (réordonnancement des chronologies), `dist/` reconstruit par-dessus un index déjà préparé |
| ≈ 09:10 | 39 | `adc04b19` a commité ce code et son `dist/` : plus aucun code en attente |
| 09:20 | 196 | Une autre session reprend le réordonnancement : 8 sources modifiées, 149 entrées de `dist/` |

Le fond stable, ce sont **38 fichiers indexés, sans aucun code** : 13 recettes et métadonnées de captures, 10 fichiers `project/00000020/`, 8 rapports et specs EP01, 3 sauvegardes `medias/00000020/qa/composition_*.json`, 3 `SKILL.md` et le rapport de porte. Une seule sauvegarde (`composition_backup_rev120_before_v3.json`) pèse 12 715 des 15 737 lignes ajoutées : elle n'a pas sa place dans Git.

**Plafonds :** `StudioFrameReviewView.svelte` 44 816 o et `motionCraftLive.svelte.ts` 42 767 o, sous le seuil d'avertissement. `motion-craft-stage.html` fait 48 121 o, hors du périmètre contrôlé.

**LS3.1 : le binaire suffit, le pilote non.**
- **Binaire [B] :** `target/debug` (09:00) contient LS3.1, et `ffmpeg`, `node` et Edge sont présents. Les 8 sources plus récentes ne touchent que l'ordre des chronologies et la barre d'aperçu. Mieux vaut quand même reconstruire sur un commit figé, application fermée, car elle verrouille l'exe. Ne pas utiliser `target/release` : il date du 21/12, avant Motion Craft.
- **Pilote [B] :** « Montage principal » est à la révision 179, 50 révisions après la v3 (129).
  - P01 et P02 ont été éclatés en 15 fragments actifs, étalés de 0 à 27,9 s.
  - P03 a six images clés qui le sortent du cadre pendant 2,1 s, et sa première ligne est masquée. J'ai rendu sa recette actuelle : « 16 $ chez Make… » a disparu, il reste « Match déjà pliés ? » [E].
  - Neuf éléments d'essai sont actifs (« TITRE PRINCIPAL », « test », rectangles…).
- **« Chronologie 02 » ne peut pas servir de secours :** c'est une copie de la v2, sans aucune recette, donc sans scène vivante. [B]
- **Restauration possible :** le point `cp_53faec33a390499aa` (révision 128, 7 clips, tous les fichiers présents) existe. Mais il ne restaure pas les recettes, et seuls 20 points sont gardés par projet.
- **Protocole absent :** `docs/motion-craft-evolution/MASTER-PLAN.md` s'arrête à LS3, et je n'ai trouvé aucun plan de test LS3.1.

---

## 6. Top 3 Recommandations ordonnées & 2 Anti-priorités

**1. Remettre le pilote et la référence d'aplomb — taille S, presque sans code.**
- Laisser finir la session en cours, puis figer l'arbre : une seule session écrit à la fois.
- Avec l'accord de l'utilisateur, dupliquer « Montage principal », puis restaurer `cp_53faec33a390499aa`.
- Ressaisir P03 (« 16 $ chez Make… / Match déjà plié ? ») et relire P01 et P07, dont les recettes ont aussi été réécrites après la v3.
- Commiter la production EP01 et les skills séparément, sortir la grosse sauvegarde de Git, puis reconstruire et relancer la porte sur ce commit.
- **Bénéfice :** l'utilisateur retrouve son hook validé, et le test part d'un état connu.

**2. LiveScene : ce que je vois = ce que j'exporte — taille M à L, une dizaine de fichiers, en trois lots.**
- **Moteur (taille S, à livrer en premier) :** ne plus écraser GSAP, partir d'une opacité de base mémorisée, signaler les erreurs de script. Rejouer les 7 essais du §1 dans un vrai navigateur, en test automatique.
- **Stockage :** déplacer la recette dans la `Composition` (carte `clip_id → recette`). Annulation, restauration, duplication de chronologie et conflits agent/humain passent alors par la révision existante. La coupe n'a plus qu'à copier l'entrée, et la cuisson à respecter `source_in_us`. Le poids est négligeable : 7 recettes font 7,5 Ko, pour un montage de 393 Ko [B].
- **Cuisson :** la placer dans `render_controller.rs::start_on_workspace`, commun à l'UI et aux agents, en tâche de fond avec progression et annulation. Après une retouche humaine, l'audit DOM avertit au lieu de bloquer.
- **Bénéfice :** plus de titre qui disparaît, de retouche perdue, ni de « Délai dépassé ».

**3. Vraie planche contact, puis test LS3.1 et suite de l'épisode — taille S/M.**
- Décoder de vraies images du rendu final et les montrer à l'agent comme à l'humain. Retirer le score de rétention des contrôles bloquants tant qu'il sature.
- Écrire le protocole LS3.1 : un `custom_html`, une coupe, une annulation, un export UI et un export agent.
- Mettre à jour la matrice de routage des moteurs, puis monter les 8 min 48 s restantes.
- **Bénéfice :** l'utilisateur juge de vraies images, et EP01 avance enfin au-delà de 30 secondes.

**À NE PAS faire maintenant :**
1. **Ni façade MCP, ni bidirectionnel code <-> canevas.** Les deux ajoutent une surface à un socle dont l'export n'est pas encore fidèle.
2. **Ni grand découpage de `composition.rs` ou `timeline_edit.rs`, ni nouveau moteur ou composant avant la fin d'EP01.** Aucun ne débloque l'épisode.

**Limites de cet avis :** aucun test Cargo relancé, application non ouverte. Les constats [C] restent à confirmer à l'usage, surtout ceux du §2. Les temps de cuisson dépendent de la charge de la machine.
