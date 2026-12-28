// `/admin/support-server` (`pages/administration/support_server.html`): the
// channels and the roles follow the server picked, and the ids are read however
// they were pasted.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';

onPage('#support-server', (form) => {
  const { guildId, statusChannelId, betaRoleId, premiumRoleId } = form.elements;
  const unreachable = form.querySelector('[data-unreachable]');

  /** Apart by spaces, commas or lines; a mention counts as its id. */
  const idsIn = (text) => [...new Set(text.split(/[\s,;]+/).map((part) => part.replace(/^<@!?|>$/g, '')).filter(Boolean))];

  /** Leaves the empty choice, then `options`. */
  function fill(select, options) {
    const [none] = select.options;
    select.replaceChildren(none, ...options);
    select.value = '';
  }

  const optionOf = ({ id, name }) => new Option(`#${name}`, id);

  function roleOf({ id, name, assignable }) {
    const option = new Option(assignable ? name : `${name} (${form.dataset.outOfReach})`, id);
    option.disabled = !assignable;
    return option;
  }

  guildId.addEventListener('change', async () => {
    const picked = guildId.value;
    for (const select of [statusChannelId, betaRoleId, premiumRoleId]) fill(select, []);
    unreachable.hidden = true;
    if (!picked) return;
    try {
      const answer = await read(`/api/admin/support-server?${new URLSearchParams({ guildId: picked })}`);
      // Another one was picked meanwhile.
      if (guildId.value !== picked) return;
      fill(statusChannelId, answer.channels.map(optionOf));
      for (const select of [betaRoleId, premiumRoleId]) fill(select, answer.roles.map(roleOf));
      unreachable.hidden = !answer.unreachable;
    } catch ({ reason }) {
      if (guildId.value === picked) notices.error(reason ?? document.body.dataset.saveFailed);
    }
  });

  form.addEventListener('kotbo:write', ({ detail }) => {
    detail.bodies = detail.bodies.map((body) => ({ ...body, betaUserIds: idsIn(body.betaUserIds), premiumUserIds: idsIn(body.premiumUserIds) }));
  });
});
