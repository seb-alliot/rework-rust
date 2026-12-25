use runique::prelude::*;

model! {
    ScheduledTask,
    table: "scheduled_tasks",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        // See SCHEDULED_TASK_TYPES in @kotbo/shared.
        kind: text [required, column: "type"],
        // Expression Cron (ex: "0 0 * * *")
        cron: text [required],
        enabled: bool [default: true],
        // ID Discord cible (ex. ID du salon)
        target_id: text [nullable],
        last_run: timestamp [nullable],

        // ── Type SEND_MESSAGE ──────────────────────────────────────────────────────
        // Texte poste dans le salon cible.
        message: text [nullable],
        // Embed facultatif : { title, description, color, imageUrl }. Un message
        // peut n'avoir que l'un ou l'autre, mais pas ni l'un ni l'autre.
        message_embed: json_binary [nullable],
        // Autorise @everyone, @here et les mentions de role. Refuse par defaut : une
        // tache qui se repete ne doit pas pouvoir pinger tout le serveur par
        // inadvertance, et le reglage se coche en connaissance de cause.
        allow_mentions: bool [default: false],
        // Tache a usage unique : desactivee juste apres son execution. Permet de
        // programmer un message a une date precise via un cron qui, sans cela, se
        // redeclencherait chaque annee.
        run_once: bool [default: false],

        // LAUNCH_GIVEAWAY: template launched each time; `targetId` replaces its channel.
        giveaway_template_id: Pk [nullable],

        // LAUNCH_XP_BOOST: multiplier and length of the boost.
        xp_boost_multiplier: float [nullable],
        xp_boost_hours: int [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: GiveawayTemplate via giveaway_template_id [set_null, cascade] as "scheduled_tasks_giveawayTemplateId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "scheduled_tasks_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "scheduled_tasks_guildId_idx",
            (giveaway_template_id) as "scheduled_tasks_giveawayTemplateId_idx",
        ],
    },
}
