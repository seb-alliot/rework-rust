use runique::prelude::*;

model! {
    DoingList,
    table: "doing_lists",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [nullable],
        // Clés des modules reliés (« suggestions », « tickets ») : seuls leurs
        // éléments peuvent être épinglés dans la liste.
        modules: array(text) [nullable],
        // Préfixe des clés de cartes (« BOUT » → BOUT-12), unique sur le serveur.
        key: text [required],
        // Prochain numéro de carte : un numéro n'est jamais réattribué.
        next_number: int [default: 1],

        created_by_id: text [required],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Tutorats dont cette liste porte les missions.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "doing_lists_guildId_fkey",
        has_many: DoingListColumn via list_id as columns,
        has_many: DoingListItem via list_id as items,
        has_many: TestingPeriod via doing_list_id as testing_periods,
    },
    meta: {
        unique_together: [
            (guild_id, key) as "doing_lists_guildId_key_key",
        ],
        indexes: [
            (guild_id) as "doing_lists_guildId_idx",
        ],
    },
}
