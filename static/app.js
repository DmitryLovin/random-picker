// whosnext frontend: plain JS, hash routing.
//   #/                        templates
//   #/templates/{id}/events   one template's events
//   #/events/{id}             one event: spins, then stops on the winner (public)
//   #/login                   sign in / create account (email + 6-digit PIN)

const app = document.getElementById("app");
let renderToken = 0; // stops an old page from drawing over a newer one

// ---------- helpers ----------

async function api(method, path, body) {
  const res = await fetch("/api" + path, {
    method,
    headers: body ? { "content-type": "application/json" } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  if (res.status === 204) return null;
  const text = await res.text();
  let data;
  try { data = JSON.parse(text); } catch { data = { error: text || res.statusText }; }
  if (res.status === 401 && me) { me = null; renderUserArea(); }
  if (!res.ok) throw Object.assign(new Error(data.error || `HTTP ${res.status}`), { status: res.status });
  return data;
}

const esc = (s) => String(s).replace(/[&<>"']/g, (c) =>
  ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

const fmtDate = (iso) => new Date(iso).toLocaleString(undefined, {
  year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", second: "2-digit",
});

function toast(msg, kind = "error") {
  const el = document.createElement("div");
  el.className = `pointer-events-auto rise rounded-full px-5 py-2.5 text-sm font-medium text-white shadow-[0_14px_32px_rgba(27,26,23,0.24)] ${
    kind === "error" ? "bg-bad" : "bg-ink"}`;
  el.textContent = msg;
  document.getElementById("toast").replaceChildren(el);
  setTimeout(() => el.remove(), 3500);
}

const btn = {
  primary: "inline-flex h-10 items-center gap-1.5 rounded-xl bg-ink px-4 text-sm font-bold text-white shadow-[0_10px_24px_rgba(27,26,23,0.18)] transition hover:-translate-y-px hover:bg-ink-2 active:translate-y-px disabled:pointer-events-none disabled:opacity-40",
  pick: "inline-flex h-10 items-center gap-1.5 rounded-xl bg-accent px-4 text-sm font-bold text-ink shadow-[0_8px_20px_rgba(232,145,44,0.28)] transition hover:-translate-y-px hover:brightness-105 active:translate-y-px disabled:pointer-events-none disabled:opacity-40 disabled:shadow-none",
  ghost: "inline-flex h-10 items-center gap-1.5 rounded-xl px-3 text-sm font-medium text-body transition hover:bg-ink/5 hover:text-ink",
  pill: "inline-flex items-center rounded-full border border-line bg-white/60 px-4 py-2 text-sm text-body transition hover:border-accent/60 hover:text-ink",
  danger: "inline-flex h-10 items-center gap-1.5 rounded-xl px-3 text-sm font-medium text-bad transition hover:bg-bad/10",
};

const chip = (p, cls = "border border-line bg-field text-body") =>
  `<span class="rounded-full px-2.5 py-0.5 text-xs font-medium ${cls}">${esc(p)}</span>`;

const field = "h-[52px] w-full rounded-xl border border-line bg-field px-4 text-base text-ink outline-none transition focus:border-accent focus:bg-white focus:ring-4 focus:ring-accent/15";
const label = "block text-[13px] font-medium text-muted";
const counter = "font-mono text-[11px] text-faint";
const backLink = "mb-3 inline-flex items-center gap-1 text-sm text-muted transition hover:text-ink";

// ---------- auth (email + 6-digit PIN) ----------

let me = null; // { id, email } when signed in

function renderUserArea() {
  const area = document.getElementById("user-area");
  area.innerHTML = me
    ? `<a href="#/" class="hidden text-body transition hover:text-ink sm:inline">Templates</a>
       <span class="hidden max-w-[14rem] truncate text-faint md:inline">${esc(me.email)}</span>
       <button data-logout class="${btn.pill}">Log out</button>`
    : `<a href="#/login" class="${btn.pill}">Sign in</a>`;
  area.querySelector("[data-logout]")?.addEventListener("click", async () => {
    try { await api("POST", "/auth/logout"); } catch {}
    me = null;
    renderUserArea();
    location.hash = "#/login";
  });
}

// A PIN field that looks like 6 boxes. It is one real (invisible) input on top
// of the boxes, so typing, Backspace, paste, phone keyboards and password
// managers all behave as with a normal field. No maxlength: it would cut a
// pasted "48 29 13" before the spaces are removed; the input handler keeps 6 digits.
const pinInput = (id, autocomplete) => `
  <div class="relative" data-pin>
    <div class="pointer-events-none grid grid-cols-6 gap-2" aria-hidden="true">
      ${'<div class="pin-box flex h-[60px] items-center justify-center rounded-xl bg-field"><div class="pin-dot"></div></div>'.repeat(6)}
    </div>
    <input id="${id}" type="password" inputmode="numeric" pattern="[0-9]{6}" required
      autocomplete="${autocomplete}" spellcheck="false"
      class="absolute inset-0 h-full w-full cursor-pointer opacity-0" style="font-size:16px; caret-color:transparent">
  </div>`;

// Mirrors the input into the boxes: a dot per digit, the next box highlighted.
// onChange runs after every redraw (used for the counters).
function wirePin(el, onChange = () => {}) {
  const boxes = el.closest("[data-pin]").querySelectorAll(".pin-box");
  const draw = () => {
    const focused = document.activeElement === el;
    boxes.forEach((box, i) => {
      box.toggleAttribute("data-filled", i < el.value.length);
      box.toggleAttribute("data-active", focused && i === Math.min(el.value.length, 5));
    });
    onChange();
  };
  const toEnd = () => el.setSelectionRange(el.value.length, el.value.length);
  el.addEventListener("input", () => { el.value = el.value.replace(/\D/g, "").slice(0, 6); toEnd(); draw(); });
  for (const ev of ["focus", "blur", "click", "keyup", "select"]) el.addEventListener(ev, () => { if (ev !== "blur") toEnd(); draw(); });
  el.redraw = draw;
  draw();
}

function loginPage(mode = "signin") {
  const signup = mode === "signup";
  app.innerHTML = `
    <div class="rise mx-auto mt-6 max-w-[460px] sm:mt-10">
      <div class="card-frame">
        <form data-auth class="card px-6 pt-10 pb-8 sm:px-9" novalidate>
          <h1 class="mb-[30px] text-[34px] leading-[1.05] font-extrabold tracking-[-0.03em]">${signup ? "Create account" : "Sign in"}</h1>

          <label class="${label} mb-2" for="a-email">Email</label>
          <input id="a-email" type="email" required autocomplete="email" class="${field}" placeholder="you@example.com">

          <div class="mt-[26px] mb-2 flex items-baseline justify-between">
            <label class="${label}" for="a-pin">${signup ? "Choose a 6-digit PIN" : "PIN"}</label>
            <span data-count1 class="${counter}">0/6</span>
          </div>
          ${pinInput("a-pin", signup ? "new-password" : "current-password")}

          ${signup ? `
          <div class="mt-[22px] mb-2 flex items-baseline justify-between">
            <label class="${label}" for="a-pin2">Repeat PIN</label>
            <span data-count2 class="${counter}">0/6</span>
          </div>
          ${pinInput("a-pin2", "new-password")}` : ""}

          <p data-err class="mt-5 hidden text-sm text-bad"></p>
          <button class="mt-[30px] h-14 w-full cursor-pointer rounded-[14px] bg-ink text-base font-bold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_10px_24px_rgba(27,26,23,0.18)] transition hover:-translate-y-px hover:bg-ink-2 hover:shadow-[0_14px_32px_rgba(27,26,23,0.24)] active:translate-y-px disabled:opacity-60">${signup ? "Create account" : "Sign in"}</button>

          <div class="mt-[26px] mb-[18px] flex items-center gap-3">
            <div class="h-px flex-1 bg-ink/10"></div><div class="diamond"></div><div class="h-px flex-1 bg-ink/10"></div>
          </div>
          <p class="text-center text-sm text-muted">
            ${signup ? "Already have an account?" : "New here?"}
            <a href="#" data-switch class="font-semibold text-accent-dark transition hover:text-accent-darker">${signup ? "Sign in" : "Create an account"}</a>
          </p>
        </form>
      </div>
    </div>`;
  const form = app.querySelector("[data-auth]");
  const err = form.querySelector("[data-err]");
  const fail = (msg) => { err.textContent = msg; err.classList.remove("hidden"); };
  form.querySelector("[data-switch]").onclick = (e) => { e.preventDefault(); loginPage(signup ? "signin" : "signup"); };

  const pin1 = document.getElementById("a-pin"), pin2 = document.getElementById("a-pin2");
  const count1 = form.querySelector("[data-count1]"), count2 = form.querySelector("[data-count2]");
  // "n/6" while typing; the repeat field shows ✓ match / ✕ no match once full
  const updateCounts = () => {
    count1.textContent = `${pin1.value.length}/6`;
    if (!pin2) return;
    const done = pin2.value.length === 6, match = done && pin1.value === pin2.value;
    count2.textContent = done ? (match ? "✓ match" : "✕ no match") : `${pin2.value.length}/6`;
    count2.classList.toggle("text-faint", !done);
    count2.classList.toggle("text-ok", match);
    count2.classList.toggle("text-bad", done && !match);
  };
  wirePin(pin1, updateCounts);
  if (pin2) wirePin(pin2, updateCounts);
  // the first PIN jumps to the repeat field once full
  if (pin2) pin1.addEventListener("input", () => { if (pin1.value.length === 6 && !pin2.value) pin2.focus(); });
  document.getElementById("a-email").focus();

  form.onsubmit = async (e) => {
    e.preventDefault();
    err.classList.add("hidden");
    const email = document.getElementById("a-email").value.trim();
    const pin = pin1.value;
    if (!/^\S+@\S+\.\S+$/.test(email)) return fail("Enter a valid email address.");
    if (!/^\d{6}$/.test(pin)) return fail("The PIN is 6 digits.");
    if (signup && pin !== pin2.value) return fail("The PINs don't match.");
    const button = form.querySelector("button");
    button.disabled = true;
    try {
      me = await api("POST", signup ? "/auth/register" : "/auth/login", { email, pin });
      button.textContent = "You’re in";
      renderUserArea();
      const back = sessionStorage.getItem("afterLogin");
      sessionStorage.removeItem("afterLogin");
      location.hash = back && back !== "#/login" ? back : "#/";
    } catch (e) {
      fail(e.message.charAt(0).toUpperCase() + e.message.slice(1) + ".");
      form.querySelectorAll("[data-pin] input").forEach((el) => { el.value = ""; el.redraw(); });
      pin1.focus();
    } finally {
      button.disabled = false;
    }
  };
}

// Pick: asks for an optional label, runs the template, opens the new event (which then spins).
const pickModal = document.getElementById("pick-modal");
const pickForm = document.getElementById("pick-form");
const pLabel = document.getElementById("p-label");
const pickErr = document.getElementById("pick-error");
let pickTemplateId = null;

function pick(templateId, templateName) {
  pickTemplateId = templateId;
  document.getElementById("pick-template").textContent = templateName;
  pLabel.value = "";
  pickErr.classList.add("hidden");
  pickModal.classList.replace("hidden", "flex");
  pLabel.focus();
}

pickForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const submit = pickForm.querySelector("[type=submit]");
  submit.disabled = true;
  try {
    const label = pLabel.value.trim();
    const ev = await api("POST", `/templates/${pickTemplateId}/events`, label ? { label } : {});
    pickModal.classList.replace("flex", "hidden");
    location.hash = `#/events/${ev.id}`;
  } catch (err) {
    pickErr.textContent = err.message;
    pickErr.classList.remove("hidden");
  } finally {
    submit.disabled = false;
  }
});

// ---------- modal ----------

const modal = document.getElementById("modal");
const form = document.getElementById("modal-form");
const fName = document.getElementById("f-name");
const fParts = document.getElementById("f-participants");
const modalErr = document.getElementById("modal-error");
let editing = null; // template being edited, or null for "new"

function openModal(template = null) {
  editing = template;
  document.getElementById("modal-title").textContent = template ? "Edit template" : "New template";
  fName.value = template ? template.name : "";
  fParts.value = template ? template.participants.join("\n") : "";
  modalErr.classList.add("hidden");
  modal.classList.replace("hidden", "flex");
  fName.focus();
}

function closeModal() {
  modal.classList.replace("flex", "hidden");
  pickModal.classList.replace("flex", "hidden");
}

for (const m of [modal, pickModal]) {
  m.addEventListener("click", (e) => {
    if (e.target === m || e.target.closest("[data-close]")) closeModal();
  });
}
document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeModal(); });

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  const body = {
    name: fName.value,
    participants: fParts.value.split("\n").map((s) => s.trim()).filter(Boolean),
  };
  const submit = form.querySelector("[type=submit]");
  submit.disabled = true;
  try {
    if (editing) await api("PATCH", `/templates/${editing.id}`, body);
    else await api("POST", "/templates", body);
    closeModal();
    toast(editing ? "Template saved" : "Template created", "ok");
    render();
  } catch (err) {
    modalErr.textContent = err.message;
    modalErr.classList.remove("hidden");
  } finally {
    submit.disabled = false;
  }
});

