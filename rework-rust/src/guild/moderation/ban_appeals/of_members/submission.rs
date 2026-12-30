//! The appeal a member sends: written, then told to the staff and to the moderators
//! whose sanctions it contests.
use runique::sea_orm::TransactionTrait;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::eligibility::{self, Blocked};
use crate::{
    ban_appeals::{
        member_messages::Sender,
        server_rules::ServerRules,
        staff_message::{items_of, publish, staff_page},
        wording::kind_label,
    },
    bot_texts::said,
};
use base_auth::session::Session;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_sanctions::{
    ban_appeal::{self as appeal, BanAppealStatus, Model as Appeal},
    ban_appeal_sanction::{self as contested, AppealItemOutcome, Model as Contested},
    sanction,
};
use guild_core::{hold_server, network::data_server_of};

const MOST_PICKED: usize = 25;
const LONGEST_STATEMENT: usize = 1500;

/// What the member sent: their answers to the form, the sanctions they picked and what
/// they say of each.
pub struct Sent<'a> {
    answers: &'a Value,
    picked: Vec<&'a str>,
    statements: HashMap<&'a str, &'a str>,
}

impl<'a> Sent<'a> {
    pub fn read(body: &'a Value) -> Result<Self, Failure> {
        let answers = body.get("data").filter(|data| data.is_object());
        let answers = answers.ok_or_else(|| {
            Failure::refused(StatusCode::BAD_REQUEST, &t("api.appeal_answers_missing"))
        })?;
        let picked = body.get("sanctionIds").and_then(Value::as_array);
        let mut picked: Vec<&str> = picked
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| !id.is_empty())
            .take(MOST_PICKED)
            .collect();
        let mut seen = HashSet::new();
        picked.retain(|id| seen.insert(*id));
        let statements = body.get("statements").and_then(Value::as_object);
        let statements = statements
            .into_iter()
            .flatten()
            .filter_map(|(id, said)| Some((id.as_str(), said.as_str()?.trim())))
            .filter(|(_, said)| !said.is_empty())
            .collect();
        Ok(Self {
            answers,
            picked,
            statements,
        })
    }
}

