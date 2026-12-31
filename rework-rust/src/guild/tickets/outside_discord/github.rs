//! An issue on GitHub from a ticket. It may be public: only what the staff wrote for it is
//! sent, with the number and the type of the ticket, never what was said there nor by whom.
// Bot: ticketGithubService.ts.
use reqwest::Client;
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::json, *},
    sea_orm::{Condition, ExprTrait},
    translation::Lang,
};

use crate::cycle::{NotDone, said, said_with};
use base_database::db::now;
use base_security::secret_box;
use base_writing::sent_values::cut_text;
use entities_support::{
    ticket::{ActiveModel, Column, Entity, Model},
    ticket_github_integration as integration,
};
use guild_core::free_plan;

const LONGEST_TITLE: usize = 256;
const LONGEST_SUMMARY: usize = 1500;
/// What the database keeps of a failure.
const LONGEST_FAILURE: usize = 200;

const PATIENCE: Duration = Duration::from_secs(10);

/// In place of the address of the issue while it is being created: the TypeScript bot reads
/// it too.
const PENDING: &str = "pending";
/// Past that, nobody is creating it any more: the bot stopped in between.
const ABANDONED_AFTER: TimeDelta = TimeDelta::minutes(2);

static GITHUB: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .user_agent("Kotbo")
        .timeout(PATIENCE)
        .build()
        .expect("the HTTP client can be built")
});

/// An issue, as GitHub describes it.
#[derive(Deserialize)]
pub struct Issue {
    pub number: i32,
    #[serde(rename = "html_url")]
    pub url: String,
}

/// Creates the issue of the ticket on the repository of its server; a ticket has only one.
/// Who calls checks the rights. Refused, and written, in `lang`.
pub async fn create_issue(
    db: &ADb,
    ticket: &Model,
    title: &str,
    summary: &str,
    lang: Lang,
) -> Result<Issue, NotDone> {
    let refused = |key: &str| Err(NotDone::Refused(said(&lang, key)));
    let guild_id = ticket.guild_id.as_str();
    if free_plan::is_on(db, guild_id).await? {
        return refused("tkg_err_plan");
    }
    let chosen = search!(integration::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let Some(chosen) = chosen else {
        return refused("tkg_err_not_configured");
    };
    match ticket.github_issue_url.as_deref() {
        Some(PENDING) if ticket.updated_at >= now() - ABANDONED_AFTER => {
            return refused("tkg_err_busy");
        }
        None | Some(PENDING) => {}
        Some(url) => {
            let why = said_with(&lang, "tkg_err_exists", &[("url", url)]);
            return Err(NotDone::Refused(why));
        }
    }
    let Some(token) = secret_box::open(&chosen.token_enc).filter(|token| !token.is_empty()) else {
        return refused("tkg_err_token");
    };
    if !claim(db, &ticket.id).await? {
        return refused("tkg_err_busy");
    }

    let title = match cut_text(title.trim(), LONGEST_TITLE) {
        "" => cut_text(&ticket.reason, LONGEST_TITLE),
        title => title,
    };
    let body = body_of(ticket, summary, lang);
    match ask(&token, &chosen, title, &body).await {
        Ok(issue) => {
            keep(db, &ticket.id, &issue).await?;
            count(db, guild_id).await;
            Ok(issue)
        }
        Err(why) => {
            tracing::warn!(ticket_id = %ticket.id, why, "issue GitHub non créée");
            release(db, &ticket.id).await?;
            note_failure(db, guild_id, &why).await;
            let why = said_with(&lang, "tkg_err_failed", &[("error", &why)]);
            Err(NotDone::Refused(why))
        }
    }
}

/// Takes the place of the issue before GitHub is asked: two calls don't create two.
// Bot: a stop during the call left `pending` for good, and the ticket « busy » with it.
async fn claim(db: &ADb, ticket_id: &str) -> Result<bool, DbErr> {
    let abandoned = Condition::all()
        .add(Column::GithubIssueUrl.eq(PENDING))
        .add(Column::UpdatedAt.lt(now() - ABANDONED_AFTER));
    let is_free = Condition::any()
        .add(Column::GithubIssueUrl.is_null())
        .add(abandoned);
    let claimed = Entity::update_many()
        .set(ActiveModel {
            github_issue_url: Set(Some(PENDING.to_string())),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::Id.eq(ticket_id))
        .filter(is_free)
        .exec(db)
        .await?;
    Ok(claimed.rows_affected > 0)
}

async fn release(db: &ADb, ticket_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            github_issue_url: Set(None),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::Id.eq(ticket_id))
        .filter(Column::GithubIssueUrl.eq(PENDING))
        .exec(db)
        .await?;
    Ok(())
}

async fn keep(db: &ADb, ticket_id: &str, issue: &Issue) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            github_issue_number: Set(Some(issue.number)),
            github_issue_url: Set(Some(issue.url.clone())),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::Id.eq(ticket_id))
        .exec(db)
        .await?;
    Ok(())
}

