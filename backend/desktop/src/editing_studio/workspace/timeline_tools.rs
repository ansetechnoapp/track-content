use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TimelineShareTarget {
    Range {
        start_us: i64,
        end_us: i64,
        #[serde(default)]
        track_ids: Option<Vec<String>>,
    },
    Clip {
        clip_id: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineShareContext {
    pub project_id: String,
    pub composition_id: String,
    pub composition_revision: u64,
    pub edit_revision: u64,
    pub fps_num: u32,
    pub fps_den: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineShareSnapshot {
    pub context: TimelineShareContext,
    pub targets: Vec<TimelineShareTarget>,
}

pub fn timeline_share_target_label(index: usize) -> String {
    let mut value = index.saturating_add(1);
    let mut label = Vec::new();
    while value > 0 {
        value -= 1;
        label.push((b'A' + (value % 26) as u8) as char);
        value /= 26;
    }
    label.iter().rev().collect()
}
