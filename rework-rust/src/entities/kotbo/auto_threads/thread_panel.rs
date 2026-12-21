use runique::prelude::*;

model! {
    ThreadPanel,
    table: "thread_panels",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        // Message publié. Vide tant que le panneau n'a pas été envoyé.
        message_id: text [nullable],

        // Nom affiché dans le dashboard.
        name: text [default: "Panneau de discussion"],
        enabled: bool [default: true],
        title: text [required],
        description: text [default: ""],
        color: text [default: "#5865f2"],
        image_url: text [nullable],
        // Salon des journaux de création et d'actions. Vide : aucun journal.
        log_channel_id: text [nullable],
        buttons: json_binary [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "thread_panels_guildId_fkey",
        has_many: PanelThread via panel_id as threads,
    },
    meta: {
        indexes: [
            (guild_id) as "thread_panels_guildId_idx",
        ],
    },
}
