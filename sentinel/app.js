// ZNS Sentinel. Displays results precomputed by zns-verifier (sentinel/tools/precompute.py).
// Nothing here checks the chain or talks to Nym: it renders saved JSON.
"use strict";

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const esc = (v) => String(v ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const num = (n) => (typeof n === "number" ? n.toLocaleString("en-US") : esc(n));
const short = (s, a = 10, b = 8) => (s && s.length > a + b + 1 ? `${s.slice(0, a)}…${s.slice(-b)}` : s || "");
const utc = (iso) => String(iso).replace("T", " ").replace("+00:00", " UTC");
const host = (u) => u.replace(/^https?:\/\//, "").replace(/:\d+$/, "");
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
const sleep = (ms) => new Promise((r) => setTimeout(r, reduced ? 0 : ms));
const normalize = (v) => String(v || "").trim().toLowerCase().replace(/\.(zec|zcash)$/, "");

const S = { meta: null, list: [], by: new Map(), attacks: null, name: "wallet", scenario: "substitute",
  sort: { key: "name", dir: 1 }, filter: "all", q: "" };

function ago(iso) {
  const m = Math.max(0, Math.round((Date.now() - Date.parse(iso)) / 60000));
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  return h < 48 ? `${h} h ago` : `${Math.round(h / 24)} days ago`;
}
const txLink = (txid, label) => `<a href="${esc(S.meta.explorer_tx_url + txid)}" target="_blank" rel="noopener">${esc(label || short(txid, 10, 8))}</a>`;

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.add("show");
  clearTimeout(toast.t);
  toast.t = setTimeout(() => t.classList.remove("show"), 1800);
}
async function copy(text, msg) {
  try { await navigator.clipboard.writeText(text); toast(msg); } catch { toast("Copy failed: select the text and copy it"); }
}

// ------------------------------------------------------------------ status
const dateLine = (iso) => { const d = new Date(iso); return `${d.getUTCDate()} ${d.toLocaleString("en-GB", { month: "short", timeZone: "UTC" })} ${d.getUTCFullYear()}, ${String(iso).slice(11, 16)} UTC`; };
const WORDS = ["zero", "one", "two", "three", "four", "five"];
function renderStatus() {
  const m = S.meta, c = m.counts, x = m.cross_check;
  const honest = c.alarms === 0 && m.viewing_key_matches_pinned && m.disputed.length === 0;
  const sep = `<span class="sep" aria-hidden="true">/</span>`;
  const dot = `<span class="sep" aria-hidden="true">·</span>`;
  $("#status").innerHTML = (honest
    ? `<span class="ok-word">${num(c.verified)} of ${num(c.names)}</span> verified`
    : `<span class="alert">${num(c.alarms)} of ${num(c.names)} names disagree</span>`)
    + `${dot}block ${num(m.verified_to)}`
    + (x && x.agrees ? `${dot}<span title="${esc(x.servers.map(host).join(", "))}">${x.servers.length} servers concur</span>` : "");
  $("#status").title = `${m.network}, report of ${dateLine(m.checked_at)}, checked ${ago(m.checked_at)}`;
  $("#foot-block").textContent = `Data snapshot block ${num(m.verified_to)}`;
  $("#foot-data").textContent = `From the zns-verifier report for ${m.network} of ${dateLine(m.checked_at)}; name server ${host(m.resolver)}.`;
  $("#finding-numbers").textContent = `Both checks agree on all ${num(m.transitions_checked)} ${m.network} Name Note transactions (${m.disputed.length} disputed) at block ${num(m.verified_to)}.`;
  $("#api-block").textContent = num(m.verified_to);
}

// ------------------------------------------------------------------ guilloche (generated, so it is crisp at any size)
const f2 = (v) => v.toFixed(1);
function rosette(el) {
  // Classic guilloche: bands of phase-shifted sine rings that weave into a mesh.
  const band = (R, A, n, lines, steps = 900) => {
    let d = "";
    for (let k = 0; k < lines; k++) {
      const ph = (k / lines) * Math.PI * 2 / n * 2;
      for (let i = 0; i <= steps; i++) {
        const t = (i / steps) * Math.PI * 2, r = R + A * Math.sin(n * t + ph * n / 2);
        d += `${i ? "L" : "M"}${f2(r * Math.cos(t))} ${f2(r * Math.sin(t))}`;
      }
    }
    return d;
  };
  const d = band(360, 34, 36, 10) + band(262, 26, 28, 9) + band(176, 20, 20, 8, 700) + band(104, 13, 14, 7, 500);
  el.innerHTML = `<path d="${d}" fill="none" stroke="currentColor" stroke-width=".55"/>
    <circle r="402" fill="none" stroke="currentColor" stroke-width=".8"/><circle r="408" fill="none" stroke="currentColor" stroke-width=".4"/>
    <circle r="214" fill="none" stroke="currentColor" stroke-width=".5"/><circle r="306" fill="none" stroke="currentColor" stroke-width=".5"/>`;
}
// A point and inward normal on a rounded rectangle, by arc length.
function rrect(W, H, inset, rad) {
  const w = W - 2 * inset - 2 * rad, h = H - 2 * inset - 2 * rad, arc = Math.PI * rad / 2;
  const segs = [["l", w, inset + rad, inset, 1, 0], ["a", arc, W - inset - rad, inset + rad, -Math.PI / 2], ["l", h, W - inset, inset + rad, 0, 1],
    ["a", arc, W - inset - rad, H - inset - rad, 0], ["l", w, W - inset - rad, H - inset, -1, 0], ["a", arc, inset + rad, H - inset - rad, Math.PI / 2],
    ["l", h, inset, H - inset - rad, 0, -1], ["a", arc, inset + rad, inset + rad, Math.PI]];
  const total = segs.reduce((a, g) => a + g[1], 0);
  return { total, at(s) {
    s = ((s % total) + total) % total;
    for (const g of segs) {
      if (s <= g[1]) {
        if (g[0] === "l") return [g[2] + g[4] * s, g[3] + g[5] * s, -g[5], g[4]];
        const a = g[4] + s / rad;
        return [g[2] + rad * Math.cos(a), g[3] + rad * Math.sin(a), -Math.cos(a), -Math.sin(a)];
      }
      s -= g[1];
    }
    return [0, 0, 0, 0];
  } };
}
function certFrame(svg) {
  const W = svg.clientWidth, H = svg.clientHeight;
  if (!W || !H) return;
  const mid = rrect(W, H, 21, 9), N = Math.round(mid.total / 2.2), lam = mid.total / Math.round(mid.total / 15);
  let d = "";
  for (const ph of [0, 2.094, 4.189]) for (const sgn of [1, -1]) {
    for (let i = 0; i <= N; i++) {
      const s = (i / N) * mid.total, [x, y, nx, ny] = mid.at(s), o = sgn * 5.2 * Math.sin((2 * Math.PI * s) / lam + ph);
      d += `${i ? "L" : "M"}${f2(x + nx * o)} ${f2(y + ny * o)}`;
    }
  }
  const box = (ins, r) => `<rect x="${ins}" y="${ins}" width="${W - 2 * ins}" height="${H - 2 * ins}" rx="${r}" fill="none" stroke="currentColor"/>`;
  svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
  svg.innerHTML = `<g stroke-width=".9">${box(9, 2)}</g><g stroke-width=".5">${box(13, 4)}${box(30, 3)}</g>
    <path d="${d}" fill="none" stroke="currentColor" stroke-width=".42" opacity=".85"/>`;
}
const frames = new ResizeObserver((es) => es.forEach((e) => certFrame(e.target)));

// ------------------------------------------------------------------ wax seal
let sealN = 0;
function seal(kind, { animate = true } = {}) {
  const id = `seal${++sealN}`, bad = kind === "blocked";
  let blob = "";
  for (let i = 0; i < 120; i++) {
    const a = (i / 120) * Math.PI * 2, r = 52 + 2.4 * Math.sin(a * 7 + .6) + 1.5 * Math.sin(a * 13 + 2) + .9 * Math.sin(a * 29 + 1);
    blob += `${i ? "L" : "M"}${f2(r * Math.cos(a))} ${f2(r * Math.sin(a))}`;
  }
  blob += "Z";
  const [c1, c2, c3] = bad ? ["#A8414C", "#7C1E2A", "#4A0E17"] : ["#2A8A68", "#0E5A43", "#05301F"];
  const ring = bad ? "PAYMENT REFUSED ✦ DO NOT PAY ✦" : "VERIFIED ON-CHAIN ✦ ZCASH NAMES ✦";
  const centre = bad
    ? `<text y="4.5" text-anchor="middle" font-family="EB Garamond, Georgia, serif" font-weight="600" font-size="12.5" letter-spacing="1.6" fill="#F2E3BC">BLOCKED</text>`
    : `<path d="M-11 0.5l7.5 7.5 15-16" fill="none" stroke="#F2E3BC" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round" opacity=".92"/>`;
  const body = `<path d="${blob}" fill="url(#${id}-g)"/>
    <circle r="43" fill="none" stroke="${c3}" stroke-width="2.4" opacity=".55"/>
    <circle r="42" fill="none" stroke="#E7CE8E" stroke-width=".8" opacity=".75"/>
    <circle r="24" fill="none" stroke="#E7CE8E" stroke-width=".7" opacity=".7"/>
    <path id="${id}-c" d="M0 -33.5a33.5 33.5 0 1 1 -.01 0" fill="none"/>
    <text font-family="EB Garamond, Georgia, serif" font-weight="600" font-size="7.6" fill="#F2E3BC" opacity=".9"><textPath href="#${id}-c" textLength="204" lengthAdjust="spacing">${ring}</textPath></text>
    ${centre}
    <ellipse cx="-16" cy="-22" rx="16" ry="8" fill="#fff" opacity=".13" transform="rotate(-30 -16 -22)"/>`;
  const crack = "M3 -58L-4 -34L6 -17L-3 0L7 15L-2 33L4 58";
  const content = bad
    ? `<defs><g id="${id}-b">${body}</g>
         <clipPath id="${id}-L"><path d="M-70 -70H3V-58L-4 -34L6 -17L-3 0L7 15L-2 33L4 58V70H-70Z"/></clipPath>
         <clipPath id="${id}-R"><path d="M70 -70H3V-58L-4 -34L6 -17L-3 0L7 15L-2 33L4 58V70H70Z"/></clipPath></defs>
       <g class="half-a" clip-path="url(#${id}-L)"><use href="#${id}-b"/></g>
       <g class="half-b" clip-path="url(#${id}-R)"><use href="#${id}-b"/></g>
       <path class="crack" d="${crack}" fill="none" stroke="#2A0509" stroke-width="2.2" stroke-linejoin="round"/>
       <path class="crack" d="${crack}" fill="none" stroke="#E8A2A8" stroke-width=".6" stroke-linejoin="round" transform="translate(1.2 0)" opacity=".7"/>`
    : `${body}<g clip-path="url(#${id}-clip)"><g transform="skewX(-20)"><rect class="sheen" x="-14" y="-70" width="16" height="140" fill="#fff"/></g></g>`;
  return `<div class="seal ${bad ? "broken" : ""} ${animate ? "drop" : "static"}" aria-hidden="true">
    <svg viewBox="-70 -70 140 140"><defs>
      <radialGradient id="${id}-g" cx="38%" cy="32%" r="75%"><stop offset="0" stop-color="${c1}"/><stop offset=".55" stop-color="${c2}"/><stop offset="1" stop-color="${c3}"/></radialGradient>
      <clipPath id="${id}-clip"><path d="${blob}"/></clipPath></defs>${content}</svg></div>`;
}

// ------------------------------------------------------------------ certificate
function lev(a, b) {
  if (Math.abs(a.length - b.length) > 2) return 9;
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++)
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
  return d[a.length][b.length];
}
function receipt(name, opts = {}) {
  const m = S.meta, r = S.by.get(name), x = m.cross_check;
  const top = `<svg class="cert-frame" aria-hidden="true"></svg>
    <div class="cert-kicker">Zcash Names, ${esc(m.network)} registry</div>
    <h2 class="cert-title">Certificate of Verification</h2><div class="cert-rule" aria-hidden="true"></div>`;
  const foot = `<div class="cert-foot">Report of ${esc(dateLine(m.checked_at))}. A saved snapshot, not a live lookup.</div>`;
  if (!r) {
    const near = S.list.filter((e) => lev(e.name, name) <= 2).slice(0, 4);
    return `<article class="cert none" aria-label="No certificate for ${esc(name)}.zec">${top}
      <div class="cert-certifies">At block ${num(m.verified_to)}, the chain holds no Name Note for</div>
      <div class="cert-name">${esc(name || "?")}.zec</div>
      <p class="cert-none-note">A wallet using zns-verifier refuses to pay it.${near.length ? ` Did you mean ${near.map((e) => `<a href="#/name/${esc(e.name)}">${esc(e.name)}</a>`).join(", ")}?` : ""}</p>
      ${foot}</article>`;
  }
  const c = r.chain, t = r.two_checks || {};
  const agrees = r.resolver_status === "verified";
  const safe = c.safe_to_pay && t.engine && t.zns_verify && agrees;
  const sig = (ok, who) => `<div class="sig"><div class="sig-mark ${ok ? "" : "no"}">${ok ? "Admitted" : "Rejected"}</div><div class="sig-line"></div><div class="sig-cap">${who}</div></div>`;
  const hosts = x ? x.servers.map(host) : [];
  return `<article class="cert ${safe ? "" : "blocked"}" aria-label="Certificate of verification for ${esc(name)}.zec">${top}
    <div class="cert-certifies">At block ${num(c.verified_at_height)} the Zcash chain binds</div>
    <div class="cert-name">${esc(name)}.zec</div>
    <div class="cert-certifies">to the address</div>
    <button type="button" class="cert-addr" data-addr="${esc(c.address)}" title="Copy the full address"><span>${esc(short(c.address, 14, 10))}</span><span class="copy-hint">copy</span></button>
    <dl class="cert-facts">
      <div><dt>Serial No.</dt><dd>${txLink(c.txid, short(c.txid, 6, 6))}</dd></div>
      <div><dt>Issued at block</dt><dd>${num(c.height)}</dd></div>
      <div><dt>Entry</dt><dd>${c.last_action === "update" ? "Update" : "Claim"}</dd></div>
    </dl>
    <div class="cert-sigs">${sig(t.engine, "zns-resolver engine")}${sig(t.zns_verify, "zns-verify")}</div>
    <p class="cert-counter">${x && x.agrees ? `Confirmed by ${WORDS[hosts.length] || hosts.length} lightwalletd servers, ${esc(hosts.join(" and "))}. ` : ""}${agrees ? "The name server's answer agrees." : `The name server's answer: ${esc(r.resolver_status)}.`}</p>
    ${foot}${seal(safe ? "verified" : "blocked", opts)}</article>`;
}
function mountCert(root) { const f = $(".cert-frame", root); if (f) { certFrame(f); frames.observe(f); } }
function showReceipt(name) {
  S.name = name;
  $("#receipt-slot").innerHTML = receipt(name);
  mountCert($("#receipt-slot"));
  $("#receipt-actions").hidden = false; // shown with the certificate, so nothing moves under it
  const r = S.by.get(name);
  $$("#receipt-actions .btn").forEach((b) => (b.hidden = !r && b.dataset.act !== "share"));
  $('#receipt-actions [data-act="download"]').href = `api/v1/names/${encodeURIComponent(name)}.json`;
  $('#receipt-actions [data-act="download"]').setAttribute("download", `${name}.zec-proof.json`);
}

// ------------------------------------------------------------------ search (hero combobox + palette)
function matches(q, n = 6) {
  q = normalize(q);
  if (!q) return S.list.slice(0, 0);
  const starts = [], inner = [];
  for (const e of S.list) {
    if (e.name.startsWith(q)) starts.push(e);
    else if (e.name.includes(q)) inner.push(e);
    if (starts.length >= n) break;
  }
  return starts.concat(inner).slice(0, n);
}
function combobox(input, list, onPick, { always = false, extras = () => [] } = {}) {
  let items = [], idx = -1;
  const draw = () => {
    const q = input.value;
    items = extras(q).concat(matches(q, always ? 8 : 6).map((e) => ({ kind: "name", e })));
    if (always && !normalize(q)) items = extras(q).concat(S.list.slice(0, 6).map((e) => ({ kind: "name", e })));
    idx = items.length ? 0 : -1;
    list.innerHTML = items.map((it, i) => `<li role="option" id="${list.id}-${i}" aria-selected="${i === idx}" data-i="${i}">${
      it.kind === "name"
        ? `<span class="s-name">${esc(it.e.name)}.zec</span><span class="s-meta">block ${num(it.e.chain.height)}</span>`
        : `<span class="s-kind">Go to</span><span>${esc(it.label)}</span>`}</li>`).join("");
    if (!always) { list.hidden = !items.length; input.setAttribute("aria-expanded", String(!list.hidden)); }
    input.setAttribute("aria-activedescendant", idx >= 0 ? `${list.id}-${idx}` : "");
  };
  const move = (d) => {
    if (!items.length) return;
    idx = (idx + d + items.length) % items.length;
    $$("li", list).forEach((li, i) => li.setAttribute("aria-selected", String(i === idx)));
    input.setAttribute("aria-activedescendant", `${list.id}-${idx}`);
    $(`#${list.id}-${idx}`)?.scrollIntoView({ block: "nearest" });
  };
  input.addEventListener("input", draw);
  input.addEventListener("focus", () => always && draw());
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
    else if (e.key === "Enter") { e.preventDefault(); onPick(idx >= 0 && list.children.length ? items[idx] : { kind: "raw", q: input.value }); }
    else if (e.key === "Escape" && !always) { list.hidden = true; input.setAttribute("aria-expanded", "false"); }
  });
  list.addEventListener("mousedown", (e) => {
    const li = e.target.closest("li");
    if (li) { e.preventDefault(); onPick(items[+li.dataset.i]); }
  });
  input.addEventListener("blur", () => { if (!always) setTimeout(() => { list.hidden = true; input.setAttribute("aria-expanded", "false"); }, 120); });
  return draw;
}
const SECTIONS = [["Attack lab", "#/lab"], ["Registry", "#/registry"], ["Developers", "#/developers"], ["API", "#/api"], ["Findings", "#/findings"]];
let lastFocus = null;
function openPalette() {
  lastFocus = document.activeElement;
  $("#palette").hidden = false;
  const i = $("#palette-input");
  i.value = "";
  i.focus();
  i.dispatchEvent(new Event("focus"));
}
function closePalette() { $("#palette").hidden = true; lastFocus?.focus?.(); }

