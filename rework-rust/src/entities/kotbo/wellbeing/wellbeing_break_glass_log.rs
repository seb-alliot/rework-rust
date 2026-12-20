use runique::prelude::*;

model! {
    WellbeingBreakGlassLog,
    table: "wellbeing_break_glass_logs",
    pk: id => Pk,
    {
        guild_id: text [required],
        actor_id: text [required],
        actor_name: text [required],
        case_id: text [nullable],
        // Accès limité aux dossiers de ce membre, si renseigné.
        subject_user_id: text [nullable],
        reason: text [required],
        // PENDING tant qu'une seconde personne n'a pas validé, puis APPROVED ou REJECTED ;
        // ENDED quand l'accès (ou la demande) est arrêté avant son échéance.
        status: text [default: "APPROVED"],
        approved_by_id: text [nullable],
        approved_by_name: text [nullable],
        decided_at: timestamp_tz [nullable],
        ended_by_id: text [nullable],
        ended_by_name: text [nullable],
        ended_at: timestamp_tz [nullable],
        expires_at: timestamp_tz [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, actor_id, expires_at)],
    },
}
