use serde::{Deserialize, Deserializer, Serialize};

pub const LAYOUT_SETTING_KEY: &str = "desktop_layout_v1";
pub const DEFAULT_NAVIGATION_WIDTH: f32 = 270.0;
pub const DEFAULT_PANEL_WIDTH: f32 = 500.0;
pub const DEFAULT_PANEL_HEIGHT: f32 = 300.0;
pub const MIN_PANEL_WIDTH: f32 = 330.0;
pub const MAX_RIGHT_PANEL_WIDTH: f32 = 840.0;
pub const MIN_PANEL_HEIGHT: f32 = 170.0;
pub const MAX_PANEL_HEIGHT: f32 = 660.0;
pub const PANEL_VIEW_USAGE_COUNT: usize = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition {
    #[default]
    Bottom,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPreferences {
    pub schema_version: u8,
    #[serde(default, skip_serializing)]
    pub navigation_visible: bool,
    #[serde(rename = "context_visible", skip_serializing)]
    pub legacy_context_visible: bool,
    pub panel_visible: bool,
    pub panel_dock: DockPosition,
    pub panel_expanded: bool,
    pub editing_studio_compact_layout: Option<bool>,
    #[serde(default, skip_serializing)]
    pub navigation_width: f32,
    pub panel_width: f32,
    pub panel_height: f32,
    /// Explicit selections, ordered Journal, Ports, Terminal, Browser,
    /// ArtifactPreview, MediaViewer, Dossier. Old eight-slot data drops the Output slot.
    #[serde(deserialize_with = "deserialize_panel_view_usage")]
    pub panel_view_usage: [u64; PANEL_VIEW_USAGE_COUNT],
    // Read the version 1/2 settings once during migration; never serialize them again.
    #[serde(skip_serializing)]
    pub right_panel_visible: bool,
    #[serde(skip_serializing)]
    pub terminal_visible: bool,
    #[serde(skip_serializing)]
    pub terminal_dock: DockPosition,
    #[serde(skip_serializing)]
    pub auxiliary_right_width: f32,
    #[serde(skip_serializing)]
    pub terminal_right_width: f32,
    #[serde(skip_serializing)]
    pub terminal_height: f32,
    #[serde(skip_serializing)]
    pub utility_panel_height: f32,
}

impl Default for LayoutPreferences {
    fn default() -> Self {
        Self {
            schema_version: 4,
            navigation_visible: false,
            legacy_context_visible: false,
            panel_visible: false,
            panel_dock: DockPosition::Bottom,
            panel_expanded: false,
            editing_studio_compact_layout: None,
            navigation_width: DEFAULT_NAVIGATION_WIDTH,
            panel_width: DEFAULT_PANEL_WIDTH,
            panel_height: DEFAULT_PANEL_HEIGHT,
            panel_view_usage: [0; PANEL_VIEW_USAGE_COUNT],
            right_panel_visible: true,
            terminal_visible: false,
            terminal_dock: DockPosition::Bottom,
            auxiliary_right_width: 300.0,
            terminal_right_width: DEFAULT_PANEL_WIDTH,
            terminal_height: DEFAULT_PANEL_HEIGHT,
            utility_panel_height: 228.0,
        }
    }
}

fn deserialize_panel_view_usage<'de, D>(
    deserializer: D,
) -> Result<[u64; PANEL_VIEW_USAGE_COUNT], D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let mut usage = [0; PANEL_VIEW_USAGE_COUNT];
    if let Some(values) = value.as_array() {
        let legacy_output_slot = values.len() == 8;
        let migrated = values
            .iter()
            .enumerate()
            .filter(|(index, _)| !legacy_output_slot || *index != 1)
            .map(|(_, value)| value);
        for (slot, value) in usage.iter_mut().zip(migrated) {
            *slot = value.as_u64().unwrap_or(0);
        }
    }
    Ok(usage)
}

impl LayoutPreferences {
    pub fn normalized(mut self) -> Self {
        match self.schema_version {
            1 | 2 => {
                self.panel_dock = self.terminal_dock;
                // The old right dock could outlive the terminal while containing
                // no persisted content. Only a visible terminal migrates as an
                // open shared panel.
                self.panel_visible = self.terminal_visible
                    && (self.terminal_dock != DockPosition::Right || self.right_panel_visible);
                self.panel_width = if self.terminal_visible {
                    self.terminal_right_width
                } else {
                    self.auxiliary_right_width
                };
                self.panel_height = if self.terminal_visible {
                    self.terminal_height
                } else {
                    self.utility_panel_height
                };
                self.schema_version = 4;
            }
            3 => {
                self.schema_version = 4;
            }
            4 => {}
            _ => return Self::default(),
        }

        if !self.panel_visible {
            self.panel_expanded = false;
        }
        self.legacy_context_visible = false;
        self.panel_width = finite_clamp(
            self.panel_width,
            DEFAULT_PANEL_WIDTH,
            MIN_PANEL_WIDTH,
            MAX_RIGHT_PANEL_WIDTH,
        );
        self.panel_height = finite_clamp(
            self.panel_height,
            DEFAULT_PANEL_HEIGHT,
            MIN_PANEL_HEIGHT,
            MAX_PANEL_HEIGHT,
        );
        self
    }