// ---------- pages ----------

const pageTitle = (text) =>
  `<h1 class="text-[34px] leading-[1.05] font-extrabold tracking-[-0.03em] [overflow-wrap:anywhere]">${text}</h1>`;

async function templatesPage(token) {
  const templates = await api("GET", "/templates");
  if (token !== renderToken) return;

  const cards = templates.map((t) => `
    <div class="soft-card flex flex-col rounded-[20px] border border-line bg-white p-6">
      <div class="mb-4 flex items-start justify-between gap-3">
        <h3 class="text-xl font-bold tracking-[-0.02em] [overflow-wrap:anywhere]">${esc(t.name)}</h3>
        <span class="${counter} mt-1.5 shrink-0">${t.participants.length} ${t.participants.length === 1 ? "person" : "people"}</span>
      </div>
      <div class="mb-6 flex flex-wrap gap-1.5">
        ${t.participants.map((p) => chip(p)).join("") || '<span class="text-sm text-faint">No participants yet</span>'}
      </div>
      <div class="mt-auto flex flex-wrap items-center gap-1">
        <button class="${btn.pick}" data-pick="${t.id}" ${t.participants.length ? "" : "disabled"}>Pick</button>
        <a class="${btn.ghost}" href="#/templates/${t.id}/events">History</a>
        <span class="flex-1"></span>
        <button class="${btn.ghost}" data-edit="${t.id}">Edit</button>
        <button class="${btn.danger}" data-delete="${t.id}">Delete</button>
      </div>
    </div>`).join("");

  app.innerHTML = `
    <div class="rise">
      <div class="mb-8 flex flex-wrap items-end justify-between gap-4">
        <div>
          ${pageTitle("Templates")}
          <p class="mt-2 text-muted">Lists of people to pick from.</p>
        </div>
        <button class="${btn.primary}" data-new>+ New template</button>
      </div>
      ${templates.length
        ? `<div class="grid gap-4 sm:grid-cols-2">${cards}</div>`
        : `<div class="rounded-[20px] border-2 border-dashed border-ink/15 bg-white/50 p-14 text-center text-muted">
             <div class="diamond mx-auto mb-4"></div>
             No templates yet. <button class="font-semibold text-accent-dark transition hover:text-accent-darker" data-new>Create the first one</button>
           </div>`}
    </div>`;

  const byId = Object.fromEntries(templates.map((t) => [t.id, t]));
  app.querySelectorAll("[data-new]").forEach((b) => b.onclick = () => openModal());
  app.querySelectorAll("[data-edit]").forEach((b) => b.onclick = () => openModal(byId[b.dataset.edit]));
  app.querySelectorAll("[data-pick]").forEach((b) => b.onclick = () => pick(b.dataset.pick, byId[b.dataset.pick].name));
  app.querySelectorAll("[data-delete]").forEach((b) => b.onclick = async () => {
    const t = byId[b.dataset.delete];
    if (!confirm(`Delete "${t.name}" and all its events?`)) return;
    try { await api("DELETE", `/templates/${t.id}`); toast("Template deleted", "ok"); render(); }
    catch (e) { toast(e.message); }
  });
}

