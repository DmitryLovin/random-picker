// Random Events frontend: plain JS, hash routing.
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

// ---------- auth (email + 6-digit PIN) ----------

let me = null; // { id, email } when signed in

function renderUserArea() {
  const area = document.getElementById("user-area");
  area.innerHTML = me
    ? `<a href="#/" class="text-slate-300 hover:text-white">Templates</a>
       <span class="hidden text-slate-400 sm:inline">${esc(me.email)}</span>
       <button data-logout class="rounded-md px-2 py-1 text-slate-300 ring-1 ring-slate-700 hover:bg-slate-800 hover:text-white">Log out</button>`
    : `<a href="#/login" class="text-slate-300 hover:text-white">Sign in</a>`;
  area.querySelector("[data-logout]")?.addEventListener("click", async () => {
    try { await api("POST", "/auth/logout"); } catch {}
    me = null;
    renderUserArea();
    location.hash = "#/login";
  });
}

const input = "w-full rounded-lg border border-slate-300 px-3 py-2 outline-none focus:border-indigo-500 focus:ring-2 focus:ring-indigo-200";

// A PIN field that looks like 6 boxes. It is one real (invisible) input on top
// of the boxes, so typing, Backspace, paste, phone keyboards and password
// managers all behave as with a normal field. No maxlength: it would cut a
// pasted "48 29 13" before the spaces are removed; the input handler keeps 6 digits.
const pinInput = (id, autocomplete) => `
  <div class="relative" data-pin>
    <div class="pointer-events-none grid grid-cols-6 gap-2" aria-hidden="true">
      ${'<div class="pin-box flex h-12 items-center justify-center rounded-lg border border-slate-300 bg-white text-2xl leading-none text-slate-800 transition"></div>'.repeat(6)}
    </div>
    <input id="${id}" type="password" inputmode="numeric" pattern="[0-9]{6}" required
      autocomplete="${autocomplete}" spellcheck="false"
      class="absolute inset-0 h-full w-full cursor-text opacity-0" style="font-size:16px; caret-color:transparent">
  </div>`;

