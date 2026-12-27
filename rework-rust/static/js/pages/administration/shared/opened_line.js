// A line of a list opened beside it, with what came with the page:
//   <li><button data-opens-line>…</button><template>…</template></li>
//        `<img data-same-picture>` in it: the one of the line
//   <dialog id="line-drawer"><div data-opened></div></dialog>
import { writeDates } from 'kotbo/dates';
import { onPage } from 'kotbo/page';
import { applyComputedStyles } from 'kotbo/styles';

onPage('#line-drawer', (drawer, signal) => {
  const opened = drawer.querySelector('[data-opened]');

  document.addEventListener('click', ({ target }) => {
    const line = target.closest('[data-opens-line]')?.closest('li');
    if (!line) return;
    opened.replaceChildren(line.querySelector('template').content.cloneNode(true));
    const picture = opened.querySelector('[data-same-picture]');
    if (picture) picture.src = line.querySelector('img').src;
    applyComputedStyles(opened);
    writeDates(opened);
    drawer.showModal();
  }, { signal });
});
