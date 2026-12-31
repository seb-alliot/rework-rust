//! Everything a case shows of a member, their linked accounts with them.
// Bot: memberCaseService.ts, `fetchGuildUserContext`.
use runique::prelude::*;

use super::groups::{self, Given};
use crate::{history::shown::counted, ink::Ink};
use base_discord::{
    members::bans,
    server_content::server::{self, Member, Server, User},
};
use base_discord_people::identities::{account_avatar, account_banner, avatar_of};
use base_writing::{format::created_at_of_id, sent_values::date_in};
use entities_sanctions::sanction::{Entity, SanctionType};
use entities_servers::member_profile as profile;
use guild_core::network::{data_server, data_server_of};
use guild_members::member_file::case::elsewhere::{self, Sanctions as Elsewhere};
use guild_moderation::applied_sanctions::linked_accounts::accounts_of;

/// A card that can be revoked takes three components, and Discord takes forty in a message.
const PER_PAGE: u64 = 4;
const AVATAR: u16 = 256;
const BANNER: u16 = 1024;

pub struct Case {
    pub guild_id: String,
    pub user_id: String,
    pub server: Arc<Option<Server>>,
    /// `None` when Discord doesn't know the account, or doesn't answer.
    pub account: Option<User>,
    /// `None` when they aren't on the server.
    pub member: Option<Member>,
    pub profile: Option<profile::Model>,
    pub is_banned: bool,
    /// Those of the page.
    pub sanctions: Vec<Given>,
    pub total: u64,
    pub by_kind: Vec<(SanctionType, i64)>,
    /// `None` when it couldn't be read.
    pub elsewhere: Option<Elsewhere>,
    /// The other accounts of the member.
    pub linked: Vec<String>,
    /// From 0.
    pub page: u64,
    /// One at least.
    pub pages: u64,
    pub ink: Ink,
}

impl Case {
    /// The page `page` of the sanctions, or the last one when there are fewer.
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        user_id: &str,
        page: u64,
        ink: Ink,
    ) -> Result<Self, DbErr> {
        let links_id = data_server(db, guild_id).await;
        let data_id = data_server_of(db, guild_id, Entity).await;
        let accounts = accounts_of(db, &links_id, user_id).await?;
        let on_discord = async {
            tokio::join!(
                server::server(guild_id),
                server::ask_user(user_id),
                server::ask_member(guild_id, user_id),
                bans::of(guild_id, user_id),
            )
        };
        let in_database = async {
            let of_accounts = accounts.as_slice();
            tokio::try_join!(
                search!(profile::Entity => GuildId eq links_id.as_str(), UserId eq user_id)
                    .first(db),
                search!(Entity => GuildId eq data_id.as_str(), TargetUserId in (of_accounts))
                    .count(db),
                counted(db, guild_id, &data_id, of_accounts),
            )
        };
        let ((server, account, member, ban), found, elsewhere) = tokio::join!(
            on_discord,
            in_database,
            elsewhere::sanctions(db, guild_id, &accounts),
        );
        let (profile, total, by_kind) = found?;
        let elsewhere = elsewhere.inspect_err(|error| {
            tracing::error!(%error, guild_id, "sanctions des autres serveurs illisibles");
        });

        let pages = total.div_ceil(PER_PAGE).max(1);
        let page = page.min(pages - 1);
        let of_accounts = accounts.as_slice();
        let sanctions = search!(Entity =>
            GuildId eq data_id.as_str(), TargetUserId in (of_accounts), desc CreatedAt)
        .into_select()
        .offset(page * PER_PAGE)
        .limit(PER_PAGE)
        .all(db)
        .await?;
        let others = accounts.iter().filter(|id| *id != user_id);
        Ok(Self {
            guild_id: guild_id.to_string(),
            user_id: user_id.to_string(),
            // Without Discord, the case shows what the database knows.
            server: server.unwrap_or_else(|_| Arc::new(None)),
            account: account.ok().flatten(),
            member: member.ok().flatten(),
            profile,
            is_banned: matches!(ban, Ok(Some(_))),
            sanctions: groups::folded(sanctions),
            total,
            by_kind,
            elsewhere: elsewhere.ok(),
            linked: others.cloned().collect(),
            page,
            pages,
            ink,
        })
    }

    pub fn username(&self) -> String {
        let kept = || self.profile.as_ref()?.username.clone();
        let live = self
            .account
            .as_ref()
            .map(|account| account.username.clone());
        live.or_else(kept)
            .or_else(|| Some(self.member.as_ref()?.user.username.clone()))
            .unwrap_or_else(|| self.ink.say("y4_memberCase_unknown_lc", &[]))
    }

    pub fn global_name(&self) -> String {
        let live = self
            .account
            .as_ref()
            .and_then(|account| account.global_name.clone());
        live.or_else(|| self.profile.as_ref()?.global_name.clone())
            .or_else(|| self.member.as_ref()?.user.global_name.clone())
            .unwrap_or_else(|| self.username())
    }

    /// The name the server sees.
    pub fn shown_name(&self) -> String {
        let live = self
            .member
            .as_ref()
            .map(|member| member.shown_name().to_string());
        live.or_else(|| self.profile.as_ref()?.display_name.clone())
            .unwrap_or_else(|| self.global_name())
    }

    pub fn tag(&self) -> String {
        let live = self.account.as_ref().map(User::tag);
        live.or_else(|| self.profile.as_ref()?.user_tag.clone())
            .or_else(|| Some(self.member.as_ref()?.user.tag()))
            .unwrap_or_else(|| {
                let id = [("id", self.user_id.as_str())];
                self.ink.say("y4_memberCase_user_fallback", &id)
            })
    }

    /// `None` for who never chose a picture.
    pub fn avatar(&self) -> Option<String> {
        let member = self.member.as_ref();
        member
            .and_then(|member| avatar_of(&self.guild_id, member, AVATAR))
            .or_else(|| account_avatar(self.account.as_ref()?, AVATAR))
            .or_else(|| self.profile.as_ref()?.avatar_url.clone())
    }

    pub fn banner(&self) -> Option<String> {
        let live = self.account.as_ref();
        live.and_then(|account| account_banner(account, BANNER))
            .or_else(|| self.profile.as_ref()?.banner_url.clone())
    }

    pub fn is_bot(&self) -> bool {
        match &self.profile {
            Some(profile) => profile.is_bot,
            None => self.account.as_ref().is_some_and(|account| account.bot),
        }
    }

    pub fn created_at(&self) -> Option<NaiveDateTime> {
        let live = self.account.as_ref();
        live.and_then(|account| created_at_of_id(&account.id))
            .or_else(|| self.profile.as_ref()?.account_created_at)
    }

    pub fn joined_at(&self) -> Option<NaiveDateTime> {
        let live = self.member.as_ref();
        live.and_then(|member| date_in(member.joined_at.as_deref()?))
            .or_else(|| self.profile.as_ref()?.guild_joined_at)
    }

    /// What the moderators wrote about them.
    pub fn note(&self) -> Option<&str> {
        let note = self.profile.as_ref()?.moderator_note.as_deref();
        note.filter(|note| !note.is_empty())
    }
}
