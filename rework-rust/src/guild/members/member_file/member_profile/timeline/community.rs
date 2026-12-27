//! Suggestions, answers to forms, giveaways won and reputation.
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{Condition, DerivePartialModel};

use super::{Actor, COMMUNITY, Event, Page, shortened};
use crate::member_file::member_profile::summary::won_by;
use entities_community_life::{giveaway, suggestion};
use entities_progression::{reputation_vote as vote, reputation_vote::ReputationVoteKind};
use entities_questionnaires::{custom_form as form, custom_form_submission as answer};

/// The statuses of a suggestion the staff said yes to.
const ACCEPTED: [&str; 3] = ["APPROVED", "IN_PROGRESS", "IMPLEMENTED"];

/// What the timeline reads of a suggestion.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "suggestion::Entity")]
struct Suggested {
    id: String,
    content: String,
    status: String,
    upvoters: Option<Vec<String>>,
    downvoters: Option<Vec<String>>,
    created_at: NaiveDateTime,
}

pub async fn suggestions(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let suggestions = suggestion::Entity::find()
        .filter(suggestion::Column::GuildId.eq(page.servers.data))
        .filter(suggestion::Column::UserId.eq(page.user_id))
        .filter(suggestion::Column::CreatedAt.lt(page.before))
        .order_by_desc(suggestion::Column::CreatedAt)
        .limit(page.size)
        .into_partial_model::<Suggested>()
        .all(db)
        .await?;
    let events = suggestions.into_iter().map(|suggestion| {
        let votes = [&suggestion.upvoters, &suggestion.downvoters]
            .map(|voters| voters.as_ref().map_or(0, Vec::len));
        let is_accepted = ACCEPTED.contains(&suggestion.status.as_str());
        Event::new(
            COMMUNITY,
            "suggestion.created",
            format!("suggestion:{}", suggestion.id),
            suggestion.created_at,
            tf("api.member_event_suggested", &votes),
        )
        .described(shortened(Some(&suggestion.content)))
        .linked("/suggestions")
        .toned(if is_accepted { "success" } else { "neutral" })
    });
    Ok(events.collect())
}

pub async fn form_answers(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let answers: Vec<(String, String, NaiveDateTime)> = answer::Entity::find()
        .select_only()
        .columns([
            answer::Column::Id,
            answer::Column::FormId,
            answer::Column::CreatedAt,
        ])
        .filter(answer::Column::GuildId.eq(page.servers.data))
        .filter(answer::Column::UserId.eq(page.user_id))
        .filter(answer::Column::CreatedAt.lt(page.before))
        .order_by_desc(answer::Column::CreatedAt)
        .limit(page.size)
        .into_tuple()
        .all(db)
        .await?;
    if answers.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<(String, String)> = form::Entity::find()
        .select_only()
        .columns([form::Column::Id, form::Column::Name])
        .filter(form::Column::Id.is_in(answers.iter().map(|(_, form_id, _)| form_id.as_str())))
        .into_tuple()
        .all(db)
        .await?;
    let names: HashMap<String, String> = names.into_iter().collect();

    let events = answers.into_iter().map(|(id, form_id, answered_at)| {
        let name = names.get(&form_id).map_or("", String::as_str);
        Event::new(
            COMMUNITY,
            "form.submitted",
            format!("form:{id}"),
            answered_at,
            tf("api.member_event_form", &[name]),
        )
        .linked(format!("/forms/{form_id}/responses"))
    });
    Ok(events.collect())
}

pub async fn giveaway_wins(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let won: Vec<(String, String, NaiveDateTime)> = giveaway::Entity::find()
        .select_only()
        .columns([
            giveaway::Column::Id,
            giveaway::Column::Prize,
            giveaway::Column::EndsAt,
        ])
        .filter(giveaway::Column::GuildId.eq(page.servers.data))
        .filter(won_by(page.user_id))
        .filter(giveaway::Column::EndsAt.lt(page.before))
        .order_by_desc(giveaway::Column::EndsAt)
        .limit(page.size)
        .into_tuple()
        .all(db)
        .await?;
    let events = won.into_iter().map(|(id, prize, ended_at)| {
        Event::new(
            COMMUNITY,
            "giveaway.won",
            format!("giveaway:{id}"),
            ended_at,
            tf("api.member_event_won", &[prize]),
        )
        .linked("/giveaways")
        .toned("success")
    });
    Ok(events.collect())
}

pub async fn reputation(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let votes = vote::Entity::find()
        .filter(vote::Column::GuildId.eq(page.servers.data))
        .filter(
            Condition::any()
                .add(vote::Column::ReceiverId.eq(page.user_id))
                .add(vote::Column::GiverId.eq(page.user_id)),
        )
        .filter(vote::Column::CreatedAt.lt(page.before))
        .order_by_desc(vote::Column::CreatedAt)
        .limit(page.size)
        .all(db)
        .await?;
    let events = votes.into_iter().map(|vote| {
        let is_received = vote.receiver_id == page.user_id;
        let other = if is_received {
            vote.giver_id
        } else {
            vote.receiver_id
        };
        let sign = if vote.value > 0 { '+' } else { '−' };
        let points = format!("{sign}{}", vote.value.unsigned_abs());
        // The staff writes an adjustment: nobody "gave" it.
        let is_adjustment = matches!(vote.kind, ReputationVoteKind::Adjustment);
        let title = match (is_adjustment, is_received) {
            (true, true) => "api.member_event_reputation_adjusted",
            (true, false) => "api.member_event_reputation_adjusting",
            (false, true) => "api.member_event_reputation_received",
            (false, false) => "api.member_event_reputation_given",
        };
        Event::new(
            COMMUNITY,
            if is_received {
                "reputation.received"
            } else {
                "reputation.given"
            },
            format!("rep:{}", vote.id),
            vote.created_at,
            tf(title, &[points]),
        )
        .described(shortened(vote.reason.as_deref()))
        .linked(format!("/members/{other}"))
        .by(Actor::known(other, None))
        .toned(if is_received && vote.value > 0 {
            "success"
        } else {
            "neutral"
        })
    });
    Ok(events.collect())
}
