//! What happens to who is caught: what they sent joins the known scams, the sanction the
//! server chose falls, and its journals tell of it.
use runique::{
    aliases::ADb,
    chrono::TimeDelta,
    prelude::{AEngine, Duration, tokio, tracing},
    translation::Lang,
};

use super::{
    caught::{self, Caught},
    reinvitation, remove,
    settings::Settings,
};
use crate::failed;
use base_bot::told::after_write::{VISION_REVIEW, tell_bot};
use base_discord::{requests::messages::Message, server_content::invitations};
use base_writing::sent_values::cut_text;
use discord_shared::{embeds, failures::Failed};
use entities_servers::guild::SanctionType;
use guild_channels::management::trap_channel;
use guild_core::{
    language,
    staff_server::{self, Alert},
};
use guild_discord_logs::event_channel::publish;
use guild_moderation::{
    applied_sanctions::{
        Deed, Order, Person, Reach, apply,
        jail::{self, Source},
    },
    bot_texts::said,
};
use guild_raid_protection::content::{scams::trapped, vision::pictures::Source as Picture};

const REASON: &str = "Kotbo Honeypot: Sent a message in the restricted honeypot channel (possible hacked account / spam bot).";
const DAY: u32 = 24 * 3600;
/// A minute less than what Discord allows: twenty-eight days.
const LONGEST_TIMEOUT: i32 = 28 * 24 * 60 - 1;
const LONGEST_QUOTE: usize = 1000;
/// Several pictures are downloaded, then read one after the other. The member waits for
/// their sanction meanwhile.
const LONGEST_READING: Duration = Duration::from_secs(20);

/// Sanctions the member, once whatever they sent at the same time. `message_id` is their
/// message, when it is still in the channel.
pub async fn punish(
    engine: &AEngine,
    caught: &Caught,
    message_id: Option<&str>,
    settings: &Settings,
) -> Result<(), Failed> {
    let key = caught.key();
    if !caught::claim(engine, &key).await? {
        if let Some(message_id) = message_id {
            remove(&caught.channel_id, message_id).await;
        }
        return Ok(());
    }
    let sanctioned = sanction(&engine.db, caught, message_id, settings).await;
    caught::end_claim(engine, &key, sanctioned.is_ok()).await;
    sanctioned
}

async fn sanction(
    db: &ADb,
    caught: &Caught,
    message_id: Option<&str>,
    settings: &Settings,
) -> Result<(), Failed> {
    let guild_id = caught.guild_id.as_str();
    let lang = language::spoken_on(db, guild_id).await;
    // Before the message is removed: Discord soon forgets its pictures.
    if !caught.content.is_empty() || !caught.images.is_empty() {
        learn_from(db, caught).await;
    }
    if let Some(message_id) = message_id {
        remove(&caught.channel_id, message_id).await;
    }

    let deed = deed_of(db, guild_id, settings).await?;
    let bot = Person::bot().await.map_err(failed)?;
    let target = Person::new(caught.user_id.as_str(), caught.tag.as_str());
    let links: Vec<String> = caught.transcript.iter().cloned().collect();
    let proof = links.first();
    let proof = proof.map_or_else(String::new, |url| format!("\nProof/Transcript: {url}"));
    let reason = format!("{REASON}{proof}");
    // The others keep the name of the moderator in the journal of Discord.
    let is_said_raw = matches!(deed, Deed::Ban { .. } | Deed::Kick | Deed::Softban { .. });
    let order = Order {
        guild_id,
        target: &target,
        moderator: &bot,
        reason: &reason,
        reason_on_discord: is_said_raw.then_some(reason.as_str()),
        evidence_links: &links,
        reach: Reach::Everywhere,
    };

    // The message with the way back can only be sent while they are still there.
    let invitation = reinvitation::send(db, caught, deed, settings, lang).await?;
    if let Err(failure) = apply(db, order, deed).await {
        if let Some(invitation) = invitation
            && let Err(error) = invitations::remove(&invitation.code, "").await
        {
            tracing::warn!(%error, guild_id, "invitation du salon piège non retirée");
        }
        return Err(failed(failure));
    }
    tracing::warn!(
        guild_id,
        user_id = caught.user_id,
        ?deed,
        "membre pris au salon piège"
    );
    if let Err(error) = trap_channel::count_catch(db, guild_id).await {
        tracing::error!(?error, guild_id, "compteur du salon piège non mis à jour");
    }
    tell_staff(db, caught, deed, lang).await;
    Ok(())
}

