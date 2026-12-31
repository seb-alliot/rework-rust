//! One page of the sanctions of a member, those of their linked accounts with them.
// Bot: sanction.ts, `buildSanctionListView`.
use runique::{chrono::TimeDelta, prelude::*, translation::Lang};

use base_discord::requests::messages::Embed;
use base_writing::sent_values::{cut_text, length};
use entities_sanctions::sanction::{Column, Entity, Model, SanctionType};
use guild_core::network::{data_server, data_server_of};
use guild_moderation::{
    applied_sanctions::{Person, duration, linked_accounts::accounts_of, warnings::Rules},
    bot_texts::said,
};

use crate::wording;

const PER_PAGE: u64 = 5;
const LONGEST_REASON: usize = 180;
const COLOR: u32 = 0x58_65_f2;

pub struct Page {
    pub embed: Embed,
    /// From 0.
    pub number: u64,
    /// One at least.
    pages: u64,
}

impl Page {
    pub fn is_first(&self) -> bool {
        self.number == 0
    }

    pub fn is_last(&self) -> bool {
        self.number + 1 >= self.pages
    }

    pub async fn read(
        db: &ADb,
        guild_id: &str,
        target: &Person,
        asked: u64,
        lang: Lang,
    ) -> Result<Self, DbErr> {
        let links_id = data_server(db, guild_id).await;
        let data_id = data_server_of(db, guild_id, Entity).await;
        let accounts = accounts_of(db, &links_id, &target.id).await?;
        let accounts = accounts.as_slice();
        let (total, summary) = tokio::try_join!(
            search!(Entity => GuildId eq data_id.as_str(), TargetUserId in (accounts)).count(db),
            counted(db, guild_id, &data_id, accounts),
        )?;
        let pages = total.div_ceil(PER_PAGE).max(1);
        let number = asked.min(pages - 1);
        let sanctions = search!(Entity =>
            GuildId eq data_id.as_str(), TargetUserId in (accounts), desc CreatedAt)
        .into_select()
        .offset(number * PER_PAGE)
        .limit(PER_PAGE)
        .all(db)
        .await?;

        let lines: Vec<String> = (number * PER_PAGE + 1..)
            .zip(&sanctions)
            .map(|(place, given)| lines_of(place, given, lang))
            .collect();
        let description = if lines.is_empty() {
            said(lang, "b1_no_sanctions_found", &[])
        } else {
            lines.join("\n\n")
        };
        let of_kind = |kind: SanctionType| {
            let found = summary.iter().find(|(counted, _)| *counted == kind);
            found.map_or(0, |(_, count)| *count).to_string()
        };
        let summary = [
            ("total", total.to_string()),
            ("warn", of_kind(SanctionType::Warn)),
            ("timeout", of_kind(SanctionType::Timeout)),
            ("kick", of_kind(SanctionType::Kick)),
            ("tempban", of_kind(SanctionType::TempBan)),
            ("ban", of_kind(SanctionType::Ban)),
        ];
        let summary = summary
            .each_ref()
            .map(|(name, count)| (*name, count.as_str()));
        let (current, last) = ((number + 1).to_string(), pages.to_string());
        let place = [("current", current.as_str()), ("total", &last)];
        let embed = Embed {
            title: said(
                lang,
                "b1_sanction_history_title",
                &[("target", &target.tag)],
            ),
            color: COLOR,
            description: Some(description),
            fields: vec![(
                said(lang, "b1_summary", &[]),
                said(lang, "b1_sanction_summary", &summary),
                false,
            )],
            footer: Some(said(lang, "b1_page_footer", &place)),
            ..Embed::default()
        };
        Ok(Self {
            embed,
            number,
            pages,
        })
    }
}

/// How many sanctions of each kind, those archived only when the server counts them.
pub async fn counted(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    accounts: &[String],
) -> Result<Vec<(SanctionType, i64)>, DbErr> {
    let mut given = search!(Entity => GuildId eq data_id, TargetUserId in (accounts));
    if !Rules::of(db, guild_id).await?.count_archived_in_warn_score {
        given = given.filter(Column::ArchivedAt.is_null());
    }
    given
        .into_select()
        .select_only()
        .column(Column::Kind)
        .column_as(Column::Id.count(), "given")
        .group_by(Column::Kind)
        .into_tuple()
        .all(db)
        .await
}

fn lines_of(place: u64, given: &Model, lang: Lang) -> String {
    let relative = |date: NaiveDateTime| format!("<t:{}:R>", date.and_utc().timestamp());

    let kind = given.kind.db_value();
    let named = wording::kind_or_reminder(kind, given.weight, lang);
    let status = wording::status(&given.status, lang);
    let lasts = given.duration_seconds.filter(|seconds| *seconds != 0);
    let lasts = lasts.map_or_else(String::new, |seconds| {
        let lasts = TimeDelta::seconds(i64::from(seconds));
        format!(" · {}", duration::in_full(lasts, lang))
    });
    let emoji = wording::emoji(kind);
    let head = format!("**{place}. {emoji} {named}** ({status}){lasts}");

    let reason = shortened(given.reason.trim(), lang);
    let reason = said(lang, "b1_sanction_line_reason", &[("reason", &reason)]);

    let moderator = given.moderator_tag.clone();
    let moderator = moderator.unwrap_or_else(|| format!("<@{}>", given.moderator_user_id));
    let created = relative(given.created_at);
    let about = [("moderator", moderator.as_str()), ("created", &created)];
    let by = said(lang, "b1_sanction_line_moderation", &about);

    let mut lines = vec![head, reason, by];
    if let Some(end) = given.expires_at {
        let end = relative(end);
        lines.push(said(lang, "b1_sanction_line_end", &[("date", &end)]));
    }
    lines.join("\n")
}

fn shortened(reason: &str, lang: Lang) -> String {
    if reason.is_empty() {
        said(lang, "b1_no_reason", &[])
    } else if length(reason) > LONGEST_REASON {
        format!("{}...", cut_text(reason, LONGEST_REASON - 3))
    } else {
        reason.to_string()
    }
}
