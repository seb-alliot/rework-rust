use runique::prelude::*;

model! {
    GlobalBlacklist,
    table: "global_blacklist",
    columns: camelCase,
    pk: user_id => Pk,
    {
        reason: text [nullable],
        added_by: text [required],
        created_at: timestamp [auto_now],
    },
}