/// Adds what they sent to the known scams. Too long, it goes on by itself.
async fn learn_from(db: &ADb, caught: &Caught) {
    let (db, caught) = (db.clone(), caught.clone());
    let learning = tokio::spawn(async move {
        let (guild_id, has_pictures) = (caught.guild_id, !caught.images.is_empty());
        let pictures = caught.images.into_iter().map(|image| Picture {
            url: image.url,
            name: image.name,
        });
        let (user_id, pictures) = (caught.user_id, pictures.collect());
        trapped::record(&db, &guild_id, &user_id, &caught.content, pictures).await;
        if has_pictures {
            tell_bot(&guild_id, VISION_REVIEW);
        }
    });
    if tokio::time::timeout(LONGEST_READING, learning)
        .await
        .is_err()
    {
        tracing::warn!("arnaque du salon piège longue à enregistrer");
    }
}

async fn deed_of(db: &ADb, guild_id: &str, settings: &Settings) -> Result<Deed, Failed> {
    let lasts = settings.minutes();
    let lasts = lasts.map(|minutes| TimeDelta::minutes(minutes.into()));
    let has_jail = settings.honeypot_sanction == SanctionType::Jail
        && jail::is_set_up(db, guild_id).await.map_err(failed)?;
    Ok(match settings.honeypot_sanction {
        SanctionType::Ban => Deed::Ban {
            lasts,
            erased_seconds: DAY,
        },
        SanctionType::Kick => Deed::Kick,
        SanctionType::Softban => Deed::Softban {
            erased_seconds: 7 * DAY,
        },
        SanctionType::Warn => Deed::Warn {
            weight: Some(settings.automod_warn_weight),
        },
        SanctionType::Jail if has_jail => Deed::Jail {
            lasts,
            source: Source::Honeypot,
        },
        // A server without a quarantine silences them instead.
        _ => {
            let minutes = settings.minutes().unwrap_or(LONGEST_TIMEOUT);
            Deed::TimeOut {
                lasts: TimeDelta::minutes(Ord::min(minutes, LONGEST_TIMEOUT).into()),
            }
        }
    })
}

/// The journal of the server, then that of the staff's own.
async fn tell_staff(db: &ADb, caught: &Caught, deed: Deed, lang: Lang) {
    let (title, action) = wording(deed, lang);
    let content = match cut_text(&caught.content, LONGEST_QUOTE) {
        "" => said(lang, "x1_honeypot_no_text", &[]),
        content => content.to_string(),
    };
    let values = [
        ("tag", caught.tag.as_str()),
        ("id", caught.user_id.as_str()),
        ("action", action.as_str()),
        ("channel", caught.channel_id.as_str()),
        ("content", content.as_str()),
    ];
    let mut description = said(lang, "x1_honeypot_log_desc", &values);
    if let Some(url) = &caught.transcript {
        description += &said(lang, "x1_honeypot_log_transcript", &[("url", url)]);
    }
    let guild_id = caught.guild_id.as_str();
    let mut embed = embeds::failure(lang, &title, description).await;
    let message = Message::embed(embed.clone());
    publish(db, guild_id, "security_honeypot", None, message).await;
    // The foot then names the server it comes from.
    embed.footer = None;
    staff_server::tell(db, guild_id, Alert::Moderation, embed).await;
}

/// The title and the action, as the journals say them.
fn wording(deed: Deed, lang: Lang) -> (String, String) {
    let lasting = |lasts: Option<TimeDelta>| match lasts {
        Some(lasts) => duration(lasts.num_minutes()),
        None => said(lang, "x1_honeypot_permanent", &[]),
    };
    let (kind, action, lasts) = match deed {
        Deed::Ban { lasts: None, .. } => ("ban", "ban_perm", String::new()),
        Deed::Ban { lasts, .. } => ("ban", "ban_timed", lasting(lasts)),
        Deed::Kick => ("kick", "kick", String::new()),
        Deed::Softban { .. } => ("softban", "softban", String::new()),
        Deed::Warn { .. } => ("warn", "warn", String::new()),
        Deed::Jail { lasts, .. } => ("jail", "jail", lasting(lasts)),
        Deed::TimeOut { .. } => ("timeout", "timeout", String::new()),
    };
    let action = format!("x1_honeypot_action_{action}");
    (
        said(lang, &format!("x1_honeypot_title_{kind}"), &[]),
        said(lang, &action, &[("duration", &lasts)]),
    )
}

/// In the largest unit that falls right.
// Bot: autoSanction.ts, `formatMinutes`.
fn duration(minutes: i64) -> String {
    const HOUR: i64 = 60;
    const DAY: i64 = 24 * HOUR;
    if minutes % DAY == 0 {
        format!("{} j", minutes / DAY)
    } else if minutes % HOUR == 0 {
        format!("{} h", minutes / HOUR)
    } else {
        format!("{minutes} min")
    }
}