async function templateEventsPage(token, templateId) {
  const [t, events] = await Promise.all([
    api("GET", `/templates/${templateId}`),
    api("GET", `/templates/${templateId}/events`),
  ]);
  if (token !== renderToken) return;

  const rows = events.map((ev) => `
    <tr class="border-t border-ink/[0.06] transition hover:bg-paper">
      <td class="px-5 py-3.5 text-sm">
        <a class="transition hover:text-accent-dark" href="#/events/${ev.id}">${ev.label ? `<span class="block max-w-[14rem] truncate font-semibold sm:max-w-sm" title="${esc(ev.label)}">${esc(ev.label)}</span>` : '<span class="text-faint">No label</span>'}</a>
        <div class="mt-0.5 font-mono text-[11px] text-faint">${esc(fmtDate(ev.randomed_at))}</div>
      </td>
      <td class="px-5 py-3.5">${chip(ev.winner, "bg-accent/15 font-semibold text-accent-darker")}</td>
      <td class="hidden px-5 py-3.5 font-mono text-xs text-faint sm:table-cell">${ev.participants.length}</td>
      <td class="px-5 py-3.5 text-right whitespace-nowrap">
        <a class="${btn.ghost}" href="#/events/${ev.id}">Show</a>
        <button class="${btn.danger}" data-delete="${ev.id}">Delete</button>
      </td>
    </tr>`).join("");

  app.innerHTML = `
    <div class="rise">
      <a href="#/" class="${backLink}">← Templates</a>
      <div class="mb-8 flex flex-wrap items-end justify-between gap-4">
        <div>
          ${pageTitle(esc(t.name))}
          <div class="mt-3 flex flex-wrap gap-1.5">${t.participants.map((p) => chip(p)).join("")}</div>
        </div>
        <div class="flex gap-2">
          <button class="${btn.ghost}" data-edit>Edit template</button>
          <button class="${btn.pick}" data-pick ${t.participants.length ? "" : "disabled"}>Pick new</button>
        </div>
      </div>
      <div class="soft-card overflow-hidden rounded-[20px] border border-line bg-white">
        ${events.length ? `
          <table class="w-full text-left">
            <thead class="font-mono text-[11px] tracking-wider text-faint uppercase">
              <tr><th class="px-5 py-3 font-medium">Event</th><th class="px-5 py-3 font-medium">Winner</th>
                  <th class="hidden px-5 py-3 font-medium sm:table-cell">People</th><th></th></tr>
            </thead>
            <tbody>${rows}</tbody>
          </table>`
        : `<p class="p-12 text-center text-muted">No events yet. Press <b class="text-ink">Pick new</b> to run the first one.</p>`}
      </div>
    </div>`;

  app.querySelector("[data-pick]").onclick = () => pick(t.id, t.name);
  app.querySelector("[data-edit]").onclick = () => openModal(t);
  app.querySelectorAll("[data-delete]").forEach((b) => b.onclick = async () => {
    if (!confirm("Delete this event?")) return;
    try { await api("DELETE", `/events/${b.dataset.delete}`); render(); }
    catch (e) { toast(e.message); }
  });
}

