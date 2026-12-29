//! What is already there when the server closes: its rules are changed, never replaced, and
//! the exceptions the staff made for other roles stay.
use runique::{prelude::*, translation::tf};

use super::{
    Laying,
    rules::{BOT_WRITES, READS, WRITES},
};
use crate::{
    plan::{self, Audience, Kind},
    told,
};
use base_database::db::{create_or_change, now};
use base_discord::{
    DiscordError,
    requests::changes::Target,
    rights::permissions::VIEW_CHANNEL,
    server_content::{
        channel_rules::{self, RuleChange},
        channels::{self, Found},
    },
};
use base_web::response::Failure;
use entities_protection::raid_protection_config as raid;
use entities_servers::welcome_config;
use guild_welcome::messages::settings_of;

const SEES: RuleChange = RuleChange {
    allow: VIEW_CHANNEL,
    deny: 0,
    unset: 0,
};

impl Laying<'_> {
    /// Leaves the channel of the rules to the bot alone. Only that one: any other the staff
    /// pointed out may be where the members talk.
    pub(super) async fn silence(&mut self, channel: &Found) {
        let everyone = RuleChange {
            allow: READS,
            deny: WRITES,
            unset: 0,
        };
        let bot = RuleChange {
            allow: BOT_WRITES,
            ..RuleChange::default()
        };
        let changes = [
            (Target::Role(self.guild_id()), everyone),
            (Target::Member(&self.bot_id), bot),
        ];
        if let Err(error) = self.change_rules(channel, &changes).await {
            let why = [channel.name.clone(), told(error.into())];
            let warning = tf("api.server_template_warn_read_only", &why);
            self.laid.warnings.push(warning);
        }
    }

    async fn change_rules(
        &self,
        channel: &Found,
        changes: &[(Target<'_>, RuleChange)],
    ) -> Result<(), DiscordError> {
        for (target, change) in changes {
            let now = channel.rule_of(target.id());
            let reason = &self.asked.reason;
            channel_rules::change(&channel.id, *target, now, *change, reason).await?;
        }
        Ok(())
    }

    /// Closes to everyone, and opens to the members, the channels that were already there:
    /// one left open would undo the closing of the server. Who writes there doesn't change.
    pub(super) async fn close_what_was_there(&mut self) -> Result<(), Failure> {
        let Some(member) = self.member_role.clone() else {
            return Ok(());
        };
        // The staff, the captcha and the rules each have their own public.
        let of_members = |key: &str| {
            plan::find(key).is_some_and(|item| {
                item.audience == Audience::Member && !matches!(item.kind, Kind::Role | Kind::Module)
            })
        };
        let items = self.laid.items.iter();
        let already = items.filter(|item| !item.created && of_members(item.key));
        let already: Vec<_> = already.map(|item| (item.key, item.id.clone())).collect();
        for (key, id) in already {
            let Some(channel) = channels::read(&id).await? else {
                continue;
            };
            let closed = RuleChange {
                deny: VIEW_CHANNEL,
                ..RuleChange::default()
            };
            let mut changes = vec![
                // The bot first: closed to everyone, it couldn't change the rest.
                (Target::Member(&self.bot_id), SEES),
                (Target::Role(&member), SEES),
                (Target::Role(self.guild_id()), closed),
            ];
            // The welcome is for the newcomer it names.
            if key == "welcome.welcome"
                && let Some(unverified) = &self.unverified_role
            {
                changes.insert(1, (Target::Role(unverified), SEES));
            }
            if let Err(error) = self.change_rules(&channel, &changes).await {
                let why = [channel.name.clone(), told(error.into())];
                let warning = tf("api.server_template_warn_not_closed", &why);
                self.laid.warnings.push(warning);
            }
        }
        Ok(())
    }

    /// Who gives the member role: the captcha once passed or, without it, the welcome
    /// module on arrival.
    pub(super) async fn choose_arrival_role(&mut self) -> Result<(), Failure> {
        let Some(member) = self.member_role.clone() else {
            return Ok(());
        };
        let db = &self.engine.db;
        let settings = settings_of(db, self.guild_id()).await?;
        let on_arrival = settings.join_role_id.filter(|id| !id.is_empty());
        if self.has("captcha.category") {
            // Given on arrival, it would spare them the captcha.
            if on_arrival.as_ref() == Some(&member) {
                self.give_on_arrival(None).await?;
            }
            return Ok(());
        }
        raid::Entity::update_many()
            .col_expr(raid::Column::CaptchaEnabled, Expr::value(false))
            .col_expr(raid::Column::UpdatedAt, Expr::value(now()))
            .filter(raid::Column::GuildId.eq(self.guild_id()))
            .filter(raid::Column::CaptchaEnabled.eq(true))
            .exec(db)
            .await?;
        match on_arrival {
            None => self.give_on_arrival(Some(member)).await?,
            Some(other) if other != member => {
                // Their choice stays, but nobody would ever get the member role.
                let name = self.role_name(&other).await?.unwrap_or(other);
                let names = [name, self.name_of("role.member")];
                let warning = tf("api.server_template_warn_arrival_role", &names);
                self.laid.warnings.push(warning);
            }
            Some(_) => {}
        }
        Ok(())
    }

    async fn give_on_arrival(&self, role_id: Option<String>) -> Result<(), DbErr> {
        let row = welcome_config::ActiveModel {
            guild_id: Set(self.guild_id().to_string()),
            join_role_id: Set(role_id),
            ..Default::default()
        };
        let key = [welcome_config::Column::GuildId];
        create_or_change(&self.engine.db, row, &key).await?;
        Ok(())
    }
}
