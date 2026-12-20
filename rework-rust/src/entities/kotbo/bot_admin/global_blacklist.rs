use runique::prelude::*;

model! {
    GlobalBlacklist,
    table: "global_blacklist",
    pk: user_id => Pk,
    {
        reason: text [nullable],
        added_by: text [required],
        created_at: timestamp_tz [auto_now],
    },
}
