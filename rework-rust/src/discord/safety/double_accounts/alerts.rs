//! What the staff answers to an alert: the accounts are one member's, or they aren't.
// Bot: dcDetectionService.ts, `handleDCInteraction`.
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use guild_members::double_accounts::{Decided, Pair, clear, confirm, refuse_link};

/// What the link says of itself, on every server.
const REASON: &str = "Validé par la modération (Interface de détection ou signalement).";

/// The accounts a button is about.
struct About<'a> {
    guild_id: &'a str,
    account: &'a str,
    /// `None` when no other account was found.
    other: Option<&'a str>,
}

impl<'a> About<'a> {
    /// `None` when there is nothing to decide, or not for who pressed.
    async fn read(call: &'a ComponentCall) -> Result<Option<Self>, Failed> {
        let Some(guild_id) = call.guild_id.as_deref() else {
            return Ok(None);
        };
        if !may_moderate(call, guild_id).await? {
            refuse(call, "x2_ih_dc_no_permission").await?;
            return Ok(None);
        }
        // `dc_validate_link:{account}:{other}`, or `dc_validate_{account}_{other}`.
        let name = call.custom_id.as_str();
        let accounts = name.split_once(':').map(|(_, accounts)| accounts);
        let accounts = accounts.or_else(|| name.splitn(3, '_').nth(2));
        let mut accounts = accounts.unwrap_or_default().split([':', '_']);
        let account = accounts.next().filter(|account| !account.is_empty());
        let other = accounts.next();
        Ok(account.map(|account| Self {
            guild_id,
            account,
            other: other.filter(|other| !other.is_empty() && *other != "none"),
        }))
    }
}

async fn refuse(call: &ComponentCall, why: &str) -> Result<(), Failed> {
    call.answer_privately(&Message::text(said(call.lang, why)))
        .await
}

pub async fn link(call: &ComponentCall) -> Result<(), Failed> {
    let Some(about) = About::read(call).await? else {
        return Ok(());
    };
    let Some(other) = about.other else {
        return refuse(call, "x7_dcdetect_no_alt").await;
    };
    call.update_later().await?;
    let decided = Decided {
        accounts: &[about.account, other],
        by: &call.user_id,
        keeps_score: false,
    };
    confirm(&call.engine, about.guild_id, decided, REASON).await?;
    let values = [
        ("user", about.account),
        ("alt", other),
        ("staff", &*call.user_id),
    ];
    call.settle(said_with(call.lang, "x7_dcdetect_linked", &values))
        .await
}

pub async fn dismiss(call: &ComponentCall) -> Result<(), Failed> {
    let Some(about) = About::read(call).await? else {
        return Ok(());
    };
    call.update_later().await?;
    let accounts: Vec<&str> = [about.account].into_iter().chain(about.other).collect();
    let decided = Decided {
        accounts: &accounts,
        by: &call.user_id,
        keeps_score: false,
    };
    clear(&call.engine, about.guild_id, decided).await?;
    // The link a member asked for waits on the dashboard too.
    let pair = about.other.and_then(|other| Pair::of(about.account, other));
    if let Some(pair) = pair {
        refuse_link(&call.engine, about.guild_id, &pair).await?;
    }
    let values = [("staff", &*call.user_id)];
    call.settle(said_with(call.lang, "x7_dcdetect_false_positive", &values))
        .await
}
