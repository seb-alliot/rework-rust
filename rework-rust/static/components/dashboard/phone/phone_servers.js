// The servers of a phone (`phone_servers.html`): their sheet takes the whole screen while
// a name is typed.
import { serverList } from 'kotbo/server-list';

function start() {
  const sheet = document.getElementById('phone-servers');
  const field = sheet.querySelector('[data-server-search]');
  const cancel = sheet.querySelector('[data-ends-server-search]');
  const add = sheet.querySelector('.phone-servers__add');
  const draw = serverList(sheet);

  function search(isOn) {
    sheet.querySelector('.kotbo-sheet').classList.toggle('kotbo-sheet--immersive', isOn);
    cancel.hidden = !isOn;
    add.hidden = isOn;
    const { style } = sheet.querySelector('.kotbo-sheet__panel');
    if (isOn) {
      // `kotbo.js` fits it again when a keyboard opens.
      style.height = `${visualViewport.height}px`;
      return;
    }
    style.marginTop = '';
    style.height = 'calc(100dvh - 2.5rem)';
    field.value = '';
    draw();
  }

  // On the document, after `kotbo.js`, which gives a sheet its usual height there.
  document.addEventListener('focusin', ({ target }) => target === field && search(true));
  field.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') sheet.querySelector('li:not([hidden]) .phone-servers__server')?.click();
  });
  sheet.addEventListener('click', (event) => {
    if (event.target.closest('[data-ends-server-search]')) search(false);
    else if (event.target.closest('[aria-current="true"]')) event.preventDefault();
  });
  // Closed by whatever means, it opens again without a search.
  new MutationObserver(() => sheet.hidden && search(false)).observe(sheet, { attributes: true, attributeFilter: ['hidden'] });
}

document.addEventListener('kotbo:phone-sheets', start);
