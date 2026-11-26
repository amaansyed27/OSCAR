// Draws the canonical Orb wherever [data-orb] appears, and the shared icons.
const ORB = (id) => `
<svg class="orb" viewBox="0 0 582 582" aria-hidden="true">
  <defs>
    <radialGradient id="s${id}" cx="36%" cy="17%" r="84%"><stop offset="0" stop-color="#4A93C9"/><stop offset=".42" stop-color="#3786C5"/><stop offset="1" stop-color="#3282C1"/></radialGradient>
    <linearGradient id="e${id}" x1="0" y1="0" x2=".88" y2="1"><stop offset="0" stop-color="#EEB035"/><stop offset=".55" stop-color="#E9AC2D"/><stop offset="1" stop-color="#DFAE42"/></linearGradient>
    <radialGradient id="f${id}" cx="42%" cy="32%" r="76%"><stop offset="0" stop-color="#FACA43"/><stop offset=".7" stop-color="#F9C840"/><stop offset="1" stop-color="#F8C441"/></radialGradient>
    <filter id="d${id}" x="-35%" y="-35%" width="180%" height="190%"><feDropShadow dx="-7" dy="15" stdDeviation="7" flood-color="#17669F" flood-opacity=".58"/></filter>
  </defs>
  <circle cx="288" cy="292" r="264" fill="url(#s${id})"/>
  <g class="face" filter="url(#d${id})">
    <circle cx="374" cy="289" r="187" fill="url(#e${id})"/>
    <circle cx="381" cy="289" r="177" fill="url(#f${id})"/>
    <circle cx="299" cy="275" r="42" fill="#E74A49"/>
    <path d="M426 276 C444 261, 465 258, 485 272" fill="none" stroke="#E74A49" stroke-width="21" stroke-linecap="round"/>
  </g>
</svg>`;
const ICONS = {
  chat: '<path d="M20.5 11.5a8.5 8.5 0 0 1-8.5 8.5 9 9 0 0 1-3.5-.7L4 21l1.2-4.1a8.5 8.5 0 1 1 15.3-5.4Z"/>',
  memory: '<path d="M4 9h16v10a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1ZM3 5h18v4H3Zm7 8h4"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 0 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 0 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H9a1.6 1.6 0 0 0 1-1.5V3a2 2 0 0 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H21a2 2 0 0 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1Z"/>',
  attach: '<path d="m9 13 6.1-6.1a2.3 2.3 0 0 1 3.3 3.3l-8 8a4 4 0 0 1-5.7-5.7l8.2-8.2"/>',
  globe: '<circle cx="12" cy="12" r="8"/><path d="M4 12h16M12 4c-2 2-3 5-3 8s1 6 3 8c2-2 3-5 3-8s-1-6-3-8Z"/>',
  dial: '<path d="M4 15a8 8 0 1 1 16 0"/><path d="m12 15 4-5"/>',
  up: '<path d="M12 19V5m-6 6 6-6 6 6"/>',
  check: '<path d="m5 12 5 5 9-10"/>',
  search: '<circle cx="11" cy="11" r="6"/><path d="m20 20-4.5-4.5"/>',
  task: '<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/>',
  file: '<path d="M14 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8Z"/><path d="M14 3v5h5"/>',
  chevron: '<path d="m9 6 6 6-6 6"/>',
};
let n = 0;
for (const el of document.querySelectorAll("[data-orb]")) {
  el.innerHTML = ORB(n++);
  const idle = new URLSearchParams(location.search).get("state") === "empty";
  el.firstElementChild.dataset.state = idle ? "idle" : el.dataset.orb;
}
for (const el of document.querySelectorAll("[data-icon]")) {
  el.outerHTML = `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">${ICONS[el.dataset.icon]}</svg>`;
}
const theme = new URLSearchParams(location.search).get("theme");
if (theme) document.documentElement.dataset.theme = theme;
const state = new URLSearchParams(location.search).get("state");
if (state) document.documentElement.dataset.state = state;
// Open at the newest message, as the app does.
for (const el of document.querySelectorAll(".scroll")) el.scrollTop = el.scrollHeight;
