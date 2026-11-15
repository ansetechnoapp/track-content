use super::*;

impl Workspace {
    pub fn seek_frame(&mut self, frame_index: u64) {
        let Some(point) = self
            .frame_index
            .as_ref()
            .and_then(|index| index.point(frame_index))
        else {
            return;
        };
        let _ = self
            .player
            .command("seek", Some(point.timestamp_us as f64 / 1_000_000.0));
    }
    pub fn seek_seconds(&mut self, seconds: f64) {
        self.seek_us((seconds.max(0.0) * 1_000_000.0).round() as i64);
    }
    pub fn seek_us(&mut self, timestamp_us: i64) {
        let Some(point) = self
            .frame_index
            .as_ref()
            .and_then(|index| index.nearest(timestamp_us as f64 / 1_000_000.0))
        else {
            return;
        };
        self.seek_frame(point.frame_index);
    }
    #[cfg(test)]
    pub fn zoom_timeline(&mut self, factor: f32) {
        let duration = self
            .composition
            .active
            .as_ref()
            .map(|composition| (composition.duration_us() as f64 / 1_000_000.0).max(10.0))
            .or_else(|| self.current_version().map(Version::duration_seconds))
            .unwrap_or(0.0);
        let previous_span = duration / self.timeline_zoom.max(0.1) as f64;
        let center = self.timeline_start_seconds + previous_span * 0.5;
        self.timeline_zoom = (self.timeline_zoom * factor).clamp(0.1, 64.0);
        let new_span = duration / self.timeline_zoom as f64;
        self.timeline_start_seconds =
            (center - new_span * 0.5).clamp(0.0, (duration - new_span).max(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_zoom_uses_active_composition_duration() {
        let mut workspace = Workspace::default();
        let mut composition = crate::editing_studio::Composition::blank("project", "Montage");
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "text".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 100_000_000,
                text: "Titre".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: false,
                box_style: None,
            });
        workspace.composition.active = Some(composition);

        workspace.zoom_timeline(2.0);

        assert_eq!(workspace.timeline_zoom, 2.0);
        assert!((workspace.timeline_start_seconds - 25.0).abs() < f64::EPSILON);
    }

    #[test]
    fn blank_composition_zoom_uses_its_ten_second_empty_timeline() {
        let mut workspace = Workspace::default();
        workspace.composition.active = Some(crate::editing_studio::Composition::blank(
            "project",
            "Montage vide",
        ));

        workspace.zoom_timeline(2.0);

        assert!((workspace.timeline_start_seconds - 2.5).abs() < f64::EPSILON);
    }
}
