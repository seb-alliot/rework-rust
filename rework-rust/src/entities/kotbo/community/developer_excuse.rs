use runique::prelude::*;

model! {
    DeveloperExcuse,
    table: "developer_excuses",
    pk: id => Pk,
    {
        text: text [required],
        language: text [default: "fr"],
        category: text [nullable],
        created_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (language),
            (category),
        ],
    },
}
