# Voix par défaut Vivienne et génération audio sans permission préalable

## Demande et décision

L’utilisateur a demandé que la voix Edge TTS féminine française Vivienne (`fr-FR-VivienneMultilingualNeural`) devienne la voix utilisée quand rien ne la précise, et que ce défaut rende inutile toute demande d’autorisation avant la génération d’un audio. La règle est écrite dans son fichier propriétaire unique : `memory/agents/03-video-capcut-medias.md` (§ « Voix de synthèse »). Les autres documents ne reçoivent que des pointeurs (`project/AGENTS.md`, `tools/video-production/README.md`).

## Ce qui a été vérifié avant de décider

- Le défaut technique était `male` (Rémy) à quatre endroits indépendants : `tools/tts-voice-catalog.mjs`, `tools/speech-removal-server.mjs` (logique dupliquée), `app/components/voice-polish-panel.tsx`, et trois sites Rust (`voice_ui.rs` × 3, `app_state.rs` × 2).
- Une règle « aucune permission » aurait été fausse si elle avait été écrite sans vérifier l’exécution : `tools/agent-script-runner.mjs` imposait une approbation humaine à `audio.voice-audition` (risque `write`), donc un agent en CLI aurait été bloqué malgré la consigne. L’exemption a été ajoutée et bornée au contrat exact du script (`hasVoiceAuditionGate`).
- Les portes de décision utilisateur ne sont pas des permissions de génération : confirmation du texte, publication `pending`, choix dans « À écouter et valider » (`approved` + `continue_allowed`), autorisation explicite Kokoro. Elles sont conservées et réécrites dans la règle pour que le texte et le code concordent.

## Résolution appliquée

- Défaut unique `TTS_DEFAULT_VOICE_KEY = "female"` dans `tools/tts-voice-catalog.mjs`; le serveur de parole, le panneau web (import direct, plus de valeur littérale) et le Desktop natif (`VOICE_TTS_DEFAULT_VOICE` dans `app.rs`) le reprennent.
- `tools/generate-voice-auditions.mjs` : `--voices` devient optionnel et retombe sur la voix par défaut; la liste des voix dérive de `TTS_VOICE_KEYS` au lieu d’être redéclarée. Entrée de registre `audio.voice-audition` passée en `required: false`.
- Contrats stricts volontairement non assouplis : les schémas Desktop `voice-tts-request.v1` / `voice-tts-batch-request.v2` et `native-tts-runner.normalizeTtsRequest` exigent toujours `voice`, parce qu’une demande Desktop est produite par une interface qui a un sélecteur de voix. Le défaut s’applique aux chemins sans notion de voix, pas aux contrats.
- Le flux `audio.tts-generate` garde sa confirmation Desktop (demande préparée par l’utilisateur dans le module Voix).

## Erreurs commises pendant la tâche (leçons)

1. **Identifiant inventé de part en part.** J’ai d’abord écrit `useState<TtsVoice>(TTS_DEFAULT_VOICE)` puis importé `TTS_DEFAULT_VOICE_KEY` : deux noms différents pour la même idée, dans le même fichier. Cause : édition de l’usage avant d’avoir fixé l’import. La suite de tests a attrapé l’erreur (`voice-flow-contract` 7/8) plutôt qu’un contrôle visuel — c’est la preuve que la porte « test ciblé » sert avant tout à rattraper ce genre de distraction.
2. **Test écrit pour un code qui n’existe pas.** J’ai ajouté une assertion sur `normalizeTtsBatchRequest` sans voix, en supposant que le runner allait être rendu tolérant. Ce code n’avait jamais été écrit. Un test ne décrit pas une intention non implémentée : soit on implémente d’abord, soit on n’écrit pas le test. Le bloc a été supprimé avant exécution.
3. **Churn de formatage.** `rustfmt` lancé sur les trois fichiers Rust touchés a reformatté environ 300 lignes préexistantes non conformes dans `voice_ui.rs` (et un réordonnancement de `mod` dans `app.rs`). Le comportement est préservé, mais le diff est illisible en partie. Prévention : formater d’abord le contenu ajouté à la main au format rustfmt, puis vérifier le fichier, sans le reformater entièrement.
4. **Non-dit corrigé a posteriori.** Le changement d’`agent-script-runner.mjs` (retrait d’une exigence d’approbation humaine) est une modification de politique d’autorisation déduite de la demande, pas explicitement demandée. Elle aurait dû être signalée comme telle avant d’être écrite.

## Constat annexe, préexistant et indépendant

`cargo test` ne compilait pas avant cette tâche : `src/layout.rs:255` utilise `DEFAULT_CONTEXT_WIDTH` alors que le `use super::{…}` du module `tests` de layout.rs (ligne 196) ne l’importe pas (`E0425`). `layout.rs` était vierge de toute modification locale (`git diff HEAD` vide) : casse présente dans le commit `f3bad0de`. Import ajouté pour rétablir la porte de validation native.

## Validation réalisée

- `node --test tests/voice-flow-contract.test.mjs tests/voice-narration-agent-contract.test.mjs tests/native-tts-runner.test.mjs tests/speech-automation-contract.test.mjs` : **37/37**, après le changement du runner (inclut le nouveau contrat « voix par défaut = Vivienne », la résolution hors français vers une voix féminine de la langue, et les assertions d’approbation `audio.voice-audition` = false / `audio.tts-generate` = true).
- `node --test tests/agent-script-manager-contract.test.mjs` : 17/18. L’échec est **étranger à cette tâche et préexistant dans l’état non commité** : `capcut.production-export` a perdu son `executionDisabledReason` (travail Canvas 2D + WebCodecs en cours, hunks à `tools/agent-script-registry.mjs:1733` et descriptions HyperFrames réécrites), alors que le test exige encore les quatre commandes CapCut désactivées. Aucun de mes changements ne touche ce script; la cause n’est pas vérifiée au-delà du diff, donc rien n’a été « réparé » : réactiver ou re-bloquer cette commande CapCut est une décision à prendre par le travail en cours.
- ESLint sur les six fichiers touchés : aucun problème. `pnpm typecheck` : uniquement les échecs préexistants (copies `dist-native-*` et `project/00000008/production/canvas-webcodecs/composition.ts`), rien dans les fichiers modifiés.
- `rustfmt --edition 2024 --check` sur `app.rs`, `voice_ui.rs`, `app_state.rs` : exit 0. `cargo check` : exit 0. `cargo test --no-fail-fast` après la correction de `layout.rs` : **277 réussis, 0 échec, 1 ignoré** en 13,58 s.

## Limites de la preuve

Aucune synthèse audio réelle n’a été lancée (aucun service vocal contacté, aucun MP3 régénéré) : le défaut est prouvé par le code et les tests de contrat, pas par une écoute. Aucune fenêtre Desktop ni navigateur exercé : le nouvel état initial du sélecteur de voix n’a pas été observé à l’écran. Les auditions historiques déjà approuvées (projet 00000002, Vivienne) ne sont pas affectées, `audio.voice-narration` reprend la voix approuvée plutôt que le défaut.
