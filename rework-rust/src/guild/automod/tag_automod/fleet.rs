//! What the other servers using Kotbo think of a tag's server: how many of
//! them reported it after a wave, or block it by a rule of their own.
use runique::{prelude::*, utils::aliases::ADb};

use entities_protection::{tag_automod_rule as rule, tag_risk_report as report};

/// How many servers warn against each of `servers`. One that both reported and
/// blocks counts once; a block the bot set by itself after a wave doesn't count.
pub async fn warnings_about(db: &ADb, servers: &[&str]) -> Result<HashMap<String, usize>, DbErr> {
    if servers.is_empty() {
        return Ok(HashMap::new());
    }
    let reported = report::Entity::find()
        .select_only()
        .columns([report::Column::TagGuildId, report::Column::ReporterGuildId])
        .filter(report::Column::TagGuildId.is_in(servers.iter().copied()))
        .into_tuple::<(String, String)>()
        .all(db);
    let blocked = rule::Entity::find()
        .select_only()
        .columns([rule::Column::TargetGuildId, rule::Column::GuildId])
        .filter(rule::Column::TargetGuildId.is_in(servers.iter().copied()))
        .filter(rule::Column::TargetType.eq("SERVER"))
        .filter(rule::Column::Effect.eq("BLOCK"))
        .filter(rule::Column::Enabled.eq(true))
        .filter(rule::Column::Source.ne("WAVE"))
        .into_tuple::<(Option<String>, String)>()
        .all(db);
    let (reported, blocked) = tokio::try_join!(reported, blocked)?;

    let blocked = blocked
        .into_iter()
        .filter_map(|(server, by)| Some((server?, by)));
    let warned: HashSet<(String, String)> = reported.into_iter().chain(blocked).collect();
    let mut warnings = HashMap::new();
    for (server, _) in warned {
        *warnings.entry(server).or_default() += 1;
    }
    Ok(warnings)
}
