//! Audience par pilier : lit les mesures déjà enregistrées et signale les dérives.

use super::store::{ChannelPlanStore, PlanContext};
use super::{ChannelPillarRecord, PillarAlert, PlanError, PlanResult, now_ms};
use crate::channel_analytics::{
    AnalyticsError, DriftStatus, PillarDriftReport, evaluate_pillar_drift, store::channel_videos,
};

/// Bien plus que les cinq dernières vidéos de chaque pilier, sans relire toute la chaîne.
const VIDEO_WINDOW: usize = 200;

impl ChannelPlanStore {
    pub(super) fn pillar_drifts(
        &self,
        context: &PlanContext,
        pillars: &[ChannelPillarRecord],
    ) -> PlanResult<Vec<PillarDriftReport>> {
        if pillars.is_empty() {
            return Ok(Vec::new());
        }
        let videos = channel_videos(
            &self.database.connection,
            &context.account_id,
            &context.channel_id,
            VIDEO_WINDOW,
        )
        .map_err(from_analytics)?;
        let now = now_ms();
        Ok(pillars
            .iter()
            .map(|pillar| evaluate_pillar_drift(&pillar.pillar_id, context.platform, &videos, now))
            .collect())
    }
}

/// Le résumé, relu par les agents à chaque étape, ne cite que les piliers à traiter.
pub(super) fn alerts(
    pillars: &[ChannelPillarRecord],
    drifts: &[PillarDriftReport],
) -> Vec<PillarAlert> {
    drifts
        .iter()
        .filter(|drift| {
            matches!(drift.status, DriftStatus::Warning | DriftStatus::SplitRecommended)
        })
        .filter_map(|drift| {
            let pillar = pillars.iter().find(|pillar| pillar.pillar_id == drift.pillar_id)?;
            Some(PillarAlert {
                pillar_id: drift.pillar_id.clone(),
                title: pillar.title.clone(),
                status: drift.status,
                reason: drift.reason.clone(),
            })
        })
        .collect()
}

fn from_analytics(error: AnalyticsError) -> PlanError {
    PlanError::new(error.code, error.message)
}
