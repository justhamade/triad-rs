"use strict";
const $ = (id) => document.getElementById(id);
const el = (tag, attrs = {}, ...children) => {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") node.className = v; else if (k.startsWith("on")) node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, v);
  }
  for (const child of children.flat()) node.append(child instanceof Node ? child : String(child ?? ""));
  return node;
};
const pretty = (value) => JSON.stringify(value, null, 2);
let model = null, routes = {}, current = null;

async function getJson(url, options) {
  const response = await fetch(url, options);
  const text = await response.text();
  let body; try { body = JSON.parse(text); } catch { body = text; }
  return { ok: response.ok, status: response.status, body };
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
  const variant = schema.oneOf || schema.anyOf;
  if (variant) return skeleton(variant.find((s) => resolve(s, root).type !== "null") || variant[0], root, depth + 1);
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

function renderNav() {
  const nav = $("aggregates");
  nav.replaceChildren(el("small", {}, model.app));
  for (const agg of model.aggregates) {
    const link = el("a", { href: "#" + agg.name, class: agg.name === current ? "on" : "",
      onclick: (e) => { e.preventDefault(); show(agg.name); } },
      agg.name, " ", el("small", {}, routes[agg.name] || "not mounted"));
    nav.append(link);
  }
  $("stream-agg").replaceChildren(...model.aggregates.map((a) => el("option", { value: a.name }, a.name)));
}

function show(name) {
  current = name;
  renderNav();
  const agg = model.aggregates.find((a) => a.name === name);
  const base = routes[name];
  const errors = Object.fromEntries(agg.errors.map((e) => [e.code, e]));
  const view = $("tab-model");
  view.replaceChildren(
    el("h2", {}, agg.name, " ", el("small", {}, agg.persistence.replace("_", "-"))),
    el("p", { class: "doc" }, agg.doc || ""),
    el("h3", {}, "Commands"),
    el("table", {}, el("thead", {}, el("tr", {}, el("th", {}, "command"), el("th", {}, "emits / errors"), el("th", {}, "scenarios"), el("th", {}, ""))),
      el("tbody", {}, agg.commands.map((c) => el("tr", {},
        el("td", {}, el("code", {}, c.name), c.route ? el("div", {}, el("code", {}, c.route)) : "", el("div", { class: "doc" }, c.doc)),
        el("td", {}, c.emits.map((e) => el("span", { class: "chip ev" }, e)),
          c.errors.map((code) => el("span", { class: "chip err", title: (errors[code] || {}).hint || "" }, code, errors[code] && errors[code].http ? " " + errors[code].http : ""))),
        el("td", {}, String(c.scenarios.length)),
        el("td", {}, base ? el("button", { class: "go", onclick: () => compose(agg, c.name) }, "Try") : ""))))),
    el("div", { id: "composer" }),
    el("h3", {}, "Events"),
    el("table", {}, el("tbody", {}, agg.events.map((e) => el("tr", {},
      el("td", {}, el("code", {}, e.name), e.version > 1 ? el("small", {}, " v" + e.version) : ""), el("td", { class: "doc" }, e.doc))))),
    el("h3", {}, "Errors"),
    el("table", {}, el("tbody", {}, agg.errors.map((e) => el("tr", {},
      el("td", {}, el("code", {}, e.code)), el("td", {}, String(e.http || 422)), el("td", { class: "doc" }, e.hint))))),
    agg.invariants.length ? el("h3", {}, "Invariants") : "",
    agg.invariants.length ? el("ul", {}, agg.invariants.map((i) => el("li", {}, el("code", {}, i.id), " ", i.doc))) : "",
  );
}

function compose(agg, name) {
  const base = routes[agg.name];
  const id = el("input", { placeholder: "id", size: 24, value: localStorage.getItem("triad.id." + agg.name) || "" });
  const version = el("input", { placeholder: "x-expected-version (optional)", size: 26 });
  const key = el("input", { placeholder: "idempotency-key (optional)", size: 26 });
  const body = el("textarea", {}, pretty(commandBody(agg, name)));
  const out = el("div");
  const send = async () => {
    localStorage.setItem("triad.id." + agg.name, id.value);
    const headers = { "content-type": "application/json" };
    if (version.value) headers["x-expected-version"] = version.value;
    if (key.value) headers["idempotency-key"] = key.value;
    let url = `${base}/${encodeURIComponent(id.value)}/commands`;
    let payload = body.value;
    const command = agg.commands.find((item) => item.name === name);
    if (command && command.route && base) {
      const marker = command.route.indexOf("/{id}");
      const suffix = marker >= 0 ? command.route.slice(marker) : command.route;
      url = base + suffix.replaceAll("{id}", encodeURIComponent(id.value));
      try {
        const parsed = JSON.parse(body.value);
        if (parsed && typeof parsed === "object" && name in parsed) payload = JSON.stringify(parsed[name]);
      } catch (error) { /* keep the textarea text */ }
    }
    const result = await getJson(url, { method: "POST", headers, body: payload });
    out.replaceChildren(el("div", { class: "out" + (result.ok ? "" : " bad") },
      el("div", {}, `POST ${url} → ${result.status}`), el("pre", {}, pretty(result.body))));
  };
  $("composer").replaceChildren(el("h3", {}, "Send ", el("code", {}, name)),
    el("div", { class: "row" }, id, version, key), body,
    el("div", { class: "row" }, el("button", { class: "go", onclick: send }, "Send")), out);
}

async function loadStream() {
  const agg = $("stream-agg").value, id = $("stream-id").value;
  const result = await getJson(`/_triad/streams/${encodeURIComponent(agg)}/${encodeURIComponent(id)}`);
  const out = $("stream-out");
  if (!result.ok) return out.replaceChildren(el("pre", { class: "out bad" }, pretty(result.body)));
  const b = result.body;
  if (b.persistence === "state_stored") {
    return out.replaceChildren(el("p", {}, `version ${b.version}`), el("pre", { class: "out" }, pretty(b.state)));
  }
  out.replaceChildren(el("p", {}, `${b.events.length} events, version ${b.version}`),
    el("table", {}, el("thead", {}, el("tr", {}, ["v", "event", "payload", "meta"].map((h) => el("th", {}, h)))),
      el("tbody", {}, b.events.map((e) => el("tr", {}, el("td", {}, String(e.version)),
        el("td", {}, el("code", {}, e.event_type), e.schema_version > 1 ? el("small", {}, " v" + e.schema_version) : ""),
        el("td", {}, el("pre", {}, pretty(e.payload))), el("td", {}, el("pre", {}, pretty(compact(e.meta)))))))));
}

const compact = (meta) => Object.fromEntries(Object.entries(meta).filter(([, v]) => v != null));

function renderLag(body) {
  const lag = body.lag ?? 0;
  const waiting = body.waiting_at;
  if (waiting == null) {
    $("log-lag").textContent = `projection lag ${lag}`;
    return;
  }
  const seconds = Math.max(0, Math.round((body.waiting_ms || 0) / 1000));
  $("log-lag").textContent = `projection lag ${lag} · waiting at position ${waiting} for ${seconds}s`;
}

async function loadLog() {
  const after = Number($("log-after").value) || 0;
  const result = await getJson(`/_triad/log?after=${after}&limit=100`);
  if (!result.ok) return;
  renderLag(result.body);
  const rows = $("log-rows");
  for (const r of result.body.records) {
    rows.prepend(el("tr", {}, el("td", {}, String(r.position)),
      el("td", {}, el("code", {}, `${r.aggregate}/${r.stream_id}`), el("small", {}, " v" + r.stream_version)),
      el("td", {}, el("code", {}, r.event_type)),
      el("td", {}, el("pre", {}, pretty(r.payload))), el("td", {}, el("pre", {}, pretty(compact(r.meta))))));
    $("log-after").value = r.position;
  }
}

for (const button of document.querySelectorAll("nav button")) {
  button.addEventListener("click", () => {
    for (const b of document.querySelectorAll("nav button")) b.classList.toggle("on", b === button);
    for (const tab of ["model", "queries", "projections", "streams", "log", "components"]) $("tab-" + tab).classList.toggle("hidden", tab !== button.dataset.tab);
    if (button.dataset.tab === "log") loadLog();
    if (button.dataset.tab === "components" && !$("components-frame").src) $("components-frame").src = "/_triad/components";
    if (button.dataset.tab === "queries") renderQueries();
    if (button.dataset.tab === "projections") loadProjections();
  });
}

function renderQueries() {
  const list = $("query-list");
  const queries = model.queries || [];
  if (!queries.length) {
    list.replaceChildren(el("p", { class: "doc" }, "This model has no queries."));
    return;
  }
  list.replaceChildren(...queries.map((query) => {
    const inputs = (query.params || []).map((param) => el("input", { placeholder: param.name, "data-param": param.name, size: 16 }));
    const out = el("div");
    const run = async () => {
      let path = query.route;
      const extra = [];
      for (const input of inputs) {
        const token = "{" + input.dataset.param + "}";
        if (path.includes(token)) path = path.replace(token, encodeURIComponent(input.value));
        else if (input.value) extra.push(encodeURIComponent(input.dataset.param) + "=" + encodeURIComponent(input.value));
      }
      const url = extra.length ? path + "?" + extra.join("&") : path;
      const result = await getJson(url);
      out.replaceChildren(el("div", { class: "out" + (result.ok ? "" : " bad") },
        el("div", {}, `GET ${url} → ${result.status}`), el("pre", {}, pretty(result.body))));
    };
    return el("div", {}, el("h3", {}, query.name, " ", el("code", {}, query.route)),
      el("p", { class: "doc" }, query.doc || ("reads " + query.projection)),
      el("div", { class: "row" }, ...inputs, el("button", { class: "go", onclick: run }, "Run")), out);
  }));
}

async function loadProjections() {
  const result = await getJson("/_triad/projections");
  const list = $("projection-list");
  if (!result.ok) {
    list.replaceChildren(el("pre", { class: "out bad" }, pretty(result.body)));
    return;
  }
  if (!result.body.length) {
    list.replaceChildren(el("p", { class: "doc" }, "No projection has stored a checkpoint yet."));
    return;
  }
  list.replaceChildren(el("table", {},
    el("thead", {}, el("tr", {}, ["name", "version", "active", "position", "lag", "holder", "stale versions", "set aside"].map((h) => el("th", {}, h)))),
    el("tbody", {}, result.body.map((row) => el("tr", {},
      el("td", {}, el("code", {}, row.name)),
      el("td", {}, String(row.version)),
      el("td", {}, row.active ? "yes" : ""),
      el("td", {}, String(row.position)),
      el("td", {}, String(row.lag)),
      el("td", {}, row.holder || ""),
      el("td", {}, (row.stale_versions || []).join(", ")),
      el("td", {}, el("pre", {}, pretty(row.set_aside))))))));
}
$("stream-load").addEventListener("click", loadStream);
$("log-load").addEventListener("click", loadLog);
setInterval(() => { if ($("log-follow").checked) loadLog(); }, 1500);

(async () => {
  const [m, r] = await Promise.all([getJson("/model"), getJson("/_triad/routes")]);
  model = m.body;
  routes = Object.fromEntries(r.body.map((x) => [x.aggregate, x.base]));
  $("title").textContent = `triad · ${model.app}`;
  document.title = `triad · ${model.app}`;
  if (model.aggregates.length) show(model.aggregates[0].name); else renderNav();
})();

// The Components tab appears when the app serves a triad-rs-web component gallery (debug builds).
fetch("/_triad/components", { method: "HEAD" })
  .then((response) => { if (response.ok) $("components-tab").hidden = false; })
  .catch(() => {});
