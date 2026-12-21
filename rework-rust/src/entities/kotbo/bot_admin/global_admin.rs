use runique::prelude::*;

model! {
    GlobalAdmin,
    table: "global_admins",
    columns: camelCase,
    pk: user_id => Pk,
    {
        added_by: text [required],
        created_at: timestamp [auto_now],
    },
}
