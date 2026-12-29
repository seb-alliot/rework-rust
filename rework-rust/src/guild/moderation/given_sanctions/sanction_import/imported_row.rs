//! A sanction read in the file.
use runique::{
    prelude::{serde_json::Value, *},
    translation::{Lang, tf},
    utils::aliases::ADb,
};

use base_database::db::now;
use base_writing::{
    format::is_discord_id,
    sent_values::{date, text},
};
use entities_sanctions::sanction::{ActiveModel, Column, Entity, SanctionStatus, SanctionType};
use entities_settings::dashboard_audit_log as log;
use guild_core::{access::InGuild, language};

/// The same sanction given this close to another one is the same.
const SAME_WITHIN: runique::chrono::Duration = runique::chrono::Duration::seconds(60);

/// What is written for a sanction whose reason the file doesn't say.
const NO_REASON: &str = "defaults.imported_reason";

/// Whether both say the same, `NO_REASON` in any language: the server may have
/// changed its own since the first import.
fn is_same_reason(one: &str, other: &str) -> bool {
    let is_unsaid = |reason: &str| {
        let languages = language::AVAILABLE.into_iter();
        languages
            .map(Lang::from)
            .any(|lang| lang.get(NO_REASON) == reason)
    };
    one == other || (is_unsaid(one) && is_unsaid(other))
}

/// Where the rows go.
pub(super) struct Place<'a> {
    pub guild_id: &'a str,
    /// The server whose data this one uses.
    pub data_id: &'a str,
    /// The bot they come from, empty when it isn't said.
    pub source: &'a str,
    pub lang: Lang,
}

/// A row that can be added.
pub(super) struct Row {
    /// Its place in the file.
    pub(super) index: usize,
    pub(super) kind: SanctionType,
    pub(super) target_id: String,
    pub(super) target_tag: String,
    moderator_id: String,
    moderator_tag: String,
    reason: String,
    created_at: NaiveDateTime,
    /// For a sanction that ends.
    seconds: Option<i32>,
}

/// The sanctions the server already has for the members of the file, and those of the
/// file as they are met: a sanction written twice in it is added once.
pub(super) struct Known(HashMap<String, Vec<(SanctionType, String, NaiveDateTime)>>);

impl Known {
    pub(super) async fn of(db: &ADb, data_id: &str, rows: &[Row]) -> Result<Self, DbErr> {
        let targets: HashSet<&str> = rows.iter().map(|row| row.target_id.as_str()).collect();
        let sanctions: Vec<(String, SanctionType, String, NaiveDateTime)> = search!(Entity =>
            GuildId eq data_id, TargetUserId in (targets))
        .into_select()
        .select_only()
        .columns([
            Column::TargetUserId,
            Column::Kind,
            Column::Reason,
            Column::CreatedAt,
        ])
        .into_tuple()
        .all(db)
        .await?;
        let mut known: HashMap<_, Vec<_>> = HashMap::new();
        for (target_id, kind, reason, created_at) in sanctions {
            let of_target = known.entry(target_id).or_default();
            of_target.push((kind, reason, created_at));
        }
        Ok(Self(known))
    }

    /// Whether `row` wasn't there yet; it is from now on.
    pub(super) fn is_new(&mut self, row: &Row) -> bool {
        let of_target = self.0.get(&row.target_id).map_or(&[][..], Vec::as_slice);
        let is_there = of_target.iter().any(|(kind, reason, created_at)| {
            *kind == row.kind
                && is_same_reason(reason, &row.reason)
                && (*created_at - row.created_at).abs() <= SAME_WITHIN
        });
        if !is_there {
            let of_target = self.0.entry(row.target_id.clone()).or_default();
            of_target.push((row.kind.clone(), row.reason.clone(), row.created_at));
        }
        !is_there
    }
}

