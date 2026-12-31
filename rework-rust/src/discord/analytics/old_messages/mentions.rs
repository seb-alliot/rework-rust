//! Who the old messages mention, found in their text: it was once not kept.
use std::collections::BTreeSet;

use runique::prelude::*;
use sea_query::CaseStatement;

use base_bot::presence;
use entities_measures::message_log::{Column, Entity};

const PART: u64 = 1000;

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("<@!?([0-9]+)>").expect("a valid pattern"));

/// Gives how many messages were filled. Those already filled aren't touched: it can be
/// stopped and started again.
pub(super) async fn fill(db: &ADb, guild_id: &str) -> Result<u64, DbErr> {
    let nobody = || Column::MentionedUserIds.eq(Vec::<String>::new());
    let mut filled = 0;
    let mut cursor: Option<String> = None;
    while !presence::is_blocked() {
        // Those that only mention roles come back empty: the cursor goes past them.
        let mut found = search!(Entity => GuildId eq guild_id, Content contains "<@")
            .into_select()
            .filter(nobody());
        if let Some(cursor) = &cursor {
            found = found.filter(Column::Id.gt(cursor));
        }
        let messages: Vec<(String, String)> = found
            .select_only()
            .columns([Column::Id, Column::Content])
            .order_by_asc(Column::Id)
            .limit(PART)
            .into_tuple()
            .all(db)
            .await?;
        let Some((last, _)) = messages.last() else {
            break;
        };
        cursor = Some(last.clone());

        // One write for all of them.
        let (mut ids, mut lists) = (Vec::new(), CaseStatement::new());
        for (id, content) in &messages {
            let mentioned = MENTION.captures_iter(content);
            let mentioned: BTreeSet<&str> = mentioned
                .filter_map(|mention| mention.get(1))
                .map(|member| member.as_str())
                .collect();
            if !mentioned.is_empty() {
                let mentioned: Vec<String> = mentioned.into_iter().map(str::to_string).collect();
                lists = lists.case(Column::Id.eq(id), Expr::value(mentioned));
                ids.push(id);
            }
        }
        if ids.is_empty() {
            continue;
        }
        let written = Entity::update_many()
            .col_expr(Column::MentionedUserIds, lists.into())
            .filter(Column::Id.is_in(ids))
            .filter(nobody())
            .exec(db)
            .await?;
        filled += written.rows_affected;
    }
    Ok(filled)
}
