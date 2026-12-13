# Rapport d'exécution — Bootstrap Niche #1 : Business & Tech — Enquêtes & Stratégies

Date d'exécution : 2026-12-13
Spécification : [NICHE-01-BUSINESS-TECH-SPEC.md](NICHE-01-BUSINESS-TECH-SPEC.md)
Mode : CLI uniquement (`native/track-content-desktop/target/debug/track-content-desktop.exe`, binaire du 2026-12-12, plus récent que la version release).
Code source : **aucune modification** (aucun `.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json` ou script touché).

> Note d'état : la niche était déjà initialisée par une exécution antérieure (même contenu cible). Les commandes de la spécification ont été rejouées. L'import a donc retourné `existing` pour les 6 chaînes, et `style save` a incrémenté la version du profil (2) avec un contenu conforme.

## 1. Chaîne active

| Champ | Valeur |
|---|---|
| `channelId` | `ch_0f59776a24104fa592f449b650392ae9` |
| `name` | Business & Tech — Enquêtes & Stratégies |
| `accountId` | `acc_default` (compte « Créateur Principal », non verrouillé) |
| `nicheTopic` | Business & Tech |
| `sync-dna` | OK — `profileVersion: 2`, 7 skills synchronisés dans l'ADN |

`sync-dna` a écrit dans l'ADN de la chaîne : `editorialPromise` (identité éditoriale), `defaultWorldId: noir_investigation`, `targetCutIntervalSec: 3.5`, `targetLufs: -14.0`, les 5 `avoidRules` et les 7 `preferredSkills`.

## 2. Import des 6 chaînes de référence

Commande : `niche-forge channels import-batch <tmp>/channels-batch.json` (`syncAfter: true`).
Résultat : `totalSubmitted: 6`, `addedCount: 0`, `existingCount: 6`, `failedCount: 0`, `synced: true`, `syncWarnings: []`.

| `input` | `status` | `creatorId` | `title` | Vidéos suivies | Remarque |
|---|---|---|---|---|---|
| `https://www.youtube.com/@MagnatesMedia` | existing | `cr_ccbf13a8100d4ce0840a799c0021d048` | MagnatesMedia | 8 dans le pack (studied), ~15 suivies | — |
| `https://www.youtube.com/@ColdFusion` | existing | `cr_b68f5c2820dd4e82815e04fc4e6fd255` | ColdFusion | 8 dans le pack | — |
| `https://www.youtube.com/channel/UCkCGANrihzExmu9QiqZpPlQ` | existing | `cr_4d9409825a0c43e69640bea9fab0a168` | `UCkCGANrihzExmu9QiqZpPlQ` | 8 dans le pack | Titre et handle non résolus (How Money Works) : YouTube n'a pas renvoyé le nom ; la chaîne et ses vidéos sont bien synchronisées |
| `https://www.youtube.com/@PolyMatter` | existing | `cr_5598902c0de04da8ad1b082c6aac8882` | PolyMatter | 8 dans le pack | — |
| `https://www.youtube.com/@Economie-Expliquee` | existing | `cr_433bc11b7f5448e5aa5ca041528c6ae0` | L'Économie Expliquée | 8 dans le pack | — |
| `https://www.youtube.com/@WendoverProductions` | existing | `cr_d2253c1d7da3423a9258c2d5522c49cd` | Wendover Productions | 8 dans le pack | — |

Critère de passage : **6/6 créateurs présents**, `readyForMultiCreatorSynthesis: true`. Total : 90 vidéos suivies dans la niche, 18 outliers détectés.

### Étude croisée (`study-pack --max-videos-per-creator 8`)

