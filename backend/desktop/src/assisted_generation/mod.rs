//! File Multi-Projets « Prompts & Génération Assistée » (Lot C).
//!
//! Permet aux agents de déposer uniquement des tâches de génération IA externes (`cef_guided`,
//! Flow Vidéo, escalade Flow Images lente, Upsampler) — JAMAIS de recherche web/stock/archives
//! (`NO_RESEARCH_DELEGATION`) — avec armement FIFO par `(page_id, allowed_hosts)` dans CEF,
//! livraison glisser-déposer et détection ciblée dans Google Drive `_assisted_inbox/`.

pub mod contract;
pub mod inbox;
pub mod store;

#[cfg(test)]
mod tests {
    use super::contract::{
        AssistedJobCreateRequest, AssistedJobKind, AssistedJobState, validate_and_resolve_request,
    };
    use super::inbox::{
        AssistedInboxStabilityTracker, extract_job_id_from_filename, poll_assisted_inbox_once,
    };
    use super::store::AssistedGenerationStore;
    use std::fs;
    use uuid::Uuid;

    fn sample_req(provider_id: &str, prompt: &str) -> AssistedJobCreateRequest {
        AssistedJobCreateRequest {
            project_id: "proj_asml_01".to_owned(),
            project_title: Some("EP01 ASML".to_owned()),
            folder_id: Some("00000020".to_owned()),
            channel_id: Some("ch_tech".to_owned()),
            passage_id: Some("p_04".to_owned()),
            kind: AssistedJobKind::AiVideoClip,
            provider_id: provider_id.to_owned(),
            target_url: None,
            model_hint: Some("ltx-2.5".to_owned()),
            aspect_ratio: "16:9".to_owned(),
            dispatch_strategy: "on_demand".to_owned(),
            prompt_text: prompt.to_owned(),
            negative_prompt: None,
            anchor_image_path: None,
            expected_resolution: None,
            needs_upscale: false,
            recommended_upscaler: None,
            notes: None,
        }
    }

    #[test]
    fn no_research_delegation_blocks_stock_web_and_flux_requests() {
        let err1 = validate_and_resolve_request(&sample_req("pexels", "Cleanroom wafer clip"))
            .unwrap_err();
        assert!(err1.starts_with("NO_RESEARCH_DELEGATION"), "{err1}");

        let err2 = validate_and_resolve_request(&sample_req(
            "loremotion",
            "Cherche sur Wikimedia une photo de la machine ASML",
        ))
        .unwrap_err();
        assert!(err2.starts_with("NO_RESEARCH_DELEGATION"), "{err2}");

        let err3 = validate_and_resolve_request(&sample_req("cloudflare_flux", "Blue studio bg"))
            .unwrap_err();
        assert!(err3.starts_with("NO_RESEARCH_DELEGATION"), "{err3}");
    }

    #[test]
    fn commercial_guard_blocks_blacklisted_providers_and_denied_models() {
        let err_black = validate_and_resolve_request(&sample_req("vidou", "Slow zoom")).unwrap_err();
        assert!(err_black.starts_with("NON_COMMERCIAL_PROVIDER_BLOCKED"), "{err_black}");

        let mut minimax = sample_req("loremotion", "Slow cinematic pan");
        minimax.model_hint = Some("minimax-h3".to_owned());
        let err_model = validate_and_resolve_request(&minimax).unwrap_err();
        assert!(err_model.starts_with("DENIED_MODEL_BLOCKED"), "{err_model}");
    }

