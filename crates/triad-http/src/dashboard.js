"use strict";
// The model and teaching side of the triad explorer, at /_triad: the Model tab (aggregates,
// processes, projections and queries, with their scenarios and code), the command Try composer
// and the Components frame. Routed by the hash, so each view has a link: #model/Account,
// #model/query/Balance, #try=Account/Open/acc-1.
//
// The data (streams, events, the log, traces, queries and projection rows) is only in the
// server-rendered pages at /_triad/x (ADR 0006, option C). Old hash links to those views redirect
// there; see `dataTarget`.
// No framework and no inline script: a web app's `script-src 'self'` policy allows this file.

const $ = (id) => document.getElementById(id);
const el = (tag, attrs = {}, ...children) => {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k === "class") node.className = v;
    else if (k === "style" && typeof v === "object") Object.assign(node.style, v);
    else if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, v === true ? "" : String(v));
  }
  for (const child of children.flat(Infinity)) {
    if (child === null || child === undefined || child === false || child === "") continue;
    node.append(child instanceof Node ? child : String(child));
  }
  return node;
};
// replaceChildren with nested arrays flattened and empty values dropped, as el does.
const put = (node, ...children) => {
  node.replaceChildren(...children.flat(Infinity).filter((c) => c !== null && c !== undefined && c !== false && c !== "")
    .map((c) => c instanceof Node ? c : String(c)));
  return node;
};
const pretty = (value) => JSON.stringify(value, null, 2);
const variant = (value) => value && typeof value === "object" ? Object.keys(value)[0] : String(value);
const enc = encodeURIComponent;

// ---------------------------------------------------------------------------------------------
// What the page knows: the model, how commands arrive, and a short-lived index of streams.

const S = { model: null, routes: {}, forms: {}, head: 0, streams: null, streamsAt: 0 };

async function getJson(url, options) {
  const started = performance.now();
  let response;
  try { response = await fetch(url, options); } catch (error) {
    return { ok: false, status: 0, body: { title: "network error", detail: String(error) }, ms: 0 };
  }
  const text = await response.text();
  let body; try { body = JSON.parse(text); } catch { body = text; }
  return { ok: response.ok, status: response.status, body, ms: Math.round(performance.now() - started) };
}

// Every stream in the store, by aggregate, for the Try composer's id list. Read from the global
// log by the server; cached briefly.
async function streamIndex(force = false) {
  if (!force && S.streams && performance.now() - S.streamsAt < 3000) return S.streams;
  const result = await getJson("/_triad/streams");
  S.streams = result;
  S.streamsAt = performance.now();
  if (result.ok) S.head = Math.max(S.head, result.body.head || 0);
  return result;
}
const streamsOf = (index, aggregate) => {
  if (!index || !index.ok) return [];
  const found = index.body.aggregates.find((a) => a.name === aggregate);
  return found ? found.streams : [];
};

// ---------------------------------------------------------------------------------------------
// JSON, drawn line by line: keys blue, strings green, numbers bold.

function jsonView(value) {
  const box = el("div", { class: "json" });
  const walk = (key, x, depth, last) => {
    const pad = depth * 16 + "px";
    const line = el("div", { style: { paddingLeft: pad } });
    if (key !== null) line.append(el("span", { class: "k" }, JSON.stringify(key)), el("span", { class: "p" }, ": "));
    const comma = last ? "" : ",";
    if (x && typeof x === "object") {
      const open = Array.isArray(x) ? "[" : "{", close = Array.isArray(x) ? "]" : "}";
      const keys = Object.keys(x);
      if (!keys.length) { line.append(el("span", { class: "p" }, open + close + comma)); box.append(line); return; }
      line.append(el("span", { class: "p" }, open)); box.append(line);
      keys.forEach((k, i) => walk(Array.isArray(x) ? null : k, x[k], depth + 1, i === keys.length - 1));
      box.append(el("div", { style: { paddingLeft: pad } }, el("span", { class: "p" }, close + comma)));
      return;
    }
    line.append(el("span", { class: typeof x === "string" ? "s" : "n" }, JSON.stringify(x)), el("span", { class: "p" }, comma));
    box.append(line);
  };
  walk(null, value, 0, true);
  return box;
}
const copy = (text) => navigator.clipboard && navigator.clipboard.writeText(text).catch(() => {});
const copyButton = (label, text, cls = "btn") => el("button", { type: "button", class: cls,
  onclick: (e) => { copy(typeof text === "function" ? text() : text); const b = e.currentTarget; const was = b.textContent; b.textContent = "Copied"; setTimeout(() => { b.textContent = was; }, 1200); } }, label);

