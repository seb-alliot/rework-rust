//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;

#[derive(Serialize)]
pub struct ShownSignup {
    pub month: String,
    pub count: usize,
}

#[derive(Serialize)]
pub struct ListedGift {
    pub id: String,
    pub name: String,
    pub emoji: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BirthdaysAnswer<'a> {
    pub config: ShownSettings<'a>,
    pub role_manageable: Option<bool>,
    pub total: i64,
    pub gift_items: Vec<ListedGift>,
    pub member_count: Option<i64>,
    pub stats: BirthdaysStats,
    pub upcoming: Vec<ListedBirthday<'a>>,
}

#[derive(Serialize)]
pub struct BirthdaysStats {
    pub signups: Vec<ShownSignup>,
    pub visible: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedBirthday<'a> {
    pub user_id: &'a str,
    pub day: i32,
    pub month: i32,
    pub in_days: i64,
    pub display_name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
}

/// How the birthdays are celebrated.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub channel_id: Option<&'a str>,
    pub role_id: Option<&'a str>,
    pub message: Option<&'a str>,
    pub extra_messages: &'a [String],
    pub group_message: Option<&'a str>,
    pub announce_hour: i32,
    pub embed_enabled: bool,
    pub embed_color: Option<&'a str>,
    pub image_url: Option<&'a str>,
    pub wish_button: bool,
    pub dm_enabled: bool,
    pub dm_message: Option<&'a str>,
    pub reminder_channel_id: Option<&'a str>,
    pub calendar_channel_id: Option<&'a str>,
    pub gift_coins: i32,
    pub gift_xp: i32,
    pub gift_xp_boost: f64,
    pub gift_role_id: Option<&'a str>,
    pub gift_item_id: Option<&'a str>,
    pub member_gifts: bool,
}
