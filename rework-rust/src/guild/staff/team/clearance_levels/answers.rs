//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLevel<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub color: Option<&'a str>,
    pub rank: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct LevelsAnswer<'a> {
    pub levels: Vec<ShownLevel<'a>>,
}

#[derive(Serialize)]
pub struct LevelAnswer<'a> {
    pub level: ShownLevel<'a>,
}

#[derive(Serialize)]
pub struct UpdateLevelAnswer<'a> {
    pub level: ShownLevel<'a>,
}
