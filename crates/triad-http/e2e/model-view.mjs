// Loads dashboard.js the way the browser does, with a fake DOM, and checks what /_triad still
// draws after ADR 0006 (option C): the Model tab's query page, with the labels typed parameters
// get from the catalog, and an aggregate page whose Try composer lists stream ids. The data views
// (streams, events, log, trace, queries, projections) are the server-rendered pages under
// /_triad/x and are tested in Rust; an old hash link to one of them must redirect there.
//
// The fake document is built in the same realm as the script: `el` checks `instanceof Node`.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const script = readFileSync(join(root, "src/dashboard.js"), "utf8");

const prelude = `
class Node {}
class El extends Node {
  constructor(tag) {
    super();
    this.tagName = String(tag).toUpperCase();
    this.children = [];
    this.attrs = {};
    this.className = "";
    this.style = {};
    this.hidden = false;
    this._text = "";
    this.parent = null;
    this.listeners = {};
  }
  set textContent(value) {
    this._text = value == null ? "" : String(value);
    this.children = [];
  }
  get textContent() {
    return this._text + this.children.map((child) => child.textContent ?? "").join("");
  }
  set id(value) { this.attrs.id = String(value); }
  get id() { return this.attrs.id || ""; }
  get dataset() { return { tab: this.attrs["data-tab"] }; }
  setAttribute(key, value) { this.attrs[key] = String(value); }
  getAttribute(key) { return this.attrs[key]; }
  removeAttribute(key) { delete this.attrs[key]; }
  addEventListener(type, fn) { (this.listeners[type] ||= []).push(fn); }
  focus() {}
  scrollIntoView() {}
  append(...nodes) {
    for (const node of nodes.flat()) {
      if (node == null || node === false || node === "") continue;
      if (typeof node === "string" || typeof node === "number") {
        const text = new El("#text");
        text._text = String(node);
        text.parent = this;
        this.children.push(text);
      } else {
        node.parent = this;
        this.children.push(node);
      }
    }
  }
  replaceChildren(...nodes) {
    this.children = [];
    this._text = "";
    this.append(...nodes);
  }
  set innerHTML(html) {
    this.children = [];
    const match = /<([a-zA-Z0-9]+)/.exec(html);
    const child = new El(match ? match[1] : "span");
    child.parent = this;
    this.children.push(child);
  }
  get content() {
    return { firstChild: this.children[0] || null };
  }
}
function walk(node, visit) {
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}
const body = new El("body");
for (const id of ["title", "find", "find-input", "view", "crumbs", "tour-tab", "components-tab"]) {
  const node = new El(id === "find" ? "form" : "div");
  node.id = id;
  body.append(node);
}
const document = {
  body,
  title: "",
  createElement: (tag) => new El(tag),
  getElementById(id) {
    let found = null;
    walk(body, (node) => { if (node.attrs && node.attrs.id === id) found = node; });
    return found;
  },
  querySelector: () => null,
  querySelectorAll: () => [],
  addEventListener() {},
  removeEventListener() {},
};
const hashListeners = [];
const window = {
  scrollTo() {},
  addEventListener(type, fn) { if (type === "hashchange") hashListeners.push(fn); },
  dispatchEvent(event) { if (event.type === "hashchange") for (const fn of hashListeners) fn(event); },
};
const replaced = [];
const location = { hash: "#model/query/Orders", href: "http://127.0.0.1/_triad#model/query/Orders", replace(url) { replaced.push(url); } };
const history = { replaceState() {} };
globalThis.Node = Node;
globalThis.document = document;
globalThis.window = window;
globalThis.location = location;
globalThis.history = history;
globalThis.__viewText = () => document.getElementById("view").textContent;
globalThis.__replaced = () => replaced.slice();
globalThis.__go = (hash) => { location.hash = hash; window.dispatchEvent({ type: "hashchange" }); };
`;

const model = {
  app: "Bank",
  aggregates: [{
    name: "Account", doc: "", persistence: "event_sourced", errors: [], invariants: [], scenarios: [],
    commands: [{ name: "Open", doc: "", emits: ["Opened"], errors: [], scenarios: [] }],
    events: [{ name: "Opened", version: 1, doc: "" }],
  }],
  projections: [], processes: [],
  queries: [{
    name: "Orders", doc: "", projection: "OrderList", route: "/orders/{acct}", live: false, scenarios: [],
    params: [
      { name: "acct", doc: "", required: true, id_of: "Account" },
      { name: "page", doc: "1-based page", required: false, schema: { type: "integer", format: "uint32" } },
      { name: "status", doc: "", required: false, schema: { type: "string", enum: ["open", "closed"] } },
    ],
  }],
};

