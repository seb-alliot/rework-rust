//! How long the messages are kept.

pub struct Retention {
    /// Its texts are `onb_logs_retention_<key>`.
    pub key: &'static str,
    pub days: u32,
    pub icon: &'static str,
}

pub static RETENTIONS: [Retention; 3] = [
    Retention {
        key: "short",
        days: 7,
        icon: "clock",
    },
    Retention {
        key: "standard",
        days: 30,
        icon: "calendar",
    },
    Retention {
        key: "long",
        days: 90,
        icon: "archive",
    },
];

/// The one named `key`, else the usual one.
pub fn retention(key: &str) -> &'static Retention {
    let named = RETENTIONS.iter().find(|retention| retention.key == key);
    named.unwrap_or(&RETENTIONS[1])
}