/// Takes the appeal of `member` and gives its identifier.
pub(super) async fn submit(
    db: &ADb,
    guild_id: &str,
    rules: &ServerRules,
    member: &Session,
    sent: &Sent<'_>,
) -> Result<String, Failure> {
    let data_id = data_server_of(db, guild_id, appeal::Entity).await;
    let user_id = member.user_id.as_str();
    let open = eligibility::of(db, guild_id, &data_id, user_id, rules)
        .await?
        .map_err(|blocked| refused(blocked.name()))?;
    // Only what was just found open to them: the sanction of somebody else can't be named.
    let picked: Option<Vec<&sanction::Model>> = sent
        .picked
        .iter()
        .map(|id| open.sanctions.iter().find(|given| given.id == **id))
        .collect();
    let picked = picked.ok_or_else(|| refused("invalid_sanction"))?;
    if picked.len() > open.most_at_once {
        return Err(refused("too_many_sanctions"));
    }
    if picked.is_empty() && !open.is_banned {
        return Err(refused("no_sanction_selected"));
    }

    let kinds: Vec<&str> = picked.iter().map(|given| given.kind.db_value()).collect();
    let transaction = db.begin().await?;
    // Sent twice at once, it is taken once.
    hold_server(&transaction, &data_id).await?;
    let waiting = search!(appeal::Entity =>
        GuildId eq data_id.as_str(), UserId eq user_id,
        Status in [BanAppealStatus::Pending, BanAppealStatus::NeedsInfo])
    .into_select()
    .count(&transaction)
    .await?;
    if waiting > 0 {
        return Err(refused(Blocked::ActiveAppeal.name()));
    }
    let taken = appeal::ActiveModel {
        guild_id: Set(data_id.clone()),
        user_id: Set(user_id.to_string()),
        user_tag: Set(Some(member.username.clone())),
        avatar: Set(member.avatar.clone()),
        data: Set(sent.answers.clone()),
        form_id: Set(rules.form_for(&kinds)),
        ban_reason: Set(open.ban_reason.clone()),
        status: Set(BanAppealStatus::Pending),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    for given in &picked {
        let statement = sent.statements.get(given.id.as_str());
        let statement = statement.map(|said| cut_text(said, LONGEST_STATEMENT).to_string());
        contests(&taken, given, statement)?
            .insert(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let items = items_of(db, &taken.id).await?;
    announce(
        guild_id,
        &BusinessEvent::BanAppealSubmitted {
            appeal_id: taken.id.clone(),
            user_id: user_id.to_string(),
            user_tag: member.username.clone(),
            sanction_count: i64::try_from(items.len()).unwrap_or(i64::MAX),
        },
    );
    publish(db, guild_id, rules, &taken, &items).await;
    if rules
        .0
        .as_ref()
        .is_some_and(|saved| saved.notify_issuing_moderator)
    {
        tell_moderators(db, guild_id, member, &items).await;
    }
    Ok(taken.id)
}

/// The line of the appeal about the sanction `given`, as it was when contested.
fn contests(
    appeal: &Appeal,
    given: &sanction::Model,
    statement: Option<String>,
) -> Result<contested::ActiveModel, Failure> {
    let kind = given.kind.db_value();
    Ok(contested::ActiveModel {
        appeal_id: Set(appeal.id.clone()),
        guild_id: Set(appeal.guild_id.clone()),
        sanction_id: Set(Some(given.id.clone())),
        sanction_type: Set(kind.parse().map_err(|()| refused("invalid_sanction"))?),
        sanction_reason: Set(given.reason.clone()),
        sanction_created_at: Set(given.created_at),
        moderator_user_id: Set(Some(given.moderator_user_id.clone())),
        moderator_tag: Set(given.moderator_tag.clone()),
        member_statement: Set(statement),
        outcome: Set(AppealItemOutcome::Pending),
        ..Default::default()
    })
}

/// Tells each moderator which of their sanctions are contested: they may add what they
/// know before the verdict.
async fn tell_moderators(db: &ADb, guild_id: &str, member: &Session, items: &[Contested]) {
    const LONGEST_REASON: usize = 150;

    let sender = Sender::of(db, guild_id).await;
    let lang = sender.lang;
    let mut told: Vec<&str> = Vec::new();
    for moderator in items
        .iter()
        .filter_map(|item| item.moderator_user_id.as_deref())
    {
        if moderator.is_empty() || told.contains(&moderator) {
            continue;
        }
        told.push(moderator);
        let mut lines = vec![
            said(lang, "y6_appeal_mod_intro", &[("server", &sender.name)]),
            said(
                lang,
                "y6_appeal_mod_member",
                &[("member", &member.username)],
            ),
        ];
        let own = items
            .iter()
            .filter(|item| item.moderator_user_id.as_deref() == Some(moderator));
        lines.extend(own.map(|item| {
            let kind = kind_label(item.sanction_type.db_value(), lang);
            let reason = cut_text(&item.sanction_reason, LONGEST_REASON);
            let about = [("type", kind.as_str()), ("reason", reason)];
            said(lang, "y6_appeal_mod_line", &about)
        }));
        lines.push(String::new());
        lines.push(said(
            lang,
            "y6_appeal_mod_context",
            &[("url", &staff_page())],
        ));
        let message = lines.join("\n");
        sender.write_to_moderator(db, moderator, &message).await;
    }
}

/// What the page answers to `blocked_by`, which it knows too.
fn refused(blocked_by: &str) -> Failure {
    let why = t(&format!("api.appeal_blocked_{blocked_by}"));
    let said = json!({ "error": why, "blockedBy": blocked_by });
    Failure::Refused(StatusCode::FORBIDDEN, said)
}