// A grid table: --cols sets the columns, --minw the width below which it scrolls.
const table = (label, cols, minw, head, rows) => el("div", { class: "scroll" },
  el("div", { class: "gt", role: "table", "aria-label": label, style: `--cols: ${cols}; --minw: ${minw}` },
    el("div", { class: "gh", role: "row" }, head.map((h) => typeof h === "string" ? el("span", { role: "columnheader" }, h) : h)),
    rows));
const cell = (cls, ...children) => el("span", { role: "cell", class: cls }, ...children);
const link = (href, cls, ...children) => el("a", { href, class: cls }, ...children);

// Hrefs, in one place. The data views are the server-rendered pages under /_triad/x.
const X = "/_triad/x";
const H = {
  stream: (aggregate, id) => `${X}/streams/${enc(aggregate)}/${enc(id)}`,
  streams: (aggregate) => aggregate ? `${X}/streams/${enc(aggregate)}` : `${X}/streams`,
  trace: (position) => `${X}/trace/${position}`,
  log: (params) => `${X}/log` + (params ? "?" + new URLSearchParams(params) : ""),
  projection: (name) => `${X}/projections/${enc(name)}`,
  query: (name) => `${X}/queries/${enc(name)}`,
  model: (name, kind) => kind ? `#model/${kind}/${enc(name)}` : `#model/${enc(name)}`,
};

// ---------------------------------------------------------------------------------------------
// The shell: tabs and breadcrumbs. The find box is a plain form to /_triad/x/find.

