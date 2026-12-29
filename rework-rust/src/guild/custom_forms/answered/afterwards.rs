//! What an answer sets off once it is kept: an application for a form that recruits, a
//! word to the staff, the automatic answers and the workflows. What fails is only logged.
// Bot: customFormService.ts, `processCustomFormSubmissionSideEffects`, `publishFormSubmitted`.
use runique::{
    prelude::{Serialize, serde_json::Value, *},
    translation::Lang,
    utils::aliases::ADb,
};

use crate::closure;
use base_bot::told::{
    after_write::{FORM_ANSWERED, tell_bot_about},
    business_events::{BusinessEvent, FormAnswer, announce},
};
use base_database::db::{now, read_column, short_id};
use base_discord::{
    DiscordError,
    requests::messages::{self, Embed, Message},
    server_content::channels::to_write_in,
};
use base_writing::format::iso_date;
use entities_questionnaires::{
    custom_form as form, custom_form_submission as answer,
    recruitment_candidature::{self as candidature, CandidatureStatus},
};
use entities_servers::guild;
use guild_core::language::spoken_on;
use guild_recruitment_forms::open_positions::follow_candidatures;

const COLOR: u32 = 0x63_66_F1;

/// What `buildFormModal` of the bot asks when a form has no question for Discord, and how
/// its answer is named.
const ONLY_QUESTION: (&str, &str) = ("default_response", "Votre message");

pub(super) struct Answered {
    pub(super) engine: AEngine,
    pub(super) form: form::Model,
    pub(super) saved: answer::Model,
    /// Discord said who answers; without it, anyone could name someone else.
    pub(super) is_signed_in: bool,
}

/// What the automatic answers read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    user_id: String,
    form_id: String,
    answers: Value,
}

fn tell_automatic_answers(guild_id: &str, user_id: String, form_id: String, answers: Value) {
    let told = Told {
        user_id,
        form_id,
        answers,
    };
    tell_bot_about(guild_id, FORM_ANSWERED, told);
}

impl Answered {
    pub(super) async fn follow(self) {
        let db = &self.engine.db;
        if self.form.max_submissions.is_some() {
            closure::follow(db, &self.form.id).await;
        }
        if self.form.is_recruitment
            && let Err(error) = self.apply(db).await
        {
            tracing::error!(%error, form_id = %self.form.id, "candidature du formulaire non créée");
        }
        let (form, saved) = (self.form, self.saved);
        let user_id = saved.user_id.filter(|id| !id.is_empty());
        let user_id = user_id.filter(|_| self.is_signed_in);
        let guild_id = form.guild_id;
        let event = BusinessEvent::FormSubmitted {
            form_id: form.id.clone(),
            form_name: form.name,
            submission_id: saved.id,
            user_id: user_id.clone(),
            author_name: saved.username.or(saved.user_tag).unwrap_or_default(),
            answers: under_questions(&form.structure, &saved.data),
        };
        announce(&guild_id, &event);
        if let Some(user_id) = user_id {
            tell_automatic_answers(&guild_id, user_id, form.id, saved.data);
        }
    }

    /// The answer of a form that recruits is an application too.
    async fn apply(&self, db: &ADb) -> Result<(), DbErr> {
        let (form, saved) = (&self.form, &self.saved);
        let member_id = saved.user_id.as_deref().filter(|id| !id.is_empty());
        let new = candidature::ActiveModel {
            id: Set(short_id()),
            guild_id: Set(form.guild_id.clone()),
            custom_form_id: Set(Some(form.id.clone())),
            discord_id: Set(member_id.map(String::from)),
            username: Set(saved.username.clone()),
            data: Set(saved.data.clone()),
            status: Set(CandidatureStatus::Pending),
            ..Default::default()
        };
        let applied = new.insert(db).await?;
        follow_candidatures(db, &form.id).await;

        let Some(channel_id) = channel_of_applications(db, &form.guild_id).await? else {
            return Ok(());
        };
        let lang = spoken_on(db, &form.guild_id).await;
        let none = lang.get("bot.y2_cf_not_provided");
        let member = member_id.map_or_else(|| none.to_string(), |id| format!("<@{id}>"));
        let name = applied.username.as_deref().unwrap_or(&none);
        let told = lang.get("bot.y2_cf_app_desc");
        let told = filled(
            &told,
            &[
                ("{discord}", &member),
                ("{form}", &form.name),
                ("{name}", name),
            ],
        );
        let title = lang.get("bot.y2_cf_app_title").into_owned();
        tell_staff(&form.guild_id, &channel_id, title, told, &lang, &applied.id).await;
        Ok(())
    }
}

