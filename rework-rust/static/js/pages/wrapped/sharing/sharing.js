// What a member decides of their own Wrapped, or of the server's when they manage it:
// whether it is public, its link, and where it is sent. The rows of
// `components/wrapped/sharing.html`, in the two windows of `share.js`.
import { confirms, notices } from 'kotbo/notices';
import { onPart } from 'kotbo/page';
import { send } from 'kotbo/send';
import { openSending } from 'kotbo/wrapped-discord';
import { told } from 'kotbo/wrapped-texts';

export class Sharing {
  /** The member's `{ shared, token }`, the server's `{ publicEnabled }`. */
  share = null;
  visibility = null;
  canManageVisibility = false;
  isBusy = false;
  layout = 'poster';

  constructor(guildId) {
    this.guildId = guildId;
  }

  isPublic(kind) {
    return Boolean(kind === 'server' ? this.visibility?.publicEnabled : this.share?.shared);
  }

  /** Where the server draws its pictures, once it is public. */
  source(kind) {
    if (kind === 'member' && this.isPublic(kind) && this.share.token) return { token: this.share.token };
    return kind === 'server' && this.isPublic(kind) ? { guildId: this.guildId } : null;
  }

  link(kind) {
    if (kind === 'server') return `${location.origin}/w/s/${this.guildId}${this.layout === 'mosaic' ? '?layout=mosaic' : ''}`;
    return this.share?.token ? `${location.origin}/w/${this.share.token}` : '';
  }

  async publish(kind, isPublic) {
    const address = `/api/user/wrapped/guilds/${this.guildId}`;
    if (kind === 'server') this.visibility = (await send('PUT', `${address}/visibility`, { publicEnabled: isPublic })).visibility;
    else this.share = (await send(isPublic ? 'POST' : 'DELETE', `${address}/me/share`)).share;
  }

  /** What `share.js` shows and does besides the pictures, for a member's or a server's. */
  offer(kind) {
    if (kind !== 'member' && kind !== 'server') return null;
    return {
      show: (dialog) => {
        shown = { kind, sharing: this };
        showRows(dialog);
      },
      send: () => openSending(this, kind),
    };
  }
}

/** The `kind` and its `sharing` in the open window. */
let shown = null;

function showRows(dialog) {
  const { kind, sharing } = shown;
  const isPublic = sharing.isPublic(kind);
  const canPublish = kind === 'member' || sharing.canManageVisibility;
  const row = (name) => dialog.querySelector(`[data-share-row="${name}"]`);
  if (row('discord')) row('discord').hidden = false;

  const published = row('public');
  published.hidden = !canPublish;
  published.querySelector('[data-share-label]').textContent = told(kind === 'server' ? 'wr_share_server_public' : 'wr_share_public');
  published.querySelector('[data-share-about]').textContent = told(kind === 'server' ? 'wr_share_server_public_desc' : isPublic ? 'wr_share_public_on' : 'wr_share_public_off');
  published.querySelector('input').checked = isPublic;
  published.querySelector('input').disabled = sharing.isBusy;

  const layout = row('layout');
  layout.hidden = kind !== 'server' || !canPublish || !isPublic;
  layout.querySelector('[data-share-about]').textContent = told(`wr_share_layout_${sharing.layout}_desc`);
  for (const choice of layout.querySelectorAll('input')) choice.checked = choice.value === sharing.layout;

  row('link').hidden = !canPublish;
  row('link').querySelector('button').disabled = !isPublic || !sharing.link(kind);
}

async function publish(input) {
  const { kind, sharing } = shown;
  const dialog = input.closest('dialog');
  const isPublic = input.checked;
  // It changes once the server says so.
  input.checked = !isPublic;
  if (sharing.isBusy) return;
  if (isPublic && !(await confirms({
    title: told('wr_share_confirm_title'),
    description: told('wr_share_confirm_desc'),
    confirmLabel: told('wr_share_confirm_ok'),
  }))) return;
  sharing.isBusy = true;
  showRows(dialog);
  try {
    await sharing.publish(kind, isPublic);
    if (kind === 'member' && !isPublic) notices.success(told('wr_share_revoked'));
  } catch {
    notices.error(told('wr_share_error'));
  } finally {
    sharing.isBusy = false;
    showRows(dialog);
  }
}

async function copyLink() {
  const url = shown.sharing.link(shown.kind);
  try {
    await navigator.clipboard.writeText(url);
    notices.success(told('wr_share_copied'));
  } catch {
    notices.error(told('wr_share_copy_failed', { url }));
  }
}

onPart('[data-share-row]', (row) => {
  const { shareRow: name } = row.dataset;
  if (name === 'public') row.addEventListener('change', ({ target }) => publish(target));
  else if (name === 'link') row.querySelector('button').addEventListener('click', copyLink);
  else if (name === 'discord') row.querySelector('button').addEventListener('click', () => openSending(shown.sharing, shown.kind));
  else if (name === 'layout') {
    row.addEventListener('change', ({ target }) => {
      shown.sharing.layout = target.value;
      showRows(row.closest('dialog'));
    });
  }
});