function setTab(tab) {
  for (const a of document.querySelectorAll(".xtabs .xtab")) {
    if (a.dataset.tab === tab) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
  }
}
function guideHref() {
  const tab = document.querySelector("[data-tab=guide]");
  return tab ? tab.getAttribute("href") : "/_triad/x/guide";
}
// begin:walkthrough-target
// `#guide` and `#tour`, and a bare `/_triad`, are the one walkthrough. Anything else stays.
function walkthroughTarget(hash, guideHref) {
  const name = String(hash || "").replace(/^#/, "").split(/[/?]/)[0];
  if (name !== "" && name !== "guide" && name !== "tour") return null;
  const base = String(guideHref || "/_triad/x/guide").split("#")[0];
  return base + "#" + (name === "tour" ? "tour" : "guide");
}
// end:walkthrough-target
// begin:data-target
// The data views moved to the server-rendered pages (ADR 0006). An old hash link to one of them,
// such as #stream/Account/a1 or #trace=7, opens the same thing under /_triad/x. Parameters are
// carried across where the new page reads them; a broken escape in an old link is kept as typed.
function dataTarget(hash) {
  const raw = String(hash || "").replace(/^#/, "");
  const legacy = /^trace=(\d+)$/.exec(raw);
  if (legacy) return "/_triad/x/trace/" + legacy[1];
  const cut = raw.indexOf("?");
  const path = cut < 0 ? raw : raw.slice(0, cut);
  const params = new URLSearchParams(cut < 0 ? "" : raw.slice(cut + 1));
  const decode = (p) => { try { return decodeURIComponent(p); } catch { return p; } };
  const parts = path.split("/").filter(Boolean).map(decode);
  const tail = (n) => parts.slice(n).map(encodeURIComponent).join("/");
  const only = (...keys) => {
    const kept = new URLSearchParams();
    for (const k of keys) for (const v of params.getAll(k)) if (v !== "") kept.append(k, v);
    const text = kept.toString();
    return text ? "?" + text : "";
  };
  switch (parts[0]) {
    case "streams": return parts[1] ? "/_triad/x/streams/" + tail(1) + only("q") : "/_triad/x/streams";
    case "stream": {
      // The old timeline could tick several types; the page filters by one.
      const types = params.getAll("type");
      params.delete("type");
      if (types[0]) params.set("type", types[0]);
      return parts.length >= 3 ? "/_triad/x/streams/" + tail(1) + only("type", "at") : "/_triad/x/streams";
    }
    case "event": return /^\d+$/.test(parts[1] || "") ? "/_triad/x/trace/" + parts[1] : "/_triad/x/log";
    case "trace": return "/_triad/x/trace" + (/^\d+$/.test(parts[1] || "") ? "/" + parts[1] : "");
    case "events":
    case "log": {
      // A correlation link lists that correlation's events, which has its own page.
      const correlation = params.get("correlation");
      if (correlation) return "/_triad/x/correlation/" + encodeURIComponent(correlation);
      // The old facet named a stream `Aggregate/id`; the log filters the two separately.
      const stream = params.get("stream") || "";
      const slash = stream.indexOf("/");
      if (slash > 0) {
        params.set("aggregate", stream.slice(0, slash));
        params.set("stream", stream.slice(slash + 1));
      }
      return "/_triad/x/" + parts[0] + only("type", "aggregate", "stream", "actor", "process", "tenant", "q", "after");
    }
    case "queries": return "/_triad/x/queries" + (parts[1] ? "/" + tail(1) : "") + (cut < 0 ? "" : "?" + params.toString());
    case "projections": return "/_triad/x/projections" + (parts[1] ? "/" + tail(1) + only("q") : "");
    default: return null;
  }
}
// end:data-target
function redirectWalkthrough() {
  const target = walkthroughTarget(location.hash, guideHref()) || dataTarget(location.hash);
  if (!target) return false;
  location.replace(target);
  return true;
}
function crumbs(items, url) {
  const nav = $("crumbs");
  const parts = [link(guideHref(), "lk", "Explorer")];
  items.forEach(([label, href, mono], i) => {
    parts.push(el("span", { class: "sep", "aria-hidden": "true" }, "/"));
    if (i === items.length - 1) parts.push(el("span", { class: "cur" + (mono ? " mono" : ""), "aria-current": "page" }, label));
    else parts.push(link(href, "lk" + (mono ? " mono" : ""), label));
  });
  put(nav, parts, url ? el("span", { class: "url", id: "crumb-url" }, url) : el("span", { class: "url" }),
    copyButton("Copy link", () => location.href, "btn sm"));
}


// How commands reach an aggregate: a JSON route (triad-http), forms (a triad-web feature), or
// neither, when only processes and server code send them.
function via(name) {
  if (S.routes[name]) return { short: "JSON · " + S.routes[name], long: `Commands arrive as JSON: POST ${S.routes[name]}/{id}/commands.` };
  if (S.forms[name]) return { short: "forms · " + S.forms[name], long: `Commands arrive from this app's HTML forms: POST ${S.forms[name]}/{id}/commands/{Command}.` };
  return { short: "processes only", long: "No HTTP route sends its commands: processes or server code do." };
}
const modeLabel = (persistence) => persistence === "state_stored" ? "state stored" : "event sourced";

// ---------------------------------------------------------------------------------------------
// Router. Each view renders into #view; a later navigation cancels an earlier one's renders and
// stops its timers.

let token = 0;
let cleanups = [];
const view = () => $("view");

function parseHash() {
  const raw = location.hash.slice(1);
  // `#try=Agg/Cmd[/id]`, linked from the server-rendered explorer: open the command composer.
  const tried = /^try=([^/]+)\/([^/]+)(?:\/(.*))?$/.exec(raw);
  if (tried) {
    const params = new URLSearchParams({ try: decodeURIComponent(tried[2]) });
    if (tried[3]) params.set("id", decodeURIComponent(tried[3]));
    return { parts: ["model", decodeURIComponent(tried[1])], params };
  }
  const [path, query] = raw.split("?");
  return { parts: path.split("/").filter(Boolean).map(decodeURIComponent), params: new URLSearchParams(query || "") };
}

async function route() {
  if (redirectWalkthrough()) return;
  for (const fn of cleanups) fn();
  cleanups = [];
  const mine = ++token;
  const live = () => mine === token;
  const { parts, params } = parseHash();
  const [name = "guide", ...rest] = parts;
  window.scrollTo(0, 0);
  const views = { guide: guideView, model: modelView, components: frameView("components") };
  const render = views[name] || guideView;
  try { await render(rest, params, live); } catch (error) {
    if (live()) put(view(), el("div", { class: "box emp" }, el("span", { class: "er b" }, "This view failed"), el("span", { class: "mono" }, String(error))));
    console.error(error);
  }
}
window.addEventListener("hashchange", route);


// ---------------------------------------------------------------------------------------------
// Guide: the flow from request to live page, and where each step is in this app.

async function guideView(rest, params, live) {
  setTab("guide");
  crumbs([["Guide"]], "/_triad/flow.svg");
  const [picture, flow, log] = await Promise.all([fetch("/_triad/flow.svg").then((r) => r.text()), getJson("/_triad/flow.json"), getJson("/_triad/log?limit=1")]);
  if (!live()) return;
  if (log.ok) S.head = log.body.head;
  const stages = flow.ok ? flow.body : [];
  const box = el("div", { class: "flow-wrap" });
  box.innerHTML = picture; // the server's own diagram, no script
  const steps = el("ol", { class: "steps" });
  const select = (id) => {
    for (const item of steps.children) item.classList.toggle("on", item.dataset.stage === id);
    for (const g of box.querySelectorAll(".flow-stage")) {
      g.classList.toggle("flow-on", g.dataset.stage === id);
      g.classList.toggle("flow-dim", id !== null && g.dataset.stage !== id);
    }
    const item = steps.querySelector(`li[data-stage="${id}"]`);
    if (item) item.scrollIntoView({ block: "nearest", behavior: "smooth" });
  };
  for (const g of box.querySelectorAll(".flow-stage")) {
    g.setAttribute("tabindex", "0");
    g.setAttribute("role", "button");
    g.setAttribute("aria-label", g.querySelector(".flow-title").textContent);
    g.addEventListener("click", () => select(g.dataset.stage));
    g.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); select(g.dataset.stage); } });
  }
  put(steps, stages.map((stage) => {
    const [count, names] = here(stage.id);
    return el("li", { "data-stage": stage.id, onclick: () => select(stage.id) },
      el("h3", {}, stage.title, " ", el("span", { class: "q", style: "font-weight:400" }, stage.caption)),
      el("div", {}, stage.explain),
      el("div", { class: "here" }, el("b", {}, "In this app: "), count, names ? ". " : "", names));
  }));
  put(view(),
    el("div", { class: "hd", style: "margin-bottom:4px" }, el("h1", {}, "How this app works")),
    el("p", { class: "doc" }, "Every change in a triad-rs app takes the same path. A request becomes a typed command; ",
      el("span", { class: "mono" }, "decide"), " turns it into events; the events are appended to one log; and everything else (processes, read tables, queries, live pages) is fed from that log. Select a step to read what happens there and where it is in this app."),
    box,
    el("div", { style: "display:flex;gap:8px;margin-bottom:14px" },
      S.head ? link(H.trace(S.head), "btn pri", "Trace the newest event") : "",
      link("#model", "btn", "Read the model"), link(H.streams(), "btn", "Browse streams")),
    steps);
}

