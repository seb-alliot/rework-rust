//! `/evaluations`: a member of the staff reads theirs or a colleague's; the administrators
//! make one, or read those of everyone (`apps/bot/src/commands/admin/evaluations.ts`).
use runique::prelude::*;

use base_discord::{
    requests::messages::Message,
    rights::permissions::ADMINISTRATOR,
    server_content::{emojis::Emojis, server},
};
use discord_shared::{
    checks::failures::Failed, language::said, screens::panels::refusal,
    sending::calls::CommandCall, server::servers::team_server,
};
use entities_team::staff_member;
use guild_staff::evaluation::{
    evaluations::{Overview, of_member},
    new_evaluations::evaluate_one,
};
use guild_staff_file::{Team, line_of};

use crate::shown;

const USUAL_DAYS: i64 = 30;
/// The grades that make evaluations without being administrators on Discord.
const IN_CHARGE: [&str; 2] = ["ADMIN", "OWNER"];

/// Who typed the command, for the server of the team.
struct Author {
    line: Option<staff_member::Model>,
    /// Being an administrator of the staff's own server gives nothing here.
    is_admin: bool,
}

impl Author {
    async fn of(call: &CommandCall, guild_id: &str) -> Result<Self, Failed> {
        let team = Team::of(&call.engine, guild_id).await;
        Ok(Self {
            line: line_of(&team, &call.user_id).await?,
            is_admin: administers(guild_id, &call.user_id).await?,
        })
    }

    fn is_in_charge(&self) -> bool {
        let grade = self.line.as_ref().map(|line| line.grade.as_str());
        self.is_admin || grade.is_some_and(|grade| IN_CHARGE.contains(&grade))
    }
}

async fn administers(guild_id: &str, user_id: &str) -> Result<bool, Failed> {
    let server = server::server(guild_id).await?;
    let Some(server) = server.as_ref() else {
        return Ok(false);
    };
    if server.belongs_to(user_id) {
        return Ok(true);
    }
    let member = server::ask_member(guild_id, user_id).await?;
    Ok(member.is_some_and(|member| server.grants(&member, ADMINISTRATOR)))
}

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let guild_id = team_server(&call.engine, guild_id).await?;
    let author = Author::of(call, &guild_id).await?;
    let emojis = Emojis::of_discord().await;
    let answer = match call.path().as_slice() {
        ["me"] | ["check"] if author.line.is_none() && !author.is_admin => {
            refused(call, &emojis, "access_denied_staff_only")
        }
        ["me"] | ["check"] => read_one(call, &emojis, &guild_id).await?,
        ["generate"] if !author.is_in_charge() => refused(call, &emojis, "admin_only_generate"),
        ["generate"] => make(call, &emojis, &guild_id).await?,
        ["overview"] if !author.is_in_charge() => refused(call, &emojis, "admin_only_overview"),
        ["overview"] => {
            let overview = Overview::of(&call.engine.db, &guild_id).await?;
            shown::overview(call.lang, &emojis, &overview)
        }
        _ => return Ok(()),
    };
    call.edit_answer(&answer).await
}

fn refused(call: &CommandCall, emojis: &Emojis, why: &str) -> Message {
    let word = |name: &str| said(call.lang, &format!("c2_evaluations_{name}"));
    refusal(emojis, &word("access_denied_title"), &word(why))
}

async fn read_one(call: &CommandCall, emojis: &Emojis, guild_id: &str) -> Result<Message, Failed> {
    let chosen = call.member("membre");
    let user = chosen.map_or(&call.user, |chosen| chosen.user);
    let evaluations = of_member(&call.engine.db, guild_id, &user.id.to_string()).await?;
    Ok(shown::member(call.lang, emojis, user, &evaluations))
}

async fn make(call: &CommandCall, emojis: &Emojis, guild_id: &str) -> Result<Message, Failed> {
    let chosen = call.member("membre");
    let user = chosen.map_or(&call.user, |chosen| chosen.user);
    let days = call.integer("periode").unwrap_or(USUAL_DAYS);
    let made = evaluate_one(&call.engine.db, guild_id, &user.id.to_string(), days).await?;
    Ok(shown::made(call.lang, emojis, &user.name, days, &made))
}