const errors = [];
const context = vm.createContext({
  console: { error: (...args) => errors.push(args.map(String).join(" ")), log() {} },
  performance: { now: () => 0 },
  setTimeout, clearTimeout, setInterval, clearInterval,
  URLSearchParams, encodeURIComponent, decodeURIComponent, navigator: {},
  localStorage: { getItem: () => null, setItem() {} },
  JSON, Object, Array, Math, Date, Number, String, Promise, Error, parseInt, isNaN, RegExp,
  model,
});

const fetchSource = `
globalThis.fetch = (url, options = {}) => {
  const path = String(url).split("?")[0];
  const respond = (body, ok = true, status = 200) => Promise.resolve({
    ok, status, text: async () => JSON.stringify(body),
  });
  if (options.method === "HEAD") return Promise.resolve({ ok: false, status: 404 });
  if (path === "/_triad/model" || path === "/model") return respond(model);
  if (path === "/_triad/routes") return respond([{ aggregate: "Account", base: "/accounts" }]);
  if (path === "/_triad/streams") return respond({ head: 3, aggregates: [{ name: "Account", streams: [{ id: "a1", version: 2, position: 1, last_event: "Opened" }] }] });
  if (path === "/_triad/web/features") return respond([]);
  if (path === "/_triad/log") return respond({ records: [], head: 3, position: 3, lag: 0, waiting_at: null, waiting_ms: null });
  return respond({ title: "not stubbed", detail: String(url) }, false, 404);
};
`;

vm.runInContext(prelude + fetchSource + script, context);

async function settle() {
  for (let i = 0; i < 40; i++) await new Promise((resolve) => setImmediate(resolve));
}

function fail(message) {
  throw new Error(`${message}\n${errors.join("\n")}`);
}

const find = (test) => vm.runInContext(`(() => {
  const found = [];
  const visit = (node) => { if ((${test})(node)) found.push(node); (node.children || []).forEach(visit); };
  visit(document.getElementById("view"));
  return found;
})()`, context);

// The Model tab's query page: the declared parameters, with the labels their types give.
await settle();
const queryText = vm.runInContext("__viewText()", context);
if (queryText.includes("This view failed")) fail(`query page crashed: ${queryText}`);
for (const want of ["Orders", "id of Account", "integer (uint32)", "one of open, closed"]) {
  if (!queryText.includes(want)) fail(`query page is missing "${want}": ${queryText}`);
}
const runs = find(`(n) => n.tagName === "A" && n.textContent === "Run it"`);
if (runs.length !== 1 || runs[0].attrs.href !== "/_triad/x/queries/Orders") {
  fail(`"Run it" should open the server page: ${JSON.stringify(runs.map((n) => n.attrs.href))}`);
}
if (errors.length) fail(errors.join("\n"));

// An aggregate page, then Try: the composer lists the streams the store has.
vm.runInContext("__go('#try=Account/Open')", context);
await settle();
const accountText = vm.runInContext("__viewText()", context);
if (accountText.includes("This view failed")) fail(`aggregate page crashed: ${accountText}`);
if (!accountText.includes("Send Open")) fail(`the Try composer did not open: ${accountText}`);
const options = find(`(n) => n.tagName === "OPTION" && n.attrs.value === "a1"`);
if (options.length !== 1) fail(`the id list does not offer a1: ${accountText}`);
const streams = find(`(n) => n.tagName === "A" && n.textContent === "Streams"`);
if (streams.length !== 1 || streams[0].attrs.href !== "/_triad/x/streams/Account") {
  fail(`"Streams" should open the server page: ${JSON.stringify(streams.map((n) => n.attrs.href))}`);
}
if (errors.length) fail(errors.join("\n"));

// A data view's old hash link goes to the server page, and nothing is drawn for it here.
vm.runInContext("__go('#stream/Account/a1')", context);
await settle();
const replaced = vm.runInContext("__replaced()", context);
if (replaced.at(-1) !== "/_triad/x/streams/Account/a1") fail(`#stream did not redirect: ${JSON.stringify(replaced)}`);
if (errors.length) fail(errors.join("\n"));
console.log("the model's query page labels typed parameters; Try lists stream ids; old data links redirect to /_triad/x");
