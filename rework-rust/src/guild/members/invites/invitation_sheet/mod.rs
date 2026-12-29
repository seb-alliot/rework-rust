//! `GET /invitations/{code}?days=&tz=`: the sheet of an invite link, with who came with it
//! and what became of them.
// Bot: members.ts, inviteDetailService.ts.
mod default_link;
mod quality;
mod ranking;
mod retention;
mod timing;

use runique::chrono::{Days, NaiveDate};
use runique::chrono_tz::Tz;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::invitation_links::{link_of, refuse_wrong_code};
use base_database::{db::read_column, whole_row::whole_row};
use base_discord::server_content::server;
use base_discord_people::identities::{banner_of, splash_of};
use base_scheduling::time_zones::zone_of;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_measures::member_invite as arrival;
use entities_servers::{guild, member_profile as profile};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

const MEMBERS: &str = "members";
const USUAL_DAYS: f64 = 30.0;
const MOST_DAYS: f64 = 365.0;
const BANNER: u16 = 1024;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Period {
    days: String,
    tz: String,
}

impl Period {
    pub fn of(days: &str, tz: &str) -> Self {
        Self {
            days: days.to_string(),
            tz: tz.to_string(),
        }
    }

    fn days(&self) -> usize {
        let sent = self.days.trim().parse::<f64>().ok();
        let days = sent.map(f64::floor).filter(|days| *days != 0.0);
        let days = days.filter(|days| days.is_finite()).unwrap_or(USUAL_DAYS);
        days.clamp(1.0, MOST_DAYS) as usize
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, code)): Path<(String, String)>,
    Query(period): Query<Period>,
) -> Result<Response, Failure> {
    let sheet = sheet_of(&engine.db, &member, &code, &period).await?;
    Ok(Json(sheet).into_response())
}

/// An arrival by the link.
#[derive(Clone)]
struct Join {
    user_id: String,
    joined_at: NaiveDateTime,
    left_at: Option<NaiveDateTime>,
}

pub async fn sheet_of(
    db: &ADb,
    member: &InGuild,
    code: &str,
    period: &Period,
) -> Result<Value, Failure> {
    if !member.access.can_manage_settings() {
        let sections = Sections::of_any_module(db, member).await?;
        if !sections.rights(MEMBERS).can_view {
            return Err(sections::closed(MEMBERS));
        }
    }
    refuse_wrong_code(code)?;
    let guild_id = member.guild_id.as_str();
    let link = link_of(db, guild_id, code).await?;
    let data_id = data_server(db, guild_id).await;

    let joins = search!(arrival::Entity => GuildId eq guild_id, InviteCode eq code, desc JoinedAt)
        .into_select()
        .select_only()
        .columns([
            arrival::Column::UserId,
            arrival::Column::JoinedAt,
            arrival::Column::LeftAt,
        ])
        .into_tuple::<(String, NaiveDateTime, Option<NaiveDateTime>)>()
        .all(db);
    let (joins, zone) = tokio::join!(joins, zone_asked(db, guild_id, &period.tz));
    let zone = zone?;
    let joins: Vec<Join> = joins?
        .into_iter()
        .map(|(user_id, joined_at, left_at)| Join {
            user_id,
            joined_at,
            left_at,
        })
        .collect();

    let trend = Trend::of(&joins, period.days(), zone);
    let known = server::server(guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "serveur non lu pour la fiche d'une invitation");
        Arc::new(None)
    });
    let known = (*known).as_ref();
    let (people, quality, ranking, default) = tokio::try_join!(
        shown_joins(db, &data_id, &joins),
        quality::of(db, &data_id, &joins),
        ranking::of(db, guild_id, code),
        default_link::of(db, guild_id, known),
    )?;
    let default = default.map(|(used, kind)| {
        json!({
            "url": format!("https://discord.gg/{used}"),
            "isThis": used == code,
            "code": used,
            "kind": kind,
        })
    });
    let picture = |server| banner_of(server, BANNER).or_else(|| splash_of(server, BANNER));
    Ok(json!({
        "invite": whole_row(&link),
        "serverBannerUrl": known.and_then(picture),
        "defaultInvite": default,
        "timing": timing::of(&joins, &trend.labels, &trend.arrivals, zone),
        "trend": trend.shown(),
        "joins": people,
        "retention": retention::of(&joins),
        "quality": quality,
        "ranking": ranking,
    }))
}