// ------------------------------------------------------------------ attack lab
const STEPS = { substitute: "rebinds the name to an attacker's address (synthetic, not a real wallet)",
  replay: "serves the name's previous on-chain address, from before its owner changed it",
  fake: "invents a lookalike name the chain never registered" };
async function attacks() {
  if (!S.attacks) S.attacks = await fetch("data/attacks.json", { cache: "no-cache" }).then((r) => r.json());
  return S.attacks;
}
function setScenario(s) {
  S.scenario = s;
  $$(".seg [data-scenario]").forEach((b) => b.setAttribute("aria-checked", String(b.dataset.scenario === s)));
}
function labHelp() {
  const can = S.meta.replay_names.includes(S.name);
  const rb = $('.seg [data-scenario="replay"]');
  rb.disabled = !can;
  if (!can && S.scenario === "replay") setScenario("substitute");
  $("#lab-help").innerHTML = S.by.has(S.name)
    ? `Replay needs a name whose address changed on chain. On ${esc(S.meta.network)} only ${S.meta.replay_names.map((n) => `<a href="#/lab/${esc(n)}/replay">${esc(n)}</a>`).join(" and ")} did.`
    : `${esc(S.name)}.zec is not in the registry. Try <a href="#/lab/wallet/substitute">wallet</a>.`;
}
function reason(v) {
  const f = v.fields || [];
  if (v.code === "resolver_disagrees" && f.includes("missing")) return "The chain has no such name: the server invented it. Nothing is sent.";
  if (v.code === "resolver_disagrees" && f.includes("txid")) return "The server's record is an older Name Note than the chain's latest. Nothing is sent.";
  if (v.code === "resolver_disagrees") return "The server's address is not what the chain binds to this name. Nothing is sent.";
  return esc(v.message || v.code);
}

