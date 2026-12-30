//! A toxic message or nickname: removed and sanctioned when the bot acts alone, shown to
//! the staff otherwise.
// Bot: aegisActions.ts, `handleToxic`.
use runique::prelude::*;

use super::{
    api::Notes,
    cards::{self, toxic},
    found::{Found, points},
    queue::Source,
};
use base_discord::requests::messages::{self, Mentions, Message};
use base_web::response::Failure;
use entities_protection::aegis_detection::ActiveModel;
use guild_automod::aegis::detections::{
    evidence::{USUAL_CONTEXT, capture, with_excerpt},
    sanctioned::{self, Done, deed_of},
};
use guild_moderation::{applied_sanctions::Person, bot_texts::said};

/// How long the channel is told why a message is gone.
const NOTICE_STAYS: Duration = Duration::from_secs(6);

pub struct Judged {
    /// Without a toxicity, AegisAI was out of reach: a banned word was found.
    pub notes: Notes,
    pub is_late: bool,
    /// `false` when the staff decides.
    pub acts_alone: bool,
    /// What the card adds.
    pub note: Option<String>,
}

pub async fn handle(found: &Found<'_>, judged: Judged) -> Result<(), Failure> {
    let Found { db, job, lang, .. } = *found;
    let guild_id = job.guild_id.as_str();
    let is_nickname = job.source == Source::Nickname;
    let message_id = job.message_id.as_deref();
    // Before anything is removed, and even for the staff to decide: the author may remove
    // the message meanwhile.
    let evidence = if is_nickname {
        None
    } else {
        capture(db, guild_id, &job.channel_id, message_id, USUAL_CONTEXT).await
    };
    let Judged {
        notes,
        is_late,
        mut acts_alone,
        mut note,
    } = judged;
    if acts_alone && found.settings.is_review_only {
        acts_alone = false;
        note = Some(said(lang, "y2_aa_free_plan", &[]));
    }
    // Gone already, by its author or by another filter: nobody is sanctioned blindly.
    if acts_alone && !is_nickname && !is_there(found).await {
        acts_alone = false;
        note = Some(said(lang, "y2_aa_message_gone", &[]));
    }

    let row = ActiveModel {
        kind: Set("TOXIC".to_string()),
        source: Set(job.source.name().to_string()),
        target_user_id: Set(job.target_id.clone()),
        toxicity: Set(notes.toxicity),
        emotion: Set(notes.emotion.map(|felt| felt.label.name().to_string())),
        emotion_score: Set(notes.emotion.map(|felt| felt.score)),
        excerpt: Set(Some(job.excerpt.clone())),
        late: Set(is_late),
        evidence_url: Set(evidence.clone()),
        ..found.row()
    };
    let card_channel = found.settings.review_channel_id.as_deref();
    if !acts_alone {
        let detection = found
            .write(ActiveModel {
                action: Set("REVIEW".to_string()),
                status: Set("PENDING".to_string()),
                ..row
            })
            .await?;
        let body = toxic(&detection, note.as_deref(), lang);
        cards::post(db, card_channel, &detection, body, false, lang).await;
        return Ok(());
    }

    let moderator = Person::bot().await?;
    let score = notes
        .toxicity
        .map(|score| format!(" ({} %)", points(score)));
    let score = [("score", score.as_deref().unwrap_or_default())];
    let named = |key: &str| with_excerpt(&said(lang, key, &score), Some(&job.excerpt));
    let deed = deed_of(found.settings);
    let judging = |reason| sanctioned::Judged {
        db,
        guild_id,
        author_id: &job.author_id,
        reason,
        moderator: &moderator,
    };
    let Done {
        action,
        sanction_id,
    } = if is_nickname {
        let reason = named("y2_aa_reason_nick");
        let (done, is_renamed) = judging(&reason).replace_nickname(deed, lang).await;
        if !is_renamed {
            note = Some(said(lang, "y2_aa_nick_kept", &[]));
        }
        done
    } else {
        let reason = named("y2_aa_reason_message");
        remove(found, &reason).await;
        if found.settings.notify_member {
            tell_channel(found).await;
        }
        let links: Vec<String> = evidence.into_iter().collect();
        judging(&reason).sanction(deed, &links).await
    };

    let rule = said(
        lang,
        if is_nickname {
            "y2_aa_rule_nick"
        } else {
            "y2_aa_rule_message"
        },
        &[],
    );
    found.trigger(&job.author_id, &rule, told_as(&action));
    let written = found
        .write(ActiveModel {
            action: Set(action),
            status: Set("AUTO".to_string()),
            sanction_id: Set(sanction_id),
            ..row
        })
        .await;
    match written {
        Ok(detection) => {
            let body = toxic(&detection, note.as_deref(), lang);
            cards::post(db, card_channel, &detection, body, false, lang).await;
        }
        // Starting again would sanction twice.
        Err(error) => tracing::error!(%error, guild_id, "action AegisAI non enregistrée"),
    }
    Ok(())
}

/// The action as AutoMod names its own.
fn told_as(action: &str) -> &'static str {
    match action {
        "DELETE" => "DELETE",
        _ if action.ends_with("TIMEOUT") => "TIMEOUT",
        _ if action.ends_with("WARN") => "WARN",
        _ => "LOG",
    }
}

/// One that can't be read counts as gone.
async fn is_there(found: &Found<'_>) -> bool {
    let channel_id = found.job.channel_id.as_str();
    let Some(message_id) = found.job.message_id.as_deref() else {
        return false;
    };
    match messages::read(channel_id, message_id).await {
        Ok(message) => message.is_some(),
        Err(error) => {
            tracing::warn!(%error, channel_id, message_id, "message toxique illisible");
            false
        }
    }
}

async fn remove(found: &Found<'_>, reason: &str) {
    let channel_id = found.job.channel_id.as_str();
    let Some(message_id) = found.job.message_id.as_deref() else {
        return;
    };
    if let Err(error) = messages::remove(channel_id, message_id, reason).await {
        tracing::warn!(%error, channel_id, message_id, "message toxique non retiré");
    }
}

/// Says why the message is gone, then takes it back.
async fn tell_channel(found: &Found<'_>) {
    let author_id = found.job.author_id.as_str();
    let text = said(found.lang, "y2_aa_removed_insult", &[("userId", author_id)]);
    let notice = Message::text(text).notifying(Mentions::of_member(author_id));
    let channel_id = found.job.channel_id.clone();
    let notice_id = match messages::post(&channel_id, &notice).await {
        Ok(notice_id) => notice_id,
        Err(error) => {
            tracing::debug!(%error, channel_id, "avis d'AegisAI non posté");
            return;
        }
    };
    tokio::spawn(async move {
        tokio::time::sleep(NOTICE_STAYS).await;
        if let Err(error) = messages::remove(&channel_id, &notice_id, "").await {
            tracing::debug!(%error, channel_id, "avis d'AegisAI non retiré");
        }
    });
}
