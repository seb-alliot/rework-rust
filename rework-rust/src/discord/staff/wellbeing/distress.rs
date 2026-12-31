//! The messages that worry: the cell is given their link, never their text, and decides.
//! Their author receives its resources in private.
// Bot: events/wellbeingWatch.ts, wellbeingWatchPolicy.ts.
use base_discord::{
    requests::messages::{self, Message},
    server_content::server,
};
use base_web::limits::rate_limiter;
use base_writing::format::without_accents;
use discord_shared::{checks::failures::Failed, language::said, module::Heard};
use entities_support::wellbeing_distress_signal as signal;
use guild_core::language;
use guild_wellbeing::{
    alerts::{self, Alert, DISTRESS},
    setup::help,
};
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use crate::config_of;

/// A member is told of once a day: the cell isn't drowned.
static SIGNALS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 24 * 60 * 60));

/// Narrow on purpose: « en finir avec ce boss » or « going to die in this raid » don't count.
static WORRYING: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"\bme (suicider|scarifier|foutre en l'air)\b|\bsuicidaire\b|\benvie d'en finir\b|\b(veux|voudrais|envie de) me tuer\b|\b(veux|envie de|besoin de) me faire du mal\b|\bplus (envie|la force|aucune raison) de vivre\b|\ben finir avec (la vie|ma vie)\b|\bkill myself\b|\b(want|wanna) to die\b|\bwant to hurt myself\b|\bend it all\b|\bsuicidal\b|\bself[- ]?harm\b|\bno reason to live\b",
    )
});
/// Said for a laugh as much as in earnest: what follows tells.
static MAYBE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"\benvie de (mourir|crever|disparaitre)\b|\b(veux|voudrais|prefererais) (mourir|disparaitre)\b",
    )
});
/// « mourir de rire », « crever de faim ».
const NOT_IN_EARNEST: [&str; 8] = [
    "rire", "faim", "chaud", "froid", "honte", "fatigue", "soif", "ennui",
];

#[allow(clippy::expect_used)]
fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("motif écrit dans le code")
}

fn is_worrying(content: &str) -> bool {
    let text = without_accents(content).replace(['’', '`'], "'");
    WORRYING.is_match(&text)
        || MAYBE.find_iter(&text).any(|said| {
            let next = text[said.end()..].strip_prefix(" de ");
            !next.is_some_and(|next| NOT_IN_EARNEST.iter().any(|word| next.starts_with(word)))
        })
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    // Before any reading of the database: this runs on every message.
    if message.author.bot || !is_worrying(&message.content) {
        return Ok(());
    }
    let db = &heard.engine.db;
    let config = config_of(db, guild_id).await?;
    let Some(config) = config.filter(|config| config.enabled && config.distress_watch) else {
        return Ok(());
    };
    let user_id = message.author.id.to_string();
    if !SIGNALS.is_allowed(&format!("{guild_id}:{user_id}")) {
        return Ok(());
    }

    let found = signal::ActiveModel {
        guild_id: Set(guild_id.clone()),
        user_id: Set(user_id.clone()),
        channel_id: Set(message.channel_id.to_string()),
        message_id: Set(message.id.to_string()),
        ..Default::default()
    };
    found.insert(db).await?;
    let alert = Alert {
        event: DISTRESS,
        actor_id: "",
        text: alerts::text_of("alert_distress", &[]),
        also_told: Vec::new(),
    };
    alerts::send(db, &config, alert);

    let server = server::server(guild_id).await?;
    let spoken = (*server).as_ref();
    let spoken = spoken.and_then(|server| server.preferred_locale.as_deref());
    let resources = help::for_language(help::resources_of(Some(&config)), spoken);
    if resources.is_empty() {
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let name = alerts::server_name(guild_id).await;
    let head = said(lang, "wbc_distress_dm");
    let text = format!("{head}\n\n{}", help::in_words(&name, &resources));
    let sent_from = alerts::sent_from(db, guild_id).await;
    if let Err(refusal) = messages::tell(&user_id, Message::text(text), &sent_from).await {
        tracing::debug!(%refusal, "ressources d'aide non remises");
    }
    Ok(())
}