// One short line; characters that differ from the other address are marked. A click shows it in full.
function addrLine(addr, other, cls) {
  const mark = (str, off) => [...str].map((ch, k) => (other && other[off + k] !== ch ? `<mark class="d-${cls}">${esc(ch)}</mark>` : esc(ch))).join("");
  const sh = addr.length > 28 ? `${mark(addr.slice(0, 16), 0)}…${mark(addr.slice(-10), addr.length - 10)}` : mark(addr, 0);
  return `<button type="button" class="addr ${cls}" aria-expanded="false" title="Show the full address"><span class="a-short">${sh}</span><span class="a-full">${mark(addr, 0)}</span></button>`;
}
function renderPanels(res) {
  const lie = res.server_response, v = res.verifier, chain = v.chain;
  $("#panel-server .panel-body").innerHTML = `
    <span class="pill lie">Simulated lie</span>
    <p class="muted-p">The server ${esc(STEPS[S.scenario])}.</p>
    <div>pay <span class="mono">${esc(lie.name)}.zec</span> to</div>
    ${addrLine(lie.address, chain && chain.address, "lie")}
    <dl class="kv"><dt>Name Note tx</dt><dd>${S.scenario === "fake" ? "none (invented)" : txLink(lie.txid)}</dd>
      <dt>Block</dt><dd>${S.scenario === "fake" ? "none" : num(lie.height)}</dd></dl>
    <span class="pill bad">A wallet that trusts the server pays this</span>`;
  $("#panel-chain .panel-body").innerHTML = chain
    ? `<div>${esc(chain.name)}.zec is bound to</div>
       ${addrLine(chain.address, lie.address, "good")}
       <dl class="kv"><dt>Name Note tx</dt><dd>${txLink(chain.txid)}</dd><dt>Block</dt><dd>${num(chain.height)} (${esc(chain.last_action)})</dd>
         <dt>Verified to</dt><dd>${num(S.meta.verified_to)}</dd></dl>
       <div class="verdict-box pop">${seal("blocked")}<div class="vb-title">Blocked</div><p>${reason(v)}</p>
         <div class="raw">zns-verifier resolve ${esc(v.name)} --json → exit ${res.exit_code}, "code": "${esc(v.code)}", "fields": ${esc(JSON.stringify(v.fields || []))}</div></div>`
    : `<div>${esc(v.name)}.zec</div><div class="addr">No Name Note for this name on chain.</div>
       <div class="verdict-box pop">${seal("blocked")}<div class="vb-title">Blocked</div><p>${reason(v)}</p>
         <div class="raw">zns-verifier resolve ${esc(v.name)} --json → exit ${res.exit_code}, "code": "${esc(v.code)}", "fields": ${esc(JSON.stringify(v.fields || []))}</div></div>`;
}
function renderIdle() {
  const r = S.by.get(S.name);
  $("#panel-server .panel-body").innerHTML = r
    ? `<p class="muted-p">The public name server served the same record as the chain at block ${num(S.meta.verified_to)}.</p>${addrLine(r.chain.address, null, "")}<span class="pill ok">Agrees with the chain</span>`
    : `<p class="muted-p">Pick a registered name.</p>`;
  $("#panel-chain .panel-body").innerHTML = r
    ? `${addrLine(r.chain.address, null, "good")}<dl class="kv"><dt>Name Note tx</dt><dd>${txLink(r.chain.txid)}</dd><dt>Block</dt><dd>${num(r.chain.height)}</dd></dl>`
    : "";
}
function pathPoint(path, t, back) {
  const L = path.getTotalLength();
  return path.getPointAtLength(back ? L * (1 - t) : L * t);
}
async function travel(path, cls, back, ms = 700) {
  const p = $("#pkt");
  p.setAttribute("class", cls);
  p.setAttribute("opacity", "1");
  if (reduced) return;
  const t0 = performance.now();
  await new Promise((done) => {
    const f = (now) => {
      const t = Math.min(1, (now - t0) / ms);
      const e = t < .5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
      const pt = pathPoint(path, e, back);
      p.setAttribute("cx", pt.x); p.setAttribute("cy", pt.y);
      t < 1 ? requestAnimationFrame(f) : done();
    };
    requestAnimationFrame(f);
  });
}
let running = 0;
async function runAttack() {
  const my = ++running;
  const name = S.name, sc = S.scenario;
  const data = (await attacks())[name]?.[sc];
  if (my !== running) return;
  const cap = $("#diagram-cap"), ls = $("#ln-server"), lc = $("#ln-chain");
  const reset = () => {
    ["#n-wallet", "#n-server", "#n-chain"].forEach((n) => $(n).setAttribute("class", `node${n === "#n-chain" ? " chain" : ""}`));
    [ls, lc].forEach((l) => l.setAttribute("class", "ln"));
    $("#verdict").setAttribute("opacity", "0");
  };
  reset();
  if (!data) { cap.textContent = `No saved run for ${name}.zec with this attack.`; renderIdle(); return; }
  $("#panel-server .panel-body").innerHTML = ""; $("#panel-chain .panel-body").innerHTML = "";
  cap.textContent = `Wallet asks the name server for ${name}.zec`;
  ls.setAttribute("class", "ln hot");
  await travel(ls, "", false);
  if (my !== running) return;
  $("#n-server").setAttribute("class", "node lie");
  cap.innerHTML = `The server answers with a lie: it ${esc(STEPS[sc])}`;
  await sleep(250);
  ls.setAttribute("class", "ln bad");
  await travel(ls, "lie", true);
  if (my !== running) return;
  cap.textContent = "Before paying, zns-verifier checks the answer against the chain";
  lc.setAttribute("class", "ln hot");
  await travel(lc, "", false, 650);
  if (my !== running) return;
  $("#n-chain").setAttribute("class", "node chain good");
  lc.setAttribute("class", "ln ok");
  await travel(lc, "ok", true, 650);
  if (my !== running) return;
  $("#pkt").setAttribute("opacity", "0");
  $("#n-wallet").setAttribute("class", "node flash");
  const v = $("#verdict");
  v.setAttribute("class", "");
  v.setAttribute("opacity", "1");
  cap.innerHTML = `<strong class="bad">Blocked.</strong> ${reason(data.verifier)}`;
  renderPanels(data);
}
function setLab(name, sc, run) {
  S.name = normalize(name) || "wallet";
  $("#lab-name").value = S.name;
  if (sc) setScenario(sc);
  labHelp();
  if (run && S.by.has(S.name)) runAttack(); else { renderIdle(); $("#diagram-cap").textContent = "Pick an attack and press Run attack."; }
}

