use runique::prelude::*;

model! {
    CampaignStep,
    table: "campaign_steps",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        CampaignDelivery as "CampaignDelivery": [
            Channel = "CHANNEL",
            Dm = "DM",
        ],
        CampaignStepStatus as "CampaignStepStatus": [
            Pending = "PENDING",
            Sent = "SENT",
            Failed = "FAILED",
            Skipped = "SKIPPED",
        ],
    },
    {
        campaign_id: Pk [required],

        // Ordre d'affichage. L'envoi suit `offsetMinutes`, pas cette position.
        position: int [default: 0],
        // Decalage par rapport a `Campaign.startAt`. Negatif pour un teaser.
        offset_minutes: int [default: 0],

        delivery: choice [enum(CampaignDelivery), default: "CHANNEL"],
        // Salon vise pour une etape CHANNEL. Ignore pour une etape DM.
        channel_id: text [nullable],
        content: text [required],
        // Embed facultatif : { title, description, color, imageUrl }.
        embed: json_binary [nullable],

        status: choice [enum(CampaignStepStatus), default: "PENDING"],
        sent_at: timestamp [nullable],
        // Message poste, pour aller y relire les reactions.
        message_id: text [nullable],
        // Erreur de la derniere tentative, conservee pour le diagnostic.
        last_error: text [nullable],

        // ── Mesures ────────────────────────────────────────────────────────────────
        // Membres retenus par le ciblage au moment de l'envoi.
        recipient_count: int [default: 0],
        // Envois reussis (une etape CHANNEL vaut 1 si le message est parti).
        delivered_count: int [default: 0],
        // MP refuses, salon introuvable, permission manquante.
        failed_count: int [default: 0],
        // Reactions relevees sur le message poste, a la derniere mesure.
        reaction_count: int [default: 0],
        metrics_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Campaign via campaign_id [cascade, cascade] as "campaign_steps_campaignId_fkey",
    },
    meta: {
        indexes: [
            (campaign_id, position) as "campaign_steps_campaignId_position_idx",
            (status) as "campaign_steps_status_idx",
        ],
    },
}
