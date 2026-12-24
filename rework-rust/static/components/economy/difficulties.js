// The levels of `economy/difficulties.html`. The server says first what the one picked
// would change (`kotbo:asks`), and applies it once `confirmed` is sent with it.
import { asks } from 'kotbo/notices';

document.addEventListener('kotbo:asks', async ({ target, detail: { picked, details, confirms } }) => {
  if (!target.matches('[data-difficulties]')) return;
  const button = [...target.querySelectorAll('button')].find(({ value }) => value === picked);
  if (!button) return;
  const question = [button.dataset.question, details].filter(Boolean).join('\n');
  if (!await asks(question, { confirmLabel: confirms, tone: 'warning' }) || !button.isConnected) return;
  const { confirmed } = target.elements;
  confirmed.value = 'on';
  button.click();
  confirmed.value = '';
});
