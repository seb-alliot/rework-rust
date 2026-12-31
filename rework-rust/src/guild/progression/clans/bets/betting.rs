//! What a server lets its members bet, and who bets: read once for each action.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, QueryTrait},
    translation::Lang,
};

use super::{
    INVITED, JOINED, OPEN,
    words::{Stopped, Words},
};
use crate::{
    CLANS,
    settings::{ServerClans, ShownSettings, settings_as_json},
};
use base_database::{data_server::data_server, server_part::ServerPart};
use base_discord::server_content::server::Member;
use entities_community_life::clan_member_contribution as contribution;
use entities_games::{clan_bet as bet, clan_bet_participant as participant};
use guild_core::features;
use guild_progression::clans::{self, KnownClan, accounts_of, member_points::clan_among};

/// The bets of a server where they are on.
pub struct Betting {
    /// The server on Discord, whose settings these are.
    pub guild_id: String,
    /// The one whose clans and bets it uses.
    pub data_id: String,
    settings: ServerClans,
    pub(super) clans: Vec<KnownClan>,
}

/// A member with the clan their points go to.
pub(super) struct Bettor {
    pub user_id: String,
    /// Every account of theirs: what they may do is counted on the person.
    pub accounts: Vec<String>,
    /// The one their points are kept under.
    pub account: String,
    pub clan_id: String,
}

/// The account the points of a member are kept under.
pub(super) fn main_of(accounts: &[String]) -> String {
    accounts.iter().min().cloned().unwrap_or_default()
}

impl Betting {
    /// `None` where the bets, or the clans they stake the points of, are off.
    pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        let settings = ServerClans::of_server(db, guild_id).await?;
        let Some(settings) = settings.filter(|settings| settings.bets_enabled) else {
            return Ok(None);
        };
        let server = features::of_server_named(db, guild_id).await?;
        let runs = server.is_some_and(|(_, _, states)| states.get(CLANS) == Some(&true));
        if !runs {
            return Ok(None);
        }
        let data_id = data_server(db, guild_id).await;
        let clans = if settings.clans_enabled {
            clans::of_server(db, &data_id).await?
        } else {
            Vec::new()
        };
        Ok(Some(Self {
            guild_id: guild_id.to_string(),
            data_id,
            settings,
            clans,
        }))
    }

    /// The same, or what the member is told where they are off.
    pub async fn to_bet(db: &ADb, guild_id: &str, lang: Lang) -> Result<Self, Stopped> {
        let betting = Self::of_server(db, guild_id).await?;
        betting.ok_or_else(|| Words(lang).stop("err_disabled", &[]))
    }

    pub(super) fn settings(&self) -> ShownSettings<'_> {
        settings_as_json(&self.settings)
    }

    pub(super) fn season(&self) -> i32 {
        self.settings.current_clan_season
    }

    /// The roles that settle the bets beside the administrators.
    pub fn referee_roles(&self) -> &[String] {
        self.settings
            .bet_resolver_role_ids
            .as_deref()
            .unwrap_or_default()
    }

    /// `member` as someone who bets; refuses one without a clan.
    pub(super) async fn bettor(
        &self,
        db: &ADb,
        member: &Member,
        words: Words,
    ) -> Result<Bettor, Stopped> {
        let user_id = member.id();
        let Some(clan) = clan_among(&self.clans, member) else {
            let mention = format!("<@{user_id}>");
            return Err(words.refuse("no_clan", &[("member", &mention)]));
        };
        let accounts = accounts_of(db, &self.data_id, user_id).await?;
        Ok(Bettor {
            user_id: user_id.to_string(),
            account: main_of(&accounts),
            accounts,
            clan_id: clan.id.clone(),
        })
    }

    /// How many bets still open the person is in or invited to, but for `except`.
    pub(super) async fn open_bets<C: ConnectionTrait>(
        &self,
        db: &C,
        accounts: &[String],
        except: Option<&str>,
    ) -> Result<u64, DbErr> {
        let theirs = participant::Entity::find()
            .select_only()
            .column(participant::Column::BetId)
            .filter(participant::Column::UserKey.is_in(accounts))
            .filter(participant::Column::Status.is_in([JOINED, INVITED]))
            .into_query();
        let mut open = bet::Entity::find()
            .filter(bet::Column::GuildId.eq(self.data_id.as_str()))
            .filter(bet::Column::Status.is_in(OPEN))
            .filter(bet::Column::Id.in_subquery(theirs));
        if let Some(except) = except {
            open = open.filter(bet::Column::Id.ne(except));
        }
        PaginatorTrait::count(open, db).await
    }

    /// The points the bettor has left in the season, which nobody else moves until the end
    /// of `transaction`.
    pub(super) async fn held_points(
        &self,
        transaction: &DatabaseTransaction,
        bettor: &Bettor,
    ) -> Result<i64, DbErr> {
        self.points_of(&bettor.clan_id, &bettor.account)
            .lock_exclusive()
            .into_tuple::<i32>()
            .one(transaction)
            .await
            .map(points_in)
    }

    /// The same, only to show them.
    pub(super) async fn points(
        &self,
        db: &ADb,
        clan_id: &str,
        account: &str,
    ) -> Result<i64, DbErr> {
        self.points_of(clan_id, account)
            .into_tuple::<i32>()
            .one(db)
            .await
            .map(points_in)
    }

    fn points_of(&self, clan_id: &str, account: &str) -> Select<contribution::Entity> {
        search!(contribution::Entity =>
            GuildId eq self.data_id.as_str(), ClanId eq clan_id, UserId eq account,
            Season eq self.season())
        .into_select()
        .select_only()
        .column(contribution::Column::Xp)
    }
}

fn points_in(line: Option<i32>) -> i64 {
    i64::from(Ord::max(0, line.unwrap_or(0)))
}