/// The zone of who reads, else that of the server.
async fn zone_asked(db: &ADb, guild_id: &str, asked: &str) -> Result<Tz, DbErr> {
    if let Ok(zone) = asked.parse() {
        return Ok(zone);
    }
    let saved = read_column::<guild::Entity, String>(
        db,
        guild::Column::Timezone,
        (guild::Column::Id, guild_id),
    )
    .await?;
    Ok(zone_of(saved.as_deref()))
}

/// The arrivals and the departures day by day, over the period and the one before.
struct Trend {
    labels: Vec<String>,
    arrivals: Vec<u32>,
    departures: Vec<u32>,
    arrivals_before: Vec<u32>,
    departures_before: Vec<u32>,
    joined: usize,
    /// Of those who came in the period, however late.
    left: usize,
}

impl Trend {
    fn of(joins: &[Join], days: usize, zone: Tz) -> Self {
        let today = Utc::now().with_timezone(&zone).date_naive();
        let back = |from: NaiveDate, days: usize| from - Days::new(days as u64);
        let start = back(today, days - 1);
        let days_from = |dates: Vec<NaiveDateTime>, from: NaiveDate| {
            let mut counts = vec![0; days];
            for date in dates {
                let place = usize::try_from((day_of(date, zone) - from).num_days()).ok();
                if let Some(count) = place.and_then(|place| counts.get_mut(place)) {
                    *count += 1;
                }
            }
            counts
        };
        let (mut joined, mut left) = (0, 0);
        for join in joins {
            if day_of(join.joined_at, zone) >= start {
                joined += 1;
                left += usize::from(join.left_at.is_some());
            }
        }
        let arrived = || joins.iter().map(|join| join.joined_at).collect();
        let gone = || joins.iter().filter_map(|join| join.left_at).collect();
        let before = back(start, days);
        Self {
            labels: start
                .iter_days()
                .take(days)
                .map(|day| day.to_string())
                .collect(),
            arrivals: days_from(arrived(), start),
            departures: days_from(gone(), start),
            arrivals_before: days_from(arrived(), before),
            departures_before: days_from(gone(), before),
            joined,
            left,
        }
    }

    fn shown(&self) -> Value {
        json!({
            "totalJoined": self.joined,
            "totalLeft": self.left,
            "totalStayed": self.joined - self.left,
            "labels": self.labels,
            "counts": self.arrivals,
            "departures": self.departures,
            "previousArrivals": self.arrivals_before,
            "previousDepartures": self.departures_before,
        })
    }
}

fn day_of(date: NaiveDateTime, zone: Tz) -> NaiveDate {
    date.and_utc().with_timezone(&zone).date_naive()
}

/// Those who came, the latest first.
async fn shown_joins(db: &ADb, data_id: &str, joins: &[Join]) -> Result<Vec<Value>, DbErr> {
    if joins.is_empty() {
        return Ok(Vec::new());
    }
    let user_ids: HashSet<&str> = joins.iter().map(|join| join.user_id.as_str()).collect();
    let profiles = search!(profile::Entity => GuildId eq data_id, UserId in (user_ids))
        .all(db)
        .await?;
    let profiles: HashMap<&str, &profile::Model> = profiles
        .iter()
        .map(|known| (known.user_id.as_str(), known))
        .collect();
    let shown = joins.iter().map(|join| {
        let known = profiles.get(join.user_id.as_str());
        let named = |name: &Option<String>| name.clone().filter(|name| !name.is_empty());
        let name =
            known.and_then(|known| named(&known.username).or_else(|| named(&known.user_tag)));
        json!({
            "userId": join.user_id,
            "userTag": name.unwrap_or_else(|| format!("Utilisateur {}", join.user_id)),
            "joinedAt": iso_date(&join.joined_at),
            "leftAt": join.left_at.as_ref().map(iso_date),
            "avatarUrl": known.and_then(|known| named(&known.avatar_url)),
            "accountCreatedAt": known
                .and_then(|known| known.account_created_at.as_ref())
                .map(iso_date),
            "messageCount": known.map_or(0, |known| known.message_count),
            "ghostStatus": known.and_then(|known| named(&known.ghost_status)),
            "isBot": known.is_some_and(|known| known.is_bot),
        })
    });
    Ok(shown.collect())
}

/// `part` of `whole` in percent, with one decimal; none of nothing.
fn percent(part: usize, whole: usize) -> Option<f64> {
    (whole > 0).then(|| (part as f64 / whole as f64 * 1000.0).round() / 10.0)
}

fn one_decimal(number: f64) -> f64 {
    (number * 10.0).round() / 10.0
}
