use runique::prelude::*;

model! {
    Ticket,
    table: "tickets",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        TicketStatus as "TicketStatus": [
            Pending = "PENDING",
            Open = "OPEN",
            Claimed = "CLAIMED",
            Closed = "CLOSED",
            Archived = "ARCHIVED",
            Rejected = "REJECTED",
            Orphaned = "ORPHANED",
            Queued = "QUEUED",
        ],
    },
    {
        guild_id: text [required],
        // Guild of the network where the row was created.
        origin_guild_id: text [nullable],
        channel_id: text [nullable, unique],
        // "CHANNEL", "DM", "THREAD"
        mode: text [default: "CHANNEL"],
        thread_id: text [nullable, unique],
        ticket_type_id: text [nullable],
        ticket_type_label: text [nullable],
        staff_role_id: text [nullable],
        category_id: text [nullable],
        // Discord User ID of the opener
        user_id: text [required],
        // Username of the opener
        username: text [required],
        // Reason requested in modal
        reason: text [required],
        // Description requested in modal
        description: text [required],
        status: choice [enum(TicketStatus), default: "OPEN"],
        // Discord User ID of claiming staff
        claimed_by_id: text [nullable],
        // Username of claiming staff
        claimed_by_name: text [nullable],
        // Discord User ID of closing staff
        closed_by_id: text [nullable],
        // Username of closing staff
        closed_by_name: text [nullable],
        // Linked Transcript ID
        transcript_id: text [nullable],
        restore_count: int [default: 0],
        last_restored_at: timestamp [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
        closed_at: timestamp [nullable],
        // Past closed periods, [{ from, to }] in ISO, the transcript may leave out.
        closed_spans: json_binary [default: "[]"],
        // Premier message d'une autre personne que l'auteur : sert au délai de première réponse.
        first_response_at: timestamp [nullable],
        first_responder_id: text [nullable],
        // Dernier message de l'auteur et dernier message du staff : disent à qui
        // revient la parole (« en attente du staff ») sans relire le salon.
        last_member_message_at: timestamp [nullable],
        last_staff_message_at: timestamp [nullable],
        // LOW | NORMAL | HIGH | URGENT
        priority: text [default: "NORMAL"],
        tags: array(text) [nullable, default: []],
        inactivity_alert_sent: bool [default: false],
        // Time of the inactivity reminder: start of the automatic closing delay.
        inactivity_alert_at: timestamp [nullable],
        // One automatic answer per ticket, even if the opening is replayed.
        ai_auto_reply_at: timestamp [nullable],
        // GitHub issue created from this ticket.
        github_issue_number: int [nullable],
        github_issue_url: text [nullable],
        // Dernière relance du staff (membre resté sans réponse) et leur nombre :
        // une relance par attente, le compteur alimente les statistiques.
        staff_reminder_sent_at: timestamp [nullable],
        staff_reminder_count: int [default: 0],
        // SLA alerts already sent, once per level.
        sla_warned_at: timestamp [nullable],
        sla_breached_at: timestamp [nullable],
        is_anonymous: bool [default: false],
        // Si relay sur serveur staff, l'ID du serveur staff
        staff_server_guild_id: text [nullable],

        // ── Validation prealable (pre-accepte) ────────────────────────────────────
        // Le salon reste verrouille tant qu'aucun staff n'a pris le ticket en charge.
        // Memorise sur le ticket et pas seulement sur la config : la config peut
        // changer entre l'ouverture et la prise en charge.
        lock_until_claim: bool [default: false],
        // Salon ou la demande attend sa validation
        review_channel_id: text [nullable],
        // Carte de validation a mettre a jour apres decision
        review_message_id: text [nullable],
        reviewed_by_id: text [nullable],
        reviewed_by_name: text [nullable],
        reviewed_at: timestamp [nullable],
        // Who already approved, when several approvals are required.
        approved_by: array(text) [nullable, default: []],
        rejection_reason: text [nullable],

        // ── File d'attente (limite Discord atteinte) ──────────────────────────────
        // `queuedAt` fixe l'ordre de passage et n'est pas reecrit quand une nouvelle
        // tentative echoue : le ticket garde sa place. `queueScope` dit quelle limite
        // le bloque (GUILD_CHANNELS, CATEGORY_CHANNELS:<id>, ACTIVE_THREADS:<id>).
        queued_at: timestamp [nullable],
        queue_scope: text [nullable],

        // ── Archivage ─────────────────────────────────────────────────────────────
        // Le salon reste en place, verrouille en lecture seule. `archivedFromCategoryId`
        // memorise d'ou il vient pour que le desarchivage le remette a sa place.
        archived_by_id: text [nullable],
        archived_by_name: text [nullable],
        archived_at: timestamp [nullable],
        archived_from_category_id: text [nullable],

        // ── Verrou anti-suppression ───────────────────────────────────────────────
        // Tant qu'il tient, aucune suppression n'est acceptee, ni depuis Discord ni
        // depuis le dashboard. `deletionLockedUntil` vide = verrou sans echeance.
        deletion_locked: bool [default: false],
        deletion_locked_until: timestamp [nullable],
        deletion_locked_by_id: text [nullable],
        deletion_locked_by_name: text [nullable],
        deletion_lock_reason: text [nullable],

        // Pause of the automations (`pausedUntil` null = no end).
        paused: bool [default: false],
        paused_until: timestamp [nullable],
        paused_by_id: text [nullable],

        // Closing request: the author confirms, or it closes after `closeRequestAutoHours`.
        close_requested_at: timestamp [nullable],
        close_requested_by_id: text [nullable],
        close_request_reason: text [nullable],
        close_request_auto_hours: int [nullable],
        close_request_message_id: text [nullable],

        // Internal note of the staff, never shown to the author.
        staff_note: text [nullable],
        staff_note_by_id: text [nullable],
        staff_note_at: timestamp [nullable],

        // ── Humeur (Kotbo × AegisAI) ──────────────────────────────────────────────
        // Dernière émotion marquée de l'auteur et pic de toxicité de ses messages.
        mood_label: text [nullable],
        mood_score: float [nullable],
        peak_toxicity: float [nullable],
        mood_updated_at: timestamp [nullable],

        // ── Support hors Discord (Web / E-mail) ───────────────────────────────────
        // DISCORD | WEB | EMAIL
        source: text [default: "DISCORD"],
        requester_email: text [nullable],
        web_access_token: text [nullable, unique],

        // Comptage des tickets clos sur une journée (snapshot Pulse). Les autres accès
        // du Pulse sont déjà couverts : (guildId, status) est un préfixe de
        // (guildId, status, createdAt), et (guildId, createdAt) existe ci-dessus.
        // Balayage de la file d'attente, tous serveurs confondus.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "tickets_guildId_fkey",
        has_many: TicketWebMessage via ticket_id as web_messages,
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "tickets_guildId_createdAt_idx",
            (guild_id, status, created_at) as "tickets_guildId_status_createdAt_idx",
            (guild_id, user_id, status) as "tickets_guildId_userId_status_idx",
            (guild_id, status, inactivity_alert_sent) as "tickets_guildId_status_inactivityAlertSent_idx",
            (close_requested_at) as "tickets_closeRequestedAt_idx",
            (guild_id, transcript_id) as "tickets_guildId_transcriptId_idx",
            (guild_id, closed_at) as "tickets_guildId_closedAt_idx",
            (guild_id, claimed_by_id, status) as "tickets_guildId_claimedById_status_idx",
            (status, queued_at) as "tickets_status_queuedAt_idx",
            (guild_id, requester_email) as "tickets_guildId_requesterEmail_idx",
        ],
    },
}
