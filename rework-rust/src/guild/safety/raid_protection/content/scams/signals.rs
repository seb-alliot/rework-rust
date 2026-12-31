//! The words that give a scam away. None is suspect alone, a real giveaway has some: only
//! enough of them together count.
// Bot: scamHeuristics.ts, `SIGNALS`, `looksLikeFakeGiveaway`, `looksLikeRecruitmentScam`.
use runique::prelude::{LazyLock, Regex};

use super::addresses::unmasked;

/// From this weight on, the words are those of a scam.
const LEAST_WEIGHT: u32 = 8;
const LEAST_SIGNALS_OF_GIVEAWAY: usize = 4;

/// Its name, its weight and its words.
type Written = (&'static str, u32, &'static str);

struct Signal {
    name: &'static str,
    weight: u32,
    words: Regex,
}

/// Money to come and get on a website.
const GIVEAWAY: &[Written] = &[
    (
        "giveaway",
        3,
        r"giving\s+away|give\s?away|free\s+(?:money|bonus|crypto)|claim\s+(?:your|the)\s+(?:reward|bonus|prize)|(?-u:\b)bonus(?-u:\b)|(?-u:\b)reward(?-u:\b)|gratuit|cadeau|offert|je\s+(?:offre|donne)",
    ),
    (
        "promo_code",
        3,
        r"promo(?:tion(?:al)?)?\s*[- ]?code|bonus\s+code|(?:enter|use|apply)\s+(?:the\s+)?(?:special\s+)?(?:promo\s+)?code|code\s+promo|code\s+bonus",
    ),
    (
        "crypto_casino",
        2,
        r"casino|crypto(?:currency)?|(?-u:\b)usdt(?-u:\b)|(?-u:\b)usdc(?-u:\b)|(?-u:\b)btc(?-u:\b)|bitcoin|(?-u:\b)eth(?-u:\b)|ethereum|airdrop|withdraw|wallet|retrait|portefeuille|jackpot|slots?(?-u:\b)",
    ),
    (
        "celebrity",
        2,
        r"mr\.?\s?beast|jimmy\s+donaldson|elon\s+musk|pewdiepie|kai\s+cenat|ishowspeed|(?-u:\b)xqc(?-u:\b)|(?-u:\b)drake(?-u:\b)|(?-u:\b)ninja(?-u:\b)|(?-u:\b)squeezie(?-u:\b)|(?-u:\b)inoxtag(?-u:\b)|(?-u:\b)michou(?-u:\b)|(?-u:\b)amixem(?-u:\b)",
    ),
    (
        "everyone",
        2,
        r"(?:to|for)\s+everyone\s+who|everyone\s+who\s+(?:register|sign)|à\s+tous\s+ceux\s+qui|first\s+[0-9]+\s+(?:people|users|members)|les\s+[0-9]+\s+premiers",
    ),
    (
        "urgency",
        1,
        r"will\s+be\s+deleted|hurry|limited\s+(?:time|offer)|only\s+today|fastest|don'?t\s+miss|expire|dépêche|offre\s+limitée|temps\s+limité|ne\s+(?:rate|ratez)\s+pas",
    ),
    (
        "big_amount",
        1,
        r"[$€£]\s?[0-9]{1,3}(?:[,. ][0-9]{3})+|[$€£]\s?[0-9]{3,}|[0-9]{3,}\s?(?:\$|€|usd|usdt|eur)(?-u:\b)",
    ),
];

