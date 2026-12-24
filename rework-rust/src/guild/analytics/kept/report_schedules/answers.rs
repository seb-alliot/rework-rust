//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSchedule<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub frequency: &'a str,
    pub weekday: i32,
    pub month_day: i32,
    pub hour: i32,
    pub channel_id: Option<&'a str>,
    pub user_ids: &'a [String],
    pub sections: &'a [String],
    pub enabled: bool,
    pub next_run_at: String,
    pub last_sent_at: Option<String>,
    pub created_by_id: &'a str,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct SchedulesAnswer<'a> {
    pub schedules: Vec<ShownSchedule<'a>>,
}
