//! The two accounts of a link.
use runique::{prelude::*, translation::t};

use base::common::writing::format::is_discord_id;

/// The member of the address: the handler gives it with `add_value`.
pub const FIRST: &str = "user1_id";
/// The account the page sends.
pub const SECOND: &str = "user2_id";

/// A link is kept one way only: the smaller identifier first, in the order of
/// the texts.
pub fn sort(form: &mut impl RuniqueForm) -> Result<(), StrMap> {
    let [account, other] = [FIRST, SECOND].map(|name| form.cleaned::<String>(name));
    let (Some(account), Some(other)) = (
        account.filter(|id| is_discord_id(id)),
        other.filter(|id| is_discord_id(id)),
    ) else {
        let why = t("api.member_id_invalid").into_owned();
        return Err(StrMap::from([(SECOND.to_string(), why)]));
    };
    if account > other {
        form.add_value(FIRST, &other).add_value(SECOND, &account);
    }
    Ok(())
}
