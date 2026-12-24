//! Where a member stands on the scale of the warnings.
use runique::prelude::Serialize;

use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

const MOST_STEPS: i64 = 8;

/// As `components/staff/warn_meter.html` takes it.
#[derive(Serialize)]
pub struct Meter {
    count_label: String,
    title: String,
    tone: &'static str,
    steps: Vec<bool>,
}

impl Meter {
    pub fn of(count: i64, threshold: i64) -> Self {
        let steps = threshold.clamp(1, MOST_STEPS);
        let label = if count == 0 {
            text("sx_warn_none")
        } else if count >= steps {
            text("sx_warn_reached")
        } else {
            text_with("sx_warn_left", &[("n", &(steps - count).to_string())])
        };
        let count_label = format!("{count}/{steps}");
        Self {
            title: format!("{count_label} · {label}"),
            count_label,
            tone: match count {
                0 => "idle",
                _ if count >= steps => "danger",
                _ if count >= steps - 1 => "warning",
                _ => "notice",
            },
            steps: (0..steps).map(|step| step < count).collect(),
        }
    }
}
