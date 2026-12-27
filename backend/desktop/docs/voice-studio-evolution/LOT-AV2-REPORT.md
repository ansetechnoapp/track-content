# Rapport LOT-AV2 — Studio → Audio

**Date :** 2026-12-19  
**Statut :** **IMPLÉMENTÉ — validations de code PASS.** La revue visuelle runtime n’a pas été réalisée, conformément à l’autorisation explicite Code-Only de l’utilisateur.

## Livrables

- Génération vocale : style Gemini vide par défaut, étapes compactes, profil `Mastering Studio`, `oralAudit` en direct (la requête réactive capture synchroniquement les paramètres, dont le style), pied `Générer` fixe et type de requête `VoiceBatchGenerationParams` incluant `masteringProfile`.
- Sources : durée des clips en `mm:ss`, rendus vides repliés avec dépliage manuel possible et bouton `+ Importer` routé vers le sélecteur natif existant.
- Inspecteur : ouverture de Mixage à chaque nouveau clip sélectionné; `Régénérer…` ouvre Voix et préremplit le texte d’une prise candidate en mode Segment.
- Console : quatre bus alignés, en-têtes en dB, repères dB adaptés à l’échelle du fader, zone Duck de hauteur fixe, mesures pleine largeur et repères de phase.
- Repères, navigation et lecteur : CTA vers l’atelier Texte à l’état vide, seuils responsive Skills 330/560 px, libellé compact `Voix & Sources` et ellipse du titre de lecteur.
- Timeline : WAV PCM extrait sans décodage Web Audio pour les formats compatibles, 320 bins, clips image/vidéo dans `V1 · Frames`, durée `mm:ss`, couleurs de waveform par piste et contraste des commandes au repos/survol/actif.
- Palette : les styles d’interface modifiés s’appuient sur les tokens; `--preview-vignette` documente l’effet de vignette du lecteur, indépendant du thème.
- Aucun fichier protégé ni composant explicitement exclu (`GovernanceDecisionInbox.svelte`, `FrameDesignCanvasStage.svelte`, `CreatorsRadarManageDrawer.svelte`) n’a été modifié. Aucun `<form>` natif, constructeur brut `std::process::Command::new` ni `#[allow(dead_code)]` n’a été ajouté.

## Correctifs CSS complémentaires — 19 décembre 2026

- `AudioMixerConsole.svelte` : les sélecteurs des quatre tranches ciblent désormais `.strip.strip-voice`, `.strip.strip-music`, `.strip.strip-effects` et `.strip.strip-master`, en accord avec la classe dynamique.
- `AudioVoiceGeneratorTab.svelte` : `.vg-engines` et `.vg-steps` ne sont plus inclus dans le groupe flex; les doublons sont retirés, en conservant les étapes en grille trois colonnes et les moteurs en flex vertical.
- Seuls ces deux composants ont été édités; le build demandé a resynchronisé les bundles générés de `dist/`.

## Tailles exactes (octets)

| Fichier UI v2 | Octets |
|---|---:|
| `AudioTimeline.svelte` | 41 988 |
| `audioWaveformFast.ts` | 2 638 |
| `AudioLeftPanel.svelte` | 2 897 |
| `AudioVoiceGeneratorTab.svelte` | 20 622 |
| `voiceStudioTypes.ts` | 4 946 |
| `voiceStudio.svelte.ts` | 14 327 |
| `AudioMixerConsole.svelte` | 16 452 |
| `AudioInspector.svelte` | 14 861 |
| `AudioSourcesTab.svelte` | 12 949 |
| `AudioPausesSection.svelte` | 5 068 |
| `AudioCuesTab.svelte` | 3 380 |
| `StudioAudioView.svelte` | 9 913 |
| `TabSkills.svelte` | 21 310 |
| `PreviewHeaderBar.svelte` | 13 221 |
| `studio-preview.css` | 10 756 |
| `tokens.css` | 5 402 |

Tous les `.svelte` / `.ts` modifiés sont strictement sous 45 000 octets; `AudioTimeline.svelte` est sous 44 000 et `audioWaveformFast.ts` sous 6 000. Le Maintenance Gate confirme zéro fichier Rust au-dessus de 200 Ko et zéro fichier UI v2 au-dessus de 45 Ko.

## Validations finales

| Porte | Résultat |
|---|---|
| `pnpm --dir native\track-content-desktop\resources\ui-v2 check` | Relancé après les correctifs : exit 0, **0 erreur**; les 3 avertissements globaux sont exclusivement dans les trois composants explicitement exclus; **0 avertissement dans les fichiers AV2 touchés** |
| `pnpm --dir native\track-content-desktop\resources\ui-v2 build` | Relancé après les correctifs : PASS, exit 0; 107 assets générés. Les avertissements Svelte restent dans les composants exclus; avertissement Rollup préexistant sur le découpage de `comparison.svelte.ts` |
| `cargo clippy --bins --tests -- -D warnings` | PASS |
| Tests ciblés | PASS : `voice_studio` 40 (dont 13 nouveaux tests hors-ligne), `audio_skills` 2, `niche_forge` 22, `parity_contract_tests` 3, `agent_registry` 29, `no_unprotected_commands` 7/7; test de budget planner 1/1 |
| `Invoke-MaintenanceGate.ps1 -SkipTests` | PASS, FAIL: 0, WARN: 0; tests exécutés séparément ci-dessus; rapport de gate actualisé |
| `cargo build --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop` | Relancé après les correctifs : PASS, profil debug |
| Smoke CLI | PASS : skill `human_voice_direction`; plan vocal avec `oralAudit.score` et `warnings`; schéma de génération avec `masteringProfile` |
| Fichiers protégés / exclus | PASS : inchangés |

## Limites de preuve

Les sources, `pnpm check`, le build et les portes Rust/CLI ont été contrôlés. Aucune capture de fenêtre native/WebView2, comparaison pixel à pixel, interaction clavier live ni parcours d’usage n’est revendiqué; cette étape a été explicitement dispensée pour l’implémentation Code-Only. Le rendu visuel final reste donc à observer dans l’application.