// Diagram layout: side by side on wide screens, stacked on phones.
const LAYOUT = {
  wide: { vb: "0 0 760 224", wallet: [100, 112], server: [580, 50], chain: [580, 174], verdict: [100, 196],
    ls: "M164 112 C 310 112, 340 50, 490 50", lc: "M164 112 C 310 112, 340 174, 490 174" },
  narrow: { vb: "0 0 380 400", wallet: [190, 60], server: [100, 330], chain: [280, 330], verdict: [190, 190],
    ls: "M190 94 C 190 200, 100 200, 100 300", lc: "M190 94 C 190 200, 280 200, 280 300" },
};
function layoutDiagram() {
  const L = matchMedia("(max-width: 760px)").matches ? LAYOUT.narrow : LAYOUT.wide;
  $("#diagram").setAttribute("viewBox", L.vb);
  $("#ln-server").setAttribute("d", L.ls);
  $("#ln-chain").setAttribute("d", L.lc);
  const narrow = L === LAYOUT.narrow;
  [["#n-wallet", L.wallet], ["#n-server", L.server], ["#n-chain", L.chain], ["#verdict", L.verdict]].forEach(([id, [x, y]]) => $(id).setAttribute("transform", `translate(${x} ${y})`));
  $$("#n-server rect.outer, #n-chain rect.outer").forEach((r) => { r.setAttribute("x", narrow ? -82 : -90); r.setAttribute("width", narrow ? 164 : 180); });
  $$("#n-server rect.inner, #n-chain rect.inner").forEach((r) => { r.setAttribute("x", narrow ? -78 : -86); r.setAttribute("width", narrow ? 156 : 172); });
  const start = $("#ln-server").getPointAtLength(0);
  $("#pkt").setAttribute("cx", start.x); $("#pkt").setAttribute("cy", start.y);
}