const ROW = 72; // px height of one reel row

function shuffled(arr) {
  const a = [...arr];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

async function eventPage(token, eventId) {
  const ev = await api("GET", `/events/${eventId}`);
  if (token !== renderToken) return;
  const gifUrl = `/api/events/${ev.id}/spin.gif`;
  // file name from the label or template name, e.g. "dr-18411.gif"
  const gifName = ((ev.label || ev.name).toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "").slice(0, 60) || "event") + ".gif";

  app.innerHTML = `
    <div class="rise mx-auto max-w-xl">
      ${ev.mine ? `<a href="#/templates/${ev.template_id}/events" class="${backLink}">← ${esc(ev.name)}</a>` : ""}
      <div class="card-frame">
        <div class="card px-6 pt-8 pb-7 sm:px-9">
          <div class="mb-6 text-center">
            <div class="font-mono text-[11px] tracking-[.25em] text-accent-dark uppercase">who's next</div>
            <h1 class="mt-2 text-[30px] leading-[1.1] font-extrabold tracking-[-0.03em] [overflow-wrap:anywhere]">${esc(ev.label || ev.name)}</h1>
            ${ev.label ? `<div class="mt-1 text-sm text-muted">${esc(ev.name)}</div>` : ""}
          </div>
          <div class="relative overflow-hidden rounded-2xl border border-line bg-field" style="height:${ROW * 3}px">
            <div id="strip" class="reel-strip"></div>
            <div class="pointer-events-none absolute inset-x-0 border-y-2 border-accent bg-accent/[0.06]" style="top:${ROW}px;height:${ROW}px"></div>
            <div class="pointer-events-none absolute inset-0 bg-gradient-to-b from-field via-transparent to-field"></div>
          </div>
          <div id="result" class="mt-6 flex h-20 items-center justify-center text-lg font-medium text-muted">spinning…</div>
        </div>
      </div>
      <div class="mt-6 flex flex-wrap justify-center gap-2">
        <button class="${btn.ghost}" data-replay>↻ Replay</button>
        <a class="${btn.ghost}" href="${gifUrl}" download="${esc(gifName)}">⬇ GIF</a>
        <button class="${btn.ghost}" data-copy-gif>Copy GIF link</button>
        ${ev.mine ? `<button class="${btn.pick}" data-pick>Pick new</button>` : ""}
      </div>
      <p class="mt-4 text-center font-mono text-[11px] text-faint">${esc(fmtDate(ev.randomed_at))}</p>
    </div>`;

  if (ev.mine) app.querySelector("[data-pick]").onclick = () => pick(ev.template_id, ev.name);
  app.querySelector("[data-replay]").onclick = () => spin(ev);
  app.querySelector("[data-copy-gif]").onclick = async () => {
    try {
      await navigator.clipboard.writeText(location.origin + gifUrl);
      toast("GIF link copied", "ok");
    } catch {
      prompt("Copy the GIF link:", location.origin + gifUrl);
    }
  };
  spin(ev);
}