// What each step of the flow is called in this app.
function here(id) {
  const m = S.model;
  const aggs = m.aggregates || [], queries = m.queries || [], projections = m.projections || [], processes = m.processes || [];
  const commands = aggs.flatMap((a) => a.commands.map((c) => a.name + "." + c.name));
  const scenarios = aggs.reduce((n, a) => n + a.scenarios.length, 0);
  const list = (items, max = 8) => items.length > max ? items.slice(0, max).join(", ") + ` and ${items.length - max} more` : items.join(", ");
  switch (id) {
    case "request": {
      const json = aggs.filter((a) => S.routes[a.name]).map((a) => `${a.name} at ${S.routes[a.name]}`);
      const html = aggs.filter((a) => !S.routes[a.name] && S.forms[a.name]).map((a) => `${a.name} at ${S.forms[a.name]}`);
      const none = aggs.filter((a) => !S.routes[a.name] && !S.forms[a.name]).map((a) => a.name);
      return [`${aggs.length} aggregates`, [json.length ? "JSON: " + list(json) : "", html.length ? "forms: " + list(html) : "",
        none.length ? "processes only: " + list(none) : ""].filter(Boolean).join("; ")];
    }
    case "command": return [`${commands.length} commands`, list(commands)];
    case "decide": return [`${scenarios} scenarios test decide with no server`, "Open an aggregate in the Model tab to read them, with their code."];
    case "log": return [`${S.head} events stored`, "The Log tab shows them in order; each row links to its trace."];
    case "process": return [`${processes.length} processes`, list(processes.map((p) => p.name))];
    case "projection": return [`${projections.length} projections`, list(projections.map((p) => `${p.name} (${p.lifecycle})`))];
    case "read": return ["Their rows", list(projections.map((p) => `${p.name}: ${p.storage}`))];
    case "query": return [`${queries.length} queries`, list(queries.map((q) => q.name))];
    case "live": {
      const lives = queries.filter((q) => q.live);
      return [`${lives.length} live queries`, lives.length ? list(lives.map((q) => q.name)) : "None: pages read once."];
    }
    default: return ["", ""];
  }
}

// ---------------------------------------------------------------------------------------------
// Model: aggregates, processes, projections and queries, each with its scenarios and code.