// ------------------------------------------------------------------ code
const CODE = {
  rust: { lang: "rust", note: "examples/pay_by_name.rs, run with: cargo run --example pay_by_name -- amsterdam.zec",
    src: `let local = LocalRegistry::open(TESTNET, "zns-testnet.sqlite")?; // pinned registry UFVK
local.sync_to_tip(Duration::from_secs(900)).await?;              // Name Notes from the chain
let server = RemoteResolver::new(TESTNET.default_resolvers[0], Duration::from_secs(20))
    .snapshot().await.ok();                 // whole list, second opinion; unreachable is fine
match resolve(&local, &name, server.as_ref()) {
    Ok(a) if a.safe_to_pay() => println!("pay {}", a.record.address),
    Ok(a) => println!("ask the user first: {} imitates an older name", a.record.name),
    Err(refusal) => println!("do not pay: {refusal}"),
}` },
  ts: { lang: "ts", note: "Any language that can run a process: exit 0 is an answer, 1 a refusal (both print JSON), 2 means nothing could be checked.",
    src: `import { execFile } from "node:child_process";
import { promisify } from "node:util";
const run = promisify(execFile);

export async function checkName(name: string) {
  try {
    const { stdout } = await run("zns-verifier", ["--network", "mainnet", "resolve", name, "--json"]);
    return JSON.parse(stdout);                       // { ok: true, safe_to_pay, address, txid, height, ... }
  } catch (e: any) {
    if (e.code === 1) return JSON.parse(e.stdout);   // { ok: false, code: "resolver_disagrees" | "not_registered" | ..., message }
    throw e;                                         // could not check: do not pay
  }
}
// Pay only when ok && safe_to_pay.` },
  cli: { lang: "sh", note: "Testnet demo from a fresh clone: make demo-fast. The mainnet commands are read-only.",
    src: `# rebuild the registry from the chain, then answer one name (exit 1 = refusal)
zns-verifier --network mainnet resolve wallet.zec --json

# audit the public name server; confirm with two more lightwalletd servers
zns-verifier --network mainnet \\
  --cross-check https://zec.rocks:443 \\
  --cross-check https://us.zec.stardust.rest:443 verify

# names bound to an address (reverse lookup), from the chain
zns-verifier --network mainnet whois <unified-address> --json` },
};
function highlight(src, lang) {
  const KW = { rust: /\b(let|match|if|fn|async|await|Ok|Err|mut|use|pub)\b/, ts: /\b(import|from|const|export|async|function|try|catch|await|return|if|throw|any|string)\b/, sh: /^(zns-verifier|curl|jq|git|make|cd)\b/ }[lang];
  return src.split("\n").map((line) => {
    let out = "", rest = line;
    const cm = lang === "sh" ? rest.match(/^(\s*)(#.*)$/) : rest.match(/^(.*?)(\/\/.*)$/);
    let comment = "";
    if (cm && !(lang !== "sh" && /"[^"]*\/\/[^"]*"/.test(cm[1] + cm[2]) && cm[1].split('"').length % 2 === 0)) { rest = cm[1]; comment = cm[2]; }
    const re = /("(?:[^"\\]|\\.)*")|(\b\d[\d_]*\b)|(\b[A-Za-z_][\w]*\b)(?=\s*[(!])|(--[\w-]+)|(\b[A-Za-z_][\w-]*\b)|([^"\w-]+|.)/g;
    let m;
    while ((m = re.exec(rest))) {
      const [t, s, n, f, flag, w] = m;
      if (s) out += `<span class="tok-s">${esc(s)}</span>`;
      else if (n) out += `<span class="tok-n">${esc(n)}</span>`;
      else if (flag) out += `<span class="tok-p">${esc(flag)}</span>`;
      else if (f && KW && KW.test(f)) out += `<span class="tok-k">${esc(f)}</span>`;
      else if (f) out += `<span class="tok-f">${esc(f)}</span>`;
      else if (w && KW && KW.test(w)) out += `<span class="tok-k">${esc(w)}</span>`;
      else out += esc(t);
    }
    return out + (comment ? `<span class="tok-c">${esc(comment)}</span>` : "");
  }).join("\n");
}
function codeBlock(el, { src, lang, note }) {
  el.innerHTML = `<button type="button" class="copy">Copy</button><pre><code>${highlight(src, lang)}</code></pre>${note ? `<p class="note">${esc(note)}</p>` : ""}`;
  $(".copy", el).addEventListener("click", () => copy(src, "Code copied"));
}
function initCode() {
  codeBlock($("#p-rust"), CODE.rust);
  codeBlock($("#p-ts"), CODE.ts);
  codeBlock($("#p-cli"), CODE.cli);
  const tabs = $$('.tabs [role="tab"]');
  const pick = (t) => {
    tabs.forEach((x) => { const on = x === t; x.setAttribute("aria-selected", String(on)); x.tabIndex = on ? 0 : -1; $("#" + x.getAttribute("aria-controls")).hidden = !on; });
  };
  tabs.forEach((t, i) => {
    t.addEventListener("click", () => pick(t));
    t.addEventListener("keydown", (e) => {
      const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
      if (d) { const n = tabs[(i + d + tabs.length) % tabs.length]; pick(n); n.focus(); }
    });
  });
  const base = new URL("./", location.href.split("#")[0]).href.replace(/\/$/, "");
  const site = /github\.io/.test(base) ? base : "https://jasekeee.github.io/zns-verified-names/sentinel";
  codeBlock($("#api-code"), { lang: "sh", note: `Every file carries "snapshot": the block (${num(S.meta.verified_to)}), the time and the cross-check it came from.`,
    src: `# one proof
curl -s ${site}/api/v1/names/wallet.json

# the snapshot block and how many names it holds
curl -s ${site}/api/v1/index.json | jq '.snapshot.block, .count'` });
}

