//! `/detections`: why the members suspected of being somebody's second account are,
//! worked out again from what the database holds.
// Bot: dcDetectionService.ts, `getDetectionEvidence`.
mod ages;
mod arrival;
pub(crate) mod cross_server;
mod deep;
mod learned_model;
mod names;
mod on_arrival;
mod scoring;
mod signals;
pub mod suspects;

use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::Lang};

pub(super) use self::learned_model::forget;
use self::{
    arrival::{Around, bots_among},
    learned_model::Learned,
    scoring::Weights,
};
pub use self::{
    cross_server::sharing_servers,
    learned_model::Opinion,
    names::{base_of, likeness},
    on_arrival::{Judged, judged},
    signals::{Raised, Signal},
};
use entities_servers::member_profile::Entity;

/// A member looked into, as their profile tells them.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Suspect {
    user_id: String,
    user_tag: Option<String>,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    is_bot: bool,
    account_created_at: Option<NaiveDateTime>,
    guild_joined_at: Option<NaiveDateTime>,
    guild_left_at: Option<NaiveDateTime>,
    last_seen_at: NaiveDateTime,
    message_count: i32,
    is_suspected_dc: bool,
    presence_tracking_opt_out: bool,
}

struct Evidence {
    signals: Vec<Signal>,
    alts: Vec<String>,
    total: i64,
}

/// The server looked into: its own identifier, and the one its members are kept under.
#[derive(Clone, Copy)]
struct Place<'a> {
    guild_id: &'a str,
    data_id: &'a str,
    lang: Lang,
}

/// The evidence against each of `suspects`, in their order; `None` for those nothing is
/// held against. `is_deep` also compares how the accounts write, connect and talk, which
/// takes long: for one suspect at a time.
async fn evidence_of(
    db: &ADb,
    place: Place<'_>,
    suspects: &[Suspect],
    is_deep: bool,
) -> Result<Vec<Option<Evidence>>, DbErr> {
    if suspects.is_empty() {
        return Ok(Vec::new());
    }
    let Place {
        guild_id,
        data_id,
        lang,
    } = place;
    let (around, weights, learned) = tokio::try_join!(
        Around::of(db, guild_id, data_id, suspects),
        Weights::of(db, data_id),
        Learned::of(db, data_id),
    )?;
    let mut all: Vec<Raised> = suspects
        .iter()
        .map(|who| around.raised_by(lang, who))
        .collect();
    let named: HashSet<&str> = all
        .iter()
        .flat_map(|raised| raised.alts.iter().map(String::as_str))
        .collect();
    let bots = bots_among(db, data_id, named).await?;
    for raised in &mut all {
        raised.without(&bots);
    }
    if is_deep {
        for (who, raised) in suspects.iter().zip(&mut all) {
            let signals = deep::signals(db, place, &who.user_id, &raised.alts).await?;
            signals.into_iter().for_each(|signal| raised.add(signal));
        }
    }
    let judged = suspects.iter().zip(all).map(|(who, mut raised)| {
        if raised.signals.is_empty() {
            if !who.is_suspected_dc {
                return None;
            }
            raised.add(suspected_earlier(lang));
        }
        let score = scoring::score(&raised.signals, &weights);
        Some(Evidence {
            total: learned.mixed(score.total, &raised.signals, score.families),
            signals: raised.signals,
            alts: raised.alts,
        })
    });
    Ok(judged.collect())
}

/// For a member suspected by a scan, whose reasons no longer hold.
fn suspected_earlier(lang: Lang) -> Signal {
    Signal {
        kind: "young_account",
        label: lang.get("api.dc_signal_earlier").to_string(),
        score: 10,
        matched_user_id: None,
        detail: Some(lang.get("api.dc_signal_earlier_detail").to_string()),
    }
}
