//! The appeals of a server as their public page reads them.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use super::{
    eligibility::{self, Shown},
    open_rules,
};
use base_auth::session::Session;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_questionnaires::custom_form as form;
use entities_sanctions::ban_appeal as appeal;
use guild_core::network::data_server_of;
use guild_custom_forms::appearance;

const ICON_SIZE: u16 = 256;

/// What the page shows to `member`, `None` for a visitor who isn't signed in.
pub async fn shown(db: &ADb, guild_id: &str, member: Option<&Session>) -> Result<Value, Failure> {
    let rules = open_rules(db, guild_id).await?;
    let Some((name, icon)) = identities::of_server(guild_id, ICON_SIZE).await else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let data_id = data_server_of(db, guild_id, appeal::Entity).await;

    let viewer = match member {
        Some(member) => {
            let user_id = member.user_id.as_str();
            let eligibility = eligibility::of(db, guild_id, &data_id, user_id, &rules).await?;
            json!({
                "userId": user_id,
                "username": member.username,
                "eligibility": Shown::from(eligibility),
                "latestAppeal": latest(db, &data_id, user_id).await?,
            })
        }
        None => Value::Null,
    };

    let kinds = rules.contestable();
    let by_kind: Vec<(&str, &str)> = kinds
        .iter()
        .filter_map(|kind| {
            let form = rules.forms_by_kind()?.get(*kind)?.as_str()?.trim();
            (!form.is_empty()).then_some((*kind, form))
        })
        .collect();
    let usual = rules.0.as_ref().and_then(|saved| saved.form_id.as_deref());
    let named = by_kind.iter().map(|(_, form)| *form).chain(usual);
    let form_data_id = data_server_of(db, guild_id, form::Entity).await;
    let forms = forms_of(db, &form_data_id, named.collect()).await?;
    let forms_by_kind: Map<String, Value> = by_kind
        .iter()
        .filter_map(|(kind, form)| Some(((*kind).to_string(), forms.get(*form)?.clone())))
        .collect();
    let saved = rules.0.as_ref();
    Ok(json!({
        "guildId": guild_id,
        "guildName": name,
        "guildIcon": icon,
        "welcomeText": rules.own_text(|saved| saved.welcome_text.as_deref()),
        "cooldownDays": saved.map(|saved| saved.cooldown_days),
        "appealableTypes": kinds,
        "maxSanctionsPerAppeal": saved.map(|saved| saved.max_sanctions_per_appeal),
        "form": usual.and_then(|form| forms.get(form)),
        "formsByType": forms_by_kind,
        "viewer": viewer,
    }))
}

/// The forms `ids` of the server, cleaned again before being served.
async fn forms_of(
    db: &ADb,
    data_id: &str,
    ids: HashSet<&str>,
) -> Result<HashMap<String, Value>, DbErr> {
    type Row = (String, Value, Option<Value>, Option<String>);

    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let forms: Vec<Row> = search!(form::Entity => GuildId eq data_id, Id in (ids))
        .into_select()
        .select_only()
        .columns([
            form::Column::Id,
            form::Column::Structure,
            form::Column::Theme,
            form::Column::CustomCss,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let forms = forms.into_iter().map(|(id, structure, theme, css)| {
        let css = css.map(Value::String);
        let shown = json!({
            "id": id,
            "structure": structure,
            "theme": appearance::theme(theme.as_ref()),
            "customCss": appearance::css(css.as_ref()),
        });
        (id, shown)
    });
    Ok(forms.collect())
}

/// The last appeal of the member, with what they and the staff wrote.
async fn latest(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<Value>, DbErr> {
    let latest = search!(appeal::Entity => GuildId eq data_id, UserId eq user_id, desc CreatedAt)
        .first(db)
        .await?;
    Ok(latest.map(|latest| {
        json!({
            "id": latest.id,
            "status": latest.status.db_value(),
            "createdAt": iso_date(&latest.created_at),
            "decidedAt": latest.decided_at.as_ref().map(iso_date),
            "decisionReason": latest.decision_reason,
            "infoRequest": latest.info_request,
            "infoResponse": latest.info_response,
            "messages": latest.messages,
        })
    }))
}
