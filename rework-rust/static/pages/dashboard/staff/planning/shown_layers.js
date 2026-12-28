// Whose items the planning shows, and of which kinds: the form `display` is sent once it
// is closed with other choices.
export function prepareDisplay(display) {
  const layers = [...display.querySelectorAll('[data-layer]')];
  const people = [...display.querySelectorAll('[data-person]')];
  const groups = [...display.querySelectorAll('[data-picks-all]')].map((all) => ({ all, members: [...all.closest('fieldset').querySelectorAll('[data-person]')] }));

  function followGroups() {
    for (const { all, members } of groups) {
      const picked = members.filter(({ checked }) => checked).length;
      all.checked = picked === members.length;
      all.indeterminate = picked > 0 && !all.checked;
    }
  }
  const picksOf = () => [...layers, ...people].map(({ checked }) => checked).join();
  let applied = picksOf();
  followGroups();
  display.addEventListener('change', ({ target }) => {
    const group = groups.find(({ all }) => all === target);
    for (const member of group?.members ?? []) member.checked = target.checked;
    followGroups();
  });
  display.addEventListener('submit', () => {
    applied = picksOf();
    const picked = people.filter(({ checked }) => checked);
    display.elements.hide.value = layers.filter(({ checked }) => !checked).map(({ value }) => value).join();
    display.elements.who.value = picked.length === people.length || !picked.length ? 'all' : picked.map(({ value }) => value).join();
    if (display.matches(':popover-open')) display.hidePopover();
  });
  display.addEventListener('toggle', ({ newState }) => {
    if (newState === 'closed' && display.isConnected && picksOf() !== applied) display.requestSubmit();
  });
}