// ------------------------------------------------------------------ registry
function rows() {
  const q = normalize(S.q);
  let v = S.list.filter((e) => (S.filter === "all" || e.chain.last_action === S.filter) && (!q || e.name.includes(q) || e.chain.address.toLowerCase().includes(q)));
  const k = S.sort.key, d = S.sort.dir;
  v.sort((a, b) => {
    const x = k === "height" ? a.chain.height - b.chain.height : k === "action" ? a.chain.last_action.localeCompare(b.chain.last_action) : 0;
    return (x || a.name.localeCompare(b.name)) * d;
  });
  return v;
}
function renderRegistry() {
  const v = rows();
  $("#reg-body").innerHTML = v.map((e) => {
    const t = e.two_checks || {};
    return `<tr tabindex="0" data-name="${esc(e.name)}">
      <td class="name">${esc(e.name)}</td>
      <td class="addr hide-s">${esc(short(e.chain.address, 12, 8))}</td>
      <td class="num">${num(e.chain.height)}</td>
      <td class="hide-s"><span class="tag ${esc(e.chain.last_action)}">${esc(e.chain.last_action)}</span></td>
      <td class="tx hide-m">${esc(short(e.chain.txid, 8, 6))}</td>
      <td>${t.engine && t.zns_verify ? '<span class="agree">✓ 2 agree</span>' : '<span class="tag">disputed</span>'}</td></tr>`;
  }).join("");
  $("#reg-count").textContent = `${v.length} of ${S.list.length} names, block ${num(S.meta.verified_to)}`;
  const c = (f) => S.list.filter((e) => f === "all" || e.chain.last_action === f).length;
  $$("#reg-filter button").forEach((b) => (b.textContent = `${{ all: "All", claim: "Claims", update: "Updates" }[b.dataset.f]} ${c(b.dataset.f)}`));
  $$(".reg thead th").forEach((th) => {
    const b = $("button", th);
    if (b) th.setAttribute("aria-sort", b.dataset.sort === S.sort.key ? (S.sort.dir > 0 ? "ascending" : "descending") : "none");
  });
}
function openDrawer(name) {
  lastFocus = document.activeElement;
  $("#drawer-body").innerHTML = receipt(name) + (S.by.has(name)
    ? `<div class="receipt-actions"><a class="btn" href="api/v1/names/${encodeURIComponent(name)}.json" download="${esc(name)}.zec-proof.json">Download proof (JSON)</a>
       <a class="btn" href="#/name/${esc(name)}">Open certificate</a><a class="btn" href="#/lab/${esc(name)}/substitute">Try an attack</a></div>` : "");
  $("#drawer-title").textContent = `${name}.zec`;
  $("#drawer").hidden = false;
  mountCert($("#drawer-body"));
  $("#drawer [data-close].icon-btn").focus();
}
function closeDrawer() {
  $("#drawer").hidden = true;
  if (location.hash.startsWith("#/registry/")) history.replaceState(null, "", "#/registry");
  lastFocus?.focus?.();
}

