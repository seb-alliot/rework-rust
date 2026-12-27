//! How often a task is usually done.
pub const DAILY: &str = "0 0 * * *";

/// The usual paces: the cron expression that means each, and its name.
pub const PACES: [(&str, &str); 4] = [
    ("0 * * * *", "schedules_freq_hourly"),
    (DAILY, "schedules_freq_daily"),
    ("0 0 * * 0", "schedules_freq_weekly"),
    ("0 0 1 * *", "schedules_freq_monthly"),
];
