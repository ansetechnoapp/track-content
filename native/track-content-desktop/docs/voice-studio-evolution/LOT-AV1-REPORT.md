# Rapport LOT-AV1 — Moteur vocal, mastering, skills et planner

**Date :** 2026-12-19  
**Statut :** AV1 implémenté et contrôlé; les portes de code combinées AV1+AV2 sont exécutées. La revue visuelle runtime AV2 reste non effectuée, conformément à la dispense Code-Only explicite.

## Livrables AV1

- Ajout de l’oraliseur et de l’audit d’oralité : nettoyage Markdown, pauses par moteur, filtrage des balises Gemini/SSML, suppression prudente de l’IPA sans altérer les fractions ni les unités avec barre oblique.
- Alignement du payload Voice Design/Remix Gemini, lecture défensive snake_case/camelCase, métadonnées Duo par locuteur et signalement des restrictions de facturation/Tier 1.
- Ajout des profils `documentary_warm`, `podcast_close`, `clean_broadcast` et `raw`, intégration de leur empreinte, fondus de raccord, room tone, conservation des silences et fallback FFmpeg pour les anciennes versions.
- Segmentation Edge TTS aux frontières de paragraphes; ajout du skill `human_voice_direction`, mise à jour des guides et schémas, consigne Hook/audit/profil au planner avec test de budget du paquet.
- Aucun fichier protégé de la demande n’a été modifié. Aucun `Command::new` brut ni `#[allow(dead_code)]` n’a été ajouté aux fichiers Rust modifiés.

## Vérifications exécutées

| Vérification | Résultat |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --bins --tests -- -D warnings` | PASS, 0 avertissement Clippy |
| `voice_studio` | PASS, 40 tests |
| `audio_skills` | PASS, 2 tests |
| `niche_forge` | PASS, 22 tests |
| Test planner `compiled_voice_step_stays_under_6000_byte_mission_packet_budget` | PASS, paquet ≤ 6 000 octets |
| `parity_contract_tests` | PASS, 3 tests |
| `agent_registry` | PASS, 29 tests |
| `no_unprotected_commands` | PASS, 7/7 |
| `Invoke-MaintenanceGate.ps1 -SkipTests` | PASS, FAIL: 0, WARN: 0; la suite complète était explicitement ignorée |
| `cargo build --bin track-content-desktop` | PASS |
| 3 smoke tests CLI demandés | PASS : skill audio, plan avec `oralAudit.score`/`warnings`, schéma avec `masteringProfile` |

La suite `voice_studio` compte 13 nouveaux tests hors-ligne couvrant l’oraliseur, l’audit, Gemini, Duo, les profils, les empreintes, le catalogue et les frontières de paragraphes. Aucun test n’effectue d’appel réseau.

## Budgets et réserve de clôture

- `oralizer.rs` : 13 478 octets (< 16 Ko); `pipeline.rs` : 50 490 octets (< 55 Ko).
- Zéro fichier Rust ≥ 200 Kio; zéro fichier UI v2 ≥ 45 000 octets selon le gate.
- `pnpm check` : 0 erreur, **3 avertissements Svelte** dans des fichiers hors périmètre (`GovernanceDecisionInbox.svelte`, `FrameDesignCanvasStage.svelte`, `CreatorsRadarManageDrawer.svelte`). `pnpm build` a terminé avec code 0.
- Les portes de code finales après AV2 sont documentées dans [LOT-AV2-REPORT.md](./LOT-AV2-REPORT.md). La capture et la revue visuelle native/WebView2 n’ont pas été réalisées; l’utilisateur avait explicitement dispensé cette étape pour ce lot.