    #[test]
    fn fifo_arming_matches_exact_page_id_and_allowed_hosts_without_hijacking_other_sites() {
        let dir = std::env::temp_dir().join(format!("tc_assisted_{}", Uuid::new_v4().simple()));
        let mut store = AssistedGenerationStore::open_at(&dir.join("assisted.db")).unwrap();

        let job_a = store
            .enqueue(&sample_req("loremotion", "Hero cleanroom dolly-in"))
            .unwrap();
        let mut req_b = sample_req("taaft", "Abstract semiconductor wafer bokeh");
        req_b.model_hint = Some("taaft-default".to_owned());
        let job_b = store.enqueue(&req_b).unwrap();

        store.arm_job(&job_a.job_id, Some(42)).unwrap();
        store.arm_job(&job_b.job_id, Some(77)).unwrap();

        // Site tiers non autorisé -> None (jamais détourné)
        assert!(
            store
                .match_armed_job_for_download(Some(42), "https://pexels.com/video/123")
                .unwrap()
                .is_none()
        );
        // Onglet 42 sur loremotion.com -> job_a exact
        let matched = store
            .match_armed_job_for_download(Some(42), "https://loremotion.com/generate/")
            .unwrap()
            .expect("job_a matched");
        assert_eq!(matched.job_id, job_a.job_id);
        // Onglet 99 (non armé) sur loremotion.com -> None car job_a est lié à page_id 42
        assert!(
            store
                .match_armed_job_for_download(Some(99), "https://loremotion.com/generate/")
                .unwrap()
                .is_none()
        );

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn project_delivery_matches_armed_job_with_or_without_page_id_fifo() {
        let dir =
            std::env::temp_dir().join(format!("tc_assisted_proj_{}", Uuid::new_v4().simple()));
        let mut store = AssistedGenerationStore::open_at(&dir.join("assisted.db")).unwrap();

        let job_with_pid = store
            .enqueue(&sample_req("loremotion", "First armed job with page_id"))
            .unwrap();
        let job_without_pid = store
            .enqueue(&sample_req("loremotion", "Second armed job without page_id"))
            .unwrap();
        let mut req_other_proj = sample_req("loremotion", "Armed job for another project");
        req_other_proj.project_id = "proj_other_02".to_owned();
        let job_other_proj = store.enqueue(&req_other_proj).unwrap();

        store.arm_job(&job_with_pid.job_id, Some(42)).unwrap();
        store.arm_job(&job_without_pid.job_id, None).unwrap();
        store.arm_job(&job_other_proj.job_id, Some(77)).unwrap();

        assert!(
            store
                .match_armed_job_for_project_delivery("proj_asml_01", "https://pexels.com/video/1")
                .unwrap()
                .is_none()
        );
        let first = store
            .match_armed_job_for_project_delivery(
                "proj_asml_01",
                "https://loremotion.com/generate/",
            )
            .unwrap()
            .expect("first armed job for proj_asml_01");
        assert_eq!(first.job_id, job_with_pid.job_id);

        let local_path = "C:\\medias\\00000020\\02_generations\\ai_videos\\abc123.mp4";
        let delivered = store
            .mark_delivered_in_place(&first.job_id, local_path, "abc123", "cef_armed_download")
            .unwrap();
        assert_eq!(delivered.delivered_path.as_deref(), Some(local_path));

        let second = store
            .match_armed_job_for_project_delivery(
                "proj_asml_01",
                "https://loremotion.com/generate/",
            )
            .unwrap()
            .expect("second armed job without page_id");
        assert_eq!(second.job_id, job_without_pid.job_id);

        let other = store
            .match_armed_job_for_project_delivery(
                "proj_other_02",
                "https://loremotion.com/generate/",
            )
            .unwrap()
            .expect("armed job for proj_other_02");
        assert_eq!(other.job_id, job_other_proj.job_id);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn assisted_inbox_double_pass_stability_delivers_to_exact_project_folder() {
        let dir = std::env::temp_dir().join(format!("tc_assisted_inbox_{}", Uuid::new_v4().simple()));
        let inbox = dir.join("_assisted_inbox");
        let medias = dir.join("medias");
        fs::create_dir_all(&inbox).unwrap();
        fs::create_dir_all(&medias).unwrap();

        let mut store = AssistedGenerationStore::open_at(&dir.join("assisted.db")).unwrap();
        let mut req = sample_req("zsky", "Slow tilt over silicon fab");
        req.model_hint = Some("zsky-720p".to_owned());
        let job = store.enqueue(&req).unwrap();
        assert_eq!(job.needs_endcard_trim_ms, 1200);

        let dropped = inbox.join(format!("{}__render.mp4", job.job_id));
        fs::write(&dropped, b"fake-mp4-assisted-payload").unwrap();
        assert_eq!(
            extract_job_id_from_filename(&format!("{}__render.mp4", job.job_id)).as_deref(),
            Some(job.job_id.as_str())
        );

        let mut tracker = AssistedInboxStabilityTracker::default();
        // Passe 1 : attend la stabilité
        let r1 = poll_assisted_inbox_once(&mut store, &mut tracker, Some(&inbox), Some(&medias), true)
            .unwrap();
        assert_eq!(r1.pending_stability, 1);
        assert!(r1.delivered_job_ids.is_empty());

        // Passe 2 : stable -> ingéré dans medias/00000020/02_generations/ai_videos/
        let r2 = poll_assisted_inbox_once(&mut store, &mut tracker, Some(&inbox), Some(&medias), true)
            .unwrap();
        assert_eq!(r2.delivered_job_ids, vec![job.job_id.clone()]);
        let updated = store.get(&job.job_id).unwrap().unwrap();
        assert_eq!(updated.state, AssistedJobState::Completed);
        assert!(
            updated
                .delivered_path
                .as_deref()
                .unwrap_or("")
                .replace('\\', "/")
                .contains("00000020/02_generations/ai_videos")
        );

        let _ = fs::remove_dir_all(dir);
    }
}