/// What the staff wrote, then where the issue comes from.
fn body_of(ticket: &Model, summary: &str, lang: Lang) -> String {
    let kind = ticket.ticket_type_label.as_deref().unwrap_or("—");
    let date = ticket.created_at.format("%Y-%m-%d").to_string();
    let about = [
        ("ticket", ticket.id.as_str()),
        ("type", kind),
        ("date", date.as_str()),
    ];
    let foot = format!("---\n{}", said_with(&lang, "tkg_issue_footer", &about));
    match cut_text(summary.trim(), LONGEST_SUMMARY) {
        "" => foot,
        summary => format!("{summary}\n\n{foot}"),
    }
}

/// The error is what the dashboard shows: it never holds the token.
async fn ask(
    token: &str,
    chosen: &integration::Model,
    title: &str,
    body: &str,
) -> Result<Issue, String> {
    let mut issue = json!({ "title": title, "body": body });
    if !chosen.labels.is_empty() {
        issue["labels"] = json!(chosen.labels);
    }
    let address = format!("https://api.github.com/repos/{}/issues", chosen.repo);
    let sent = GITHUB
        .post(address)
        .bearer_auth(token)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .json(&issue)
        .send()
        .await;
    let answer = sent.map_err(|_| "GitHub ne répond pas.")?;
    let status = answer.status();
    if !status.is_success() {
        return Err(refusal(status.as_u16()));
    }
    let issue = answer.json().await;
    issue.map_err(|_| "Réponse de GitHub illisible.".to_string())
}

fn refusal(status: u16) -> String {
    match status {
        401 => "HTTP 401 : jeton refusé ou expiré.".to_string(),
        403 => "HTTP 403 : droits insuffisants ou limite atteinte.".to_string(),
        404 => "HTTP 404 : dépôt introuvable, ou jeton sans accès à ce dépôt.".to_string(),
        410 => "HTTP 410 : les issues sont désactivées sur ce dépôt.".to_string(),
        _ => format!("HTTP {status}"),
    }
}

/// One more issue for the dashboard. It exists already: a failure is only logged.
async fn count(db: &ADb, guild_id: &str) {
    let created = integration::Column::IssuesCreated;
    let counted = integration::Entity::update_many()
        .set(integration::ActiveModel {
            last_ok_at: Set(Some(now())),
            last_error: Set(None),
            last_error_at: Set(None),
            updated_at: Set(now()),
            ..<integration::ActiveModel as Default>::default()
        })
        .col_expr(created, Expr::col(created).add(1))
        .filter(integration::Column::GuildId.eq(guild_id))
        .exec(db)
        .await;
    if let Err(error) = counted {
        tracing::warn!(%error, guild_id, "issue GitHub non comptée");
    }
}

/// Keeps the failure for the dashboard.
async fn note_failure(db: &ADb, guild_id: &str, why: &str) {
    let noted = integration::Entity::update_many()
        .set(integration::ActiveModel {
            last_error: Set(Some(cut_text(why, LONGEST_FAILURE).to_string())),
            last_error_at: Set(Some(now())),
            updated_at: Set(now()),
            ..<integration::ActiveModel as Default>::default()
        })
        .filter(integration::Column::GuildId.eq(guild_id))
        .exec(db)
        .await;
    if let Err(error) = noted {
        tracing::warn!(%error, guild_id, "échec GitHub non gardé");
    }
}
