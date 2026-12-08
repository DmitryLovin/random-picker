// whosnext frontend: plain JS, hash routing.
//   #/                        templates
//   #/templates/{id}/events   one template's active events   (?page=N)
//   #/templates/{id}/archived one template's archived events (?page=N)
//   #/all, #/all/archived     all events: every template, quick picks, deleted templates (?page=N)
//   /e/{id}                   one event: spins, then stops on the winner (public; the server
//                             adds link-preview tags). Old #/events/{id} links still work.
//   #/login                   sign in / create account (email + 6-digit PIN)

const app = document.getElementById("app");
let renderToken = 0; // stops an old page from drawing over a newer one

// Hash routes live on "/"; from an /e/{id} page, go back there first.
function go(hash) {
  if (location.pathname === "/") location.hash = hash;
  else location.href = "/" + hash;
}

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

const fmtDate = (iso) => new Date(iso).toLocaleString("en-GB", {
  day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit", second: "2-digit",
});

function toast(msg, kind = "ok") {
  const el = document.createElement("div");
  el.className = `pop pointer-events-auto flex items-center gap-2.5 rounded-full px-5 py-3 text-sm font-medium text-white shadow-[0_14px_34px_rgba(27,26,23,0.25)] ${
    kind === "error" ? "bg-bad" : "bg-ink"}`;
  el.innerHTML = `<span class="h-1.5 w-1.5 shrink-0 rounded-full ${kind === "error" ? "bg-white" : "bg-accent"}"></span>`;
  el.append(msg);
  document.getElementById("toast").replaceChildren(el);
  setTimeout(() => el.remove(), 2600);
}

const btn = {
  primary: "inline-flex h-11 items-center rounded-xl bg-ink px-5 text-[15px] font-bold text-white shadow-[0_8px_20px_rgba(27,26,23,0.16)] transition hover:-translate-y-px hover:bg-ink-2",
  pickLg: "inline-flex h-11 items-center rounded-xl bg-accent px-5 text-[15px] font-bold text-ink transition hover:bg-accent-light disabled:pointer-events-none disabled:opacity-40",
  pick: "inline-flex h-[38px] items-center rounded-[10px] bg-accent px-[18px] text-sm font-bold text-ink transition hover:bg-accent-light disabled:pointer-events-none disabled:opacity-40",
  outline: "inline-flex h-11 items-center rounded-xl border border-line bg-white px-4 text-sm text-body transition hover:border-ink/30",
  ghost: "inline-flex h-[38px] items-center rounded-[10px] px-3 text-sm text-body transition hover:bg-chip",
  danger: "inline-flex h-[38px] items-center rounded-[10px] px-3 text-sm text-bad transition hover:bg-bad-soft",
  pill: "inline-flex items-center rounded-full border border-line bg-white/60 px-4 py-2 text-sm text-body transition hover:border-accent/60 hover:text-ink",
};

const field = "h-[52px] w-full rounded-xl border border-line bg-field px-4 text-base text-ink outline-none transition focus:border-accent focus:bg-white focus:ring-4 focus:ring-accent/15";
const label = "block text-[13px] font-medium text-muted";
const counter = "font-mono text-[11px] text-faint";
const backLink = "mb-4 inline-block text-sm text-muted transition hover:text-ink";
const pageTitle = (html) =>
  `<h1 class="text-[34px] leading-none font-extrabold tracking-[-0.035em] [overflow-wrap:anywhere] sm:text-[40px]">${html}</h1>`;
const participants = (n) => `${n} participant${n === 1 ? "" : "s"}`;

// ---------- auth (email + 6-digit PIN) ----------

let me = null; // { id, email } when signed in
let nav = "templates"; // header link shown as current: "templates" or "all"

