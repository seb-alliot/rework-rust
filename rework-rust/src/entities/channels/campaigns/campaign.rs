use runique::prelude::*;

model! {
    Campaign,
    table: "campaigns",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        CampaignStatus as "CampaignStatus": [
            Draft = "DRAFT",
            Scheduled = "SCHEDULED",
            Running = "RUNNING",
            Completed = "COMPLETED",
            Cancelled = "CANCELLED",
        ],
    },
    {
        guild_id: text [required],
        name: text [required],
        description: text [nullable],

        status: choice [enum(CampaignStatus), default: "DRAFT"],
        // Origine des temps : les etapes se placent en decalage de cette date.
        start_at: timestamp [nullable],

        // ── Audience ───────────────────────────────────────────────────────────────
        // Tous les criteres se cumulent. Aucun critere = tout le serveur, ce qui
        // n'a de sens que pour une diffusion en salon.

        // Roles vises. Vide = pas de filtre par role.
        audience_role_ids: array(text) [nullable, default: []],
        // Roles exclus, appliques apres les roles vises.
        audience_exclude_role_ids: array(text) [nullable, default: []],
        // Niveau minimum (module Niveaux). null = pas de filtre.
        audience_min_level: int [nullable],
        // Anciennete minimale sur le serveur, en jours.
        audience_min_tenure_days: int [nullable],
        // Vise au contraire ceux qui n'ont rien poste depuis N jours.
        audience_inactive_days: int [nullable],

        // ── Diffusion multi-serveurs ───────────────────────────────────────────────
        // Serveurs supplementaires ou diffuser les etapes de type CHANNEL. Le bot
        // doit y etre present ; ceux qu'il ne voit pas sont ignores a l'envoi.
        target_guild_ids: array(text) [nullable, default: []],

        // ── Attribution ────────────────────────────────────────────────────────────
        // Code d'invitation attache a la campagne. Les arrivees passees par ce code
        // depuis `startAt` lui sont creditees.
        invite_code: text [nullable],

        created_by_user_id: text [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "campaigns_guildId_fkey",
        has_many: CampaignStep via campaign_id as steps,
    },
    meta: {
        indexes: [
            (guild_id, status) as "campaigns_guildId_status_idx",
            (status, start_at) as "campaigns_status_startAt_idx",
        ],
    },
}