const SPIN_MS = 4500;
let spinId = 0; // a newer spin (Replay) cancels the finish of an older one

// Builds a long strip of shuffled names ending on the winner and slides it into place.
function spin(ev) {
  const id = ++spinId;
  const strip = document.getElementById("strip");
  const result = document.getElementById("result");
  const people = ev.participants;
  const items = [];
  while (items.length < Math.max(40, people.length * 3)) items.push(...shuffled(people));
  if (people.length > 1 && items.at(-1) === ev.winner) items.pop(); // the row above: not the winner
  const winnerIdx = items.length;
  // the row under the winner: someone else, when there is anyone else
  const others = people.filter((p) => p !== ev.winner);
  items.push(ev.winner, others.length ? others[Math.floor(Math.random() * others.length)] : ev.winner);

  strip.style.transition = "none";
  strip.style.transform = "translateY(0)";
  strip.innerHTML = items.map((p, i) => `
    <div class="flex items-center justify-center px-4 text-center text-2xl font-bold tracking-[-0.02em] transition-colors duration-500 ${
      i === winnerIdx ? "winner" : ""} text-ink" style="height:${ROW}px">${esc(p)}</div>`).join("");
  result.innerHTML = '<span class="animate-pulse">spinning…</span>';
  strip.offsetHeight; // force layout so the transition starts from 0

  strip.style.transition = `transform ${SPIN_MS}ms cubic-bezier(.12,.75,.2,1)`;
  strip.style.transform = `translateY(-${(winnerIdx - 1) * ROW}px)`;
  // A timer, not transitionend: that event can be skipped (e.g. background tabs).
  setTimeout(() => {
    if (id !== spinId || !strip.isConnected) return;
    strip.querySelectorAll("div").forEach((d) => {
      if (!d.classList.contains("winner")) d.classList.replace("text-ink", "text-faint");
    });
    strip.querySelector(".winner").classList.replace("text-ink", "text-accent-dark");
    result.innerHTML = `<div class="pop text-center">
      <div class="font-mono text-[11px] tracking-[.3em] text-accent-dark uppercase">Winner</div>
      <div class="mt-1 text-[32px] leading-tight font-extrabold tracking-[-0.03em] text-ink [overflow-wrap:anywhere]">${esc(ev.winner)}</div></div>`;
  }, SPIN_MS + 100);
}

