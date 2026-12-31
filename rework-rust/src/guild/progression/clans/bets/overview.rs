//! What a member sees of their own bets: what they may stake, what they owe, their bets
//! still open and their season. Without it, one in debt sees their gains go away without
//! a way to know what is left.
use runique::{prelude::*, sea_orm::QueryTrait, translation::Lang};

use super::{
    ACTIVE, INVITED, JOINED, PENDING,
    betting::{Betting, main_of},
    card::fitting,
    whole_bet::{WholeBet, engaged},
    words::Words,
};
use crate::public_page::bets::{SETTLED, ranking, with_members};
use base_database::db::now;
use base_discord::{requests::messages::Embed, server_content::server::Member};
use base_writing::{format::iso_date, sent_values::cut_text};
use entities_community_life::clan_point_debt as debt;
use entities_games::{clan_bet as bet, clan_bet_participant as participant};
use guild_progression::clans::{accounts_of, member_points::clan_among};

const PRIMARY: u32 = 0x5865f2;
const WARNING: u32 = 0xfee75c;
const LONGEST_SUBJECT: usize = 60;

/// The subject without what would break the link it is written in.
fn as_link_label(subject: &str) -> String {
    let plain = subject.replace(['[', ']', '(', ')'], " ");
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    cut_text(&plain, LONGEST_SUBJECT).to_string()
}

/// The bets of a member that are still open, the oldest first.
async fn open_bets(
    db: &ADb,
    betting: &Betting,
    accounts: &[String],
) -> Result<Vec<WholeBet>, DbErr> {
    let theirs = theirs(accounts)
        .filter(participant::Column::Status.is_in([JOINED, INVITED]))
        .into_query();
    let bets = search!(bet::Entity =>
        GuildId eq betting.data_id.as_str(), Status in [PENDING, ACTIVE], asc CreatedAt)
    .filter(bet::Column::Id.in_subquery(theirs))
    .all(db)
    .await?;
    let mut open = Vec::new();
    for bet in bets {
        open.push(WholeBet::around(db, &betting.guild_id, bet).await?);
    }
    Ok(open)
}

fn theirs(accounts: &[String]) -> Select<participant::Entity> {
    participant::Entity::find()
        .select_only()
        .column(participant::Column::BetId)
        .filter(participant::Column::UserKey.is_in(accounts))
}

/// A line of the list: where the bet is, what is in it and against how many.
fn line(whole: &WholeBet, accounts: &[String], words: Words) -> String {
    let label = as_link_label(&whole.bet.subject);
    let head = match whole.link() {
        Some(link) => format!("[{label}]({link})"),
        None => format!("**{label}**"),
    };
    let joined = whole.joined();
    let opponents = joined
        .iter()
        .filter(|one| !accounts.contains(&one.user_key));
    let opponents = ToString::to_string(&opponents.count());
    let told = [
        ("head", head.as_str()),
        ("engaged", &words.number(stake_of(whole, accounts))),
        ("opponents", opponents.as_str()),
        ("pot", &words.number(whole.pot())),
    ];
    words.say("mine_line", &told)
}

/// What the member has in the bet.
fn stake_of(whole: &WholeBet, accounts: &[String]) -> i64 {
    let mine = whole.of_member(accounts);
    mine.filter(|one| one.status == JOINED).map_or(0, engaged)
}

/// The bets of `member` on the server.
pub async fn of_member(
    db: &ADb,
    betting: &Betting,
    member: &Member,
    lang: Lang,
) -> Result<Embed, DbErr> {
    let words = Words(lang);
    let data_id = betting.data_id.as_str();
    let accounts = accounts_of(db, data_id, member.id()).await?;
    let account = main_of(&accounts);
    let season = betting.season();
    let settled = search!(bet::Entity =>
        GuildId eq data_id, Status eq SETTLED, Season eq season, WinningSideId not_null)
    .filter(bet::Column::Id.in_subquery(theirs(&accounts).into_query()));
    let owed = search!(debt::Entity => GuildId eq data_id, UserId eq account.as_str())
        .into_select()
        .select_only()
        .column(debt::Column::Amount)
        .into_tuple::<i32>();
    let (open, settled, owed) = tokio::try_join!(
        open_bets(db, betting, &accounts),
        settled.all(db),
        owed.one(db),
    )?;
    let settled = with_members(db, settled).await?;
    let standings = ranking(db, data_id, &settled).await?;
    let standing = standings.iter().find(|one| one.user_id == account);
    let owed = owed.unwrap_or(0);

    let mut fields = Vec::new();
    if !betting.clans.is_empty() {
        let available = match clan_among(&betting.clans, member) {
            Some(clan) => {
                let points = betting.points(db, &clan.id, &account).await?;
                let mut said = words.say("mine_available", &[("points", &words.number(points))]);
                let staked = open.iter().map(|whole| stake_of(whole, &accounts));
                let staked: i64 = staked.sum();
                if staked > 0 {
                    let amount = words.number(staked);
                    said.push_str(&words.say("mine_committed", &[("amount", &amount)]));
                }
                format!("{said}\n*Clan {}*", clan.name)
            }
            None => words.say("mine_no_clan", &[]),
        };
        fields.push((words.say("mine_points", &[]), available, false));
    }
    if owed > 0 {
        let amount = words.number(owed);
        let body = words.say("mine_debt_body", &[("amount", &amount)]);
        fields.push((words.say("mine_debt", &[]), body, false));
    }

    let (active, pending): (Vec<&WholeBet>, Vec<&WholeBet>) =
        open.iter().partition(|whole| whole.bet.status == ACTIVE);
    let titled = |name: &str, bets: &[&WholeBet]| {
        words.say(name, &[("count", &ToString::to_string(&bets.len()))])
    };
    let lines = active.iter().map(|whole| line(whole, &accounts, words));
    let lines = fitting(&lines.collect::<Vec<_>>(), words);
    let lines = lines.unwrap_or_else(|| words.say("none", &[]));
    fields.push((titled("mine_active", &active), lines, false));
    let lines = pending.iter().map(|whole| {
        let time = ToString::to_string(&whole.bet.expires_at.and_utc().timestamp());
        let line = line(whole, &accounts, words);
        words.say("mine_closes", &[("line", &line), ("time", &time)])
    });
    let lines = fitting(&lines.collect::<Vec<_>>(), words);
    let lines = lines.unwrap_or_else(|| words.say("none_f", &[]));
    fields.push((titled("mine_pending", &pending), lines, false));

    let record = match standing {
        Some(standing) => {
            let sign = if standing.net_gain >= 0 { "+" } else { "" };
            let net = format!("{sign}{}", words.number(standing.net_gain));
            let told = [
                ("wins", ToString::to_string(&standing.wins)),
                ("losses", ToString::to_string(&standing.losses)),
                ("net", net),
            ];
            let told = told.each_ref().map(|(name, value)| (*name, value.as_str()));
            let mut said = words.say("mine_record_body", &told);
            if standing.best_streak > 1 {
                let count = ToString::to_string(&standing.best_streak);
                said.push_str(&words.say("mine_streak", &[("count", &count)]));
            }
            said
        }
        None => words.say("mine_record_none", &[]),
    };
    fields.push((words.say("mine_record", &[]), record, false));

    let season = ToString::to_string(&season);
    Ok(Embed {
        title: words.say("mine_title", &[]),
        color: if owed > 0 { WARNING } else { PRIMARY },
        fields,
        footer: Some(words.say("season", &[("season", &season)])),
        timestamp: iso_date(&now()),
        ..Embed::default()
    })
}
