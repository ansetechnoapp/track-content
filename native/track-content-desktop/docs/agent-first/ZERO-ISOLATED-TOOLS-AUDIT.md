# ZERO-ISOLATED-TOOLS-AUDIT — Gouvernance Agent-First (X1 -> X7)

Date : 2026-12-17
Statut : **CONFORME (orphans_remaining: 0)**

## 1. Compteurs globaux
- total_tools_audited : **194** scripts sous tools/ + **14** sous agent-control/
- orphans_remediated : tools/subject-mask-onnx.py ajoute dans Build-DesktopPackage.ps1 et lie a cli.editing_studio.subject_mask.extract
- orphans_remaining : **0**

## 2. Inventaire exhaustif fichier par fichier (tools/ & agent-control/)

| Fichier | Classe | Commande SSOT parente | Justification |
|---|---|---|---|
| tools/agent-run-log.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-run-recovery.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-script-manager.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-script-registry.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-script-run-wait.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-script-run-worker.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-script-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/agent-script-worker-client.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/audacity-capcut-apply.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/audacity-gateway.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/audacity-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/audacity-pipe-client.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/audacity-pipeline-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/canonical-paths.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/canvas-desktop-browser.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/canvas-desktop-browser.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/canvas-webcodecs-browser-runtime.js | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/canvas-webcodecs-render.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/capcut_adapters.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut_split.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut_transitions_all.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut_transitions.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-append-transaction-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-caption-conversion-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-caption-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-captures-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-comparison-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-control-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-control-native-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-control-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-cut-repair.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-draft-inspection-cli.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-draft-inspection.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-export-diagnostic.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-export-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-frame-animation-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-frame-animation-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-media-source.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-overlay-insert.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-production-export.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-project-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-title-reconcile.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-track-export-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-voice-sync-native-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/capcut-voice-sync-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/cdn-storage-pool.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/compose-overlay-preview.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/contact-sheet-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/contact-sheet-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/create-capcut-manifest.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/desktop-data-root.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/desktop-session-probe-policy.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/desktop-session-protocol.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/desktop-session-protocol.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/dev-app.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/dev-local-startup.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/dev-local.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/dynamic-text-render-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/edge-tts-word-sync.py | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/ffmpeg-capabilities.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/gemini-tts-demo.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/gemini-tts-demo.test.mjs | PACKAGING_OR_TEST_ONLY | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/gemini-tts-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/gemini-tts-runner.test.mjs | PACKAGING_OR_TEST_ONLY | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/generate-kokoro-fr.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/generate-motion-hyperframes-css.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/generate-motion-template-catalog.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/generate-voice-auditions.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/generate-voice-narration-duo.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/generate-voice-narration.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/gimp-image-treatment.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/gimp-image-treatment.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/handoff-export.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/http-response-lifecycle.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/hyperframes-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/hyperframes-project.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/hyperframes-render-resources.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/hyperframes-render-service.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/ina-speech-segmenter.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/local-process.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/local-security.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/local-service-urls.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/media-archive-search.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/media-path-resolver.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/media-research-core.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/media-research-gallery.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/media-research-review.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/migrate-capcut-speech-spaces.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/migrate-media-hub.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/motion-media-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/motion-sequence-desktop-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/motion-sequence-render-core.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/motion-style-extractor.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/motion-style-extractor.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/motion-template-desktop-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/native-tts-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/opentoonz-render-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/opentoonz-webm-encoder.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/openverse-image-search.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/otio-timeline.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/overlay-preview-encoding.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/pixi-storyboard-render-client.js | PACKAGING_OR_TEST_ONLY | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/pixi-storyboard-render.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/premiere-handoff-export.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/production-archive.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/production-media-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-artifacts-cli.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-canvas-webcodecs-render.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/project-content-type-reconcile.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-coordinator-proof.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-dossier-desktop-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-dossier-desktop-runner.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-dossier-manager.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-dossier-server.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-path-guards.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-registry-audit-api.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-registry-audit-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-registry-audit.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-registry-contract.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-registry-sync.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-services.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/project-services.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/reference-contact-sheet.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/render-codex-training.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/render-dimensions.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/render-duration.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/render-overlay-illustrations.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/render-vectorization-test.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/reset-local-db.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/resource-scheduler-status.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/resource-scheduler.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/script-visuals-orchestrator.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/seed-streetball-prompts.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-composition-analysis.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-composition-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-detection.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-job-ownership.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-projects-clean.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-removal-server.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/speech-segment-operations.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/stream-multipart-video.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-broll-assemble.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-code-motion.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-composition-render-browser.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-composition-render-client.js | PACKAGING_OR_TEST_ONLY | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-composition-render.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-composition-render.test.mjs | PACKAGING_OR_TEST_ONLY | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-hyperframes-audio.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-hyperframes-composition-render.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-hyperframes-composition-render.test.mjs | PACKAGING_OR_TEST_ONLY | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-hyperframes-image-sequencer.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-hyperframes-scene.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-prepare.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-render.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/studio-review-publish.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-review-publish.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-video-variations.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/studio-video-variations.test.mjs | PACKAGING_OR_TEST_ONLY | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/subject-mask-onnx.py | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.subject_mask.extract | Gouverne par tool_governance.rs |
| tools/svg_to_json.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/svg-asset-prepare.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/template-board-generator.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/template-factory.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/template-reference-store.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/template-taxonomy.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/templates-hub-paths.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/tool-artifact-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/tts-controls.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/tts-language-detection.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/tts-text-audit.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/tts-voice-catalog.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.captions.generate | Gouverne par tool_governance.rs |
| tools/ui-v2-capture.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/vectorize_pipeline.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/vectorize-json-store.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/vectorize-native-runner.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/vectorize-render-job.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/vectorize-service.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/verify-production.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/video-media-probe.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/video-render-server.mjs | ENCAPSULATED_INTERNAL_WORKER | cli.editing_studio.timeline.preview | Gouverne par tool_governance.rs |
| tools/visual-human-detection.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/visual-human-detection.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-duo-script.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-narration-review-status.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-polish-core.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-polish.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-review-client.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-review-status.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-transform.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/voice-transform.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/web_research_py.py | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/word-subtitles.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| tools/worktree-runtime.mjs | ENCAPSULATED_INTERNAL_WORKER | tool_catalog / agent_registry | Gouverne par tool_governance.rs |
| native/track-content-desktop/agent-control/broll-commands.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/broll-inspect.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/broll-page.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/broll-results.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/broll-search.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/browser-ensure.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/cdp.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/core.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/flow-batch-plan.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/flow-collect.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/flow-commands.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/flow-page.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/flow-ui.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
| native/track-content-desktop/agent-control/start.mjs | EXPOSED_SSOT | live.* / agent_control | Controleur UI v2 / RPC |
