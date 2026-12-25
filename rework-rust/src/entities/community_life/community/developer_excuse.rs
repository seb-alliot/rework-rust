use runique::prelude::*;

model! {
    DeveloperExcuse,
    table: "developer_excuses",
    columns: camelCase,
    pk: id => Pk,
    {
        text: text [required],
        language: text [default: "fr"],
        category: text [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (language) as "developer_excuses_language_idx",
            (category) as "developer_excuses_category_idx",
        ],
    },
}
