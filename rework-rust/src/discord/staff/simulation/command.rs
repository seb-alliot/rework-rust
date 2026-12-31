//! `/simulation`: lists the scenarios, starts one, stops the one under way
//! (`apps/bot/src/commands/admin/simulation.ts`).
use runique::{prelude::*, translation::Lang};

use base_discord::requests::messages::Message;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{CommandCall, Suggestion},
};
use entities_team::simulation_scenario::{self as scenario, Model as Scenario};
use guild_core::network::data_server;

use super::sessions::{self, Start};

const LONGEST: usize = 1900;
/// Discord takes no more suggestions, nor longer ones.
const MOST_SUGGESTED: usize = 25;
const LONGEST_SUGGESTED: usize = 100;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let answer = match call.path().as_slice() {
        ["list"] => list(call, guild_id).await?,
        ["stop"] => {
            let was_running = sessions::stop(call, guild_id).await?;
            let told = if was_running {
                "sim_stopped"
            } else {
                "sim_no_session"
            };
            said(call.lang, told)
        }
        ["start"] => start(call, guild_id).await?,
        _ => return Ok(()),
    };
    call.edit_answer(&Message::text(answer)).await
}

async fn start(call: &CommandCall, guild_id: &str) -> Result<String, Failed> {
    let scenario_id = call.text("scenario").unwrap_or_default();
    Ok(match sessions::start(call, guild_id, scenario_id).await? {
        Start::Done => said(call.lang, "sim_started"),
        Start::Refused(why) => format!("❌ {}", said(call.lang, &format!("x9_sim_err_{why}"))),
    })
}

async fn list(call: &CommandCall, guild_id: &str) -> Result<String, Failed> {
    let scenarios = playable(&call.engine.db, guild_id).await?;
    if scenarios.is_empty() {
        return Ok(said(call.lang, "sim_list_empty"));
    }
    let lines: Vec<String> = scenarios
        .iter()
        .map(|scenario| {
            let steps = scenario.steps.as_array().map_or(0, Vec::len);
            let values = [
                ("title", scenario.title.as_str()),
                ("difficulty", &difficulty(call.lang, scenario)),
                ("steps", &steps.to_string()),
            ];
            said_with(call.lang, "sim_list_line", &values)
        })
        .collect();
    Ok(cut_text(&lines.join("\n"), LONGEST).to_string())
}

/// The scenarios that can be started, the last changed first.
async fn playable(db: &ADb, guild_id: &str) -> Result<Vec<Scenario>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(scenario::Entity => GuildId eq data_id, Enabled eq true, desc UpdatedAt)
        .all(db)
        .await
}

fn difficulty(lang: Lang, scenario: &Scenario) -> String {
    let name = match scenario.difficulty.as_str() {
        "EASY" => "sim_difficulty_easy",
        "MEDIUM" => "sim_difficulty_medium",
        "HARD" => "sim_difficulty_hard",
        other => return other.to_owned(),
    };
    said(lang, name)
}

/// The scenarios whose title holds what is typed.
pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let (Some((_, typed)), Some(guild_id)) = (call.typed(), &call.guild_id) else {
        return Ok(());
    };
    let typed = typed.to_lowercase();
    let scenarios = playable(&call.engine.db, guild_id).await?;
    let suggested: Vec<Suggestion> = scenarios
        .into_iter()
        .filter(|scenario| scenario.title.to_lowercase().contains(&typed))
        .take(MOST_SUGGESTED)
        .map(|scenario| {
            let name = format!("{} ({})", scenario.title, difficulty(call.lang, &scenario));
            Suggestion {
                name: cut_text(&name, LONGEST_SUGGESTED).to_string(),
                value: scenario.id,
            }
        })
        .collect();
    call.suggest(&suggested).await
}