| Créateur | `creatorCount` | Vidéos étalon | Forces distinctes retenues |
|---|---|---|---|
| MagnatesMedia | 8 | `vid_b62e24d839304a148c68d9816ce780a5`, `vid_92848d4dd4a44e488643467ebe145ed5`, `vid_f9b7077b1bbf41929b8b70cb74905d7c` | Hook cinématique, archives et coupures de presse en 2.5D |
| ColdFusion | 8 | `vid_c908e08ce53641e89b4e2018cfdc4d21`, `vid_2261a867057c465f82b8ae2ffedf831b`, `vid_d509dbac76ff443ca6d7e82bae89ec5f` | Ton enquêteur calme, crédibilité journalistique, mixage posé |
| How Money Works | 8 | `vid_d24b1b6d3f2d4f0c93c7278438c185e0`, `vid_4aeb64b885e74dc593fea9afef857853`, `vid_e5b0b97684de447ea0f9b1e50b6a54b9` | Sources économiques primaires, angles fort RPM |
| PolyMatter | 8 | `vid_37770aedb70e49b8acd45f1186deae0c`, `vid_224e6643686b4e8d8479ecd172e56886`, `vid_9758571cf35447a7bb8d6aa0294cdbd1` | Cartes animées, schémas vectoriels épurés, format 10–14 min |
| L'Économie Expliquée | 8 | `vid_07755f2c866442308bc6763949cd0cae`, `vid_62efe2d9f23f45e3a6329115b160e504`, `vid_8da2726cd1054c298e8bb9009e72293b` | Vulgarisation francophone fluide, sans jargon inutile |
| Wendover Productions | 8 | `vid_742621909e014b059029e36dc170e1db`, `vid_87728d23b08a44bba7f255ccfcd24891`, `vid_42a217797b024b6685cd3f1091589e71` | Architecture en actes, relances de rétention |

`creatorsWithVideosCount: 6`, `studiedPatternCount: 0` (aucun pattern enregistré côté radar pour ces vidéos).

## 3. Style personnalisé (`niche_style_profiles`)

Commande : `niche-forge style save <tmp>/style.json` → `status: ready`, sortie `exit 0`.

| Champ | Valeur |
|---|---|
| `profileId` | `sty_8050f483c206419596c57758823863db` |
| `version` | `2` (incrément après rejeu ; contenu identique à la cible) |
| `status` | `ready` |
| `title` | Documentaire Business & Tech — Enquêtes & Stratégies |
| `defaultWorldId` | `noir_investigation` (vérifié via `editing-studio stage world-list`, catégorie Cinéma) |
| `sourceCreators` | 6 créateurs réels (IDs du `study-pack`), 3 `studiedVideoIds` chacun, 2 forces propres par créateur, aucune liste dupliquée |
| `avoidRules` | 5 règles monétisation / anti-clone |

### Les 6 repères chiffrés

| Axe | Valeur |
|---|---|
| Hook `targetDurationSec` | 18 s |
| `targetCutIntervalSec` | 3.5 s |
| `maxStaticSpanSec` | 4.0 s |
| `maxSilenceMs` | 400 ms (`chapterBeatIntervalSec` : 90 s) |
| `targetLufs` / `musicDuckingDb` | -14.0 LUFS / -16.0 dB, `sfxDensity: medium` |
| `thumbnailFormula.maxWords` / `rehookCadenceSec` | 4 mots / 75 s |

Grammaire visuelle : archives/B-roll sourcés 40 %, motion 35 %, Plateau 2.5D 25 %. Arc : 4 actes (Hook & Enjeu Chiffré, Origines & Mécanisme Caché, Point de Bascule & Preuves, Impact Économique & Leçon).

## 4. Niche Skill Pack (7 skills actifs)

Commandes : `niche-forge skills upsert <tmp>/skill-1..7.json` → 7/7 `exit 0`, tous `enabled: true`.

