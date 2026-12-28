// What adds a multiplier or a reward: its button is off until its form is filled.
//   <button data-needs='{"roleId": "…"}'>   the fields, and what to say of each one
//                                          that is empty or wrong
// In a form with `novalidate`, a field is only wrong when it is empty or zero.
const isWrong = (field) => (field.form.noValidate ? !field.value || Number(field.value) === 0 : !field.value || !field.validity.valid);

function check(button) {
  const { elements } = button.form;
  const missing = Object.entries(JSON.parse(button.dataset.needs))
    .find(([name]) => isWrong(elements[name]));
  button.disabled = Boolean(missing);
  button.title = missing?.[1] ?? '';
}

const checkAll = () => document.querySelectorAll('button[data-needs^="{"]').forEach(check);
for (const type of ['input', 'change', 'kotbo:added']) document.addEventListener(type, checkAll);
checkAll();
