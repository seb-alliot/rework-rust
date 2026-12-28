// `components/wellbeing/network_cases.html`: the cases of the network entrusted
// to the member. One is open at a time, read by the server which writes the opening
// down in the journal of the cell it comes from.
import { onPage } from 'kotbo/page';
import { keepsHidden, pane } from './open_case.js';

onPage('#wb-network-cases', (entrusted) => {
  const opened = () => entrusted.querySelector('.wb-entrusted__held');

  /** What members wrote stays out of sight while the page is kept discreet. */
  function hold() {
    const held = opened();
    if (!held) return;
    const isHidden = keepsHidden();
    held.querySelector('[data-when-hidden]').hidden = !isHidden;
    held.querySelector('[data-when-shown]').hidden = isHidden;
  }

  function close(held) {
    held.parentElement.querySelector('[data-entrusted]').setAttribute('aria-expanded', 'false');
    held.remove();
  }

  // The one that is open closes without asking for it again.
  entrusted.addEventListener('htmx:beforeRequest', (event) => {
    const head = event.target.closest('[data-entrusted]');
    if (!head) return;
    const held = opened();
    if (held && held.parentElement.contains(head)) {
      event.preventDefault();
      close(held);
    } else {
      head.setAttribute('aria-busy', 'true');
    }
  });
  entrusted.addEventListener('htmx:afterRequest', ({ target }) => target.removeAttribute('aria-busy'));

  entrusted.addEventListener('kotbo:added', ({ target }) => {
    if (target.matches('.wb-entrusted__held')) {
      for (const other of entrusted.querySelectorAll('.wb-entrusted__held')) if (other !== target) close(other);
      target.parentElement.querySelector('[data-entrusted]').setAttribute('aria-expanded', 'true');
      hold();
    } else if (target.parentElement?.id === 'wb-entrusted-notes') {
      target.parentElement.hidden = false;
    }
  });

  const settle = ({ elements: { content }, lastElementChild: sends }) => {
    sends.disabled = !content.value.trim();
  };
  entrusted.addEventListener('input', ({ target }) => {
    if (target.name === 'content') settle(target.form);
  });
  // The note is written: its field is for the next one.
  entrusted.addEventListener('kotbo:says', ({ target }) => {
    if (!target.matches('form')) return;
    target.reset();
    settle(target);
  });
  pane.addEventListener('wb:discretion', hold);
});
