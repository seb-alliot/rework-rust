//! The messages `PUT /welcome-thread/steps` sends: those of the thread, in their order.
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use super::bad_request;
use base_web::response::Failure;
use base_writing::sent_values::{cut_text, number, text};
use entities_servers::welcome_thread_step::ActiveModel;

const MOST: usize = 20;
const LONGEST: usize = 2000;
/// In milliseconds, before a message is sent.
const USUAL_DELAY: i32 = 3000;
const LEAST_DELAY: i32 = 250;
const LONGEST_DELAY: i32 = 120_000;

/// The rows of the server `guild_id`, or why they can't be saved.
pub fn rows(sent: &Value, guild_id: &str) -> Result<Vec<ActiveModel>, Failure> {
    let Some(steps) = sent["steps"].as_array() else {
        return Err(bad_request("api.welcome_thread_steps_expected"));
    };
    if steps.len() > MOST {
        let why = tf("api.welcome_thread_steps_limit", &[&MOST]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let rows = (0..).zip(steps).map(|(order, step)| {
        let part = |name: &str| text(step.get(name));
        let or_none = |name: &str| {
            let text = Some(part(name)).filter(|text| !text.is_empty());
            text.map(str::to_string)
        };
        let content = part("content");
        let role_menu_id = or_none("roleMenuId");
        if content.is_empty() && role_menu_id.is_none() {
            return Err(bad_request("api.welcome_thread_step_empty"));
        }
        Ok(ActiveModel {
            // Rows written together get no id of their own.
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            order: Set(order),
            content: Set(cut_text(content, LONGEST).to_string()),
            name: Set(or_none("name")),
            avatar_url: Set(or_none("avatarUrl")),
            delay_ms: Set(delay(&step["delayMs"])),
            role_menu_id: Set(role_menu_id),
        })
    });
    rows.collect()
}

fn delay(sent: &Value) -> i32 {
    if sent.is_null() {
        return USUAL_DELAY;
    }
    let limits = (f64::from(LEAST_DELAY), f64::from(LONGEST_DELAY));
    number(Some(sent)).map_or(LEAST_DELAY, |delay| {
        delay.round().clamp(limits.0, limits.1) as i32
    })
}
