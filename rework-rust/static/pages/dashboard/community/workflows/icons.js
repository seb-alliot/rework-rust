// The icons of the automations' catalogue are named as Papicon names them
// (`AlertTriangle`, `UserPlus`); the sprite names them in kebab-case, and a few
// of them otherwise. `scripts/workflow_from_shared.mjs` reads it too, for the
// labels the server shows.
const OTHER_NAMES = {
  Cross: 'x',
  Edit: 'edit-3',
  Paper: 'file-text',
  Timer: 'hourglass',
  TextBubble: 'message-circle',
  UserCross: 'user-x',
  Warning: 'alert-triangle',
  Loader: 'refresh-cw',
};

export function spriteIcon(name) {
  if (!name) return 'alert-triangle';
  return OTHER_NAMES[name] ?? name.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
}
