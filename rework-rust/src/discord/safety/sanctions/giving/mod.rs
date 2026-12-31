//! Giving a sanction, whether it was typed or filled in a form: who may be reached, the
//! sanction itself, and what the moderator is told of it.
mod kept_on_server;
mod progressive;
mod sent_away;

use runique::{chrono::TimeDelta, prelude::ADb};

use base_discord::{
    requests::messages::Embed,
    rights::reach::{BotReach, top_role},
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use discord_shared::{screens::embeds, sending::calls::Call};
use entities_sanctions::sanction::{self, SanctionType};
use guild_moderation::{
    applied_sanctions::{Deed, Order, Person, Reach, apply, cleanup, duration},
    ban_appeals::before_leaving,
    bot_texts,
};

pub use self::{
    kept_on_server::{jail, release, time_out, warn},
    progressive::progressive,
    sent_away::{add_duration, ban, kick, softban},
};
use crate::stopped::Stopped;

/// Whom a moderator wants to sanction, and why.
pub struct Asked<'a> {
    pub call: &'a Call,
    pub guild_id: &'a str,
    pub target: Person,
    /// `None` when they aren't on the server.
    pub member: Option<Member>,
    pub moderator: Person,
    pub reason: String,
    /// Whether the moderator wants the invitations of the member removed.
    pub removes_invitations: bool,
}

/// What the moderator is told once it is done.
pub struct Done {
    pub embed: Embed,
    /// Whether it is in the record, where its report waits for them.
    pub is_recorded: bool,
}

impl<'a> Asked<'a> {
    pub async fn of(
        call: &'a Call,
        guild_id: &'a str,
        target: Person,
        reason: &str,
        removes_invitations: bool,
    ) -> Result<Self, Stopped> {
        Ok(Self {
            call,
            guild_id,
            member: server::ask_member(guild_id, &target.id).await?,
            target,
            moderator: Person::new(call.user_id.as_str(), call.user_tag()),
            reason: reason.to_string(),
            removes_invitations,
        })
    }

    fn db(&self) -> &ADb {
        &self.call.engine.db
    }

    pub fn said(&self, key: &str, values: &[(&str, &str)]) -> String {
        bot_texts::said(self.call.lang, key, values)
    }

    pub fn refused(&self, title: &'static str, why: &str) -> Stopped {
        Stopped::refused(self.call.lang, title, why)
    }

    pub fn is_oneself(&self) -> bool {
        self.target.id == self.call.user_id
    }

    pub async fn is_the_bot(&self) -> Result<bool, Stopped> {
        Ok(server::bot_id().await? == self.target.id)
    }

    /// Whether the member is as high as the moderator, who doesn't own the server.
    pub async fn is_out_of_reach(&self) -> Result<bool, Stopped> {
        let server = server::server(self.guild_id).await?;
        let (Some(server), Some(target), Some(moderator)) = (
            (*server).as_ref(),
            &self.member,
            self.call.described_member(),
        ) else {
            return Ok(false);
        };
        let height = |member: &Member| top_role(server, member).map(|role| role.position);
        Ok(!server.belongs_to(&self.call.user_id) && height(target) >= height(&moderator))
    }

    /// Refuses, for the reason `absent`, when the member isn't there; for `out_of_reach`
    /// when the bot can't do it to them.
    async fn must_be_here(
        &self,
        can: fn(&BotReach, &Member) -> bool,
        absent: &str,
        out_of_reach: &str,
    ) -> Result<(), Stopped> {
        let Some(member) = &self.member else {
            return Err(self.refused("b1_member_not_found", absent));
        };
        if can(&BotReach::on(self.guild_id).await?, member) {
            Ok(())
        } else {
            Err(self.refused("b1_action_impossible", out_of_reach))
        }
    }

    pub async fn must_be_kickable(&self) -> Result<(), Stopped> {
        let absent = "b1_member_must_be_present_kick";
        self.must_be_here(BotReach::may_kick, absent, "b1_cannot_kick_member")
            .await
    }

    /// Somebody who isn't on the server can always be banned.
    pub async fn must_be_bannable(&self, out_of_reach: &str) -> Result<(), Stopped> {
        if self.may_be_banned().await? {
            Ok(())
        } else {
            Err(self.refused("b1_action_impossible", out_of_reach))
        }
    }

    async fn may_be_banned(&self) -> Result<bool, Stopped> {
        Ok(match &self.member {
            Some(member) => BotReach::on(self.guild_id).await?.may_ban(member),
            None => true,
        })
    }

    pub fn duration(&self, written: &str) -> Result<TimeDelta, Stopped> {
        duration::read(written).ok_or_else(|| {
            let help = self.said("b1_duration_help", &[]);
            Stopped::Refused {
                title: "b1_invalid_duration_title",
                why: self.said("b1_invalid_duration_desc", &[("help", &help)]),
            }
        })
    }

    /// Tells the member how to contest a sanction of this `kind`, before it makes them leave.
    pub async fn tell_before(&self, kind: SanctionType) {
        before_leaving::tell(self.db(), self.guild_id, &self.target.id, &kind).await;
    }

    fn order(&self) -> Order<'_> {
        Order {
            guild_id: self.guild_id,
            target: &self.target,
            moderator: &self.moderator,
            reason: &self.reason,
            reason_on_discord: None,
            evidence_links: &[],
            reach: Reach::Everywhere,
        }
    }

    /// `None` when it is done but couldn't be written in the record.
    pub async fn give(
        &self,
        deed: Deed,
        reason_on_discord: Option<&str>,
    ) -> Result<Option<sanction::Model>, Failure> {
        let order = Order {
            reason_on_discord,
            ..self.order()
        };
        apply(self.db(), order, deed).await
    }

    /// An embed that says it is done, under the texts `title` and `description`, `about`
    /// being for the second.
    pub async fn success(&self, title: &str, description: &str, about: &[(&str, &str)]) -> Embed {
        let description = self.said(description, about);
        embeds::success(self.call.lang, &self.said(title, &[]), description).await
    }

    pub fn mention(&self) -> String {
        format!("<@{}>", self.target.id)
    }

    /// One more line of `embed`, under the text `name`.
    fn add(&self, embed: &mut Embed, name: &str, value: String, is_beside: bool) {
        embed.fields.push((self.said(name, &[]), value, is_beside));
    }

    pub fn add_reason(&self, embed: &mut Embed) {
        self.add(embed, "b1_reason", self.reason.clone(), false);
    }

    /// Once Discord did it, a record that couldn't be written isn't a sanction that failed:
    /// the moderator would give it twice.
    pub fn add_not_recorded(&self, embed: &mut Embed) {
        let why = self.said("b1_record_failed_desc", &[]);
        self.add(embed, "b1_record_failed_title", why, false);
    }

    fn add_id(&self, embed: &mut Embed, given: Option<&sanction::Model>) {
        match given {
            Some(given) => self.add(embed, "b1_sanction_id", given.id.clone(), false),
            None => self.add_not_recorded(embed),
        }
    }

    /// Cleans up after the sanction, and says what was removed.
    async fn clean_up(&self, embed: &mut Embed, kind: SanctionType) {
        let wanted = self.removes_invitations;
        let user_id = &self.target.id;
        let removed = cleanup::after(self.db(), self.guild_id, user_id, &kind, wanted).await;
        if wanted || removed.invitations > 0 {
            let count = removed.invitations.to_string();
            self.add(embed, "b1_invites_deleted", count, true);
        }
        if removed.messages > 0 {
            let count = removed.messages.to_string();
            self.add(embed, "b1_messages_deleted", count, true);
        }
    }
}
