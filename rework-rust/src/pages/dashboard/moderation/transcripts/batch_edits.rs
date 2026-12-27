//! What is done at once of the entries picked in a copy.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    bot_answers::{Detail, Entry, Mask, Meta},
    desk::{Desk, asked_transcript},
    entries::{holds, is_gone, members_to_rename},
    server_names::ServerNames,
    show_part,
    viewer::{path_of, shown_entries},
    writes::{failed_on_original, say_why},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use tools::{
    forms::htmx_forms::{check_token, sent_field, with_failure_message},
    writing::translated_texts::{text, text_with},
};

/// What a button of the toolbar does.
#[derive(Clone, Copy)]
enum Change {
    Remove,
    Restore,
    Mask,
    Unmask,
    Pseudonymize,
}

/// What is sent to the bot, and how many entries, or members, it changes.
struct Edit {
    body: Value,
    count: usize,
}

impl Change {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "remove" => Self::Remove,
            "restore" => Self::Restore,
            "mask" => Self::Mask,
            "unmask" => Self::Unmask,
            "pseudonymize" => Self::Pseudonymize,
            _ => return None,
        })
    }

    /// The bot takes each list whole: what is already in it stays.
    fn of(self, picked: &[&Entry], meta: &Meta, field: &str) -> Edit {
        match self {
            Self::Remove => {
                let entries = picked.iter().filter(|entry| !is_gone(entry, meta));
                let added: Vec<&String> = entries.map(|entry| &entry.id).collect();
                let count = added.len();
                let removed: Vec<&String> = meta.removed_entry_ids.iter().chain(added).collect();
                Edit {
                    body: json!({ "removedEntryIds": removed }),
                    count,
                }
            }
            Self::Restore => {
                let entries = picked.iter().filter(|entry| is_gone(entry, meta));
                let restored: HashSet<&String> = entries.map(|entry| &entry.id).collect();
                let removed = meta.removed_entry_ids.iter();
                let left: Vec<&String> = removed.filter(|id| !restored.contains(id)).collect();
                Edit {
                    body: json!({ "removedEntryIds": left }),
                    count: restored.len(),
                }
            }
            Self::Mask => masked(picked, meta, field, true),
            Self::Unmask => masked(picked, meta, field, false),
            Self::Pseudonymize => {
                let mut renamed: Vec<&str> = Vec::new();
                for id in picked
                    .iter()
                    .flat_map(|entry| members_to_rename(entry, meta))
                {
                    if !renamed.contains(&id) {
                        renamed.push(id);
                    }
                }
                let known = meta.pseudonymize.iter().map(String::as_str);
                let all: Vec<&str> = known.chain(renamed.iter().copied()).collect();
                Edit {
                    body: json!({ "pseudonymize": all }),
                    count: renamed.len(),
                }
            }
        }
    }
}

/// The `field` of the entries that have it, masked or not.
fn masked(picked: &[&Entry], meta: &Meta, field: &str, is_masked: bool) -> Edit {
    let holders = picked.iter().filter(|entry| holds(entry, meta, field));
    let ids: Vec<&String> = holders.map(|entry| &entry.id).collect();
    let others = meta.masks.iter();
    let others = others.filter(|mask| mask.field != field || !ids.contains(&&mask.entry_id));
    let mut masks: Vec<Mask> = others.cloned().collect();
    if is_masked {
        masks.extend(ids.iter().map(|id| Mask {
            entry_id: (*id).clone(),
            field: field.to_string(),
        }));
    }
    Edit {
        body: json!({ "masks": masks }),
        count: ids.len(),
    }
}

/// `POST /logs/transcripts/{transcript_id}/{change}`: `remove`, `restore`, `mask`,
/// `unmask` or `pseudonymize`. Answers with the entries.
pub async fn change_entries(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let change = request.get_path("change").and_then(Change::named);
    let (Some(change), Some(id)) = (change, asked_transcript(&request)) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    check_token(&request)?;
    let desk = Desk::open(&engine, &visit).await?;
    let mut detail = read(&visit, &id).await?;
    let count = {
        let entries = detail.entries().ok_or_else(unread)?;
        let sent = sent_field(&request, "entries").split(',');
        let sent: HashSet<&str> = sent.map(str::trim).collect();
        let picked: Vec<&Entry> = entries
            .iter()
            .filter(|entry| sent.contains(entry.id.as_str()))
            .collect();
        let edit = change.of(&picked, &detail.meta, sent_field(&request, "field"));
        if edit.count > 0 {
            let path = path_of(&id);
            let edited = visit.send_to_bot(Method::PATCH, &path, &edit.body).await;
            if let Err(refusal) = edited {
                return Ok(say_why(&request, &visit, failed_on_original(refusal)).await);
            }
        }
        edit.count
    };
    if count > 0 {
        detail = read(&visit, &id).await?;
    }
    let names = ServerNames::ask(visit.guild_id()).await;
    let entries = shown_entries(&desk, &detail, &names).ok_or_else(unread)?;
    let part = show_part(request, "entries", entries);
    if count == 0 {
        return Ok(part);
    }
    let said = text_with("tls_batch_done", &[("count", &count.to_string())]);
    Ok(with_failure_message(part, &said))
}

async fn read(visit: &Visit, id: &str) -> Result<Detail, Failure> {
    let detail = visit.ask_bot_to_work(&path_of(id)).await;
    detail.ok_or_else(unread)
}

fn unread() -> Failure {
    Failure::refused(StatusCode::BAD_GATEWAY, &text("tl_err_load"))
}
