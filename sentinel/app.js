// ZNS Sentinel. Displays results precomputed by zns-verifier (sentinel/tools/precompute.py).
// Nothing here checks the chain or talks to Nym: it renders saved JSON.
"use strict";

const $ = (s, el = document) => el.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const num = (n) => Number(n).toLocaleString("en-US");
const short = (a, h = 14, t = 10) => (a && a.length > h + t + 1 ? `${a.slice(0, h)}…${a.slice(-t)}` : a || "");
const DEFAULT_NAME = "wallet";

const state = { meta: null, registry: [], byName: new Map(), attacks: {}, name: DEFAULT_NAME, scenario: null };

function ago(iso) {
  const mins = Math.max(0, Math.round((Date.now() - Date.parse(iso)) / 60000));
  if (mins < 60) return `${mins} min ago`;
  const h = Math.round(mins / 60);
  if (h < 48) return `${h} h ago`;
  return `${Math.round(h / 24)} days ago`;
}
const utc = (iso) => esc(String(iso).replace("T", " ").replace("+00:00", " UTC"));
const txLink = (txid) => `<a class="mono" href="${esc(state.meta.explorer_tx_url + txid)}" target="_blank" rel="noopener">${esc(short(txid, 10, 8))} ↗</a>`;

// ---------------------------------------------------------------- status
function renderStatus() {
  const m = state.meta;
  const c = m.counts;
  const honest = c.alarms === 0 && m.viewing_key_matches_pinned && m.disputed.length === 0;
  const el = $("#status");
  const stale = Date.now() - Date.parse(m.checked_at) > 6 * 3600 * 1000;
  el.className = "status " + (honest ? "ok" : "alert");
  const when = `block <span class="mono">${num(m.verified_to)}</span> <span class="sep">·</span> checked ${ago(m.checked_at)} <span class="muted">(${utc(m.checked_at)})</span>`;
  el.innerHTML = honest
    ? `<span class="big"><span class="ok-mark">✓</span> Name server agreed with the chain at block ${num(m.verified_to)}</span>
       <span>${num(c.verified)}/${num(c.names)} ${esc(m.network)} names verified on-chain</span>
       <span class="sep">·</span><span>checked ${ago(m.checked_at)} <span class="muted">(${utc(m.checked_at)})</span></span>`
    : `<span class="big"><span class="alert-mark">⛔ ALERT</span></span>
       <span>${num(c.alarms)} disagreement(s) between the name server and the chain${m.viewing_key_matches_pinned ? "" : "; the server indexes a different registry key"}${m.disputed.length ? `; ${m.disputed.length} disputed transaction(s)` : ""}</span>
       <span class="sep">·</span><span>${when}</span>`;
  const x = m.cross_check;
  if (x && x.agrees) {
    const hosts = x.servers.map((u) => esc(u.replace(/^https?:\/\//, "").replace(/:\d+$/, ""))).join(", ");
    el.innerHTML += `<span class="xc">✓ Confirmed by ${x.servers.length} lightwalletd servers (${hosts}) at block <span class="mono">${num(x.height)}</span>: all ${num(x.transactions)} Name Note transactions and the block hash match.</span>`;
  }
  if (stale) el.innerHTML += `<span class="muted">This is the last saved check, not a live view.</span>`;
  $("#foot-data").innerHTML = `zns-verifier report for ${esc(m.network)}, block ${num(m.verified_to)}, ${utc(m.checked_at)}, name server ${esc(m.resolver)}`;
  $("#finding-numbers").textContent =
    `Both checks agree on all ${num(m.transitions_checked)} ${m.network} Name Note transactions (${m.disputed.length} disputed), block ${num(m.verified_to)}, ${utc(m.checked_at)}.`;
}

// ---------------------------------------------------------------- attack lab
const SCENARIOS = {
  substitute: { label: "address substitution", lie: "The server rebinds the name to an attacker's address (synthetic, not a real wallet)." },
  replay: { label: "replayed old address", lie: "The server answers with the name's previous on-chain record, before its last update." },
  fake: { label: "invented name", lie: "The server invents a lookalike name the chain never registered." },
};

function reason(v, scenario) {
  const f = v.fields || [];
  if (v.code === "resolver_disagrees" && f.includes("missing")) {
    return v.chain ? "The server hides a name the chain has." : "The chain never registered this name. The server made it up.";
  }
  if (v.code === "resolver_disagrees" && scenario === "replay") {
    return `The server's record is outdated: it differs from the chain in ${f.join(", ")}.`;
  }
  if (v.code === "resolver_disagrees") return `The server's ${f.join(", ")} is not what the chain binds to this name.`;
  if (v.code === "not_registered") return "The chain has no registration for this name.";
  return v.message || v.code;
}

function serverPanel(name, entry, scenario, atk) {
  const body = $("#panel-server .panel-body");
  const panel = $("#panel-server");
  if (!scenario) {
    panel.classList.remove("lying");
    const agreed = entry.resolver_status === "verified";
    body.innerHTML = `
      <div class="pay">pay ${esc(name)}.zec →</div>
      <div class="addr ${agreed ? "good" : "bad"}">${esc(entry.chain.address)}</div>
      <p class="note">${agreed
        ? `The public name server <span class="mono">${esc(state.meta.resolver)}</span> served this same record at block ${num(state.meta.verified_to)}.`
        : `The public name server's record for this name differed from the chain (${esc(entry.resolver_status)}).`}</p>
      <span class="chip ${agreed ? "ok" : "accepted"}">${agreed ? "agrees with the chain" : "disagrees"}</span>`;
    return;
  }
  panel.classList.add("lying");
  const lie = atk.server_response;
  const shown = lie.name;
  body.innerHTML = `
    <span class="chip sim">simulated lie · ${esc(SCENARIOS[scenario].label)}</span>
    <div class="pay" style="margin-top:12px">pay ${esc(shown)}.zec →</div>
    <div class="addr bad">${esc(lie.address)}</div>
    <dl class="kv">
      <dt>Name Note tx</dt><dd class="mono">${scenario === "fake" ? "none (invented)" : txLink(lie.txid)}</dd>
      <dt>Block</dt><dd class="mono">${scenario === "fake" ? "none" : num(lie.height)}</dd>
    </dl>
    <p class="note">${esc(SCENARIOS[scenario].lie)}</p>
    <span class="chip accepted">Trusting wallet: ✓ accepted, would pay this</span>`;
}

function chainPanel(name, entry, scenario, atk) {
  const body = $("#panel-chain .panel-body");
  const chainRec = scenario ? atk.verifier.chain || (scenario === "fake" ? null : entry.chain) : entry.chain;
  const rec = chainRec || null;
  const recHtml = rec
    ? `<div class="pay">${esc(rec.name)}.zec →</div>
       <div class="addr good">${esc(rec.address)}</div>
       <dl class="kv">
         <dt>Name Note tx</dt><dd>${txLink(rec.txid)}</dd>
         <dt>Block</dt><dd class="mono">${num(rec.height)} (${esc(rec.last_action)})</dd>
         <dt>Verified to</dt><dd class="mono">${num(state.meta.verified_to)}</dd>
       </dl>`
    : `<div class="pay">${esc(atk.server_response.name)}.zec →</div>
       <div class="addr">no registration on chain</div>
       <p class="note">The real <span class="mono">${esc(name)}.zec</span> is bound to
         <span class="mono">${esc(short(entry.chain.address))}</span>, Name Note ${txLink(entry.chain.txid)}.</p>`;
  let verdict;
  if (!scenario) {
    const safe = entry.chain.safe_to_pay;
    verdict = `<div class="verdict ${safe ? "pass" : "blocked"} fade-in">
      <div class="head">${safe ? "✓ VERIFIED" : "⚠ ASK FIRST"}</div>
      <div class="why">${safe ? "Chain and name server agree. Safe to pay." : "This name imitates an older name bound elsewhere."}</div></div>`;
  } else {
    const v = atk.verifier;
    verdict = `<div class="verdict blocked animate-block">
      <div class="head">⛔ BLOCKED</div>
      <div class="why">${esc(reason(v, scenario))} Nothing is sent.</div>
      <div class="raw">zns-verifier resolve ${esc(v.name)} --json → exit ${atk.exit_code}, "code": "${esc(v.code)}"${v.fields ? `, "fields": ${esc(JSON.stringify(v.fields))}` : ""}</div></div>`;
  }
  body.innerHTML = recHtml + verdict;
}

function renderLab() {
  const name = state.name;
  const entry = state.byName.get(name);
  const atkAll = state.attacks[name] || {};
  const hasReplay = !!atkAll.replay;
  document.querySelectorAll(".atk").forEach((b) => {
    const s = b.dataset.scenario;
    b.setAttribute("aria-pressed", String(s === state.scenario));
    b.disabled = !entry || (s === "replay" && !hasReplay);
  });
  const note = $("#scenario-note");
  if (!entry) {
    note.textContent = `${name}.zec is not in the ${state.meta.network} registry at block ${num(state.meta.verified_to)}. Try ${DEFAULT_NAME} or another name from the list.`;
    $("#panel-server .panel-body").innerHTML = "";
    $("#panel-chain .panel-body").innerHTML = `<div class="verdict blocked"><div class="head">⛔ NOT REGISTERED</div><div class="why">A wallet using zns-verifier refuses to pay a name the chain does not have.</div></div>`;
    return;
  }
  note.innerHTML = hasReplay
    ? "This name changed address on chain, so its old record can be replayed."
    : `Replay needs a name whose address changed on chain. On ${esc(state.meta.network)} only ${state.meta.replay_names.map((n) => `<a href="#lab/${esc(n)}/replay">${esc(n)}</a>`).join(" and ")} did.`;
  const atk = state.scenario ? atkAll[state.scenario] : null;
  serverPanel(name, entry, state.scenario, atk);
  chainPanel(name, entry, state.scenario, atk);
}

function setLab(name, scenario) {
  state.name = (name || DEFAULT_NAME).trim().toLowerCase().replace(/\.(zec|zcash)$/, "");
  state.scenario = scenario && SCENARIOS[scenario] ? scenario : null;
  if (state.scenario === "replay" && !(state.attacks[state.name] || {}).replay) state.scenario = null;
  $("#lab-name").value = state.name;
  const h = `#lab/${state.name}${state.scenario ? "/" + state.scenario : ""}`;
  if (location.hash !== h) history.replaceState(null, "", h);
  renderLab();
}

// ---------------------------------------------------------------- registry
function rowHtml(r) {
  const c = r.chain;
  const tc = r.two_checks;
  const agree = tc && tc.engine && tc.zns_verify;
  return `<tr data-name="${esc(r.name)}">
    <td class="name">${esc(r.name)}</td>
    <td class="mono">${esc(short(c.address, 12, 8))}</td>
    <td class="mono">${num(c.height)}</td>
    <td class="mono">${esc(short(c.txid, 8, 6))}</td>
    <td class="${agree ? "agree" : "disagree"}">${agree ? "✓ 2 engines agree" : "⛔ engines disagree"}</td></tr>`;
}

function renderRegistry(q = "") {
  const m = state.meta;
  q = q.trim().toLowerCase().replace(/\.(zec|zcash)$/, "");
  const rows = state.registry.filter((r) => !q || r.name.includes(q) || r.chain.address.toLowerCase().includes(q));
  $("#reg-summary").innerHTML = `<strong>${num(m.counts.names)}</strong> ${esc(m.network)} names · block <span class="mono">${num(m.verified_to)}</span> · ${utc(m.checked_at)}${q ? ` · ${num(rows.length)} match` : ""}`;
  $("#reg-body").innerHTML = rows.map(rowHtml).join("");
}

function openCard(name) {
  const r = state.byName.get(name);
  if (!r) return;
  const c = r.chain;
  const tc = r.two_checks || {};
  const exp = c.expires_at === "none" ? "never (forever term)" : new Date(Number(c.expires_at) * 1000).toISOString().slice(0, 10);
  $("#card-body").innerHTML = `
    <h3>${esc(c.name)}<span class="muted">.zec</span></h3>
    <span class="chip ok">verified on chain</span>
    <div class="addr good">${esc(c.address)}</div>
    <dl class="kv">
      <dt>Name Note tx</dt><dd>${txLink(c.txid)}</dd>
      <dt>Block</dt><dd class="mono">${num(c.height)} (${esc(c.last_action)})</dd>
      <dt>Claimed at</dt><dd class="mono">${c.claimed_at ? num(c.claimed_at) : "?"}</dd>
      <dt>Expires</dt><dd>${esc(exp)}</dd>
      <dt>Name server</dt><dd>${r.resolver_status === "verified" ? '<span class="green">served the same record</span>' : `<span class="red">${esc(r.resolver_status)}</span>`}</dd>
      <dt>Rule checks</dt><dd>zns-resolver engine: ${tc.engine ? '<span class="green">admits</span>' : '<span class="red">rejects</span>'} ·
        zns-verify: ${tc.zns_verify ? '<span class="green">admits</span>' : '<span class="red">rejects</span>'}</dd>
      <dt>Lookalikes</dt><dd>${c.lookalikes.length ? c.lookalikes.map((l) => `${esc(l.name)} (${esc(l.reason)})`).join(", ") : "none"}</dd>
    </dl>
    <p class="note">Proof: the Name Note in this transaction decrypts with the registry's pinned viewing key and binds this name to this
      address; zns-verifier rebuilt it from the chain up to block ${num(state.meta.verified_to)}.</p>
    <p><a href="#lab/${esc(c.name)}/substitute">Try an attack on this name →</a></p>`;
  $("#card").showModal();
}

// ---------------------------------------------------------------- tabs and routing
function showTab(tab) {
  document.querySelectorAll(".tabs button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.tab === tab)));
  document.querySelectorAll(".tab").forEach((s) => (s.hidden = s.id !== `tab-${tab}`));
}

function route() {
  const [tab, a, b] = location.hash.replace(/^#/, "").split("/");
  if (tab === "registry" || tab === "findings") {
    showTab(tab);
    if (tab === "registry" && a) openCard(a);
    return;
  }
  showTab("lab");
  // A bare URL opens straight on an attack, so the first thing seen is a refusal.
  setLab(a || state.name, a ? b : "substitute");
}

async function load() {
  const get = (f) => fetch(`data/${f}`, { cache: "no-cache" }).then((r) => {
    if (!r.ok) throw new Error(`${f}: HTTP ${r.status}`);
    return r.json();
  });
  [state.meta, state.registry, state.attacks] = await Promise.all([get("meta.json"), get("registry.json"), get("attacks.json")]);
  state.registry = state.registry.filter((r) => r.chain);
  state.registry.forEach((r) => state.byName.set(r.name, r));
  $("#names").innerHTML = state.registry.map((r) => `<option value="${esc(r.name)}">`).join("");
  renderStatus();
  renderRegistry();
  route();
}

document.addEventListener("DOMContentLoaded", () => {
  document.querySelectorAll(".tabs button").forEach((b) =>
    b.addEventListener("click", () => {
      location.hash = b.dataset.tab === "lab" ? `lab/${state.name}` : b.dataset.tab;
    }));
  document.querySelectorAll(".atk").forEach((b) =>
    b.addEventListener("click", () => setLab(state.name, state.scenario === b.dataset.scenario ? null : b.dataset.scenario)));
  $("#lab-form").addEventListener("submit", (e) => { e.preventDefault(); setLab($("#lab-name").value, null); });
  $("#lab-name").addEventListener("change", () => setLab($("#lab-name").value, null));
  $("#reg-search").addEventListener("input", (e) => renderRegistry(e.target.value));
  $("#reg-body").addEventListener("click", (e) => {
    const tr = e.target.closest("tr[data-name]");
    if (tr && !e.target.closest("a")) openCard(tr.dataset.name);
  });
  window.addEventListener("hashchange", route);
  load().catch((err) => {
    $("#status").className = "status alert";
    $("#status").textContent = `Could not load the saved report (${err.message}).`;
  });
});
