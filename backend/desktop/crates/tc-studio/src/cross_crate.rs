//! Accesseurs inter-crates stables pour `tc-agent-cli` et `track-content-desktop`
//! sans élargir les fichiers historiques protégés ou volumineux.

use std::path::Path;

impl crate::active_planner::store::ActivePlannerStore {
    pub fn forge_store(&self) -> &crate::niche_forge::store::NicheForgeStore {
        &self.forge
    }

    pub fn autopilot_store(&self) -> &crate::autopilot::store::AutopilotStore {
        &self.autopilot
    }
}

impl crate::channel_plan::store::ChannelPlanStore {
    pub fn planner_store(&self) -> &crate::active_planner::store::ActivePlannerStore {
        &self.planner
    }
}

impl crate::creators_radar::store::CreatorsRadarStore {
    pub fn active_context_pub(
        &self,
        channel_id: Option<&str>,
    ) -> crate::creators_radar::RadarResult<crate::creators_radar::store::RadarContext> {
        self.active_context(channel_id)
    }
}

impl crate::editing_studio::StudioStore {
    pub fn desktop_root_path(&self) -> &Path {
        &self.desktop_root
    }

    pub fn database_ref(&self) -> &crate::storage::Database {
        &self.database
    }

    pub fn retry_deferred_preview_cleanups_pub(&mut self) -> Result<(), String> {
        self.retry_deferred_preview_cleanups()
    }

    pub fn defer_preview_cleanup_pub(
        &mut self,
        project_id: &str,
        composition_id: &str,
        run_id: &str,
    ) -> Result<(), String> {
        self.defer_preview_cleanup(project_id, composition_id, run_id)
    }
}

impl crate::editing_studio::Composition {
    pub fn remove_asset_cascade_pub(
        &mut self,
        asset_id: &str,
        remove_referencing_clips: bool,
    ) -> Result<(usize, usize), String> {
        self.remove_asset_cascade(asset_id, remove_referencing_clips)
    }

    pub fn clip_timing_on_track_pub<'a>(&'a self, clip_id: &str) -> Option<(i64, i64, &'a str)> {
        self.clip_timing_on_track(clip_id)
    }
}