/// `text` with each mark replaced once, whatever the values hold.
fn filled(text: &str, values: &[(&str, &str)]) -> String {
    let mut told = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        told.push_str(&rest[..at]);
        rest = &rest[at..];
        match values.iter().find(|(mark, _)| rest.starts_with(mark)) {
            Some((mark, value)) => {
                told.push_str(value);
                rest = &rest[mark.len()..];
            }
            None => {
                told.push('{');
                rest = &rest[1..];
            }
        }
    }
    told.push_str(rest);
    told
}

/// Where the staff is told of the applications.
async fn channel_of_applications(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    let channel_id = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::RecruitmentLogChannelId,
        (guild::Column::Id, guild_id),
    );
    let channel_id = channel_id.await?.flatten();
    Ok(channel_id.filter(|id| !id.is_empty()))
}

async fn tell_staff(
    guild_id: &str,
    channel_id: &str,
    title: String,
    told: String,
    lang: &Lang,
    application_id: &str,
) {
    let footer = lang.get("bot.y2_cf_app_footer");
    let embed = Embed {
        title,
        description: Some(told),
        color: COLOR,
        footer: Some(footer.replace("{id}", application_id)),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let posted: Result<(), DiscordError> = async {
        if to_write_in(guild_id, channel_id).await?.is_some() {
            messages::post(channel_id, &Message::embed(embed)).await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = posted {
        tracing::warn!(%error, guild_id, "candidature non annoncée au staff");
    }
}

/// What follows an application sent with a former recruitment form named `form_name`.
pub(super) async fn follow_former(engine: AEngine, form_name: String, applied: candidature::Model) {
    let db = &engine.db;
    let guild_id = &applied.guild_id;
    match channel_of_applications(db, guild_id).await {
        Ok(Some(channel_id)) => {
            let lang = spoken_on(db, guild_id).await;
            let none = lang.get("bot.y2_cf_not_provided");
            let member = applied.discord_id.as_ref();
            let member = member.map_or_else(|| none.to_string(), |id| format!("<@{id}>"));
            let email = applied.email.as_deref().unwrap_or(&none);
            let told = lang.get("api.recruitment_form_answered");
            let told = filled(
                &told,
                &[
                    ("{form}", &form_name),
                    ("{discord}", &member),
                    ("{email}", email),
                ],
            );
            let title = lang.get("api.recruitment_form_answered_title").into_owned();
            tell_staff(guild_id, &channel_id, title, told, &lang, &applied.id).await;
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, guild_id, "salon des candidatures illisible"),
    }
    if let (Some(user_id), Some(form_id)) = (applied.discord_id, applied.form_id) {
        tell_automatic_answers(&applied.guild_id, user_id, form_id, applied.data);
    }
}

/// The answers in the order of the form, each under its question; the empty ones left out.
// Bot: customFormAnswers.ts.
fn under_questions(structure: &Value, answers: &Value) -> Vec<FormAnswer> {
    let fields = structure["fields"].as_array().into_iter().flatten();
    let questions: Vec<(&str, &str)> = fields
        .filter_map(|field| {
            let id = field["id"].as_str()?;
            Some((id, field["label"].as_str().unwrap_or(id)))
        })
        .collect();
    let Some(answers) = answers.as_object() else {
        return Vec::new();
    };
    let is_asked = |id: &str| questions.iter().any(|(asked, _)| *asked == id);
    let others = answers.keys().map(String::as_str);
    let others = others.filter(|id| !is_asked(id)).map(|id| {
        let (only, named) = ONLY_QUESTION;
        (id, if id == only { named } else { id })
    });
    let all = questions.iter().copied().chain(others);
    all.filter_map(|(id, label)| {
        let value = written(answers.get(id)?);
        let value = value.trim();
        (!value.is_empty()).then(|| FormAnswer {
            label: label.to_string(),
            value: value.to_string(),
        })
    })
    .collect()
}

fn written(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(several) => several.iter().map(written).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}
