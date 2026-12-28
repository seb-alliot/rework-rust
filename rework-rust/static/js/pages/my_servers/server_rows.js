// The rows of the list of servers, from the `<template>`s of the page.
import { filled } from 'kotbo/public-look';

const copyOf = (name) => document.querySelector(`template[data-${name}]`).content.cloneNode(true).firstElementChild;

function iconOf({ id, icon }) {
  const name = typeof icon === 'string' ? icon.trim() : '';
  if (!name) return null;
  if (name.startsWith('https://') || name.startsWith('http://')) return name;
  return `https://cdn.discordapp.com/icons/${id}/${name}.${name.startsWith('a_') ? 'gif' : 'png'}`;
}

/**
 * The row of `server`. `canAdd`: the bot can be added from here. `isAwaited`: its
 * arrival is waited for; `isLeaving`: its invitation is opening. `isFirst`: the one to
 * start with, for who has no server with the bot.
 */
export function rowOf(server, said, { canAdd, isAwaited, isLeaving, isFirst }) {
  let row = copyOf('server-row');
  const [image, letter] = row.querySelectorAll('.servers__icon');
  const icon = iconOf(server);
  if (icon) {
    image.src = icon;
    image.hidden = false;
  } else {
    letter.textContent = server.name.charAt(0).toUpperCase();
    letter.hidden = false;
  }
  row.querySelector('.list-row__label').textContent = server.name;
  row.querySelector('.list-row__description').textContent = server.owner ? said.srv_owner : said.srv_admin;
  const waiting = row.querySelector('[data-waiting]');
  const add = row.querySelector('[data-adds]');
  if (server.botPresent) {
    const link = document.createElement('a');
    link.className = row.className;
    link.href = `/dashboard/${server.id}`;
    waiting.remove();
    add.remove();
    link.append(...row.childNodes);
    row = link;
  } else if (canAdd) {
    waiting.hidden = !isAwaited;
    add.hidden = isAwaited;
    add.disabled = isLeaving;
    add.classList.toggle('btn-primary', isFirst);
    add.classList.toggle('btn-secondary', !isFirst);
    add.setAttribute('aria-label', filled(said.srv_add_named, { server: server.name }));
    add.querySelector('span').textContent = isFirst ? said.srv_add_first : said.srv_add;
  }
  row.dataset.server = server.id;
  return row;
}

/** `rows` under their `title`, for the search. */
export function groupOf(title, rows) {
  const group = copyOf('server-group');
  group.setAttribute('aria-label', title);
  group.querySelector('h2').textContent = title;
  group.querySelector('.list-group__rows').append(...rows);
  return group;
}