function modelView(rest, params) {
  setTab("model");
  const m = S.model;
  const kinds = { process: m.processes || [], projection: m.projections || [], query: m.queries || [] };
  let kind = "aggregate", name = rest[0];
  if (rest.length > 1 && kinds[rest[0]]) { kind = rest[0]; name = rest[1]; }
  if (!name && m.aggregates.length) name = m.aggregates[0].name;
  const isOn = (k, n) => k === kind && n === name;
  const item = (k, n, sub) => el("a", { class: "qi", href: k === "aggregate" ? H.model(n) : H.model(n, k), "aria-current": isOn(k, n) ? "page" : null },
    el("span", { class: "mono b" }, n), sub ? el("span", { class: "mono q", style: "font-size:11px" }, sub) : "");
  const group = (title, items) => items.length ? [el("div", { class: "lbl" }, `${title} · ${items.length}`), items] : "";
  const nav = el("nav", { class: "box side2", "aria-label": "Model" },
    group("Aggregates", m.aggregates.map((a) => item("aggregate", a.name, via(a.name).short))),
    group("Processes", kinds.process.map((p) => item("process", p.name))),
    group("Projections", kinds.projection.map((p) => item("projection", p.name, `v${p.version} · ${p.lifecycle}`))),
    group("Queries", kinds.query.map((q) => item("query", q.name, "GET " + q.route))));
  const detail = el("section", { style: "min-width:0" });
  crumbs([["Model", "#model"], [name || "empty", null, true]], "/_triad/model");
  put(view(), el("div", { class: "ql" }, nav, detail));
  if (!name) { put(detail, el("div", { class: "box emp" }, "This model declares nothing yet.")); return; }
  if (kind === "aggregate") return showAggregate(detail, m.aggregates.find((a) => a.name === name), params);
  if (kind === "process") return showProcess(detail, kinds.process.find((p) => p.name === name));
  if (kind === "projection") return showProjection(detail, kinds.projection.find((p) => p.name === name));
  return showQuery(detail, kinds.query.find((q) => q.name === name));
}

const notFound = (what) => el("div", { class: "box emp" }, `No ${what} by that name in this model.`);

function showAggregate(box, agg, params) {
  if (!agg) return put(box, notFound("aggregate"));
  const base = S.routes[agg.name];
  const errors = Object.fromEntries(agg.errors.map((e) => [e.code, e]));
  const composer = el("div", { id: "composer" });
  put(box,
    el("div", { class: "hd" }, el("h1", { class: "mono" }, agg.name), el("span", { class: "tag" }, modeLabel(agg.persistence)),
      el("span", { class: "q" }, via(agg.name).long),
      el("span", { style: "margin-left:auto" }, link(H.streams(agg.name), "btn", "Streams"))),
    el("p", { class: "doc" }, agg.doc || ""),
    el("h3", {}, "Commands"),
    el("div", { class: "box" }, table("Commands", "minmax(160px,1fr) minmax(200px,1.6fr) 80px 70px", "620px",
      ["command", "emits · errors", el("span", { role: "columnheader", class: "r" }, "scenarios"), ""],
      agg.commands.map((c) => el("div", { class: "gr wrap", role: "row" },
        cell("", el("div", { class: "mono b cm" }, c.name), c.route ? el("div", { class: "mono q", style: "font-size:11px" }, c.route) : "", c.doc ? el("div", { class: "q" }, c.doc) : ""),
        cell("", c.emits.map((e) => el("span", { class: "tag ev", style: "margin:0 4px 4px 0;display:inline-block" }, e)),
          c.errors.map((code) => el("span", { class: "tag er", style: "margin:0 4px 4px 0;display:inline-block", title: (errors[code] || {}).hint || "" },
            code, errors[code] && errors[code].http ? " " + errors[code].http : ""))),
        cell("mono r q2", String(c.scenarios.length)),
        cell("r", base ? el("button", { type: "button", class: "btn sm", onclick: () => compose(composer, agg, c.name) }, "Try") : ""))))),
    composer,
    el("h3", {}, "Events"),
    el("div", { class: "box" }, table("Events", "minmax(180px,1fr) 60px minmax(200px,2fr)", "480px", ["event", "schema", "doc"],
      agg.events.map((e) => el("div", { class: "gr wrap", role: "row" }, cell("mono ev b", e.name), cell("mono q2", "v" + e.version), cell("q", e.doc || ""))))),
    agg.errors.length ? [el("h3", {}, "Errors"),
      el("div", { class: "box" }, table("Errors", "minmax(200px,1fr) 60px minmax(200px,2fr)", "480px", ["code", "status", "hint"],
        agg.errors.map((e) => el("div", { class: "gr wrap", role: "row" }, cell("mono er", e.code), cell("mono q2", String(e.http || 422)), cell("q", e.hint || "")))))] : "",
    agg.invariants.length ? [el("h3", {}, "Invariants"), el("div", { class: "box", style: "padding:6px 0" },
      agg.invariants.map((i) => el("div", { style: "padding:4px 12px" }, el("span", { class: "mono b" }, i.id), " ", el("span", { class: "q" }, i.doc))))] : "",
    el("h3", {}, `Scenarios · ${agg.scenarios.length}`),
    el("p", { class: "doc" }, "Given past events, when a command arrives, then these events or this error. They run against decide with no server or database: ",
      el("span", { class: "mono" }, "cargo triad check"), "."),
    agg.scenarios.map((sc) => scenarioCard(sc.name, sc.source, [
      ["given", sc.given.length ? sc.given.map((g) => el("span", { class: "mono ev", title: pretty(g) }, variant(g))) : el("span", { class: "q" }, "a new stream")],
      ...sc.steps.flatMap((step) => [
        ["when", el("span", { class: "mono cm", title: pretty(step.when) }, step.command)],
        ["then", step.then.flatMap((t) => t.phrases).map((ph) => el("span", {}, ph))],
      ]),
    ])));
  const tried = params && params.get("try");
  if (tried && base && agg.commands.some((c) => c.name === tried)) {
    compose(composer, agg, tried, params.get("id") || "").then(() => composer.scrollIntoView({ block: "start" }));
  }
}

