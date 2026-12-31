//! The bans lifted.
use runique::prelude::{LazyLock, serde_json::json};

use super::{now_ms, start};
use discord_shared::{
    checks::failures::Failed, module::Heard, sending::calls::tag_of,
    server::recent_bans::RecentBans,
};

static RECENT: LazyLock<RecentBans> = LazyLock::new(RecentBans::default);

pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let Some(ban) = RECENT.lifted(&heard.event) else {
        return Ok(());
    };
    let guild_id = ban.guild_id.to_string();
    start(heard, &guild_id, "sanction:revoked", || {
        json!({
            "guildId": guild_id,
            "targetId": ban.user.id.to_string(),
            "targetTag": tag_of(&ban.user),
            "moderatorId": "",
            "type": "UNBAN",
            "sanctionId": null,
            "timestamp": now_ms(),
        })
    })
    .await;
    Ok(())
}