// ---------- router ----------

async function render() {
  const token = ++renderToken;
  const hash = location.hash || "#/";
  let m;
  try {
    if ((m = hash.match(/^#\/events\/([^/]+)$/))) return await eventPage(token, m[1]); // public
    if (hash === "#/login") return me ? (location.hash = "#/") : loginPage();
    if (!me) {
      sessionStorage.setItem("afterLogin", hash);
      location.hash = "#/login";
      return;
    }
    if ((m = hash.match(/^#\/templates\/([^/]+)\/events$/))) await templateEventsPage(token, m[1]);
    else await templatesPage(token);
  } catch (e) {
    if (token !== renderToken) return;
    if (e.status === 401) { sessionStorage.setItem("afterLogin", hash); location.hash = "#/login"; return; }
    app.innerHTML = `<div class="rise mx-auto max-w-md rounded-[20px] border border-bad/25 bg-white p-6 text-center">
      <p class="font-semibold text-bad">${esc(e.message)}</p>
      <a href="#/" class="mt-3 inline-block text-sm font-semibold text-accent-dark hover:text-accent-darker">Back to templates</a></div>`;
  }
}

window.addEventListener("hashchange", render);
api("GET", "/auth/me")
  .then((u) => { me = u; })
  .catch(() => { me = null; })
  .finally(() => { renderUserArea(); render(); });
