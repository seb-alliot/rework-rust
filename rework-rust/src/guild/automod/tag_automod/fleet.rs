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
    let reported = search!(report::Entity => TagGuildId in (servers))
        .into_select()
        .select_only()
        .columns([report::Column::TagGuildId, report::Column::ReporterGuildId])
        .into_tuple::<(String, String)>()
        .all(db);
    let blocked = search!(rule::Entity =>
        TargetGuildId in (servers),
        TargetType eq "SERVER",
        Effect eq "BLOCK",
        Enabled eq true,
        Source ne "WAVE")
    .into_select()
    .select_only()
    .columns([rule::Column::TargetGuildId, rule::Column::GuildId])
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
