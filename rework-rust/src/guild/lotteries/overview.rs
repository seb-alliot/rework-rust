//! `GET /lotteries/overview`: what the last lotteries drawn sold and gave
//! back, and who plays the most.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{LOTTERY, PICTURE, admins_only, stored, with_identity};
use base::{
    common::{web::response::Failure, writing::format::iso_date},
    discord::people::present_members::known_members,
};
use entities_games::{lottery, lottery_purchase as purchase, lottery_winner as winner};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

const LOTTERIES_COUNTED: u64 = 20;
const REGULARS_SHOWN: usize = 10;

/// What a lottery sold, and to whom.
#[derive(Default)]
struct Sales<'a> {
    tickets: i64,
    buyers: HashSet<&'a str>,
}

/// What a member played and won over all the lotteries.
struct Player<'a> {
    user_id: &'a str,
    lotteries: HashSet<&'a str>,
    tickets: i64,
    wins: i64,
}

/// The line of `user_id`, added when they have none yet.
fn player<'a, 'b>(players: &'b mut Vec<Player<'a>>, user_id: &'a str) -> &'b mut Player<'a> {
    let place = players.iter().position(|player| player.user_id == user_id);
    let place = place.unwrap_or_else(|| {
        players.push(Player {
            user_id,
            lotteries: HashSet::new(),
            tickets: 0,
            wins: 0,
        });
        players.len() - 1
    });
    &mut players[place]
}

/// The coins of an offer or a prize, none when it is something else.
fn coins(read: Option<Value>) -> i64 {
    let read = read.filter(|read| read["kind"] == "COINS");
    read.and_then(|read| read["coins"].as_f64())
        .map_or(0, |coins| coins as i64)
}

#[derive(Serialize)]
pub struct OverviewAnswer<'a> {
    pub lotteries: usize,
    pub tickets: i64,
    pub participants: usize,
    pub coins: OverviewCoins,
    pub trend: Vec<ListedPastDraw<'a>>,
    pub regulars: Vec<Value>,
}

#[derive(Serialize)]
pub struct OverviewCoins {
    pub spent: i64,
    pub awarded: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPastDraw<'a> {
    pub lottery_id: &'a str,
    pub title: &'a str,
    pub drawn_at: String,
    pub tickets: i64,
    pub participants: usize,
}

/// `GET /lotteries/overview`. For administrators.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of(db, &member, LOTTERY).await?;
    if !member.access.can_manage_settings() {
        return Err(if sections.rights(LOTTERY).can_view {
            admins_only()
        } else {
            sections::closed(LOTTERY)
        });
    }
    let data_id = data_server(db, &member.guild_id).await;

    let drawn: Vec<(String, String, Option<NaiveDateTime>)> = lottery::Entity::find()
        .select_only()
        .columns([
            lottery::Column::Id,
            lottery::Column::Title,
            lottery::Column::DrawnAt,
        ])
        .filter(lottery::Column::GuildId.eq(data_id))
        .filter(lottery::Column::Status.eq("DRAWN"))
        .order_by_desc(lottery::Column::DrawnAt)
        .limit(LOTTERIES_COUNTED)
        .into_tuple()
        .all(db)
        .await?;
    let mut drawn: Vec<(String, String, NaiveDateTime)> = drawn
        .into_iter()
        .filter_map(|(id, title, drawn_at)| Some((id, title, drawn_at?)))
        .collect();
    drawn.sort_by_key(|(.., drawn_at)| *drawn_at);
    let ids = || drawn.iter().map(|(id, ..)| id.as_str());
    let sales = purchase::Entity::find()
        .select_only()
        .columns([
            purchase::Column::LotteryId,
            purchase::Column::UserId,
            purchase::Column::Tickets,
            purchase::Column::Offer,
        ])
        .filter(purchase::Column::LotteryId.is_in(ids()))
        .filter(purchase::Column::Status.eq("PAID"))
        .into_tuple::<(String, String, i32, Value)>()
        .all(db);
    let winners = winner::Entity::find()
        .select_only()
        .columns([
            winner::Column::UserId,
            winner::Column::Prize,
            winner::Column::PaidAt,
        ])
        .filter(winner::Column::LotteryId.is_in(ids()))
        .into_tuple::<(String, Value, Option<NaiveDateTime>)>()
        .all(db);
    let (sales, winners) = tokio::try_join!(sales, winners)?;

    let mut sold: HashMap<&str, Sales> = HashMap::new();
    let mut players: Vec<Player> = Vec::new();
    let mut spent = 0;
    for (lottery_id, user_id, tickets, offer) in &sales {
        let of_lottery = sold.entry(lottery_id).or_default();
        of_lottery.tickets += i64::from(*tickets);
        of_lottery.buyers.insert(user_id);
        let buyer = player(&mut players, user_id);
        buyer.lotteries.insert(lottery_id);
        buyer.tickets += i64::from(*tickets);
        spent += coins(stored::offer(offer));
    }
    let mut awarded = 0;
    for (user_id, prize, paid_at) in &winners {
        player(&mut players, user_id).wins += 1;
        if paid_at.is_some() {
            awarded += coins(stored::prize(prize));
        }
    }

    let trend: Vec<_> = drawn
        .iter()
        .map(|(id, title, drawn_at)| {
            let sold = sold.get(id.as_str());
            ListedPastDraw {
                lottery_id: id,
                title,
                drawn_at: iso_date(drawn_at),
                tickets: sold.map_or(0, |sold| sold.tickets),
                participants: sold.map_or(0, |sold| sold.buyers.len()),
            }
        })
        .collect();
    let tickets: i64 = sold.values().map(|sold| sold.tickets).sum();
    // Someone may have won without a purchase left.
    players.retain(|player| player.tickets > 0);
    let participants = players.len();
    players.sort_by(|a, b| {
        let by_lotteries = b.lotteries.len().cmp(&a.lotteries.len());
        by_lotteries.then(b.tickets.cmp(&a.tickets))
    });
    players.truncate(REGULARS_SHOWN);
    let user_ids: Vec<&str> = players.iter().map(|player| player.user_id).collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;
    let regulars: Vec<Value> = players
        .iter()
        .map(|player| {
            let line = json!({
                "lotteries": player.lotteries.len(),
                "tickets": player.tickets,
                "wins": player.wins,
            });
            with_identity(line, player.user_id, &known)
        })
        .collect();
    Ok(Json(OverviewAnswer {
        lotteries: drawn.len(),
        tickets,
        participants,
        coins: OverviewCoins { spent, awarded },
        trend,
        regulars,
    })
    .into_response())
}
