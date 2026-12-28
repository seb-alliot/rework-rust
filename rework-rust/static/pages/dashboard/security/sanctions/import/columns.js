// The columns of a file, guessed from their headings.
const FIELDS = ['type', 'targetUserId', 'targetTag', 'moderatorUserId', 'moderatorTag', 'reason', 'createdAt', 'durationSeconds'];
const HINTS = {
  type: ['type', 'action', 'sanction', 'sanctiontype', 'punishment', 'casetype', 'punishmenttype'],
  targetUserId: ['userid', 'targetid', 'targetuserid', 'memberid', 'user id', 'discord id', 'discordid', 'target', 'victimid', 'id'],
  targetTag: ['username', 'user', 'tag', 'membertag', 'name', 'targetname', 'usertag', 'victim'],
  moderatorUserId: ['moderatorid', 'modid', 'staffid', 'executorid', 'responsableid'],
  moderatorTag: ['moderator', 'mod', 'staff', 'executor', 'moderatortag', 'responsable', 'issuer', 'author'],
  reason: ['reason', 'motif', 'description', 'raison', 'note'],
  createdAt: ['date', 'createdat', 'timestamp', 'time', 'issuedat', 'created', 'dateadded'],
  durationSeconds: ['duration', 'durationseconds', 'length', 'timeleft', 'temps'],
};
const normalizedHeader = (header) => header.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]/g, '');
export function guessedMapping(headers) {
  const mapping = {};
  for (const field of FIELDS) {
    const match = headers.find((header) => HINTS[field].includes(normalizedHeader(header)));
    if (match) mapping[field] = match;
  }
  return mapping;
}