// ------------------------------------------------------------------ router
function view(v) {
  $("#view-home").hidden = v !== "home";
  $("#view-registry").hidden = v !== "registry";
}
function nav(cur) { $$(".nav-links a").forEach((a) => (a.dataset.nav === cur ? a.setAttribute("aria-current", "page") : a.removeAttribute("aria-current"))); }
function scrollToId(id) { const el = document.getElementById(id); if (el) el.scrollIntoView({ behavior: reduced ? "auto" : "smooth", block: "start" }); }
function route() {
  let h = location.hash.replace(/^#\/?/, "");
  // Old links (#lab/name/scenario, #registry/name, #findings) parse the same way.
  const [p, a, b] = h.split("/").map(decodeURIComponent);
  $("#drawer").hidden = true;
  if (p === "registry") {
    view("registry"); nav("registry"); renderRegistry();
    if (a) openDrawer(normalize(a)); else window.scrollTo(0, 0);
    document.title = "Registry · ZNS Sentinel";
    return;
  }
  view("home");
  document.title = "ZNS Sentinel: check a Zcash name against the chain";
  if (p === "name" && a) { showReceipt(normalize(a)); nav(""); document.title = `${normalize(a)}.zec · ZNS Sentinel`; window.scrollTo(0, 0); return; }
  if (p === "lab") { nav("lab"); setLab(a || S.name, b || S.scenario, Boolean(a)); scrollToId("sec-lab"); return; }
  if (["developers", "api", "findings"].includes(p)) { nav(p); scrollToId(`sec-${p}`); return; }
  nav("");
}

// ------------------------------------------------------------------ boot
async function load() {
  const get = (f) => fetch(`data/${f}`, { credentials: "same-origin" }).then((r) => { if (!r.ok) throw new Error(`${f}: HTTP ${r.status}`); return r.json(); });
  const [meta, reg] = await Promise.all([get("meta.json"), get("registry.json")]);
  S.meta = meta;
  S.list = reg.filter((r) => r.chain).sort((a, b) => a.name.localeCompare(b.name));
  S.list.forEach((r) => S.by.set(r.name, r));
  $("#all-names").innerHTML = S.list.map((r) => `<option value="${esc(r.name)}">`).join("");
  $("#palette-input").placeholder = `Search ${S.list.length} names, or jump to a section`;
  layoutDiagram();
  matchMedia("(max-width: 760px)").addEventListener("change", layoutDiagram);
  renderStatus();
  requestAnimationFrame(() => rosette($("#hero-rosette")));
  initCode();
  showReceipt("wallet");
  renderIdle();
  labHelp();
  route();
  // Load the attack results once the lab is near, so the first paint stays light.
  new IntersectionObserver((es, o) => { if (es.some((e) => e.isIntersecting)) { attacks(); o.disconnect(); } }, { rootMargin: "400px" }).observe($("#sec-lab"));
  // The attack plays by itself the first time the lab comes into view.
  new IntersectionObserver((es, o) => { if (es.some((e) => e.isIntersecting)) { o.disconnect(); if (!running) runAttack(); } }, { threshold: 0.35 }).observe($("#diagram"));
  // The menu follows the section being read.
  const spy = new IntersectionObserver((es) => {
    if ($("#view-home").hidden) return;
    es.forEach((e) => { if (e.isIntersecting) nav(e.target.id === "view-hero" ? "" : e.target.id.replace("sec-", "")); });
  }, { rootMargin: "-45% 0px -50% 0px" });
  ["sec-lab", "sec-developers", "sec-api", "sec-findings"].forEach((id) => spy.observe(document.getElementById(id)));
  $(".hero").id = "view-hero"; spy.observe($(".hero"));
}

document.addEventListener("DOMContentLoaded", () => {
  // theme
  $("#theme").addEventListener("click", () => {
    const t = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = t;
    try { localStorage.setItem("theme", t); } catch {}
    $("#theme").setAttribute("aria-label", `Switch to ${t === "dark" ? "light" : "dark"} theme`);
  });
  // hero search
  combobox($("#check-input"), $("#check-list"), (it) => {
    const n = it.kind === "name" ? it.e.name : normalize(it.q);
    if (n) { location.hash = `#/name/${encodeURIComponent(n)}`; $("#check-input").value = n; $("#check-list").hidden = true; }
  });
  $("#check-form").addEventListener("submit", (e) => e.preventDefault());
  $(".check-go").addEventListener("click", () => { const n = normalize($("#check-input").value); if (n) location.hash = `#/name/${encodeURIComponent(n)}`; });
  // palette
  combobox($("#palette-input"), $("#palette-list"), (it) => {
    closePalette();
    if (it.kind === "name") location.hash = `#/name/${it.e.name}`;
    else if (it.kind === "go") location.hash = it.href;
    else if (normalize(it.q)) location.hash = `#/name/${encodeURIComponent(normalize(it.q))}`;
  }, { always: true, extras: (q) => SECTIONS.filter(([l]) => !normalize(q) || l.toLowerCase().includes(normalize(q))).map(([label, href]) => ({ kind: "go", label, href })) });
  $("#open-palette").addEventListener("click", openPalette);
  document.addEventListener("keydown", (e) => {
    const typing = /INPUT|TEXTAREA/.test(document.activeElement?.tagName);
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") { e.preventDefault(); $("#palette").hidden ? openPalette() : closePalette(); }
    else if (e.key === "/" && !typing) { e.preventDefault(); openPalette(); }
    else if (e.key === "Escape") { if (!$("#palette").hidden) closePalette(); else if (!$("#drawer").hidden) closeDrawer(); }
  });
  $$("#palette [data-close]").forEach((x) => x.addEventListener("click", closePalette));
  $$("#drawer [data-close]").forEach((x) => x.addEventListener("click", closeDrawer));
  // the address on a certificate: one short line; a click copies the full address
  document.addEventListener("click", (e) => {
    const a = e.target.closest("button.addr");
    if (a) { a.classList.toggle("open"); a.setAttribute("aria-expanded", String(a.classList.contains("open"))); return; }
    const b = e.target.closest(".cert-addr");
    if (b) copy(b.dataset.addr, "Full address copied");
  });
  // receipt actions
  $("#receipt-actions").addEventListener("click", async (e) => {
    const b = e.target.closest("[data-act]");
    if (!b) return;
    const r = S.by.get(S.name);
    if (b.dataset.act === "copy" && r) copy(r.chain.address, `Address of ${S.name}.zec copied`);
    if (b.dataset.act === "share") {
      const url = `${location.href.split("#")[0]}#/name/${encodeURIComponent(S.name)}`;
      if (navigator.share && matchMedia("(pointer: coarse)").matches) { try { await navigator.share({ title: `${S.name}.zec`, url }); } catch {} }
      else copy(url, "Link copied");
    }
  });
  // lab
  $$(".seg [data-scenario]").forEach((b) => b.addEventListener("click", () => { setScenario(b.dataset.scenario); history.replaceState(null, "", `#/lab/${S.name}/${S.scenario}`); runAttack(); }));
  $("#lab-run").addEventListener("click", () => { history.replaceState(null, "", `#/lab/${S.name}/${S.scenario}`); runAttack(); });
  $("#lab-name").addEventListener("change", (e) => setLab(e.target.value, null, false));
  // registry
  $("#reg-search").addEventListener("input", (e) => { S.q = e.target.value; renderRegistry(); });
  $$("#reg-filter button").forEach((b) => b.addEventListener("click", () => {
    S.filter = b.dataset.f;
    $$("#reg-filter button").forEach((x) => x.setAttribute("aria-checked", String(x === b)));
    renderRegistry();
  }));
  $$(".reg thead button").forEach((b) => b.addEventListener("click", () => {
    S.sort = { key: b.dataset.sort, dir: S.sort.key === b.dataset.sort ? -S.sort.dir : 1 };
    renderRegistry();
  }));
  const openRow = (tr) => tr && (location.hash = `#/registry/${tr.dataset.name}`);
  $("#reg-body").addEventListener("click", (e) => openRow(e.target.closest("tr")));
  $("#reg-body").addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); openRow(e.target.closest("tr")); } });
  window.addEventListener("hashchange", route);
  load().catch((err) => { $("#status").innerHTML = `<span class="alert">Could not load the saved report: ${esc(err.message)}</span>`; });
});
