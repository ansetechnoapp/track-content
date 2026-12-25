use super::super::super::composition::{AudioClip, CompositionAssetKind, VideoClip};
use super::super::super::text_audio::{AudioTreatment, DuckingSettings, GainPoint};
use super::*;

const SECOND: i64 = 1_000_000;

fn add_asset(composition: &mut Composition, id: &str, kind: CompositionAssetKind) {
    composition.assets.push(CompositionAsset {
        asset_id: id.into(),
        kind,
        name: id.into(),
        path: format!("C:/sons/{id}.wav"),
        sha256: String::new(),
        duration_us: 60 * SECOND,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
}

fn add_audio(composition: &mut Composition, id: &str, kind: AudioClipKind, start: i64, seconds: i64) {
    add_asset(composition, id, CompositionAssetKind::Audio);
    let track_id = composition.tracks[0].track_id.clone();
    composition.audio_clips.push(AudioClip {
        clip_id: id.into(),
        asset_id: id.into(),
        track_id,
        kind,
        start_us: start * SECOND,
        source_in_us: 0,
        duration_us: seconds * SECOND,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    });
}

fn treatment(clip_id: &str) -> AudioTreatment {
    AudioTreatment {
        clip_id: clip_id.into(),
        envelope: Vec::new(),
        anchor: None,
        ducking: None,
        muted: false,
        solo: false,
        locked: false,
    }
}

fn collect(composition: &Composition) -> Vec<AudioSource> {
    collect_sources(composition, (0, composition.duration_us()), &|_| Ok(true)).unwrap()
}

fn at(points: &[(i64, f64)], time_us: i64) -> f64 {
    let next = points.iter().position(|(time, _)| *time >= time_us).unwrap();
    let (to, high) = points[next];
    if next == 0 || to == time_us {
        return high;
    }
    let (from, low) = points[next - 1];
    low + (high - low) * (time_us - from) as f64 / (to - from) as f64
}

#[test]
fn music_ducks_under_the_voice_exactly_like_the_live_mixer() {
    let mut composition = Composition::blank("projet", "Son");
    add_audio(&mut composition, "musique", AudioClipKind::Music, 0, 10);
    add_audio(&mut composition, "voix", AudioClipKind::Voiceover, 4, 2);
    composition.audio_clips[0].gain = 0.8;
    composition.text_audio.buses.music = 0.5;
    composition.text_audio.audio.push(AudioTreatment {
        ducking: Some(DuckingSettings {
            voice_clip_ids: vec!["voix".into()],
            target_gain: 0.25,
            attack_us: 120_000,
            release_us: 350_000,
        }),
        ..treatment("musique")
    });
    let sources = collect(&composition);
    let music = &sources[0].level;
    assert!((at(music, SECOND) - 0.4).abs() < 1e-4);
    assert!((at(music, 5 * SECOND) - 0.1).abs() < 1e-4);
    assert!((at(music, 9 * SECOND) - 0.4).abs() < 1e-4);
    // À mi-rampe, la courbe en cosinus vaut la moyenne des deux niveaux.
    assert!((at(music, 4 * SECOND - 60_000) - 0.25).abs() < 5e-3);
    let live = plan(&composition);
    for time in (0..10 * SECOND).step_by(37_000) {
        let expected = f64::from(live.clip_level(&live.clips[0], time));
        assert!((at(music, time) - expected).abs() < 5e-3, "écart à {time} µs");
    }
    let graph = mix_graph(&sources, 10 * SECOND);
    assert!(graph.contains("eval=frame") && graph.contains("amix=inputs=2"));
    assert!(graph.contains("adelay=192000S:all=1"));
}

#[test]
fn envelopes_use_timeline_time_and_steady_levels_stay_simple() {
    let mut composition = Composition::blank("projet", "Son");
    add_audio(&mut composition, "voix", AudioClipKind::Voiceover, 2, 4);
    assert!(mix_graph(&collect(&composition), 6 * SECOND).contains("volume=1.000000,"));
    composition.text_audio.audio.push(AudioTreatment {
        envelope: vec![
            GainPoint { time_us: 3 * SECOND, gain: 1.0 },
            GainPoint { time_us: 5 * SECOND, gain: 0.0 },
        ],
        ..treatment("voix")
    });
    let level = &collect(&composition)[0].level;
    assert_eq!(level, &[(0, 1.0), (SECOND, 1.0), (3 * SECOND, 0.0), (4 * SECOND, 0.0)]);
    assert_eq!(
        level_expression(&level[1..3]),
        "1.000000+(-0.500000)*(t-1.000000)"
    );
}

#[test]
fn speed_is_split_in_clean_stages_and_reads_enough_source() {
    assert_eq!(tempo_chain(1.0), Vec::<String>::new());
    assert_eq!(tempo_chain(4.0), ["atempo=2", "atempo=2.000000"]);
    assert_eq!(tempo_chain(0.25), ["atempo=0.5", "atempo=0.500000"]);
    assert_eq!(tempo_chain(3.0), ["atempo=2", "atempo=1.500000"]);
    let mut composition = Composition::blank("projet", "Vitesse");
    add_asset(&mut composition, "rush", CompositionAssetKind::Video);
    composition.video_clips.push(VideoClip {
        clip_id: "rush".into(),
        asset_id: "rush".into(),
        track_id: composition.tracks[0].track_id.clone(),
        start_us: 0,
        source_in_us: SECOND,
        duration_us: 4 * SECOND,
    });
    composition.video_playback_rates.insert("rush".into(), 1.5);
    let graph = mix_graph(&collect(&composition), 4 * SECOND);
    assert!(graph.contains("atrim=start=1.000000:duration=6.000000"), "{graph}");
    // Un rush muet est ignoré ; un clip sonore devenu muet est une erreur expliquée.
    assert!(collect_sources(&composition, (0, 4 * SECOND), &|_| Ok(false)).unwrap().is_empty());
    add_audio(&mut composition, "voix", AudioClipKind::Voiceover, 0, 1);
    assert!(collect_sources(&composition, (0, 4 * SECOND), &|_| Ok(false)).is_err());
}

#[test]
fn mute_solo_disabled_and_out_of_range_clips_are_left_out() {
    let mut composition = Composition::blank("projet", "Pistes");
    add_audio(&mut composition, "a", AudioClipKind::Voiceover, 0, 2);
    add_audio(&mut composition, "b", AudioClipKind::Music, 0, 2);
    add_audio(&mut composition, "c", AudioClipKind::Effect, 6, 2);
    assert_eq!(collect(&composition).len(), 3);
    let part = collect_sources(&composition, (SECOND, 3 * SECOND), &|_| Ok(true)).unwrap();
    assert_eq!(part.len(), 2);
    // La plage commence au milieu du clip : son début est retiré, pas décalé.
    assert!(mix_graph(&part, 2 * SECOND).contains("atrim=start=1.000000,asetpts"));
    composition.text_audio.audio.push(AudioTreatment { solo: true, ..treatment("b") });
    assert_eq!(collect(&composition).len(), 1);
    composition.text_audio.audio.clear();
    composition.disabled_clip_ids.insert("a".into());
    assert_eq!(collect(&composition).len(), 2);
    composition.tracks[0].muted = true;
    assert!(collect(&composition).is_empty());
}

#[test]
fn the_second_pass_is_linear_and_never_pumps() {
    let report = "bruit\n{\n\"input_i\" : \"-23.40\",\n\"input_tp\" : \"-12.10\",\n\"input_lra\" : \"5.20\",\n\"input_thresh\" : \"-33.90\",\n\"target_offset\" : \"0.05\"\n}\n";
    let measured = parse_loudness(report).unwrap();
    let filter = second_pass(&measured, TARGET_PEAK_DBTP);
    for part in ["I=-14:", "TP=-1:", "LRA=11:", "measured_I=-23.4:", "offset=0.05:", "linear=true"] {
        assert!(filter.contains(part), "{part} absent de {filter}");
    }
    // Sans dynamique mesurable ou sans réserve de crête, `loudnorm` quitterait le mode linéaire.
    assert_eq!(second_pass(&Loudness { range: 0.0, ..measured }, -1.0), "volume=9.400dB");
    assert_eq!(second_pass(&Loudness { true_peak: -3.0, ..measured }, -1.0), "volume=2.000dB");
    let silence = report.replace("-23.40", "-inf");
    assert!(!parse_loudness(&silence).unwrap().integrated.is_finite());
    assert!(parse_loudness("rien").is_err());
}