/// Easy money, explained in private: advances to pay, or an account to lend.
const FAKE_JOB: &[Written] = &[
    (
        "income_promise",
        3,
        r"revenus?\s+(?:compl[ée]mentaires?|convenables?|suppl[ée]mentaires?|passifs?|r[ée]guliers?|stables?)|g[ée]n[ée]rer\s+(?:un\s+)?(?:revenu|de\s+l'argent)|gagner\s+(?:de\s+l'argent|[0-9]+|plus\s+d'argent|sa\s+vie)|earn(?:ing)?\s+(?:[$€£]|[0-9]|money|cash|extra|from\s+home)|make\s+(?:[$€£][0-9]|[0-9]+\s?k|money|extra\s+(?:money|cash))|(?:passive|extra|side|additional)\s+income|financial\s+freedom|libert[ée]\s+financi[èe]re|argent\s+facile|easy\s+money",
    ),
    (
        "job_targeting",
        2,
        r"sans\s+emploi|au\s+ch[ôo]mage|ch[ôo]meurs?|en\s+recherche\s+d'emploi|recherche\s+d'emploi|unemployed|jobless|out\s+of\s+work|looking\s+for\s+(?:a\s+)?(?:job|work)|besoin\s+d'argent|need\s+(?:extra\s+)?money",
    ),
    (
        "low_barrier",
        2,
        r"(?:il\s+)?(?:vous|te)\s+suffit\s+d'un|(?:only|just)\s+need\s+(?:a\s+)?(?:laptop|phone|computer|pc|smartphone)|no\s+experience|sans\s+exp[ée]rience|aucune\s+exp[ée]rience|(?:quelques|[0-9]+)\s+(?:minutes|heures?)\s+par\s+jour|(?:few|[0-9]+)\s+(?:minutes|hours?)\s+(?:a|per)\s+day|(?:work|working)\s+from\s+home|depuis\s+chez\s+(?:vous|toi|soi)|[àa]\s+domicile",
    ),
    (
        "coaching",
        1,
        r"accompagnement|je\s+(?:vous|t')\s?accompagne|mentor(?:ing|at)?|coaching|formation\s+(?:offerte|gratuite)|i\s+(?:will|can)\s+(?:teach|guide|show|help)\s+(?:you|[0-9]+\s+people)|i'?ll\s+(?:teach|guide|show|help)",
    ),
    (
        "dm_lure",
        3,
        r"messages?\s+priv[ée]s?|(?-u:\b)(?:en|par|un)\s+mp(?-u:\b)|(?-u:\b)dm\s+me(?-u:\b)|(?:send|shoot|drop)\s+(?:me\s+)?(?:a\s+)?(?:dm|direct\s+message|private\s+message|pm)(?-u:\b)|direct\s+message|message\s+me|inbox\s+me|friend\s+request|(?:contact|reach)\s+me|me\s+contacter|[ée]cri(?:vez|s)[- ]moi|contactez[- ]moi|contacte[- ]moi",
    ),
    (
        "qualifier",
        2,
        r"nationalit[ée]|nationality|(?:pr[ée]cis(?:ant|ez|e)|indiqu(?:ant|ez|e)|tell\s+me|mention(?:ing)?|with)\s+(?:votre|ton|ta|vos|your)\s+(?:pays|country|[âa]ge|age|ville|city)",
    ),
    (
        "off_platform",
        2,
        r"telegram|whats\s?app|(?-u:\b)signal(?-u:\b)\s+(?:app|me)|wickr|(?-u:\b)t\.me/",
    ),
    (
        "profit_share",
        2,
        r"[0-9]+\s?%\s+(?:of\s+(?:your|the)|de\s+(?:vos|tes|ton|votre))\s+(?:profits?|gains?|b[ée]n[ée]fices?|earnings)|[0-9]+\s?%\s+commission|reimburse\s+me|rembourse[zr]?[- ]moi|ask(?:ing)?\s+me\s+\(?how\)?|demande[zr]?[- ]moi\s+comment",
    ),
    (
        "big_promise",
        1,
        r"[$€£]\s?[0-9]+\s?k(?-u:\b)|[0-9]+\s?k\s?[$€£]|within\s+(?:a|one|[0-9]+)\s+(?:week|days?|hours?)|in\s+[0-9]+\s+(?:days?|hours?)|en\s+(?:une|1|[0-9]+)\s+(?:semaines?|jours?|heures?)",
    ),
];

static GIVEAWAY_SIGNALS: LazyLock<Vec<Signal>> = LazyLock::new(|| ready(GIVEAWAY));
static FAKE_JOB_SIGNALS: LazyLock<Vec<Signal>> = LazyLock::new(|| ready(FAKE_JOB));

fn ready(written: &[Written]) -> Vec<Signal> {
    let ready = written.iter().map(|&(name, weight, words)| Signal {
        name,
        weight,
        words: Regex::new(&format!("(?i){words}")).expect("the words of the scams are valid"),
    });
    ready.collect()
}

/// The signals of the text, when they weigh enough together.
fn heavy_signals(text: &str, signals: &[Signal]) -> Option<Vec<&'static str>> {
    let text = unmasked(text);
    let found = signals.iter().filter(|signal| signal.words.is_match(&text));
    let (mut names, mut weight) = (Vec::new(), 0);
    for signal in found {
        names.push(signal.name);
        weight += signal.weight;
    }
    (weight >= LEAST_WEIGHT).then_some(names)
}

/// All the signals of the text, whatever they weigh.
pub(super) fn all_in(text: &str) -> Vec<String> {
    let text = unmasked(text);
    let all = GIVEAWAY_SIGNALS.iter().chain(FAKE_JOB_SIGNALS.iter());
    let found = all.filter(|signal| signal.words.is_match(&text));
    found.map(|signal| signal.name.to_string()).collect()
}

/// The signals of a fake giveaway: a bait, a casino or somebody famous, and enough around.
pub(super) fn of_fake_giveaway(text: &str) -> Option<Vec<&'static str>> {
    let names = heavy_signals(text, &GIVEAWAY_SIGNALS)?;
    let has = |name| names.contains(&name);
    let is_one = names.len() >= LEAST_SIGNALS_OF_GIVEAWAY
        && (has("giveaway") || has("promo_code"))
        && (has("crypto_casino") || has("celebrity"));
    is_one.then_some(names)
}

/// The signals of a fake job: money promised, a private message asked for, and what no real
/// offer says.
pub(super) fn of_fake_job(text: &str) -> Option<Vec<&'static str>> {
    let names = heavy_signals(text, &FAKE_JOB_SIGNALS)?;
    let has = |name| names.contains(&name);
    let is_one = has("income_promise")
        && (has("dm_lure") || has("off_platform"))
        && (has("job_targeting") || has("low_barrier") || has("qualifier") || has("profit_share"));
    is_one.then_some(names)
}
