use runique::prelude::*;

model! {
    CampaignStep,
    table: "campaign_steps",
    pk: id => Pk,
    enums: {
        CampaignDelivery: [
            Channel = "CHANNEL",
            Dm = "DM",
        ],
        CampaignStepStatus: [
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
        embed: json [nullable],

        status: choice [enum(CampaignStepStatus), default: "PENDING"],
        sent_at: timestamp_tz [nullable],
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
        metrics_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Campaign via campaign_id [cascade],
    },
    meta: {
        indexes: [
            (campaign_id, position),
            (status),
        ],
    },
}
