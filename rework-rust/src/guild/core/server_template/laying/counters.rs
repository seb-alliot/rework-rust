//! Voice channels whose name counts the members, and who is online.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::{Laying, making::Wanted};
use base_bot::told::after_write::{SERVER_COUNTERS, tell_bot};
use base_discord::server_content::server;
use base_web::response::Failure;
use entities_servers::guild;

impl Laying<'_> {
    pub(super) async fn make_counters(&mut self) -> Result<(), Failure> {
        if !self.has("stats.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let rules = self.rules().seen_by_members(None);
        let parent_id = self.category("stats.category", None, rules).await?;
        let server = server::server(self.guild_id()).await?;
        let counted = (*server).as_ref();
        let members = counted.and_then(|server| server.member_count);
        let online = counted.and_then(|server| server.presence_count);

        let mut config = match self.settings.stats_config.take() {
            Some(Value::Object(config)) => config,
            _ => Map::new(),
        };
        if self.has("stats.members") {
            let id = self.counter("stats.members", members, &parent_id).await?;
            config.insert("memberChannelId".to_string(), id.into());
            config.insert("memberEnabled".to_string(), true.into());
            let template = self.name_of("stats.members");
            config.insert("memberTemplate".to_string(), template.into());
        }
        if self.has("stats.online") {
            let id = self.counter("stats.online", online, &parent_id).await?;
            let online = json!({
                "enabled": true,
                "type": "online",
                "channelId": id,
                "channelType": "voice",
                "template": self.name_of("stats.online"),
            });
            let mut others = match config.remove("customStats") {
                Some(Value::Array(others)) => others,
                _ => Vec::new(),
            };
            others.retain(|counter| counter["type"] != "online");
            others.push(online);
            config.insert("customStats".to_string(), others.into());
        }
        let changes = guild::ActiveModel {
            stats_enabled: Set(true),
            stats_config: Set(Some(Value::Object(config))),
            ..Default::default()
        };
        self.save(changes).await?;
        // The page of the counters is one of its own.
        self.turn_on("auto_thread").await?;
        tell_bot(self.guild_id(), SERVER_COUNTERS);
        Ok(())
    }

    /// Already with its number: the bot only comes round every ten minutes.
    async fn counter(
        &mut self,
        key: &'static str,
        count: Option<i64>,
        parent_id: &str,
    ) -> Result<String, Failure> {
        let count = count.unwrap_or(0).to_string();
        let wanted = Wanted {
            parent_id: Some(parent_id.to_string()),
            rules: Some(self.rules().members_see_a_counter()),
            name: Some(self.name_of(key).replace("{count}", &count)),
            ..Wanted::default()
        };
        Ok(self.channel(key, None, wanted).await?.channel.id)
    }
}