    pub fn set_panel_width(&mut self, width: f32) {
        self.panel_width = finite_clamp(
            width,
            DEFAULT_PANEL_WIDTH,
            MIN_PANEL_WIDTH,
            MAX_RIGHT_PANEL_WIDTH,
        );
    }

    pub fn set_panel_height(&mut self, height: f32) {
        self.panel_height = finite_clamp(
            height,
            DEFAULT_PANEL_HEIGHT,
            MIN_PANEL_HEIGHT,
            MAX_PANEL_HEIGHT,
        );
    }
}

fn finite_clamp(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_PANEL_HEIGHT, DEFAULT_PANEL_WIDTH, DockPosition, LayoutPreferences,
    };

    #[test]
    fn new_preferences_start_with_one_hidden_bottom_panel() {
        let preferences = LayoutPreferences::default().normalized();
        assert_eq!(preferences.schema_version, 4);
        assert!(!preferences.panel_visible);
        assert!(!preferences.panel_expanded);
        assert_eq!(preferences.editing_studio_compact_layout, None);
        assert_eq!(preferences.panel_dock, DockPosition::Bottom);
        assert_eq!(preferences.panel_width, DEFAULT_PANEL_WIDTH);
        assert_eq!(preferences.panel_height, DEFAULT_PANEL_HEIGHT);
    }

    #[test]
    fn version_two_migration_keeps_terminal_position_visibility_and_size() {
        let old: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 2,
            "terminal_visible": true,
            "terminal_dock": "right",
            "terminal_right_width": 620.0,
            "terminal_height": 410.0,
            "utility_panel_height": 228.0,
            "right_panel_visible": true,
        }))
        .unwrap();
        let migrated = old.normalized();
        assert_eq!(migrated.schema_version, 4);
        assert!(!migrated.panel_expanded);
        assert_eq!(migrated.editing_studio_compact_layout, None);
        assert!(migrated.panel_visible);
        assert_eq!(migrated.panel_dock, DockPosition::Right);
        assert_eq!(migrated.panel_width, 620.0);
        assert_eq!(migrated.panel_height, 410.0);
    }

    #[test]
    fn version_one_bottom_terminal_migration_keeps_its_height_and_visibility() {
        let old: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "terminal_visible": true,
            "terminal_dock": "bottom",
            "terminal_right_width": 640.0,
            "terminal_height": 420.0,
        }))
        .unwrap();
        let migrated = old.normalized();
        assert!(migrated.panel_visible);
        assert_eq!(migrated.panel_dock, DockPosition::Bottom);
        assert_eq!(migrated.panel_width, 640.0);
        assert_eq!(migrated.panel_height, 420.0);
    }

    #[test]
    fn hidden_legacy_right_dock_does_not_open_an_empty_panel() {
        let old: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 2,
            "terminal_visible": true,
            "terminal_dock": "right",
            "right_panel_visible": false,
        }))
        .unwrap();
        assert!(!old.normalized().panel_visible);
    }

    #[test]
    fn a_visible_but_empty_legacy_right_dock_does_not_open_during_migration() {
        let old: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 2,
            "terminal_visible": false,
            "terminal_dock": "right",
            "right_panel_visible": true,
            "auxiliary_right_width": 410.0,
        }))
        .unwrap();
        let migrated = old.normalized();
        assert!(!migrated.panel_visible);
        assert_eq!(migrated.panel_dock, DockPosition::Right);
        assert_eq!(migrated.panel_width, 410.0);
    }

    #[test]
    fn version_four_settings_round_trip_without_legacy_keys() {
        let preferences = LayoutPreferences {
            panel_visible: true,
            panel_dock: DockPosition::Right,
            panel_expanded: true,
            editing_studio_compact_layout: Some(false),
            panel_width: 700.0,
            panel_height: 350.0,
            ..LayoutPreferences::default()
        };
        let value = serde_json::to_value(&preferences).unwrap();
        assert_eq!(value["schema_version"], 4);
        assert_eq!(value["panel_dock"], "right");
        assert_eq!(value["panel_expanded"], true);
        assert_eq!(value["editing_studio_compact_layout"], false);
        assert!(value.get("terminal_dock").is_none());
        assert!(value.get("navigation_visible").is_none());
        assert!(value.get("navigation_width").is_none());
        let restored: LayoutPreferences = serde_json::from_value(value).unwrap();
        assert_eq!(restored.panel_visible, preferences.panel_visible);
        assert_eq!(restored.panel_dock, preferences.panel_dock);
        assert_eq!(restored.panel_expanded, preferences.panel_expanded);
        assert_eq!(
            restored.editing_studio_compact_layout,
            preferences.editing_studio_compact_layout
        );
        assert_eq!(restored.panel_width, preferences.panel_width);
        assert_eq!(restored.panel_height, preferences.panel_height);

        let version_three: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 3,
            "panel_visible": true,
            "panel_dock": "bottom",
            "panel_expanded": true,
        }))
        .unwrap();
        let migrated = version_three.normalized();
        assert_eq!(migrated.schema_version, 4);
        assert!(migrated.panel_expanded);
        assert_eq!(migrated.editing_studio_compact_layout, None);

        let legacy: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "navigation_visible": true,
            "navigation_width": 270.0,
        }))
        .unwrap();
        assert!(legacy.navigation_visible);
        assert_eq!(legacy.navigation_width, 270.0);
    }

    #[test]
    fn shell_layout_preferences_round_trip_through_desktop_settings() {
        let root = std::env::temp_dir().join(format!(
            "track-layout-settings-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let preferences = LayoutPreferences {
            panel_visible: true,
            panel_dock: DockPosition::Right,
            panel_expanded: true,
            editing_studio_compact_layout: Some(true),
            panel_width: 680.0,
            panel_height: 390.0,
            ..LayoutPreferences::default()
        };
        let expected = serde_json::to_value(&preferences).unwrap();
        {
            let mut database = crate::storage::Database::open_at(&root).unwrap();
            database
                .set_setting_value(crate::layout::LAYOUT_SETTING_KEY, &expected)
                .unwrap();
        }
        let database = crate::storage::Database::open_at(&root).unwrap();
        let stored = database
            .setting_value(crate::layout::LAYOUT_SETTING_KEY)
            .unwrap()
            .unwrap();
        let restored: LayoutPreferences = serde_json::from_value(stored).unwrap();
        assert_eq!(serde_json::to_value(restored).unwrap(), expected);
        drop(database);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn panel_view_usage_round_trips_and_invalid_usage_does_not_discard_layout() {
        let preferences: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 3,
            "panel_visible": true,
            "panel_width": 640.0,
            "panel_view_usage": [4, "bad", -1, 8, 2, null, 3, 5]
        }))
        .unwrap();
        assert_eq!(preferences.panel_width, 640.0);
        assert_eq!(preferences.panel_view_usage, [4, 0, 8, 2, 0, 3, 5]);

        let malformed: LayoutPreferences = serde_json::from_value(serde_json::json!({
            "schema_version": 3,
            "panel_width": 620.0,
            "panel_view_usage": {"Journal": 99}
        }))
        .unwrap();
        assert_eq!(malformed.panel_width, 620.0);
        assert_eq!(malformed.panel_view_usage, [0; 7]);

        let round_trip: LayoutPreferences =
            serde_json::from_value(serde_json::to_value(&preferences).unwrap()).unwrap();
        assert_eq!(round_trip.panel_view_usage, preferences.panel_view_usage);
    }

    #[test]
    fn hidden_panel_cannot_restore_an_expanded_layout() {
        let preferences = LayoutPreferences {
            panel_visible: false,
            panel_expanded: true,
            ..LayoutPreferences::default()
        };
        assert!(!preferences.normalized().panel_expanded);
    }

    #[test]
    fn panel_dimensions_are_bounded_and_reject_non_finite_values() {
        let mut preferences = LayoutPreferences::default();
        preferences.set_panel_width(920.0);
        preferences.set_panel_height(80.0);
        let normalized = preferences.clone().normalized();
        assert_eq!(normalized.panel_width, 840.0);
        assert_eq!(normalized.panel_height, 170.0);
        preferences.set_panel_width(230.0);
        assert_eq!(preferences.panel_width, super::MIN_PANEL_WIDTH);
        preferences.set_panel_width(f32::NAN);
        preferences.set_panel_height(f32::INFINITY);
        assert_eq!(preferences.panel_width, DEFAULT_PANEL_WIDTH);
        assert_eq!(preferences.panel_height, DEFAULT_PANEL_HEIGHT);
    }
}
