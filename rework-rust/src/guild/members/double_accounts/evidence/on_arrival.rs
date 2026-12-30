//! What a newcomer raised, looked into at once: the bot only knows what their arrival
//! shows, the rest is found here.
// Bot: dcDetectionService.ts, `analyzeMemberJoin`, from the links of the other servers on.
use runique::{prelude::*, translation::Lang};

use super::{
    Place,
    arrival::bots_among,
    cross_server, deep,
    learned_model::{Learned, Opinion},
    scoring::{self, Weights},
    signals::{Raised, Signal},
};
use guild_core::network::data_server;

/// What is held against a newcomer.
pub struct Judged {
    pub signals: Vec<Signal>,
    /// The accounts they name, bots left out.
    pub alts: Vec<String>,
    /// The score of the signals alone, out of 100.
    pub heuristic: i64,
    /// The same, mixed with what was learned from the staff.
    pub total: i64,
    /// How many families of signals agree, and what this multiplies the score by.
    pub families: usize,
    pub agreement: f64,
    /// `None` while too few decisions were made.
    pub learned: Option<Opinion>,
}

/// Adds to what `user_id` raised on arrival, and weighs it all. `None` when nothing is
/// held against them. What can't be read is left out: the staff is told of the rest.
pub async fn judged(
    db: &ADb,
    guild_id: &str,
    lang: Lang,
    user_id: &str,
    mut raised: Raised,
) -> Result<Option<Judged>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let partners = cross_server::partners(db, guild_id, &[user_id]).await;
    let partners = known(partners, guild_id, "liens des autres serveurs");
    let partners = partners.flatten().and_then(|mut all| all.remove(user_id));
    for signal in cross_server::signals(lang, partners.as_deref().unwrap_or_default()) {
        raised.add(signal);
    }
    let named = raised.alts.iter().map(String::as_str).collect();
    let bots = bots_among(db, &data_id, named).await?;
    raised.without(&bots);

    let place = Place {
        guild_id,
        data_id: &data_id,
        lang,
    };
    let habits = deep::signals(db, place, user_id, &raised.alts).await;
    for signal in known(habits, guild_id, "habitudes des comptes").unwrap_or_default() {
        raised.add(signal);
    }
    if raised.signals.is_empty() {
        return Ok(None);
    }

    let weights = Weights::of(db, &data_id).await;
    let weights = known(weights, guild_id, "poids des signaux").unwrap_or_default();
    let score = scoring::score(&raised.signals, &weights);
    let learned = Learned::of(db, &data_id).await;
    let learned = known(learned, guild_id, "modèle appris");
    let opinion = learned.and_then(|model| model.opinion(&raised.signals, score.families));
    let total = opinion
        .as_ref()
        .map_or(score.total, |opinion| opinion.mixed_with(score.total));
    Ok(Some(Judged {
        signals: raised.signals,
        alts: raised.alts,
        heuristic: score.total,
        total,
        families: score.families,
        agreement: score.agreement,
        learned: opinion,
    }))
}

fn known<T>(read: Result<T, DbErr>, guild_id: &str, what: &str) -> Option<T> {
    read.inspect_err(|error| {
        tracing::warn!(%error, guild_id, what, "détection à l'arrivée incomplète");
    })
    .ok()
}
