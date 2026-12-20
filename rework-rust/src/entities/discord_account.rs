use runique::prelude::*;

extend! {
    table: "eihwaz_users",
    fields: {
        id_discord: text [nullable, unique],
    }
}