// One scenario: given/when/then rows, and its code from the source file when the app runs from
// its workspace.
function scenarioCard(name, source, rows) {
  return el("div", { class: "scn" }, el("h4", {}, name),
    el("dl", { class: "gwt" }, rows.map(([term, value]) => [el("dt", {}, term), el("dd", {}, value)])),
    source ? codeDetails(source) : "");
}

function codeDetails(source) {
  const body = el("div");
  const details = el("details", {}, el("summary", {}, "Code · ", el("span", { class: "mono" }, source)), body);
  details.addEventListener("toggle", async () => {
    if (!details.open || body.dataset.loaded) return;
    body.dataset.loaded = "1";
    const result = await getJson("/_triad/source?at=" + enc(source));
    if (!result.ok) {
      put(body, el("p", { class: "q" }, (result.body && result.body.detail) || "Source is not available."));
      return;
    }
    const pre = el("pre", { class: "code" });
    pre.innerHTML = result.body.html; // escaped and highlighted by the server
    put(body, el("div", { class: "q", style: "font-size:11px;margin-top:4px" }, `lines ${result.body.start}–${result.body.end}`), pre);
  });
  return details;
}

function showProcess(box, process) {
  if (!process) return put(box, notFound("process"));
  put(box,
    el("div", { class: "hd" }, el("h1", { class: "mono" }, process.name), el("span", { class: "tag" }, "process")),
    el("p", { class: "doc" }, process.doc || ""),
    el("p", { class: "q2", style: "max-width:72em" }, "A process reacts to events in the log by sending commands. Each command it sends carries the event that caused it, so the Trace tab can follow the chain. Its commands go through decide like any other, and its actor is ",
      el("span", { class: "mono" }, "process:" + process.name), "."),
    el("div", { style: "display:flex;gap:8px;margin:8px 0" }, link(H.log({ process: process.name }), "btn", "Its events in the Log")),
    el("h3", {}, `Scenarios · ${process.scenarios.length}`),
    el("div", { class: "box", style: "padding:6px 0" }, process.scenarios.map((sc) => el("div", { style: "padding:4px 12px" }, typeof sc === "string" ? sc : sc.name))));
}

function showProjection(box, projection) {
  if (!projection) return put(box, notFound("projection"));
  const queries = (S.model.queries || []).filter((q) => q.projection === projection.name);
  put(box,
    el("div", { class: "hd" }, el("h1", { class: "mono pj" }, projection.name), el("span", { class: "tag" }, `v${projection.version}`),
      el("span", { class: "tag" }, projection.lifecycle), el("span", { class: "tag" }, projection.storage),
      el("span", { style: "margin-left:auto" }, link(H.projection(projection.name), "btn", "Status and rows"))),
    el("p", { class: "doc" }, projection.doc || ""),
    el("p", { class: "q2", style: "max-width:72em" }, "The projection runner reads the log in order and folds these events into rows. Drop the rows and they are rebuilt from the log."),
    el("h3", {}, "Reads"),
    el("div", { style: "display:flex;flex-wrap:wrap;gap:6px" }, projection.reads.map((r) => el("span", { class: "tag ev" }, r))),
    el("h3", {}, "Queries over it"),
    queries.length ? el("div", { style: "display:flex;flex-wrap:wrap;gap:8px" }, queries.map((q) => [link(H.query(q.name), "mono lk", q.name), q.live ? el("span", { class: "live" }, "live") : ""]))
      : el("p", { class: "q" }, "None."),
    projection.registered_at ? [el("h3", {}, "Registered"), codeDetails(projection.registered_at)] : "",
    el("h3", {}, `Scenarios · ${projection.scenarios.length}`),
    projection.scenarios.map((sc) => scenarioCard(sc.name, sc.source, [
      ["given", sc.given.map((g) => el("span", { class: "mono ev", title: pretty(g) }, variant(g)))],
      ["then", (sc.rows || []).map((r) => el("span", {}, el("span", { class: "mono" }, r.key), r.row ? " has a row" : " has no row"))
        .concat(sc.expect_error ? [el("span", {}, "the fold fails")] : [])],
    ])));
}