impl Row {
    /// The row `sent`, or why it can't be read.
    pub(super) fn of(
        (index, sent): (usize, &Value),
        member: &InGuild,
        lang: Lang,
    ) -> Result<Self, String> {
        let session = &member.session;
        let read = |name: &str| text(sent.get(name));
        let or = |text: &str, usual: &str| match text {
            "" => usual.to_string(),
            text => text.to_string(),
        };
        let wrong = |why: &str, name: &str| tf(why, &[read(name)]);
        let kind = read("type").to_uppercase().parse::<SanctionType>().ok();
        let kind = kind
            .filter(|kind| !matches!(kind, SanctionType::Jail))
            .ok_or_else(|| wrong("api.sanction_import_type_wrong", "type"))?;
        let target_id = Some(read("targetUserId"))
            .filter(|id| is_discord_id(id))
            .ok_or_else(|| wrong("api.sanction_import_target_wrong", "targetUserId"))?;
        let created_at = sent
            .get("createdAt")
            .and_then(date)
            .ok_or_else(|| wrong("api.sanction_import_date_wrong", "createdAt"))?;
        let moderator_id = Some(read("moderatorUserId")).filter(|id| is_discord_id(id));
        let moderator_id = moderator_id.unwrap_or(&session.user_id);
        let unnamed = if moderator_id == session.user_id {
            session.username.as_str()
        } else {
            "Import"
        };
        let ends = matches!(kind, SanctionType::Timeout | SanctionType::TempBan);
        let seconds = sent["durationSeconds"]
            .as_f64()
            .filter(|seconds| ends && *seconds >= 1.0);
        Ok(Self {
            index,
            kind,
            target_tag: or(read("targetTag"), target_id),
            target_id: target_id.to_string(),
            moderator_tag: or(read("moderatorTag"), unnamed),
            moderator_id: moderator_id.to_string(),
            reason: or(read("reason"), &lang.get(NO_REASON)),
            created_at,
            seconds: seconds.map(|seconds| seconds as i32),
        })
    }

    /// Adds `rows` in one write.
    pub(super) async fn add_all(db: &ADb, rows: &[Self], place: &Place<'_>) -> Result<(), DbErr> {
        if rows.is_empty() {
            return Ok(());
        }
        Entity::insert_many(rows.iter().map(|row| row.as_sanction(place)))
            .exec_without_returning(db)
            .await?;
        Ok(())
    }

    pub(super) async fn add(&self, db: &ADb, place: &Place<'_>) -> Result<(), DbErr> {
        Entity::insert(self.as_sanction(place))
            .exec_without_returning(db)
            .await?;
        Ok(())
    }

    fn as_sanction(&self, place: &Place<'_>) -> ActiveModel {
        let (source, lang) = (place.source, place.lang);
        let ends_at = self
            .seconds
            .map(|seconds| self.created_at + runique::chrono::Duration::seconds(seconds.into()));
        let still_runs = ends_at.is_some_and(|end| end > now());
        ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(place.data_id.to_string()),
            origin_guild_id: Set(Some(place.guild_id.to_string())),
            kind: Set(self.kind.clone()),
            status: Set(if still_runs {
                SanctionStatus::Active
            } else {
                SanctionStatus::Resolved
            }),
            target_user_id: Set(self.target_id.clone()),
            target_tag: Set(Some(self.target_tag.clone())),
            moderator_user_id: Set(self.moderator_id.clone()),
            moderator_tag: Set(Some(self.moderator_tag.clone())),
            reason: Set(self.reason.clone()),
            duration_seconds: Set(self.seconds),
            expires_at: Set(ends_at),
            next_action_at: Set(ends_at.filter(|_| still_runs)),
            resolved_at: Set((!still_runs).then(|| ends_at.unwrap_or(self.created_at))),
            resolution_note: Set(Some(if source.is_empty() {
                lang.get("defaults.imported_from_file").into_owned()
            } else {
                lang.format("defaults.imported_from", &[source])
            })),
            created_at: Set(self.created_at),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    pub(super) fn log(&self, guild_id: &str, source: &str) -> log::ActiveModel {
        let target = format!("{} ({})", self.target_tag, self.target_id);
        let mut details = format!(
            "Type: {} | Cible: {target} | Modérateur: {} | Raison: {}",
            self.kind.db_value(),
            self.moderator_tag,
            self.reason
        );
        if !source.is_empty() {
            details.push_str(&format!(" | Source: {source}"));
        }
        log::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            user: Set(format!("{} ({})", self.moderator_tag, self.moderator_id)),
            action: Set("Sanction - Import".to_string()),
            context: Set(target),
            module: Set("Modération".to_string()),
            event_type: Set("Manuel".to_string()),
            details: Set(details),
            date_iso: Set(now()),
            ..Default::default()
        }
    }
}
