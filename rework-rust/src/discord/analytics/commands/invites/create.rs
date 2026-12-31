//! `/invites create`: an invitation that ends, that gives roles, or that lets in some
//! accounts only. The dashboard makes the same ones.
use runique::{prelude::tracing, translation::with_lang};
use twilight_model::{
    application::interaction::application_command::CommandOptionValue, channel::Attachment,
};

use super::{durations::seconds_in, ending, mentions_of, told_of, with_code, yes_or_no};
use base_discord::{
    requests::{
        api::HTTP,
        messages::{Embed, Message},
    },
    server_content::invitations::NewInvitation,
};
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::SUCCESS,
    sending::calls::CommandCall,
};
use guild_raid_protection::invites::new_invitation::{Made, Wanted, ids_in, make};

const LONGEST_SEC: f64 = 7.0 * 24.0 * 3600.0;
const MOST_USES: u32 = 100;
const LARGEST_FILE: u64 = 1_000_000;

pub async fn create(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let message = if call.is_privileged {
        match made(call, guild_id).await {
            Ok(embed) => Message::embed(embed),
            Err(why) => Message::text(why),
        }
    } else {
        Message::text(said(call.lang, "inv_err_manage_guild"))
    };
    call.edit_answer(&message).await
}

/// The error is what to tell the member.
async fn made(call: &CommandCall, guild_id: &str) -> Result<Embed, String> {
    let refused = |why: &str| said(call.lang, &format!("inv_err_{why}"));
    let seconds = seconds_in(call.text("expires")).ok_or_else(|| refused("duration"))?;
    let mut accounts = call.text("users").unwrap_or_default().to_string();
    if let Some(file) = sent_file(call) {
        let kind = file.content_type.as_deref().unwrap_or_default();
        if file.size > LARGEST_FILE || !(kind.is_empty() || kind.starts_with("text/")) {
            return Err(refused("file"));
        }
        let content = downloaded(&file.url).await;
        let content = content.map_err(|failure| told_of(call, &failure, "inv_err_create"))?;
        accounts.push('\n');
        accounts.push_str(&content);
    }
    // Discord holds the option within these bounds already.
    let uses = u32::try_from(call.integer("max_uses").unwrap_or(0));
    let uses = uses.ok().filter(|uses| *uses <= MOST_USES);
    let (Some(max_uses), 0.0..=LONGEST_SEC) = (uses, seconds) else {
        return Err(refused("bounds"));
    };

    let roles = ["role", "role2", "role3"].into_iter();
    let role_ids = roles.filter_map(|name| Some(call.role(name)?.id.to_string()));
    let channel_id = call
        .channel("channel")
        .map(|channel| channel.id.to_string());
    let invitation = NewInvitation {
        max_age: seconds as u32,
        max_uses,
        temporary: call.boolean("temporary") == Some(true),
        unique: true,
    };
    let reason = format!("[Kotbo] /invites create par {}", call.user_tag());
    // The refusals are written in the language being used.
    let making = async {
        let wanted = Wanted::new(
            channel_id,
            invitation,
            role_ids.collect(),
            ids_in(&accounts),
        )?;
        let made = make(&call.engine.db, guild_id, &call.user_id, &wanted, &reason).await?;
        Ok::<_, Failure>((wanted, made))
    };
    let (wanted, made) = with_lang(call.lang, making)
        .await
        .map_err(|failure| why_not(call, failure))?;
    Ok(described(call, &wanted, &made))
}

fn sent_file(call: &CommandCall) -> Option<&Attachment> {
    let [subcommand] = call.command.options.as_slice() else {
        return None;
    };
    let CommandOptionValue::SubCommand(options) = &subcommand.value else {
        return None;
    };
    let id = options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Attachment(id) if option.name == "users_file" => Some(id),
        _ => None,
    })?;
    call.command.resolved.as_ref()?.attachments.get(id)
}

async fn downloaded(url: &str) -> Result<String, Failed> {
    let unavailable = |error: reqwest::Error| {
        let error = error.without_url().to_string();
        tracing::warn!(error, "liste d'accès d'une invitation illisible");
        Failed::Undelivered("liste d'accès d'une invitation illisible")
    };
    let answer = HTTP.get(url).send().await.map_err(unavailable)?;
    // The text of an error holds no account: the invitation would let everybody in.
    let answer = answer.error_for_status().map_err(unavailable)?;
    answer.text().await.map_err(unavailable)
}

fn why_not(call: &CommandCall, failure: Failure) -> String {
    let failure: Failed = match failure {
        refused @ Failure::Refused(..) => {
            let why = refused.said();
            return why.unwrap_or_else(|| said(call.lang, "inv_err_create"));
        }
        Failure::Db(error) => error.into(),
        Failure::Discord(error) => with_code(error).into(),
    };
    told_of(call, &failure, "inv_err_create")
}

fn described(call: &CommandCall, wanted: &Wanted, made: &Made) -> Embed {
    let lang = call.lang;
    let field = |name: &str, value: String, is_beside: bool| {
        (said(lang, &format!("inv_field_{name}")), value, is_beside)
    };
    let uses = match wanted.invitation.max_uses {
        0 => said(lang, "inv_unlimited"),
        uses => uses.to_string(),
    };
    let ends_at = made.expires_at.as_deref().and_then(date_in);
    let mut fields = vec![
        field("link", made.url.clone(), false),
        field("expires", ending(ends_at, lang), true),
        field("uses", uses, true),
        field(
            "temporary",
            yes_or_no(wanted.invitation.temporary, lang),
            true,
        ),
    ];
    if !wanted.role_ids.is_empty() {
        fields.push(field("roles", mentions_of(&wanted.role_ids), false));
    }
    if !wanted.allowed_ids.is_empty() {
        let count = wanted.allowed_ids.len().to_string();
        let count = said_with(lang, "inv_allowed_count", &[("n", &count)]);
        fields.push(field("allowed", count, false));
    }
    Embed {
        title: said(lang, "inv_created_title"),
        color: SUCCESS,
        fields,
        ..Embed::default()
    }
}
