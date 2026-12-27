//! `GET /lotteries/overview`: what the last lotteries drawn sold and gave
//! back, and who plays the most.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::ExprTrait;

use super::{
    LOTTERY, PICTURE, WithIdentity, admins_only,
    stored::{self, Prize, Terms},
    with_identity,
};
use base_discord_people::present_members::known_members;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{lottery, lottery_purchase as purchase, lottery_winner as winner};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

const LOTTERIES_COUNTED: u64 = 20;
const REGULARS_SHOWN: usize = 10;
const SOLD_OFFER: &str = "sold_offer";

/// What a lottery sold, and to whom.
#[derive(Default)]
struct Sales {
    tickets: i64,
    buyers: usize,
}

/// What a member played and won over all the lotteries.
#[derive(Serialize)]
pub struct Player<'a> {
    #[serde(skip)]
    user_id: &'a str,
    lotteries: usize,
    tickets: i64,
    wins: i64,
}

/// The members, in the order they are first met.
#[derive(Default)]
struct Players<'a> {
    met: Vec<Player<'a>>,
    places: HashMap<&'a str, usize>,
}

impl<'a> Players<'a> {
    /// The line of `user_id`, added when they have none yet.
    fn of(&mut self, user_id: &'a str) -> &mut Player<'a> {
        let place = *self.places.entry(user_id).or_insert_with(|| {
            self.met.push(Player {
                user_id,
                lotteries: 0,
                tickets: 0,
                wins: 0,
            });
            self.met.len() - 1
        });
        &mut self.met[place]
    }
}

#[derive(Serialize)]
pub struct OverviewAnswer<'a> {
    pub lotteries: usize,
    pub tickets: i64,
    pub participants: usize,
    pub coins: OverviewCoins,
    pub trend: Vec<ListedPastDraw<'a>>,
    pub regulars: Vec<WithIdentity<'a, &'a Player<'a>>>,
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

async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let sections = Sections::of(db, member, LOTTERY).await?;
    if member.access.can_manage_settings() {
        Ok(())
    } else if sections.rights(LOTTERY).can_view {
        Err(admins_only())
    } else {
        Err(sections::closed(LOTTERY))
    }
}

/// A lottery drawn: its identifier, its title and when.
type Drawn = (String, String, NaiveDateTime);

/// The last lotteries drawn, the oldest first.
async fn last_drawn(db: &ADb, data_id: &str) -> Result<Vec<Drawn>, DbErr> {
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
    let mut drawn: Vec<Drawn> = drawn
        .into_iter()
        .filter_map(|(id, title, drawn_at)| Some((id, title, drawn_at?)))
        .collect();
    drawn.sort_by_key(|(.., drawn_at)| *drawn_at);
    Ok(drawn)
}

/// The coins an offer costs, none when it is something else.
fn coins_of(offer: &Value) -> i64 {
    match stored::offer(offer).map(|offer| offer.terms) {
        Some(Terms::Coins { coins, .. }) => coins,
        _ => 0,
    }
}

fn past_draw<'a>(draw: &'a Drawn, sold: &HashMap<&str, Sales>) -> ListedPastDraw<'a> {
    let (id, title, drawn_at) = draw;
    let sold = sold.get(id.as_str());
    ListedPastDraw {
        lottery_id: id,
        title,
        drawn_at: iso_date(drawn_at),
        tickets: sold.map_or(0, |sold| sold.tickets),
        participants: sold.map_or(0, |sold| sold.buyers),
    }
}

/// `GET /lotteries/overview`. For administrators.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let drawn = last_drawn(db, &data_id).await?;
    let ids = || drawn.iter().map(|(id, ..)| id.as_str());
    let paid = || {
        purchase::Entity::find()
            .select_only()
            .filter(purchase::Column::LotteryId.is_in(ids()))
            .filter(purchase::Column::Status.eq("PAID"))
    };
    // What each member bought in each lottery, the first buyer first.
    let sales = paid()
        .columns([purchase::Column::LotteryId, purchase::Column::UserId])
        .column_as(purchase::Column::Tickets.sum(), "tickets")
        .group_by(purchase::Column::LotteryId)
        .group_by(purchase::Column::UserId)
        .order_by_asc(purchase::Column::CreatedAt.min())
        .into_tuple::<(String, String, Option<i64>)>()
        .all(db);
    // PostgreSQL can't group by a column stored as `json`.
    let offers = paid()
        .expr_as(
            Expr::col(purchase::Column::Offer).cast_as("jsonb"),
            SOLD_OFFER,
        )
        .column_as(purchase::Column::Id.count(), "purchases")
        .group_by(Expr::col(SOLD_OFFER))
        .into_tuple::<(Value, i64)>()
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
    let (sales, offers, winners) = tokio::try_join!(sales, offers, winners)?;

    let mut sold: HashMap<&str, Sales> = HashMap::new();
    let mut players = Players::default();
    for (lottery_id, user_id, tickets) in &sales {
        let tickets = tickets.unwrap_or(0);
        let of_lottery = sold.entry(lottery_id).or_default();
        of_lottery.tickets += tickets;
        of_lottery.buyers += 1;
        let buyer = players.of(user_id);
        buyer.lotteries += 1;
        buyer.tickets += tickets;
    }
    let spent = offers
        .iter()
        .map(|(offer, purchases)| coins_of(offer) * purchases);
    let spent = spent.sum();
    let mut awarded = 0;
    for (user_id, prize, paid_at) in &winners {
        players.of(user_id).wins += 1;
        if let (Some(_), Some(Prize::Coins { coins })) = (paid_at, stored::prize(prize)) {
            awarded += coins;
        }
    }

    let trend = drawn.iter().map(|draw| past_draw(draw, &sold)).collect();
    let tickets: i64 = sold.values().map(|sold| sold.tickets).sum();
    // Someone may have won without a purchase left.
    let mut players = players.met;
    players.retain(|player| player.tickets > 0);
    let participants = players.len();
    players.sort_by(|a, b| {
        let by_lotteries = b.lotteries.cmp(&a.lotteries);
        by_lotteries.then(b.tickets.cmp(&a.tickets))
    });
    players.truncate(REGULARS_SHOWN);
    let user_ids: Vec<&str> = players.iter().map(|player| player.user_id).collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;
    let regulars = players.iter();
    let regulars = regulars.map(|player| with_identity(player, player.user_id, &known));
    Ok(Json(OverviewAnswer {
        lotteries: drawn.len(),
        tickets,
        participants,
        coins: OverviewCoins { spent, awarded },
        trend,
        regulars: regulars.collect(),
    })
    .into_response())
}
