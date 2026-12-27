//! `/api/dashboard/guilds/{guild_id}/member-case-layout`: the tabs of a
//! member's sheet, in the order each staff role reads them.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::{db::now, whole_row::whole_row};
use base_discord::server_content::server;
use base_discord_people::identities::once_each;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{is_discord_id, strings_in},
    sent_values::{cut_text, text},
};
use entities_settings::member_case_layout::{ActiveModel, Column, Entity, Model};
use guild_core::{access::Own, journal, network::data_server};

const TABS: [&str; 15] = [
    "extra",
    "resume",
    "identite",
    "activite",
    "analytics",
    "contenu",
    "messages",
    "logs",
    "sanctions",
    "candidatures",
    "invites",
    "connexions",
    "linked_accounts",
    "notes",
    "wellbeing",
];
/// The sheet always keeps the tab it opens on.
const FIRST_TAB: &str = "resume";
const MOST_RULES: usize = 20;
const LONGEST_NAME: usize = 60;

async fn rules_of(db: &ADb, data_id: &str) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Position)
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSheetLayout<'a> {
    pub tab_order: &'a [String],
    pub hidden_tabs: &'a [String],
}

#[derive(Serialize)]
struct SheetLayouts<'a> {
    mine: Option<ShownSheetLayout<'a>>,
    /// Every rule, for an administrator only.
    #[serde(skip_serializing_if = "Option::is_none")]
    rules: Option<Vec<Value>>,
}

/// `GET /member-case-layout`: the first rule about a role of the reader, and
/// every rule for an administrator.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let (rules, reader) = tokio::join!(
        rules_of(db, &data_id),
        server::member(guild_id, &member.session.user_id)
    );
    let rules = rules?;

    // Without an answer from Discord, the sheet keeps its usual order.
    let reader = reader.ok();
    let reader = reader.as_deref().and_then(Option::as_ref);
    let mine = reader.and_then(|reader| {
        // Everybody has the role that bears the server's identifier.
        let has = |role: &String| role == guild_id || reader.has_role(role);
        rules
            .iter()
            .find(|rule| rule.role_ids.iter().flatten().any(has))
    });
    let mine = mine.map(|rule| ShownSheetLayout {
        tab_order: rule.tab_order.as_deref().unwrap_or_default(),
        hidden_tabs: rule.hidden_tabs.as_deref().unwrap_or_default(),
    });
    let is_admin = member.access.can_manage_settings();
    let rules = is_admin.then(|| rules.iter().map(whole_row).collect());
    Ok(Json(SheetLayouts { mine, rules }).into_response())
}

/// The texts of the list `sent` that `accepts` takes, each one once.
fn accepted_texts(sent: Option<&Value>, accepts: fn(&str) -> bool) -> Vec<String> {
    let texts = sent.into_iter().flat_map(strings_in);
    let texts = once_each(texts.filter(|one| accepts(one)));
    texts.into_iter().map(str::to_owned).collect()
}

#[derive(Serialize)]
pub struct OkAnswer {
    pub ok: bool,
    pub count: usize,
}

/// `PUT /member-case-layout`: `{ rules }`, which replace those saved.
pub async fn save_layout(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if !member.access.can_manage_settings() {
        let why = t("api.member_sheet_layout_admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let data_id = data_server(db, &member.guild_id).await;

    let sent = body.get("rules").and_then(Value::as_array);
    let at = now();
    let rules: Vec<ActiveModel> = sent
        .into_iter()
        .flatten()
        .take(MOST_RULES)
        .zip(1..)
        .map(|(rule, place): (&Value, i32)| {
            let name = cut_text(text(rule.get("name")), LONGEST_NAME);
            let name = if name.is_empty() {
                format!("Règle {place}")
            } else {
                name.to_owned()
            };
            let is_tab = |tab: &str| TABS.contains(&tab);
            let can_hide = |tab: &str| tab != FIRST_TAB && TABS.contains(&tab);
            ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.clone()),
                name: Set(name),
                position: Set(place - 1),
                role_ids: Set(Some(accepted_texts(rule.get("roleIds"), is_discord_id))),
                tab_order: Set(Some(accepted_texts(rule.get("tabOrder"), is_tab))),
                hidden_tabs: Set(Some(accepted_texts(rule.get("hiddenTabs"), can_hide))),
                created_at: Set(at),
                updated_at: Set(at),
            }
        })
        .collect();
    let count = rules.len();

    let transaction = db.begin().await?;
    Entity::delete_many()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .exec(&transaction)
        .await?;
    if !rules.is_empty() {
        Entity::insert_many(rules)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let entry = journal::Entry {
        module: "Fiche membre",
        action: "Disposition de la fiche membre",
        details: &format!("{count} règle(s) enregistrée(s)."),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(OkAnswer { ok: true, count }).into_response())
}
