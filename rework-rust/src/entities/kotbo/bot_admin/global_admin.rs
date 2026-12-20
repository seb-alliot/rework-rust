use runique::prelude::*;

model! {
    GlobalAdmin,
    table: "global_admins",
    pk: user_id => Pk,
    {
        added_by: text [required],
        created_at: timestamp_tz [auto_now],
    },
}