function showQuery(box, query) {
  if (!query) return put(box, notFound("query"));
  put(box,
    el("div", { class: "hd" }, el("h1", { class: "mono" }, query.name), el("span", { class: "tag" }, "GET"), el("span", { class: "mono q2" }, query.route),
      el("span", { class: "q" }, "reads"), link(H.model(query.projection, "projection"), "mono pj lk", query.projection), query.live ? el("span", { class: "live" }, "live") : "",
      el("span", { style: "margin-left:auto" }, link(H.query(query.name), "btn", "Run it"))),
    el("p", { class: "doc" }, query.doc || "", query.live ? " Live: an open page receives the row again over server-sent events whenever it changes." : ""),
    (query.params || []).length ? el("p", { class: "q2" }, "Parameters: ", query.params.map((p) => el("span", { class: "mono", style: "margin-right:8px", title: p.doc || null },
      p.name, p.required ? "" : "?", ": ", el("span", { class: "q" }, paramLabel(p))))) : "",
    el("h3", {}, `Scenarios · ${query.scenarios.length}`),
    query.scenarios.map((sc) => scenarioCard(sc.name, sc.source, [
      ["given", sc.given.length ? sc.given.map((g) => el("span", { class: "mono ev", title: pretty(g) }, variant(g))) : el("span", { class: "q" }, "no events")],
      ["when", el("span", { class: "mono" }, "GET " + Object.entries(sc.params || {}).reduce((path, [k, v]) => path.replace("{" + k + "}", v), query.route))],
      ["then", (sc.phrases || []).map((ph) => el("span", {}, ph))],
    ])));
}

// A starting body for a command, from its JSON Schema (serde's external tagging).
function resolve(schema, root) {
  if (schema && schema.$ref) {
    const name = schema.$ref.split("/").pop();
    return resolve((root.$defs || root.definitions || {})[name] || {}, root);
  }
  return schema || {};
}
function skeleton(schema, root, depth = 0) {
  schema = resolve(schema, root);
  if (depth > 6) return null;
  if ("default" in schema) return schema.default;
  if (schema.const !== undefined) return schema.const;
  if (schema.enum) return schema.enum[0];
  const options = schema.oneOf || schema.anyOf;
  if (options) return skeleton(options.find((s) => resolve(s, root).type !== "null") || options[0], root, depth + 1);
  const type = Array.isArray(schema.type) ? schema.type.find((t) => t !== "null") : schema.type;
  switch (type) {
    case "object": {
      const out = {};
      for (const [k, v] of Object.entries(schema.properties || {})) out[k] = skeleton(v, root, depth + 1);
      return out;
    }
    case "array": return [];
    case "integer": case "number": return schema.minimum ?? 0;
    case "boolean": return false;
    case "string": return "";
    default: return null;
  }
}
function commandBody(agg, name) {
  const schema = agg.schemas && agg.schemas.command;
  if (!schema) return { [name]: {} };
  for (const option of schema.oneOf || []) {
    const s = resolve(option, schema);
    if (s.enum && s.enum.includes(name)) return name;
    if (s.const === name) return name;
    if (s.properties && name in s.properties) return { [name]: skeleton(s.properties[name], schema) };
  }
  return { [name]: {} };
}

// Result of an HTTP call: method and url, status, timing, the body.
function resultBox(method, url, result) {
  return el("div", { class: "res box open", role: "region", "aria-label": "Result", "aria-live": "polite" },
    el("div", { class: "resh" }, el("span", { class: "mono" }, el("span", { class: "q2" }, method), " ", url),
      el("span", { class: "hc " + (result.ok ? "ok" : "bad") }, String(result.status || "failed")), el("span", { class: "mono q" }, `${result.ms} ms`)),
    el("div", { style: "padding:12px" }, typeof result.body === "string" ? el("pre", { class: "json" }, result.body || "(empty)") : jsonView(result.body)));
}

