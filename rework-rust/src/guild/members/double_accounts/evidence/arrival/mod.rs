//! What the arrival of a member tells: how old the account was, who invited it, and the
//! accounts created, named or arrived like it.
mod around;

use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang};

use self::around::Dated;
pub(super) use self::around::{Around, bots_among};
use super::{
    Suspect,
    ages::said_age,
    cross_server,
    names::{base_of, likeness},
    signals::{Raised, Signal},
};
use base_writing::format::iso_date;
use guild_moderation::bot_texts::filled;

/// An account is young until then.
const YOUNG: TimeDelta = TimeDelta::days(30);
/// Between the creation of two accounts, and between two arrivals.
const CREATED_CLOSE: TimeDelta = TimeDelta::minutes(15);
const JOINED_CLOSE: TimeDelta = TimeDelta::minutes(10);
const MOST_CREATED_CLOSE: usize = 10;
const MOST_JOINED_CLOSE: usize = 5;
/// The latest arrivals whose name is compared.
const MOST_NAMES: usize = 200;
/// A link that brought that many members is a public one: it says nothing of them.
const PUBLIC_LINK: i64 = 10;

impl Around {
    /// What `who` raises, bots among the accounts named included.
    pub fn raised_by(&self, lang: Lang, who: &Suspect) -> Raised {
        let mut raised = Raised::default();
        self.age(lang, who, &mut raised);
        self.invitation(lang, who, &mut raised);
        self.created_close(lang, who, &mut raised);
        self.named_alike(lang, who, &mut raised);
        self.joined_close(lang, who, &mut raised);
        let in_a_row: Vec<String> = raised
            .alts
            .iter()
            .filter(|alt| are_in_a_row(&who.user_id, alt))
            .cloned()
            .collect();
        for other in in_a_row {
            raised.add(about("sequential_ids", 40, lang, "ids", &other, &[]));
        }
        let times = self.arrivals.get(&who.user_id).map_or(0, Vec::len);
        if times >= 2 {
            let label = lang.get("api.dc_signal_rejoined");
            raised.add(Signal {
                kind: "repeat_rejoiner",
                label: filled(&label, &[("count", &times.to_string())]),
                score: if times >= 4 { 40 } else { 30 },
                matched_user_id: None,
                detail: None,
            });
        }
        let partners = self.elsewhere.get(&who.user_id);
        for signal in cross_server::signals(lang, partners.map_or(&[], Vec::as_slice)) {
            raised.add(signal);
        }
        raised
    }

    fn age(&self, lang: Lang, who: &Suspect, raised: &mut Raised) {
        let (Some(created), Some(joined)) = (who.account_created_at, who.guild_joined_at) else {
            return;
        };
        let age = joined - created;
        if age < TimeDelta::zero() || age >= YOUNG {
            return;
        }
        let score = if age < TimeDelta::hours(1) {
            40
        } else if age < TimeDelta::days(3) {
            25
        } else {
            15
        };
        let dates = [
            ("created", iso_date(&created)),
            ("joined", iso_date(&joined)),
        ];
        let dates = dates.each_ref().map(|(name, date)| (*name, date.as_str()));
        raised.add(Signal {
            kind: "young_account",
            label: filled(
                &lang.get("api.dc_signal_young"),
                &[("age", &said_age(lang, age))],
            ),
            score,
            matched_user_id: None,
            detail: Some(filled(&lang.get("api.dc_signal_young_dates"), &dates)),
        });
    }

    fn invitation(&self, lang: Lang, who: &Suspect, raised: &mut Raised) {
        let Some(latest) = self.arrivals.get(&who.user_id).and_then(|all| all.first()) else {
            return;
        };
        let code = latest.code.as_deref();
        let is_public = |code| self.uses.get(code).is_some_and(|uses| *uses >= PUBLIC_LINK);
        if code.is_some_and(is_public) {
            return;
        }
        // Any other link made by a bot names nobody.
        let by_hand = || {
            let inviter = latest.inviter_id.as_ref()?;
            (!self.bots.contains(inviter)).then_some(inviter)
        };
        let sponsor = code.and_then(|code| self.askers.get(code)).or_else(by_hand);
        if let Some(sponsor) = sponsor.filter(|sponsor| **sponsor != who.user_id) {
            raised.add(about("invite_link", 20, lang, "invited", sponsor, &[]));
        }
    }

