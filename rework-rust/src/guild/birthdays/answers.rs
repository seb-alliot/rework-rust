//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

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
    pub config: Value,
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