async function compose(box, agg, name, preset) {
  const base = S.routes[agg.name];
  const index = await streamIndex();
  const listId = "ids-" + agg.name;
  const id = el("input", { class: "inp", style: "width:220px", placeholder: "id", list: listId, value: preset || localStorage.getItem("triad.id." + agg.name) || "", "aria-label": "Stream id" });
  const ids = el("datalist", { id: listId }, streamsOf(index, agg.name).map((s) => el("option", { value: s.id }, `v${s.version} · ${s.last_event}`)));
  const version = el("input", { class: "inp", style: "width:200px", placeholder: "x-expected-version", "aria-label": "Expected version" });
  const key = el("input", { class: "inp", style: "width:200px", placeholder: "idempotency-key", "aria-label": "Idempotency key" });
  const body = el("textarea", { class: "inp", "aria-label": "Command body" }, pretty(commandBody(agg, name)));
  const out = el("div");
  const send = async () => {
    localStorage.setItem("triad.id." + agg.name, id.value);
    const headers = { "content-type": "application/json", "Datastar-Request": "true" };
    if (version.value) headers["x-expected-version"] = version.value;
    if (key.value) headers["idempotency-key"] = key.value;
    let url = `${base}/${enc(id.value)}/commands`;
    let payload = body.value;
    const command = agg.commands.find((item) => item.name === name);
    if (command && command.route && base) {
      const marker = command.route.indexOf("/{id}");
      const suffix = marker >= 0 ? command.route.slice(marker) : command.route;
      url = base + suffix.replaceAll("{id}", enc(id.value));
      try {
        const parsed = JSON.parse(body.value);
        if (parsed && typeof parsed === "object" && name in parsed) payload = JSON.stringify(parsed[name]);
      } catch (error) { /* keep the textarea text */ }
    }
    const result = await getJson(url, { method: "POST", headers, body: payload });
    S.streamsAt = 0;
    put(out, resultBox("POST", url, result),
      result.ok ? el("div", { style: "margin-top:8px;display:flex;gap:8px" }, link(H.stream(agg.name, id.value), "btn sm", "Open the stream"), link(H.log(), "btn sm", "Open the Log")) : "");
  };
  put(box, el("div", { class: "box open", style: "padding:12px;margin-top:12px" },
    el("div", { class: "hd", style: "margin-bottom:10px" }, el("h2", {}, "Send ", el("span", { class: "mono cm" }, name)),
      el("button", { type: "button", class: "btn sm", style: "margin-left:auto", onclick: () => box.replaceChildren() }, "Close")),
    el("div", { style: "display:flex;flex-wrap:wrap;gap:8px;margin-bottom:8px" }, id, ids, version, key), body,
    el("div", { style: "margin-top:8px" }, el("button", { type: "button", class: "btn pri", onclick: send }, "Send")), out));
  id.focus();
}

// ---------------------------------------------------------------------------------------------
// Query parameters: the type a parameter declares, for the Model tab's query pages.

// A typed parameter's schema (`QueryDecl::param_type`), read for the input and the label.
function paramKind(param) {
  const schema = param.schema || {};
  const choices = Array.isArray(schema.enum) ? schema.enum.filter((v) => typeof v === "string")
    : Array.isArray(schema.oneOf) ? schema.oneOf.map((v) => v.const).filter((v) => typeof v === "string") : [];
  if (choices.length) return { kind: "choice", choices };
  const type = Array.isArray(schema.type) ? schema.type.find((t) => t !== "null") : schema.type;
  return { kind: type || "text", format: schema.format };
}
function paramLabel(param) {
  if (param.id_of) return `id of ${param.id_of}`;
  if (!param.schema) return "text";
  const k = paramKind(param);
  if (k.kind === "choice") return "one of " + k.choices.join(", ");
  return k.format ? `${k.kind} (${k.format})` : k.kind;
}

// ---------------------------------------------------------------------------------------------
// Components: the gallery the app serves itself, in a frame. The tour is a real page now.

function frameView(name) {
  return () => {
    setTab(name);
    crumbs([["Components"]], "/_triad/components");
    put(view(), el("iframe", { class: "gallery", title: "Component gallery", src: "/_triad/components" }));
  };
}

// ---------------------------------------------------------------------------------------------
// Start.

(async () => {
  if (redirectWalkthrough()) return;
  let m = await getJson("/_triad/model");
  if (!m.ok) m = await getJson("/model");
  const [r, log, web] = await Promise.all([getJson("/_triad/routes"), getJson("/_triad/log?limit=1"), getJson("/_triad/web/features")]);
  if (web.ok && Array.isArray(web.body)) S.forms = Object.fromEntries(web.body.map((x) => [x.aggregate, x.base]));
  S.model = m.body;
  S.routes = r.ok ? Object.fromEntries(r.body.map((x) => [x.aggregate, x.base])) : {};
  S.head = log.ok ? log.body.head : 0;
  $("title").textContent = S.model.app;
  document.title = `triad · ${S.model.app}`;
  route();
})();

// The Components tab appears when the app serves a triad-rs-web component gallery (debug builds).
fetch("/_triad/components", { method: "HEAD" })
  .then((response) => { if (response.ok) $("components-tab").hidden = false; })
  .catch(() => {});
