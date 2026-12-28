// The birthdays of the member, in their space: the days of the month that is picked, and
// the buttons there is a use for.
import { onPart } from 'kotbo/page';

/** 2000 has a February 29. */
const daysIn = (month) => (month ? new Date(Date.UTC(2000, Number(month), 0)).getUTCDate() : 31);
const isPickEdited = (select) => select.value !== ([...select.options].find((option) => option.defaultSelected)?.value ?? '');

onPart('.me-birthday', (form) => {
  const { day, month, showInCalendar } = form.elements;
  const remove = form.querySelector('[data-birthday-remove]');
  const save = form.querySelector('[type="submit"]');

  function draw() {
    const count = daysIn(month.value);
    for (const option of day.options) option.hidden = option.disabled = Number(option.value) > count;
    // The 31st of a month that has none has to be picked again.
    if (Number(day.value) > count) day.value = '';
    const isEdited = isPickEdited(day) || isPickEdited(month) || showInCalendar.checked !== showInCalendar.defaultChecked;
    form.querySelector('[data-birthday-actions]').hidden = !remove && !isEdited;
    save.hidden = !isEdited;
    save.disabled = !day.value || !month.value;
  }

  form.addEventListener('input', draw);
  draw();
});
