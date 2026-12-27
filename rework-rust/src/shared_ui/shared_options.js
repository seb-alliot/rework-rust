// A list of choices repeated in many selects is written once in the page, as for ours
// (`static/components/forms/shared_options.js`):
//   <template data-options="channels">                       its `<option>`s
//   <kotbo.searchable_select options_from="channels" … />    gets those it doesn't hold yet
// Before `library/kotbo.js`, which reads them.
(() => {
  const ID_LENGTH = 8;

  function part(tag, name, text) {
    const node = document.createElement(tag);
    node.className = name;
    if (text) node.textContent = text;
    return node;
  }

  function choice(tag, name, value) {
    const node = part(tag, name);
    node.setAttribute('role', 'option');
    node.setAttribute('aria-selected', 'false');
    node.tabIndex = -1;
    node.dataset.kotboValue = value;
    return node;
  }

  function single(option, showsId) {
    const node = choice('button', 'kotbo-sselect__option', option.value);
    node.type = 'button';
    const lead = part('span', 'kotbo-sselect__opt-lead');
    if (option.dataset.color) {
      const dot = part('span', 'kotbo-sselect__dot');
      dot.style.backgroundColor = option.dataset.color;
      lead.append(dot);
    }
    lead.append(part('span', 'kotbo-sselect__opt-name', option.textContent.trim()));
    node.append(lead);
    if (showsId) node.append(part('span', 'kotbo-sselect__opt-id', option.value));
    return node;
  }

  function multiple(option, showsId) {
    const node = choice('div', 'kotbo-mselect__option', option.value);
    const name = document.createElement('span');
    name.textContent = option.textContent.trim();
    node.append(name);
    if (showsId) node.append(part('span', 'kotbo-mselect__option-id', option.value.slice(0, ID_LENGTH)));
    return node;
  }

  function fill(select) {
    const { kotboOptionsFrom: from, kotboShowId: shows } = select.dataset;
    const shared = [...document.querySelectorAll('template[data-options]')].find((each) => each.dataset.options === from);
    if (!shared) return;
    // Filled once: it may be moved in the page afterwards.
    select.removeAttribute('data-kotbo-options-from');
    const isMultiple = 'kotboMselect' in select.dataset;
    const list = select.querySelector(isMultiple ? '.kotbo-mselect__options' : '.kotbo-sselect__menu');
    const prefix = select.querySelector('[role="listbox"]').id;
    const own = new Map([...list.querySelectorAll('[role="option"]')].map((node) => [node.dataset.kotboValue, node]));
    const nodes = [...shared.content.children].map((option, at) => {
      const held = own.get(option.value);
      if (held) return held;
      const node = (isMultiple ? multiple : single)(option, shows === 'true');
      node.id = `${prefix}-shared-${at}`;
      return node;
    });
    list.append(...nodes);
  }

  function fillIn(root) {
    if (root.matches?.('[data-kotbo-options-from]')) fill(root);
    for (const select of root.querySelectorAll('[data-kotbo-options-from]')) fill(select);
  }

  new MutationObserver((records) => {
    for (const { addedNodes } of records) {
      for (const node of addedNodes) if (node.nodeType === Node.ELEMENT_NODE) fillIn(node);
    }
  }).observe(document.documentElement, { childList: true, subtree: true });
  fillIn(document);
})();