function renderUserArea() {
  const area = document.getElementById("user-area");
  const link = (key, href, text) => `<a href="${href}" class="${
    nav === key ? "font-bold text-ink" : "font-medium text-muted"} transition hover:text-ink">${text}</a>`;
  area.innerHTML = me
    ? `${link("templates", "/#/", "Templates")}
       ${link("all", "/#/all", "All events")}
       <button data-quick class="inline-flex h-9 items-center rounded-full bg-accent px-3 text-sm sm:px-3.5 font-bold text-ink transition hover:bg-accent-light">Quick pick</button>
       <span class="hidden max-w-[16rem] truncate text-subtle lg:inline">${esc(me.email)}</span>
       <button data-logout class="${btn.pill.replace("px-4", "px-3 sm:px-4")}">Log out</button>`
    : `<a href="/#/login" class="${btn.pill}">Sign in</a>`;
  area.querySelector("[data-quick]")?.addEventListener("click", () => openQuick());
  area.querySelector("[data-logout]")?.addEventListener("click", async () => {
    try { await api("POST", "/auth/logout"); } catch {}
    me = null;
    renderUserArea();
    go("#/login");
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
  document.title = signup ? "whosnext — Create account" : "whosnext";
  app.innerHTML = `
    <div class="rise-auth mx-auto mt-2 max-w-[460px] sm:mt-5">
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
      go(back && back !== "#/login" ? back : "#/");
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
    location.href = `/e/${ev.id}`;
  } catch (err) {
    pickErr.textContent = err.message;
    pickErr.classList.remove("hidden");
  } finally {
    submit.disabled = false;
  }
});

// ---------- participant chips ----------

// A list of names typed as chips: Enter, a comma or a paste adds, Backspace on
// an empty draft removes the last one, × removes one.
function chipInput(box) {
  let list = [];
  const input = document.createElement("input");
  input.autocomplete = "off";
  input.className = "h-8 min-w-[140px] flex-1 border-0 bg-transparent px-1.5 text-[15px] text-ink outline-none";
  box.append(input);
  const count = box.nextElementSibling.querySelector("[data-chip-count]");
  const update = () => {
    input.placeholder = list.length ? "Add another…" : "@Alice Smith";
    count.textContent = `${list.length} ${list.length === 1 ? "person" : "people"}`;
  };
  const chip = (name) => {
    const el = document.createElement("span");
    el.className = "chip inline-flex h-8 items-center gap-0.5 rounded-full border border-line bg-white pr-1 pl-3 text-sm font-medium text-ink shadow-[0_1px_2px_rgba(27,26,23,0.05)]";
    el.append(name);
    const x = document.createElement("button");
    x.type = "button";
    x.title = "Remove";
    x.className = "flex h-6 w-6 items-center justify-center rounded-full text-base leading-none text-subtle transition hover:bg-chip hover:text-ink";
    x.textContent = "×";
    x.onclick = (e) => {
      e.stopPropagation();
      list = list.filter((n) => n !== name);
      el.remove();
      update();
      input.focus();
    };
    el.append(x);
    return el;
  };
  const add = (raw) => {
    for (const name of raw.split(/[\n,;]+/).map((x) => x.trim()).filter(Boolean)) {
      if (list.includes(name)) continue;
      list.push(name);
      input.before(chip(name));
    }
    update();
  };
  const commit = () => { if (input.value.trim()) add(input.value); input.value = ""; };

  box.addEventListener("click", () => input.focus());
  input.addEventListener("input", () => { if (/[,;]/.test(input.value)) commit(); });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); commit(); }
    else if (e.key === "Backspace" && !input.value && list.length) {
      list.pop();
      box.querySelectorAll(".chip")[list.length]?.remove();
      update();
    }
  });
  input.addEventListener("paste", (e) => {
    const text = e.clipboardData.getData("text");
    if (/[\n,;]/.test(text)) { e.preventDefault(); input.value += text; commit(); }
  });
  input.addEventListener("blur", commit);

  return {
    get() { commit(); return [...list]; },
    set(names) { box.querySelectorAll(".chip").forEach((c) => c.remove()); list = []; input.value = ""; add(names.join("\n")); },
    focus() { input.focus(); },
  };
}

// ---------- modals ----------

const modal = document.getElementById("modal");
const form = document.getElementById("modal-form");
const fName = document.getElementById("f-name");
const fParts = chipInput(document.getElementById("f-participants"));
const modalErr = document.getElementById("modal-error");
let editing = null; // template being edited, or null for "new"

function openModal(template = null) {
  editing = template;
  document.getElementById("modal-title").textContent = template ? "Edit template" : "New template";
  fName.value = template ? template.name : "";
  fParts.set(template ? template.participants : []);
  modalErr.classList.add("hidden");
  modal.classList.replace("hidden", "flex");
  fName.focus();
}

// Quick pick: a one-shot spin from a list of names, no template.
const quickModal = document.getElementById("quick-modal");
const quickForm = document.getElementById("quick-form");
const qLabel = document.getElementById("q-label");
const qParts = chipInput(document.getElementById("q-participants"));
const quickErr = document.getElementById("quick-error");

function openQuick(people = []) {
  qLabel.value = "";
  qParts.set(people);
  quickErr.classList.add("hidden");
  quickModal.classList.replace("hidden", "flex");
  qLabel.focus();
}

quickForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const participants = qParts.get();
  const fail = (msg) => { quickErr.textContent = msg; quickErr.classList.remove("hidden"); };
  if (participants.length < 2) return fail("Add at least two participants.");
  const submit = quickForm.querySelector("[type=submit]");
  submit.disabled = true;
  try {
    const label = qLabel.value.trim();
    const ev = await api("POST", "/events", label ? { label, participants } : { participants });
    quickModal.classList.replace("flex", "hidden");
    location.href = `/e/${ev.id}?from=all`;
  } catch (err) {
    fail(err.message);
  } finally {
    submit.disabled = false;
  }
});

function closeModal() {
  for (const m of [modal, pickModal, quickModal]) m.classList.replace("flex", "hidden");
}

for (const m of [modal, pickModal, quickModal]) {
  m.addEventListener("click", (e) => {
    if (e.target === m || e.target.closest("[data-close]")) closeModal();
  });
}
document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeModal(); });

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  const body = { name: fName.value, participants: fParts.get() };
  const submit = form.querySelector("[type=submit]");
  submit.disabled = true;
  try {
    if (editing) await api("PATCH", `/templates/${editing.id}`, body);
    else await api("POST", "/templates", body);
    closeModal();
    toast(editing ? "Template saved" : "Template created");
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
    <div class="tile flex flex-col gap-[18px] rounded-[20px] border border-ink/[0.08] bg-white px-[26px] pt-[26px] pb-[22px]">
      <div class="flex items-baseline justify-between gap-3">
        <h3 class="text-[22px] font-bold tracking-[-0.02em] [overflow-wrap:anywhere]">${esc(t.name)}</h3>
        <span class="${counter} whitespace-nowrap">${participants(t.participants.length)}</span>
      </div>
      <div class="flex flex-wrap gap-1.5">
        ${t.participants.map((p) => `<span class="rounded-full bg-chip px-[11px] py-[5px] text-[13px] text-body">${esc(p)}</span>`).join("")
          || '<span class="text-sm text-faint">No participants yet</span>'}
      </div>
      <div class="mt-auto flex items-center gap-1 border-t border-ink/[0.06] pt-3.5">
        <button class="${btn.pick} mr-1.5" data-pick="${t.id}" ${t.participants.length ? "" : "disabled"}>Pick</button>
        <a class="${btn.ghost}" href="/#/templates/${t.id}/events">Events</a>
        <button class="${btn.ghost}" data-edit="${t.id}">Edit</button>
        <button class="${btn.danger} ml-auto" data-delete="${t.id}">Delete</button>
      </div>
    </div>`).join("");

  app.innerHTML = `
    <div class="rise">
      <div class="mb-7 flex flex-wrap items-end justify-between gap-4">
        ${pageTitle("Templates")}
        <button class="${btn.primary}" data-new>+ New template</button>
      </div>
      ${templates.length
        ? `<div class="grid gap-[18px] [grid-template-columns:repeat(auto-fill,minmax(min(320px,100%),1fr))]">${cards}</div>`
        : `<div class="rounded-[20px] border-[1.5px] border-dashed border-ink/15 bg-white/50 px-6 py-[72px] text-center text-[17px] text-muted">
             No templates yet. <a href="#" class="font-semibold text-accent-dark transition hover:text-accent-darker" data-new>Create the first one</a>
           </div>`}
    </div>`;

  const byId = Object.fromEntries(templates.map((t) => [t.id, t]));
  app.querySelectorAll("[data-new]").forEach((b) => b.onclick = (e) => { e.preventDefault(); openModal(); });
  app.querySelectorAll("[data-edit]").forEach((b) => b.onclick = () => openModal(byId[b.dataset.edit]));
  app.querySelectorAll("[data-pick]").forEach((b) => b.onclick = () => pick(b.dataset.pick, byId[b.dataset.pick].name));
  app.querySelectorAll("[data-delete]").forEach((b) => b.onclick = async () => {
    const t = byId[b.dataset.delete];
    if (!confirm(`Delete "${t.name}"? Its events stay in All events.`)) return;
    try { await api("DELETE", `/templates/${t.id}`); toast("Template deleted"); render(); }
    catch (e) { toast(e.message, "error"); }
  });
}

// ---------- event lists ----------

const winnerChip = (w) => `<span class="inline-flex max-w-full items-center gap-1.5 rounded-full bg-accent-soft px-3 py-[5px] text-sm font-semibold text-accent-darker">
  <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-accent"></span><span class="truncate">${esc(w)}</span></span>`;

// Template column of All events: a link, a "One-shot" tag, or "Deleted template".
const templateCell = (ev) =>
  !ev.template_id
    ? `<span class="rounded-md border border-dashed border-ink/25 px-[9px] py-1 font-mono text-[11px] tracking-[0.08em] text-muted uppercase">One-shot</span>`
    : ev.template_name
      ? `<a href="/#/templates/${ev.template_id}/events" class="truncate text-sm font-medium text-body underline decoration-ink/20 underline-offset-[3px] transition hover:text-ink">${esc(ev.template_name)}</a>`
      : `<span class="text-sm text-faint">Deleted template</span>`;

// Active / Archived tabs with counts.
const tabs = (archived, p, activeHref, archivedHref) => {
  const tab = (on, href, text, n) => `<a href="${href}" class="inline-flex h-9 items-center gap-2 rounded-[9px] px-4 text-sm font-semibold transition ${
    on ? "bg-white text-ink shadow-[0_1px_3px_rgba(27,26,23,0.1)]" : "text-muted hover:text-ink"}">${text}<span class="${counter}">${n}</span></a>`;
  return `<div class="mb-3.5 inline-flex gap-1 rounded-xl bg-[#f0ece4] p-1">
    ${tab(!archived, activeHref, "Active", p.active)}${tab(archived, archivedHref, "Archived", p.archived)}</div>`;
};

// "1–10 of 25" and ← 1 … 4 5 6 … 9 →; nothing when everything fits on one page.
function pager(p, hrefFor) {
  const pages = Math.ceil(p.total / p.page_size);
  if (pages <= 1) return "";
  const nums = [];
  for (let i = 1; i <= pages; i++) {
    if (i === 1 || i === pages || Math.abs(i - p.page) <= 1) nums.push(i);
    else if (nums.at(-1) !== 0) nums.push(0); // 0 = gap
  }
  const arrow = (to, text) => to < 1 || to > pages
    ? `<span class="inline-flex h-[34px] items-center rounded-[9px] border border-line bg-white px-3 text-sm text-body opacity-40">${text}</span>`
    : `<a href="${hrefFor(to)}" class="inline-flex h-[34px] items-center rounded-[9px] border border-line bg-white px-3 text-sm text-body transition hover:border-ink/30">${text}</a>`;
  const num = (n) => n === 0
    ? `<span class="inline-flex h-[34px] min-w-[34px] items-center justify-center font-mono text-[13px] text-faint">…</span>`
    : `<a href="${hrefFor(n)}" class="inline-flex h-[34px] min-w-[34px] items-center justify-center rounded-[9px] px-2 font-mono text-[13px] transition hover:bg-[#f0ece4] ${
        n === p.page ? "bg-accent-soft font-bold text-accent-darker" : "font-medium text-muted"}">${n}</a>`;
  const first = (p.page - 1) * p.page_size + 1;
  return `<div class="flex flex-wrap items-center justify-between gap-3 border-t border-ink/[0.06] bg-field px-4 py-3.5 sm:px-6">
    <div class="font-mono text-xs text-subtle">${first}–${Math.min(p.total, first + p.page_size - 1)} of ${p.total}</div>
    <div class="flex items-center gap-1">${arrow(p.page - 1, "←")}${nums.map(num).join("")}${arrow(p.page + 1, "→")}</div></div>`;
}

// The table: event | (template) | winner | participants | actions. On phones:
// event, with the template and the winner under it | actions.
function eventTable(p, { archived, withTemplate, from, empty, pageHref }) {
  const grid = `grid grid-cols-[minmax(0,1fr)_auto] gap-4 ${withTemplate
    ? "sm:grid-cols-[minmax(0,2fr)_minmax(0,1.2fr)_minmax(0,1.2fr)_minmax(0,0.8fr)_auto]"
    : "sm:grid-cols-[minmax(0,2fr)_minmax(0,1.2fr)_minmax(0,1fr)_auto]"}`;
  const show = (ev) => `/e/${ev.id}${from ? `?from=${from}` : ""}`;
  const rows = p.events.map((ev) => `
    <div class="${grid} items-center border-b border-ink/5 px-4 py-[18px] transition last:border-b-0 hover:bg-[#fdfcfa] sm:px-6">
      <div class="min-w-0">
        <a class="block" href="${show(ev)}">
          <div class="truncate text-base font-semibold ${ev.label ? "" : "text-faint"}" title="${esc(ev.label || "")}">${esc(ev.label || "No label")}</div>
          <div class="mt-1 font-mono text-[11px] text-subtle">${esc(fmtDate(ev.randomed_at))}</div>
        </a>
        <div class="mt-2 flex flex-wrap items-center gap-2 sm:hidden">${withTemplate ? templateCell(ev) : ""}${winnerChip(ev.winner)}</div>
      </div>
      ${withTemplate ? `<div class="hidden min-w-0 sm:block">${templateCell(ev)}</div>` : ""}
      <div class="hidden min-w-0 sm:block">${winnerChip(ev.winner)}</div>
      <div class="hidden text-[15px] text-muted sm:block">${ev.participants.length}</div>
      <div class="flex justify-end gap-1 sm:w-[150px]">
        <a class="${btn.ghost} h-9" href="${show(ev)}">Show</a>
        ${archived ? "" : `<button class="${btn.ghost} h-9 text-muted" data-archive="${ev.id}">Archive</button>`}
      </div>
    </div>`).join("");
  return `<div class="tile overflow-hidden rounded-[20px] border border-ink/[0.08] bg-white">
      <div class="${grid} border-b border-ink/[0.06] bg-field px-4 py-3.5 font-mono text-[11px] tracking-[0.12em] text-subtle uppercase sm:px-6">
        <div>Event</div>${withTemplate ? `<div class="hidden sm:block">Template</div>` : ""}<div class="hidden sm:block">Winner</div><div class="hidden sm:block">Participants</div><div class="sm:w-[150px]"></div>
      </div>
      ${rows || `<div class="px-6 py-12 text-center text-[15px] text-muted">${archived ? "No archived events." : empty}</div>`}
      ${pager(p, pageHref)}
    </div>`;
}

// Archive buttons in a table; the list re-draws afterwards.
function wireArchive() {
  app.querySelectorAll("[data-archive]").forEach((b) => b.onclick = () => archive(b.dataset.archive));
}

// Archives (soft-deletes) an event, then calls `after` with the updated event.
// One-way: there is no restore.
async function archive(eventId, after = () => render()) {
  if (!confirm("Archive this event? It leaves the history for good, but its link keeps working.")) return;
  try {
    const ev = await api("POST", `/events/${eventId}/archive`);
    toast("Event archived");
    after(ev);
  } catch (e) { toast(e.message, "error"); }
}

// Switching tabs or pages and archiving re-draw a list page: animate only on arrival.
function listShell(key, html) {
  const arriving = !app.querySelector(`[data-list="${key}"]`);
  app.innerHTML = `<div data-list="${key}" class="${arriving ? "rise" : ""}">${html}</div>`;
}

const pickLink = (attr, text) =>
  `<a href="#" ${attr} class="font-semibold text-accent-dark transition hover:text-accent-darker">${text}</a>`;

async function templateEventsPage(token, templateId, archived, page) {
  const [t, p] = await Promise.all([
    api("GET", `/templates/${templateId}`),
    api("GET", `/templates/${templateId}/events?archived=${archived}&page=${page}`),
  ]);
  if (token !== renderToken) return;
  const base = `/#/templates/${t.id}`;

  listShell(t.id, `
      <a href="/#/" class="${backLink}">← Templates</a>
      <div class="mb-7 flex flex-wrap items-end justify-between gap-4">
        <div class="flex flex-col gap-3">
          ${pageTitle(esc(t.name))}
          <div class="flex flex-wrap gap-1.5">${t.participants.map((n) =>
            `<span class="rounded-full border border-ink/[0.08] bg-white px-[11px] py-[5px] text-[13px] text-body">${esc(n)}</span>`).join("")}</div>
        </div>
        <div class="flex items-center gap-2">
          <button class="${btn.outline}" data-edit>Edit template</button>
          <button class="${btn.pickLg}" data-pick ${t.participants.length ? "" : "disabled"}>Pick new</button>
        </div>
      </div>
      ${tabs(archived, p, `${base}/events`, `${base}/archived`)}
      ${eventTable(p, {
        archived, withTemplate: false, from: "",
        empty: `No events yet. ${pickLink("data-pick-link", "Pick a winner")}`,
        pageHref: (n) => `${base}/${archived ? "archived" : "events"}?page=${n}`,
      })}`);

  const doPick = (e) => { e?.preventDefault(); if (t.participants.length) pick(t.id, t.name); };
  app.querySelector("[data-pick]").onclick = doPick;
  app.querySelector("[data-pick-link]")?.addEventListener("click", doPick);
  app.querySelector("[data-edit]").onclick = () => openModal(t);
  wireArchive();
}

async function allEventsPage(token, archived, page) {
  const p = await api("GET", `/events?archived=${archived}&page=${page}`);
  if (token !== renderToken) return;

  listShell("all", `
      <div class="mb-7 flex flex-wrap items-end justify-between gap-4">
        ${pageTitle("All events")}
        <button class="${btn.pickLg}" data-quick-page>Quick pick</button>
      </div>
      ${tabs(archived, p, "/#/all", "/#/all/archived")}
      ${eventTable(p, {
        archived, withTemplate: true, from: "all",
        empty: `No events yet. ${pickLink("data-quick-link", "Make a quick pick")}`,
        pageHref: (n) => `/#/all${archived ? "/archived" : ""}?page=${n}`,
      })}`);

  const quick = (e) => { e?.preventDefault(); openQuick(); };
  app.querySelector("[data-quick-page]").onclick = quick;
  app.querySelector("[data-quick-link]")?.addEventListener("click", quick);
  wireArchive();
}

const ROW = 84; // px height of one reel row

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
  const action = "inline-flex h-[42px] items-center rounded-[10px] px-3.5 text-sm text-body transition hover:bg-[#f0ece4]";
  document.title = `${ev.label || ev.name} · whosnext`;
  // back to where the owner came from: All events, or the template's events
  const toTemplate = ev.template_name && new URLSearchParams(location.search).get("from") !== "all";
  const back = toTemplate
    ? `<a href="/#/templates/${ev.template_id}/events" class="${backLink}">← ${esc(ev.template_name)} events</a>`
    : `<a href="/#/all" class="${backLink}">← All events</a>`;
  if (ev.mine && !toTemplate) { nav = "all"; renderUserArea(); }
  // pick again: the same template, or a quick pick with the same people (not for deleted templates)
  const canPick = ev.mine && (!ev.template_id || ev.template_name);

  app.innerHTML = `
    <div class="rise mx-auto max-w-[640px]">
      ${ev.mine ? back : ""}
      <div class="card-frame result">
        <div class="card px-5 pt-9 pb-[34px] text-center sm:px-8">
          <div data-archived-badge class="${ev.archived_at ? "" : "hidden"} mb-3"><span class="inline-flex items-center rounded-full bg-chip px-3 py-1 font-mono text-[11px] tracking-[0.12em] text-muted uppercase">Archived</span></div>
          <div class="font-mono text-[11px] tracking-[0.18em] text-accent-dark uppercase [overflow-wrap:anywhere]">${esc(ev.template_id ? ev.name : "One-shot")}</div>
          <h1 class="mt-2.5 mb-7 text-[28px] leading-[1.1] font-extrabold tracking-[-0.03em] [overflow-wrap:anywhere] [text-wrap:pretty] sm:text-[34px]">${esc(ev.label || ev.name)}</h1>

          <div class="relative overflow-hidden rounded-[18px] border border-ink/[0.08] bg-reel" style="height:${ROW * 3}px">
            <div id="strip" class="reel-strip"></div>
            <div class="reel-dim pointer-events-none absolute inset-x-0 top-0" style="height:${ROW}px"></div>
            <div class="reel-dim pointer-events-none absolute inset-x-0 bottom-0" style="height:${ROW}px"></div>
            <div class="pointer-events-none absolute inset-x-3.5 border-y-2 border-accent" style="top:${ROW}px;height:${ROW}px"></div>
            <div class="pointer-l"></div><div class="pointer-r"></div>
          </div>

          <div id="result" class="winner-block mt-7 min-h-[84px]">
            <div class="font-mono text-[11px] tracking-[0.3em] text-accent-dark uppercase">Winner</div>
            <div class="mt-1.5 text-[36px] leading-tight font-extrabold tracking-[-0.04em] [overflow-wrap:anywhere] sm:text-[48px]">${esc(ev.winner)}</div>
          </div>
        </div>
      </div>

      <div class="mt-[22px] flex flex-wrap items-center justify-center gap-1.5">
        <button class="${action}" data-replay>↻ Replay</button>
        <button class="${action}" data-copy-link>Copy link</button>
        <a class="${action}" href="${gifUrl}" download="${esc(gifName)}">↓ GIF</a>
        <button class="${action}" data-copy-gif>Copy GIF link</button>
        ${ev.mine && !ev.archived_at ? `<button class="${action}" data-archive>Archive</button>` : ""}
        ${canPick ? `<button class="${btn.pickLg} ml-1.5 h-[42px]" data-pick>Pick new</button>` : ""}
      </div>
      <p class="mt-3.5 text-center font-mono text-xs text-subtle">Randomed at ${esc(fmtDate(ev.randomed_at))}</p>
    </div>`;

  if (ev.mine) {
    const again = app.querySelector("[data-pick]");
    if (again) again.onclick = () => ev.template_id ? pick(ev.template_id, ev.template_name) : openQuick(ev.participants);
    const archiveBtn = app.querySelector("[data-archive]");
    if (archiveBtn) archiveBtn.onclick = () => archive(ev.id, (updated) => {
      ev.archived_at = updated.archived_at; // no re-render: that would replay the spin
      archiveBtn.remove();
      app.querySelector("[data-archived-badge]").classList.remove("hidden");
    });
  }
  app.querySelector("[data-replay]").onclick = () => spin(ev);
  const copy = async (url, done) => {
    try {
      await navigator.clipboard.writeText(url);
      toast(done);
    } catch {
      prompt("Copy the link:", url);
    }
  };
  app.querySelector("[data-copy-link]").onclick = () => copy(`${location.origin}/e/${ev.id}`, "Link copied");
  app.querySelector("[data-copy-gif]").onclick = async () => {
    try {
      await navigator.clipboard.writeText(location.origin + gifUrl);
      toast("GIF link copied");
    } catch {
      prompt("Copy the GIF link:", location.origin + gifUrl);
    }
  };
  spin(ev);
}

const SPIN_MS = 3400;
let spinId = 0; // a newer spin (Replay) cancels the finish of an older one

// Builds a long strip of shuffled names ending on the winner and slides it into place.
function spin(ev) {
  const id = ++spinId;
  const strip = document.getElementById("strip");
  const result = document.getElementById("result");
  const people = ev.participants;
  const items = [];
  while (items.length < Math.max(28, people.length * 3)) items.push(...shuffled(people));
  if (people.length > 1 && items.at(-1) === ev.winner) items.pop(); // the row above: not the winner
  const winnerIdx = items.length;
  // the row under the winner: someone else, when there is anyone else
  const others = people.filter((p) => p !== ev.winner);
  items.push(ev.winner, others.length ? others[Math.floor(Math.random() * others.length)] : ev.winner);

  strip.style.transition = "none";
  strip.style.transform = "translateY(0)";
  strip.innerHTML = items.map((p) => `
    <div class="flex items-center justify-center truncate px-8 text-[26px] font-bold tracking-[-0.02em] text-ink sm:text-[32px]" style="height:${ROW}px">${esc(p)}</div>`).join("");
  result.classList.remove("landed");
  strip.offsetHeight; // force layout so the transition starts from 0

  strip.style.transition = `transform ${SPIN_MS}ms cubic-bezier(.12,.72,.12,1)`;
  strip.style.transform = `translateY(-${(winnerIdx - 1) * ROW}px)`;
  // A timer, not transitionend: that event can be skipped (e.g. background tabs).
  setTimeout(() => {
    if (id !== spinId || !strip.isConnected) return;
    result.classList.add("landed");
  }, SPIN_MS + 100);
}

// ---------- router ----------

async function render() {
  const token = ++renderToken;
  const hash = location.hash || "#/";
  const [path, query] = hash.split("?");
  const page = Math.max(1, parseInt(new URLSearchParams(query).get("page"), 10) || 1);
  document.body.classList.toggle("auth", path === "#/login" && !me);
  document.title = "whosnext";
  const eventPath = !location.hash && location.pathname.match(/^\/e\/([^/]+)\/?$/);
  nav = path.startsWith("#/all") || (eventPath && new URLSearchParams(location.search).get("from") === "all") ? "all" : "templates";
  renderUserArea();
  let m;
  try {
    // /e/{id}: a shareable event link (public)
    if (eventPath) return await eventPage(token, eventPath[1]);
    // old-style #/events/{id}: show it under its shareable URL
    if ((m = path.match(/^#\/events\/([^/]+)$/))) {
      history.replaceState(null, "", `/e/${m[1]}`);
      return await eventPage(token, m[1]);
    }
    if (path === "#/login") return me ? go("#/") : loginPage();
    if (!me) {
      sessionStorage.setItem("afterLogin", hash);
      go("#/login");
      return;
    }
    if ((m = path.match(/^#\/templates\/([^/]+)\/(events|archived)$/))) await templateEventsPage(token, m[1], m[2] === "archived", page);
    else if ((m = path.match(/^#\/all(\/archived)?$/))) await allEventsPage(token, !!m[1], page);
    else await templatesPage(token);
  } catch (e) {
    if (token !== renderToken) return;
    if (e.status === 401) { sessionStorage.setItem("afterLogin", hash); go("#/login"); return; }
    app.innerHTML = `<div class="rise mx-auto max-w-md rounded-[20px] border border-bad/25 bg-white p-6 text-center">
      <p class="font-semibold text-bad">${esc(e.message)}</p>
      <a href="/#/" class="mt-3 inline-block text-sm font-semibold text-accent-dark hover:text-accent-darker">Back to templates</a></div>`;
  }
}

// Logo: the dot pulses while hovered and finishes the running cycle after the mouse leaves.
{
  const logo = document.querySelector(".logo");
  const dot = logo.querySelector(".logo-dot");
  let hover = false;
  logo.addEventListener("mouseenter", () => { hover = true; dot.classList.add("pulsing"); });
  logo.addEventListener("mouseleave", () => { hover = false; });
  dot.addEventListener("animationiteration", () => { if (!hover) dot.classList.remove("pulsing"); });
}

window.addEventListener("hashchange", render);
api("GET", "/auth/me")
  .then((u) => { me = u; })
  .catch(() => { me = null; })
  .finally(() => { renderUserArea(); render(); });