    fn created_close(&self, lang: Lang, who: &Suspect, raised: &mut Raised) {
        let date = who.account_created_at;
        for (other, apart) in
            closest(&self.created, who, date, CREATED_CLOSE).take(MOST_CREATED_CLOSE)
        {
            let score = if apart < TimeDelta::minutes(1) {
                50
            } else {
                35
            };
            let apart = said_age(lang, apart);
            let apart = [("age", apart.as_str())];
            raised.add(about(
                "creation_proximity",
                score,
                lang,
                "created",
                other,
                &apart,
            ));
        }
    }

    fn named_alike(&self, lang: Lang, who: &Suspect, raised: &mut Raised) {
        const ALIKE: f64 = 0.75;
        const SHORTEST_BASE: usize = 3;

        let Some(username) = who.username.as_deref().filter(|name| !name.is_empty()) else {
            return;
        };
        let base = base_of(username);
        let others = self.names.iter().filter(|(id, _)| *id != who.user_id);
        for (other, name) in others.take(MOST_NAMES).filter(|(_, name)| !name.is_empty()) {
            let alike = likeness(username, name);
            if alike >= ALIKE {
                let percent = (alike * 100.0).round().to_string();
                let percent = [("percent", percent.as_str())];
                let score = (alike * 40.0).round() as i64;
                raised.add(about(
                    "username_similarity",
                    score,
                    lang,
                    "name",
                    other,
                    &percent,
                ));
            } else if base.chars().count() >= SHORTEST_BASE && base_of(name) == base {
                let base = [("base", base.as_str())];
                raised.add(about(
                    "username_similarity",
                    30,
                    lang,
                    "name_base",
                    other,
                    &base,
                ));
            }
        }
    }

    /// Only those nothing else named.
    fn joined_close(&self, lang: Lang, who: &Suspect, raised: &mut Raised) {
        let date = who.guild_joined_at;
        for (other, apart) in closest(&self.joined, who, date, JOINED_CLOSE).take(MOST_JOINED_CLOSE)
        {
            if raised.names(other) {
                continue;
            }
            let apart = said_age(lang, apart);
            let apart = [("age", apart.as_str())];
            raised.add(about("join_proximity", 15, lang, "joined", other, &apart));
        }
    }
}

/// The signal `kind` about the account `other`, in the words `api.dc_signal_{words}`.
fn about(
    kind: &'static str,
    score: i64,
    lang: Lang,
    words: &str,
    other: &str,
    values: &[(&str, &str)],
) -> Signal {
    let mut values = values.to_vec();
    values.push(("user", other));
    Signal {
        kind,
        label: filled(&lang.get(&format!("api.dc_signal_{words}")), &values),
        score,
        matched_user_id: Some(other.to_string()),
        detail: None,
    }
}

/// The accounts of `dated` within `margin` of `date`, the closest first, without `who`.
fn closest<'a>(
    dated: &'a Dated,
    who: &Suspect,
    date: Option<NaiveDateTime>,
    margin: TimeDelta,
) -> impl Iterator<Item = (&'a str, TimeDelta)> + use<'a> {
    let mut close: Vec<(&str, TimeDelta)> = date
        .iter()
        .flat_map(|date| {
            dated
                .iter()
                .map(|(id, other)| (&**id, (*other - *date).abs()))
        })
        .filter(|(id, apart)| *apart <= margin && *id != who.user_id)
        .collect();
    close.sort_by_key(|(_, apart)| *apart);
    close.into_iter()
}

/// Whether Discord gave both identifiers within five seconds.
fn are_in_a_row(first: &str, second: &str) -> bool {
    const FIVE_SECONDS: u64 = 5 * 1000 * 4096;

    let (Ok(first), Ok(second)) = (first.parse::<u64>(), second.parse::<u64>()) else {
        return false;
    };
    first.abs_diff(second) < FIVE_SECONDS
}