| `slug` | `phase` | `priority` | Règles | `autoChecks` |
|---|---|---|---|---|
| `docu-stage-25d-pacing` | assembly | 95 | 5 | `max_static_span_sec` (lte, 4.0), `zero_clip_overlap` (exists, true), `has_world_applied` (exists, true), `min_clip_count` (gte, 12) |
| `docu-angle-sources` | ideation | 90 | 5 | `non_empty_artifact` (exists, true) |
| `docu-hook-narrative-arc` | script | 90 | 5 | `non_empty_artifact` (exists, true), `min_word_count` (gte, 1400) |
| `docu-archives-shotlist` | visuals | 85 | 5 | `non_empty_artifact` (exists, true) |
| `docu-voice-lufs-mix` | audio | 85 | 5 | `target_lufs_range` (range, [-14.5, -13.5]) |
| `docu-monetization-audit` | benchmark_audit | 80 | 5 | `max_static_span_sec` (lte, 4.0), `zero_clip_overlap` (exists, true) |
| `docu-thumbnail-packaging` | delivery | 80 | 5 | `non_empty_artifact` (exists, true) |

Tous les `kind` et `operator` utilisés existent dans le schéma `niche-forge-skill-request.v1` et dans le validateur Rust (`validate_checks`). Tous les `allowedCommands` citent des commandes CLI réelles (`editing-studio stage world-apply`, `editing-studio timeline edit`, `editing-studio script-visuals check`, `editing-studio frame-review thumbnail-export`, `editing-studio text-audio check`, `niche-forge study-pack`, `editing-studio stage world-list`). Poids JSON par skill : 1,1 à 1,7 Ko (limite Mission Pack 6 Ko respectée).

## 5. Gabarit compilé (`niche_plan_templates`)

Commande : `niche-forge template compile` (mode `auto`).

| Champ | Valeur |
|---|---|
| `templateId` | `tpl_f1de1255acd241c881b59bb4928fcad1` |
| `version` | `2` |
| `compiledFromProfileVersion` | `2` |
| Étapes | **18** (attendu 18) |
| `requiresHumanGate: true` | **4** — `idea_angle_selection` (choice), `human_segment_review` (review_segment), `thumbnail_variants_creation` (choice), `final_export_and_archive` (unlock_gate) |
| Phases couvertes | ideation, script, audio, visuals, assembly, benchmark_audit, delivery |

Chaque étape porte le `skillSlug` du pack : 2 étapes ideation, 3 script, 3 audio, 3 visuals, 3 assembly, 2 benchmark_audit, 2 delivery (total 18).

## 6. Contrôle final et propreté

- `niche-forge pack export` : OK, 39 761 octets (canal + style v2 + 7 skills + gabarit 18 étapes).
- `niche-forge summary` (final) : `creatorCount: 6`, `skillCount: 7`, `enabledSkillCount: 7`, `styleStatus: ready`, `styleVersion: 2`, `hasCompiledTemplate: true`, `templateStepCount: 18`, `readyForMultiCreatorSynthesis: true`.
- Dossier temporaire `%TEMP%\tc-niche01-bootstrap\` : supprimé en fin de mission.
- `git status --short` (exécuté après suppression du dossier temporaire) :

```text
?? native/track-content-desktop/docs/niche-bootstrap/
?? native/track-content-desktop/docs/unified-plan-skills-architecture/
```

  Seuls des documents Markdown non suivis apparaissent. Le dossier `docs/niche-bootstrap/` ne contient que la spécification et ce rapport ; `docs/unified-plan-skills-architecture/` existait avant la mission. **Aucun fichier source** (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`) n'est modifié ou ajouté.
- Coût de la mission : 0 recompilation (binaire debug existant réutilisé), 12 commandes CLI `niche-forge` + 3 commandes de lecture (`workspace status`, `workspace channel list`, `editing-studio stage world-list`).

## 7. Points à surveiller

1. **How Money Works** : le créateur est suivi et synchronisé (`cr_4d9409825a0c43e69640bea9fab0a168`, `UCkCGANrihzExmu9QiqZpPlQ`) mais son titre et son handle sont restés vides ; le style utilise donc le libellé éditorial « How Money Works ». Une resynchronisation YouTube peut corriger les métadonnées.
2. **Conformité monétisation YouTube** : les garde-fous sont posés dans le style (`avoidRules`), dans les skills (audit rythme, sources, transformation) et dans le gabarit (gate `human_segment_review`). Le respect réel reste dépendant de l'exécution de chaque projet.