// Mirrors the input into the boxes: a dot per digit, the next box highlighted.
function wirePin(el) {
  const boxes = el.closest("[data-pin]").querySelectorAll(".pin-box");
  const draw = () => {
    const focused = document.activeElement === el;
    boxes.forEach((box, i) => {
      box.innerHTML = i < el.value.length ? '<span class="block h-3 w-3 rounded-full bg-slate-800"></span>' : "";
      const active = focused && i === Math.min(el.value.length, 5);
      box.classList.toggle("border-indigo-500", active);
      box.classList.toggle("ring-2", active);
      box.classList.toggle("ring-indigo-200", active);
      box.classList.toggle("border-slate-300", !active);
    });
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
    <div class="mx-auto mt-6 max-w-sm">
      <form data-auth class="rounded-2xl bg-white p-6 shadow-sm ring-1 ring-slate-200" novalidate>
        <h1 class="text-xl font-bold">${signup ? "Create account" : "Sign in"}</h1>
        <label class="mt-5 mb-1 block text-sm font-medium" for="a-email">Email</label>
        <input id="a-email" type="email" required autocomplete="email" class="${input}" placeholder="you@example.com">
        <label class="mt-4 mb-1 block text-sm font-medium" for="a-pin">${signup ? "Choose a 6-digit PIN" : "PIN"}</label>
        ${pinInput("a-pin", signup ? "new-password" : "current-password")}
        ${signup ? `<label class="mt-4 mb-1 block text-sm font-medium" for="a-pin2">Repeat PIN</label>${pinInput("a-pin2", "new-password")}` : ""}
        <p data-err class="mt-4 hidden text-sm text-red-600"></p>
        <button class="${btn.primary} mt-5 w-full justify-center py-2.5">${signup ? "Create account" : "Sign in"}</button>
        <p class="mt-5 text-center text-sm text-slate-500">
          ${signup ? "Already have an account?" : "New here?"}
          <a href="#" data-switch class="font-semibold text-indigo-600 hover:underline">${signup ? "Sign in" : "Create an account"}</a>
        </p>
      </form>
    </div>`;
  const form = app.querySelector("[data-auth]");
  const err = form.querySelector("[data-err]");
  const fail = (msg) => { err.textContent = msg; err.classList.remove("hidden"); };
  form.querySelector("[data-switch]").onclick = (e) => { e.preventDefault(); loginPage(signup ? "signin" : "signup"); };
  form.querySelectorAll("[data-pin] input").forEach(wirePin);
  // the first PIN box jumps to the repeat field once full
  const pin1 = document.getElementById("a-pin"), pin2 = document.getElementById("a-pin2");
  if (pin2) pin1.addEventListener("input", () => { if (pin1.value.length === 6 && !pin2.value) pin2.focus(); });
  document.getElementById("a-email").focus();

  form.onsubmit = async (e) => {
    e.preventDefault();
    err.classList.add("hidden");
    const email = document.getElementById("a-email").value.trim();
    const pin = document.getElementById("a-pin").value;
    if (!/^\S+@\S+\.\S+$/.test(email)) return fail("Enter a valid email address.");
    if (!/^\d{6}$/.test(pin)) return fail("The PIN is 6 digits.");
    if (signup && pin !== document.getElementById("a-pin2").value) return fail("The PINs don't match.");
    const button = form.querySelector("button");
    button.disabled = true;
    try {
      me = await api("POST", signup ? "/auth/register" : "/auth/login", { email, pin });
      renderUserArea();
      const back = sessionStorage.getItem("afterLogin");
      sessionStorage.removeItem("afterLogin");
      location.hash = back && back !== "#/login" ? back : "#/";
    } catch (e) {
      fail(e.message.charAt(0).toUpperCase() + e.message.slice(1) + ".");
      form.querySelectorAll("[data-pin] input").forEach((el) => { el.value = ""; el.redraw(); });
      document.getElementById("a-pin").focus();
    } finally {
      button.disabled = false;
    }
  };
}

const esc = (s) => String(s).replace(/[&<>"']/g, (c) =>
  ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

const fmtDate = (iso) => new Date(iso).toLocaleString(undefined, {
  year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", second: "2-digit",
});

function toast(msg, kind = "error") {
  const el = document.createElement("div");
  el.className = `pointer-events-auto rounded-lg px-4 py-2 text-sm font-medium shadow-lg ${
    kind === "error" ? "bg-red-600 text-white" : "bg-slate-900 text-white"}`;
  el.textContent = msg;
  document.getElementById("toast").replaceChildren(el);
  setTimeout(() => el.remove(), 3500);
}

const btn = {
  primary: "inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-1.5 text-sm font-semibold text-white hover:bg-indigo-700 disabled:opacity-50",
  pick: "inline-flex items-center gap-1.5 rounded-lg bg-amber-400 px-3 py-1.5 text-sm font-bold text-slate-900 hover:bg-amber-300 disabled:opacity-50",
  ghost: "inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-slate-600 hover:bg-slate-200",
  danger: "inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-red-600 hover:bg-red-50",
};

const chip = (p, cls = "bg-slate-100 text-slate-700") =>
  `<span class="rounded-full px-2.5 py-0.5 text-xs font-medium ${cls}">${esc(p)}</span>`;

// Pick: asks for an optional label, runs the template, opens the new event (which then spins).
const pickModal = document.getElementById("pick-modal");
const pickForm = document.getElementById("pick-form");
const pLabel = document.getElementById("p-label");
const pickErr = document.getElementById("pick-error");
let pickTemplateId = null;

function pick(templateId, templateName) {
  pickTemplateId = templateId;
  document.getElementById("pick-template").textContent = `Template: ${templateName}`;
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

async function templatesPage(token) {
  const templates = await api("GET", "/templates");
  if (token !== renderToken) return;

  const cards = templates.map((t) => `
    <div class="flex flex-col rounded-xl bg-white p-5 shadow-sm ring-1 ring-slate-200">
      <div class="mb-3 flex items-start justify-between gap-3">
        <h3 class="text-lg font-semibold">${esc(t.name)}</h3>
        <span class="shrink-0 text-xs text-slate-400">${t.participants.length} participant${t.participants.length === 1 ? "" : "s"}</span>
      </div>
      <div class="mb-5 flex flex-wrap gap-1.5">
        ${t.participants.map((p) => chip(p)).join("") || '<span class="text-sm text-slate-400">No participants yet</span>'}
      </div>
      <div class="mt-auto flex flex-wrap items-center gap-1">
        <button class="${btn.pick}" data-pick="${t.id}" ${t.participants.length ? "" : "disabled"}>🎰 Pick</button>
        <a class="${btn.ghost}" href="#/templates/${t.id}/events">Events</a>
        <span class="flex-1"></span>
        <button class="${btn.ghost}" data-edit="${t.id}">Edit</button>
        <button class="${btn.danger}" data-delete="${t.id}">Delete</button>
      </div>
    </div>`).join("");

  app.innerHTML = `
    <div class="mb-6 flex items-center justify-between">
      <h1 class="text-2xl font-bold">Templates</h1>
      <button class="${btn.primary}" data-new>+ New template</button>
    </div>
    ${templates.length
      ? `<div class="grid gap-4 sm:grid-cols-2">${cards}</div>`
      : `<div class="rounded-xl border-2 border-dashed border-slate-300 p-12 text-center text-slate-500">
           No templates yet. <button class="font-semibold text-indigo-600 hover:underline" data-new>Create the first one</button>
         </div>`}`;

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
    <tr class="border-t border-slate-100 hover:bg-slate-50">
      <td class="px-4 py-3 text-sm">
        <a class="hover:underline" href="#/events/${ev.id}">${ev.label ? `<span class="block max-w-[14rem] truncate font-medium text-slate-800 sm:max-w-sm" title="${esc(ev.label)}">${esc(ev.label)}</span>` : '<span class="text-slate-400">No label</span>'}</a>
        <div class="text-xs text-slate-500">${esc(fmtDate(ev.randomed_at))}</div>
      </td>
      <td class="px-4 py-3">${chip("🏆 " + ev.winner, "bg-amber-100 text-amber-900")}</td>
      <td class="hidden px-4 py-3 text-sm text-slate-500 sm:table-cell">${ev.participants.length}</td>
      <td class="px-4 py-3 text-right whitespace-nowrap">
        <a class="${btn.ghost}" href="#/events/${ev.id}">Show</a>
        <button class="${btn.danger}" data-delete="${ev.id}">Delete</button>
      </td>
    </tr>`).join("");

  app.innerHTML = `
    <a href="#/" class="mb-2 inline-block text-sm text-slate-500 hover:text-slate-800">← Templates</a>
    <div class="mb-6 flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-2xl font-bold">${esc(t.name)}</h1>
        <div class="mt-2 flex flex-wrap gap-1.5">${t.participants.map((p) => chip(p)).join("")}</div>
      </div>
      <div class="flex gap-2">
        <button class="${btn.ghost}" data-edit>Edit template</button>
        <button class="${btn.pick}" data-pick ${t.participants.length ? "" : "disabled"}>🎰 Pick new</button>
      </div>
    </div>
    <div class="overflow-hidden rounded-xl bg-white shadow-sm ring-1 ring-slate-200">
      ${events.length ? `
        <table class="w-full text-left">
          <thead class="bg-slate-50 text-xs font-semibold tracking-wide text-slate-500 uppercase">
            <tr><th class="px-4 py-2">Event</th><th class="px-4 py-2">Winner</th>
                <th class="hidden px-4 py-2 sm:table-cell">Participants</th><th></th></tr>
          </thead>
          <tbody>${rows}</tbody>
        </table>`
      : `<p class="p-10 text-center text-slate-500">No events yet. Press <b>Pick new</b> to run the first one.</p>`}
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
    ${ev.mine ? `<a href="#/templates/${ev.template_id}/events" class="mb-2 inline-block text-sm text-slate-500 hover:text-slate-800">← ${esc(ev.name)} events</a>` : ""}
    <div class="mx-auto max-w-xl rounded-2xl bg-gradient-to-b from-rose-950 to-red-900 p-6 shadow-2xl ring-4 ring-amber-500">
      <div class="mb-4 text-center">
        <div class="text-2xl font-black tracking-widest text-amber-400 [overflow-wrap:anywhere]">7 7 7 &nbsp;${esc(ev.label || ev.name)}&nbsp; 7 7 7</div>
        ${ev.label ? `<div class="mt-1 text-sm font-medium text-amber-200/70">${esc(ev.name)}</div>` : ""}
      </div>
      <div class="relative overflow-hidden rounded-lg bg-amber-50 ring-4 ring-amber-500" style="height:${ROW * 3}px">
        <div id="strip" class="reel-strip"></div>
        <div class="pointer-events-none absolute inset-x-0 border-y-2 border-red-500" style="top:${ROW}px;height:${ROW}px"></div>
        <div class="pointer-events-none absolute inset-0 bg-gradient-to-b from-black/40 via-transparent to-black/40"></div>
      </div>
      <div id="result" class="mt-5 flex h-16 items-center justify-center text-lg font-semibold text-amber-200">spinning…</div>
    </div>
    <div class="mt-6 flex justify-center gap-2">
      <button class="${btn.ghost}" data-replay>↻ Replay</button>
      <a class="${btn.ghost}" href="${gifUrl}" download="${esc(gifName)}">⬇ GIF</a>
      <button class="${btn.ghost}" data-copy-gif>🔗 Copy GIF link</button>
      ${ev.mine ? `<button class="${btn.pick}" data-pick>🎰 Pick new</button>` : ""}
    </div>
    <p class="mt-4 text-center text-sm text-slate-500">Randomed at ${esc(fmtDate(ev.randomed_at))}</p>`;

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
    <div class="flex items-center justify-center px-4 text-center text-2xl font-bold ${
      i === winnerIdx ? "winner" : ""} text-slate-800" style="height:${ROW}px">${esc(p)}</div>`).join("");
  result.innerHTML = '<span class="animate-pulse">spinning…</span>';
  strip.offsetHeight; // force layout so the transition starts from 0

  strip.style.transition = `transform ${SPIN_MS}ms cubic-bezier(.12,.75,.2,1)`;
  strip.style.transform = `translateY(-${(winnerIdx - 1) * ROW}px)`;
  // A timer, not transitionend: that event can be skipped (e.g. background tabs).
  setTimeout(() => {
    if (id !== spinId || !strip.isConnected) return;
    strip.querySelectorAll("div").forEach((d) => {
      if (!d.classList.contains("winner")) d.classList.replace("text-slate-800", "text-slate-400");
    });
    strip.querySelector(".winner").classList.replace("text-slate-800", "text-red-600");
    result.innerHTML = `<div class="pop text-center">
      <div class="text-xs font-bold tracking-[.3em] text-amber-400 uppercase">Winner</div>
      <div class="text-3xl font-black text-white">🏆 ${esc(ev.winner)}</div></div>`;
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
    app.innerHTML = `<div class="rounded-xl bg-red-50 p-6 text-red-700 ring-1 ring-red-200">
      <p class="font-semibold">${esc(e.message)}</p>
      <a href="#/" class="mt-2 inline-block text-sm underline">Back to templates</a></div>`;
  }
}

window.addEventListener("hashchange", render);
api("GET", "/auth/me")
  .then((u) => { me = u; })
  .catch(() => { me = null; })
  .finally(() => { renderUserArea(); render(); });
