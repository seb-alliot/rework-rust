//! The accounts known to be one member's, group by group, under the settings.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Asked, Tab, show};
use base_web::response::Failure;
use dashboard_frame::{
    people::shown_members::MemberFiles,
    security::answers::{from_bot, show_page_again},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_members::double_accounts::{self, Group};
use tools::{
    forms::htmx_forms::{check_token, is_from_htmx, refused, saved_form, sent_field},
    writing::translated_texts::text_with,
};

/// As `linked_groups` of `components/security/linked_groups.html` takes it.
#[derive(Serialize)]
pub(super) struct ShownGroup {
    title: String,
    accounts: Vec<ShownAccount>,
}

#[derive(Serialize)]
struct ShownAccount {
    id: String,
    name: String,
    avatar_url: Option<String>,
    is_primary: bool,
}

/// The groups; none for who doesn't moderate, or when they can't be read.
pub(super) async fn shown_groups(
    engine: &AEngine,
    visit: &Visit,
    members: &MemberFiles<'_>,
) -> Vec<ShownGroup> {
    let groups = match double_accounts::groups(&engine.db, &visit.member).await {
        Ok(groups) => groups,
        Err(Failure::Db(error)) => {
            tracing::warn!(%error, "groupes de comptes liés illisibles");
            Vec::new()
        }
        Err(_) => Vec::new(),
    };
    let shown = |Group { accounts }: Group| ShownGroup {
        title: text_with("da_lg_group", &[("count", &accounts.len().to_string())]),
        accounts: accounts
            .into_iter()
            .map(|account| {
                let (name, avatar) = (account.username.as_deref(), account.avatar_url.as_deref());
                let shown = members.show(&account.user_id, name, avatar);
                ShownAccount {
                    id: shown.id,
                    name: shown.name,
                    avatar_url: shown.avatar_url,
                    is_primary: account.is_primary,
                }
            })
            .collect(),
    };
    groups.into_iter().map(shown).collect()
}

/// `POST /security/accounts/groups`: `account` becomes the main one of its group. The
/// bot writes it, then applies the sanctions of the group.
pub async fn choose_main_account(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let body = json!({ "userId": sent_field(&request, "account") });
    let chosen = match check_token(&request) {
        Ok(()) => visit
            .send_to_bot(Method::PUT, "/linked-groups/primary", &body)
            .await
            .map_err(from_bot),
        Err(why) => Err(why),
    };
    let page = Tab::CONFIG.address(visit.guild_id());
    if let Err(why) = chosen {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some("da_lg_done"), &page).await);
    }
    let parts = show(&engine, &visit, request, Tab::CONFIG, Asked::default()).await?;
    Ok(saved_form(parts))
}
