//! The fields of a card a request changes.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::Unchanged;

use super::{DEEPEST, LONGEST_DESCRIPTION, new_card::parent_in};
use crate::{
    refused,
    sent::{self, CARD_KINDS, LONGEST_TITLE, PRIORITIES, known_value, non_empty_text},
};
use base_web::response::Failure;
use entities_team::{doing_list as list, doing_list_item as card};

/// The fields of the card the request changes, and their names as the thread of
/// the card tells them.
pub(super) async fn changes_in(
    db: &ADb,
    list: &list::Model,
    card: &card::Model,
    body: &Value,
) -> Result<(card::ActiveModel, Vec<&'static str>), Failure> {
    let invalid = |why: &str| refused(StatusCode::BAD_REQUEST, why);
    let mut changes = card::ActiveModel {
        id: Unchanged(card.id.clone()),
        ..Default::default()
    };
    let mut fields = Vec::new();
    if body.get("title").is_some() {
        let title = non_empty_text(body.get("title"), LONGEST_TITLE);
        changes.title = Set(title.ok_or_else(|| invalid("api.list_card_title_missing"))?);
        fields.push("title");
    }
    if body.get("description").is_some() {
        changes.description = Set(non_empty_text(body.get("description"), LONGEST_DESCRIPTION));
        fields.push("description");
    }
    if let Some(sent) = body.get("priority") {
        let priority = known_value(Some(sent), &PRIORITIES);
        if priority.is_none() && !sent.is_null() {
            return Err(invalid("api.list_priority_unknown"));
        }
        changes.priority = Set(priority.map(str::to_string));
        fields.push("priority");
    }
    if let Some(sent) = body.get("dueDate") {
        let due_date = sent::due_date(sent);
        changes.due_date = Set(due_date.map_err(|_| invalid("api.list_due_date_unreadable"))?);
        fields.push("dueDate");
    }
    if body.get("labels").is_some() {
        changes.labels = Set(Some(sent::labels(body.get("labels"))));
        fields.push("labels");
    }
    if body.get("checklist").is_some() {
        changes.checklist = Set(sent::checklist(body.get("checklist")));
        fields.push("checklist");
    }
    if body.get("type").is_some() {
        let kind = known_value(body.get("type"), &CARD_KINDS);
        changes.kind = Set(kind
            .ok_or_else(|| invalid("api.list_card_kind_unknown"))?
            .to_string());
        fields.push("type");
    }
    if let Some(sent) = body.get("estimate") {
        let estimate = sent::estimate(sent);
        changes.estimate = Set(estimate.map_err(|_| invalid("api.list_estimate_invalid"))?);
        fields.push("estimate");
    }
    if let Some(sent) = body.get("parentId") {
        changes.parent_id = Set(if sent.is_null() {
            None
        } else {
            let missing = || invalid("api.list_parent_not_found");
            let parent_id = parent_in(db, list, sent.as_str().ok_or_else(missing)?).await?;
            // Up the parents of the one wanted: finding the card there would
            // make a loop.
            let parents = parents_in(db, &list.id).await?;
            let mut above = Some(&parent_id);
            for _ in 0..DEEPEST {
                let Some(id) = above else {
                    break;
                };
                if *id == card.id {
                    return Err(invalid("api.list_parent_loop"));
                }
                above = parents.get(id);
            }
            Some(parent_id)
        });
        fields.push("parentId");
    }
    Ok((changes, fields))
}

/// The parent of each card of the list that has one: it is always in the same list.
async fn parents_in(db: &ADb, list_id: &str) -> Result<HashMap<String, String>, DbErr> {
    let parents = card::Entity::find()
        .select_only()
        .columns([card::Column::Id, card::Column::ParentId])
        .filter(card::Column::ListId.eq(list_id))
        .filter(card::Column::ParentId.is_not_null())
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    Ok(parents.into_iter().collect())
}
