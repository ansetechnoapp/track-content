#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    #[test]
    fn handlers_has_no_trivial_ok_true_stubs() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut sources = vec![manifest_dir.join("src/ui_bridge/handlers.rs")];
        let handlers_dir = manifest_dir.join("src/ui_bridge/handlers");
        if let Ok(entries) = fs::read_dir(&handlers_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                    sources.push(path);
                }
            }
        }

        let forbidden_stubs = [
            "\"work_panel.open_media_file\" => Ok(json!({ \"ok\": true }))",
            "\"search.clear_all\" => Ok(json!({ \"cleared\": true }))",
            "\"project.media_gallery\" => Ok(json!({ \"ok\": true }))",
            "\"studio.sequencer.create\" => Ok(json!({ \"ok\": true }))",
            "\"studio.template.save_custom\" => Ok(json!({ \"ok\": true }))",
            "\"studio.work_area.subrender\" => Ok(json!({ \"ok\": true }))",
            "\"studio.voiceover.toggle_mic\" => Ok(json!({ \"ok\": true }))",
        ];

        for source_path in sources {
            let content = fs::read_to_string(&source_path)
                .unwrap_or_else(|_| panic!("{} should be readable", source_path.display()));
            for stub in forbidden_stubs {
                assert!(
                    !content.contains(stub),
                    "Forbidden trivial no-op stub found in {}: {stub}",
                    source_path.display()
                );
            }
        }
    }

    #[test]
    fn ui_v2_screens_and_studio_views_exist_in_catalog() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let catalog_path = manifest_dir.join("resources/ui-v2/src/lib/catalog.ts");
        let content = fs::read_to_string(&catalog_path).expect("catalog.ts should be readable");

        let required_screens = [
            "'home'",
            "'projects'",
            "'import'",
            "'settings'",
            "'production'",
            "'motion'",
            "'agent_scripts'",
            "'browser'",
            "'hyperframes_studio'",
            "'editing_studio'",
            "'planner_canvas'",
        ];
        for screen in required_screens {
            assert!(
                content.contains(screen),
                "Screen {screen} missing from catalog.ts"
            );
        }
    }

    #[test]
    fn modularized_ui_bridge_and_ui_v2_submodules_remain_present() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let expected_paths = [
            "src/ui_bridge/handlers/browser_dispatch.rs",
            "src/ui_bridge/handlers/projects_handlers.rs",
            "src/ui_bridge/handlers/shell_handlers.rs",
            "src/ui_bridge/handlers/studio_dispatch.rs",
            "src/ui_bridge/studio_assets.rs",
            "src/ui_bridge/studio_motion_ops.rs",
            "src/ui_bridge/studio_timeline_ops.rs",
            "src/ui_bridge/studio_stage_ops.rs",
            "src/ui_bridge/studio_stage_compose.rs",
            "src/editing_studio/stage_director.rs",
            "src/editing_studio/stage_puppet.rs",
            "src/editing_studio/thumbnail_composer.rs",
            "schemas/stage-compose-shot.v1.schema.json",
            "schemas/frame-review-thumbnail-export.v1.schema.json",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionStageRigOverlay.svelte",
            "resources/ui-v2/src/components/studio/frame-review/thumbnailComposerHelpers.ts",
            "resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte",
            "resources/ui-v2/src/lib/channelPlan.svelte.ts",
            "resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte",
            "resources/ui-v2/src/styles/planner-channel-plan.css",
            "src/agent_cli/editing_studio/stage_director.rs",
            "src/storage/maintenance.rs",
            "src/agent_cli/storage.rs",
            "src/agent_registry/catalog_cli_stage.rs",
            "src/workspace_hub/mod.rs",
            "src/workspace_hub/auth.rs",
            "src/workspace_hub/store.rs",
            "src/workspace_hub/store_accounts.rs",
            "src/workspace_hub/store_channels.rs",
            "src/workspace_hub/validation.rs",
            "src/creators_radar/mod.rs",
            "src/creators_radar/keyring_store.rs",
            "src/creators_radar/youtube.rs",
            "src/creators_radar/store.rs",
            "src/creators_radar/store_videos.rs",
            "src/creators_radar/store_discovery.rs",
            "src/creators_radar/tests.rs",
            "src/agent_cli/creators.rs",
            "src/ui_bridge/creators_radar.rs",
            "src/agent_registry/catalog_cli_creators.rs",
            "schemas/creators-creator-request.v1.schema.json",
            "schemas/creators-pattern-request.v1.schema.json",
            "resources/ui-v2/src/lib/creatorsRadar.svelte.ts",
            "resources/ui-v2/src/components/production/CreatorsRadarView.svelte",
            "resources/ui-v2/src/components/production/CreatorsVideoPlayerModal.svelte",
            "src/agent_cli/workspace.rs",
            "src/ui_bridge/workspace_hub.rs",
            "src/project_coordinator/mod.rs",
            "src/project_coordinator/native_create.rs",
            "src/project_coordinator/index_md.rs",
            "src/project_coordinator/tests.rs",
            "src/agent_registry/catalog_cli_workspace.rs",
            "schemas/workspace-account-request.v1.schema.json",
            "schemas/workspace-channel-request.v1.schema.json",
            "resources/ui-v2/src/lib/workspaceHub.svelte.ts",
            "resources/ui-v2/src/components/modals/WorkspaceHubModal.svelte",
            "src/capability_lab/mod.rs",
            "src/capability_lab/store.rs",
            "src/capability_lab/store_ops.rs",
            "src/capability_lab/tests.rs",
            "src/autopilot/mod.rs",
            "src/autopilot/store.rs",
            "src/autopilot/store_decisions.rs",
            "src/autopilot/tests.rs",
            "src/agent_cli/benchmark.rs",
            "src/agent_cli/autopilot.rs",
            "src/niche_forge/mod.rs",
            "src/niche_forge/store.rs",
            "src/niche_forge/store_skills.rs",
            "src/niche_forge/compiler.rs",
            "src/niche_forge/tests.rs",
            "src/agent_cli/niche_forge.rs",
            "src/ui_bridge/niche_forge.rs",
            "src/agent_registry/catalog_cli_niche_forge.rs",
            "schemas/niche-forge-channels-batch.v1.schema.json",
            "schemas/niche-forge-style-request.v1.schema.json",
            "schemas/niche-forge-skill-request.v1.schema.json",
            "schemas/niche-forge-template-request.v1.schema.json",
            "src/active_planner/mod.rs",
            "src/active_planner/mission.rs",
            "src/active_planner/plan_init.rs",
            "src/active_planner/plan_evolution.rs",
            "src/active_planner/project_skills.rs",
            "src/active_planner/skill_resolver.rs",
            "src/active_planner/project_skills_tests.rs",
            "src/active_planner/store.rs",
            "src/active_planner/store_ops.rs",
            "src/active_planner/verifier.rs",
            "src/active_planner/verifier/composition.rs",
            "src/active_planner/tests.rs",
            "src/agent_cli/active_planner.rs",
            "src/ui_bridge/active_planner.rs",
            "src/agent_registry/catalog_cli_active_planner.rs",
            "schemas/active-planner-init-request.v1.schema.json",
            "schemas/active-planner-complete-request.v1.schema.json",
            "schemas/active-planner-block-request.v1.schema.json",
            "schemas/active-planner-insert-step-request.v1.schema.json",
            "schemas/active-planner-project-skill-request.v1.schema.json",
            "schemas/active-planner-promote-skill-request.v1.schema.json",
            "schemas/active-planner-update-step-request.v1.schema.json",
            "schemas/active-planner-reopen-step-request.v1.schema.json",
            "schemas/active-planner-promote-step-request.v1.schema.json",
            "src/active_planner/benchmark_e2e_tests.rs",
            "resources/ui-v2/src/lib/activePlanner.svelte.ts",
            "resources/ui-v2/src/components/SidebarActivePlanTracker.svelte",
            "resources/ui-v2/src/components/planner/plannerCanvasLayout.ts",
            "resources/ui-v2/src/components/planner/PlannerStepCard.svelte",
            "resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte",
            "resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte",
            "resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte",
            "resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte",
            "resources/ui-v2/src/styles/planner-canvas.css",
            "resources/ui-v2/src/styles/planner-niche-forge.css",
            "src/ui_bridge/capability_lab.rs",
            "src/ui_bridge/autopilot.rs",
            "src/agent_registry/catalog_cli_capability_lab.rs",
            "src/agent_registry/catalog_cli_autopilot.rs",
            "schemas/capability-blueprint-request.v1.schema.json",
            "schemas/capability-benchmark-request.v1.schema.json",
            "schemas/capability-gap-request.v1.schema.json",
            "schemas/autopilot-run-request.v1.schema.json",
            "schemas/autopilot-decision-request.v1.schema.json",
            "schemas/autopilot-resolve-request.v1.schema.json",
            "resources/ui-v2/src/lib/capabilityLab.svelte.ts",
            "resources/ui-v2/src/lib/autopilot.svelte.ts",
            "resources/ui-v2/src/components/studio/CapabilityGapDrawer.svelte",
            "resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte",
            "resources/ui-v2/src/components/screens/home/HomeCapabilityLabPanel.svelte",
            "schemas/stage-director-patch.v1.schema.json",
            "resources/ui-v2/src/components/studio/motion-workspace/motionStageHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionStageCastPanel.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionStageInspector.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionActionBarsTimeline.svelte",
            "src/editing_studio/stage_worlds.rs",
            "resources/ui-v2/src/components/studio/motion-workspace/motionStageWorldsHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionStageAtmosphereOverlay.svelte",
            "resources/ui-v2/src/components/motion/MotionWorldsView.svelte",
            "resources/ui-v2/src/styles/studio-stage-director.css",
            "resources/ui-v2/src/components/studio/inspector/InspectorProjectDetails.svelte",
            "resources/ui-v2/src/components/studio/inspector/InspectorAnimationTab.svelte",
            "resources/ui-v2/src/components/studio/inspector/InspectorMediaTab.svelte",
            "resources/ui-v2/src/components/studio/inspector/InspectorTextTab.svelte",
            "resources/ui-v2/src/components/studio/timeline/timelineDrag.ts",
            "resources/ui-v2/src/components/studio/timeline/timelineShortcuts.ts",
            "resources/ui-v2/src/components/modals/CommandPaletteModal.svelte",
            "resources/ui-v2/src/components/screens/scripts/AgentRegistrySuggestionsBar.svelte",
            "resources/ui-v2/src/components/screens/settings/SettingsAgentHealthCard.svelte",
            "resources/ui-v2/src/components/studio/timeline/timelineMediaVisuals.ts",
            "resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte",
            "resources/ui-v2/src/components/studio/timeline/timelineHelpers.ts",
            "resources/ui-v2/src/components/studio/timeline/TimelineShareBar.svelte",
            "resources/ui-v2/src/components/studio/timeline/TimelineContextMenu.svelte",
            "resources/ui-v2/src/components/studio/timeline/TimelineModals.svelte",
            "resources/ui-v2/src/styles/studio-layout.css",
            "resources/ui-v2/src/styles/studio-timeline.css",
            "resources/ui-v2/src/styles/studio-comparison.css",
            "resources/ui-v2/src/styles/studio-code-artefacts.css",
            "resources/ui-v2/src/lib/studio/studioTypes.ts",
            "resources/ui-v2/src/lib/studio/studioHelpers.ts",
            "resources/ui-v2/src/lib/motionWorkspace.svelte.ts",
            "resources/ui-v2/src/components/studio/preview/previewVectorRig.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/motionKeyframeHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/motionVectorHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionVectorCanvasOverlay.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionVectorAppearanceCard.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/motionMaskHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionMaskOverlay.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/motionPathHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionPathOverlay.svelte",
            "resources/ui-v2/src/components/studio/motion-workspace/motionSuperpowersHelpers.ts",
            "resources/ui-v2/src/components/studio/motion-workspace/MotionSuperpowersCard.svelte",
            "schemas/motion-scene-patch.v1.schema.json",
            "resources/ui-v2/src/styles/studio-motion-workspace.css",
            "resources/ui-v2/src/components/motion/motionTemplateHelpers.ts",
            "resources/ui-v2/src/components/motion/MotionTemplateCatalogCard.svelte",
            "resources/ui-v2/src/components/motion/MotionTemplateStoryboardCard.svelte",
            "resources/ui-v2/src/components/WorkPanelMediaViewer.svelte",
            "resources/ui-v2/src/components/screens/ProjectsImportTab.svelte",
            "resources/ui-v2/src/lib/state/shellPushHandlers.ts",
            "resources/ui-v2/src/lib/agentControlHandler.ts",
            "resources/ui-v2/src/lib/state/shellActions.ts",
            "resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts",
            "resources/ui-v2/src/lib/uiStateSync.svelte.ts",
            "src/channel_plan/mod.rs",
            "src/channel_plan/store.rs",
            "src/channel_plan/store_items.rs",
            "src/channel_plan/launch.rs",
            "src/channel_plan/tests.rs",
            "src/channel_plan/e2e_multi_episode_tests.rs",
            "src/agent_cli/channel_plan.rs",
            "src/ui_bridge/channel_plan.rs",
            "src/agent_registry/catalog_cli_channel_plan.rs",
            "schemas/channel-plan-pillar-request.v1.schema.json",
            "schemas/channel-plan-item-request.v1.schema.json",
            "schemas/channel-plan-reorder-request.v1.schema.json",
            "schemas/channel-plan-launch-request.v1.schema.json",
            "src/ui_bridge/inspect.rs",
            "src/ui_v2/host_cef_slot.rs",
            "build.rs",
            "src/ui_bridge/embedded_ui.rs",
            "resources/ui-v2/src/components/AsyncView.svelte",
            "src/editing_studio/voice_studio/mod.rs",
            "src/editing_studio/voice_studio/keyring_store.rs",
            "src/editing_studio/voice_studio/store.rs",
            "src/editing_studio/voice_studio/gemini_client.rs",
            "src/editing_studio/voice_studio/edge_runner.rs",
            "src/editing_studio/voice_studio/pipeline.rs",
            "src/editing_studio/voice_studio/tests.rs",
            "src/ui_bridge/studio_voice.rs",
            "src/agent_cli/editing_studio/voice_ops.rs",
            "src/agent_registry/catalog_cli_voice.rs",
            "schemas/voice-studio-generate-request.v1.schema.json",
            "schemas/voice-studio-design-request.v1.schema.json",
            "resources/ui-v2/src/lib/voiceStudio.svelte.ts",
            "resources/ui-v2/src/components/studio/audio/VoiceLabModal.svelte",
        ];
        for rel in expected_paths {
            assert!(
                manifest_dir.join(rel).is_file(),
                "Expected modularized source file missing: {rel}"
            );
        }
    }
}
