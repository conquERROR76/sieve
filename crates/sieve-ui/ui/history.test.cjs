// Run with node history.test.cjs. The WebView bridge and history data are mocked.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const html = fs.readFileSync(__dirname + '/index.html', 'utf8');
const js = html.match(/<script>([\s\S]+?)<\/script>/)[1];

function element(tag = 'div') {
  const listeners = new Map();
  let ownText = '';
  return {
    tagName: tag.toUpperCase(),
    children: [],
    style: {},
    dataset: {},
    attributes: new Map(),
    value: '',
    classList: { add() {}, remove() {}, toggle() {}, contains() { return false; } },
    setAttribute(name, value) { this.attributes.set(name, String(value)); },
    appendChild(child) {
      if (child.tagName === '#FRAGMENT') this.children.push(...child.children);
      else this.children.push(child);
      return child;
    },
    append(...children) {
      for (const child of children) this.appendChild(child);
    },
    replaceChildren(...children) {
      this.textContent = '';
      this.append(...children);
    },
    get textContent() {
      return ownText + this.children.map(child => child.textContent ?? child).join(' ');
    },
    set textContent(text) {
      ownText = String(text);
      this.children = [];
    },
    set innerHTML(text) {
      this.textContent = text;
    },
    addEventListener(type, handler) { listeners.set(type, handler); },
    async trigger(type) {
      const handler = listeners.get(type) ?? this[`on${type}`];
      assert.equal(typeof handler, 'function', `${this.id} ${type}`);
      await handler({ target: this, currentTarget: this });
      await settle();
    }
  };
}

function settle() {
  return new Promise(resolve => setImmediate(resolve));
}

function dashboard(historyReply) {
  const nodes = new Map();
  for (const [, tag, attributes, id, trailing] of html.matchAll(/<(\w+)([^<>]*?)\bid="([^"]+)"([^<>]*)>/g)) {
    assert(!nodes.has(id), `duplicate id ${id}`);
    const node = element(tag);
    node.id = id;
    node.hidden = /\bhidden(?:\s|$)/.test(attributes + trailing);
    nodes.set(id, node);
  }
  const get = id => {
    assert(nodes.has(id), `missing id ${id}`);
    return nodes.get(id);
  };
  get('historyFilter').value = 'all';
  const document = {
    getElementById: get,
    querySelectorAll: () => [],
    addEventListener() {},
    createElement: element,
    createDocumentFragment: () => element('#fragment'),
    documentElement: element('html')
  };
  const calls = [];
  const window = {
    addEventListener() {},
    ipc: {
      postMessage(raw) {
        const { id, cmd } = JSON.parse(raw);
        calls.push(cmd);
        let reply = { ok: true, data: {} };
        if (cmd === 'get_history') {
          const response = typeof historyReply === 'function' ? historyReply() : historyReply;
          Promise.resolve(response).then(result => window.__sieveReply({ id, ...result }));
          return;
        }
        if (cmd === 'get_status') reply.data = { running: false, metrics: {} };
        if (cmd === 'get_config') reply.data = { ui_prefs: { onboarding_completed: true } };
        queueMicrotask(() => window.__sieveReply({ id, ...reply }));
      }
    }
  };
  vm.runInNewContext(js, { document, window, setTimeout, clearTimeout, setInterval() {} });
  return { get, calls };
}

async function main() {
  const { get, calls } = dashboard({ ok: true, data: { entries: [
    { kind: 'speed', timestamp_ms: 1000, direct_mbps: null, sieve_mbps: 7.5 },
    { kind: 'dns', timestamp_ms: 2000, latency_ms: 0 },
    { kind: 'quality', timestamp_ms: 3000, cumulative_avg_latency_ms: 95, total_bypassed: 16 },
    { kind: 'speed', timestamp_ms: 4000, direct_mbps: 12.5, sieve_mbps: null }
  ] } });
  await settle();
  const toggle = get('historyToggle');
  const panel = get('historyPanel');
  const rows = get('historyRows');
  const filter = get('historyFilter');
  const summary = get('historySummary');

  assert.equal(panel.hidden, true);
  assert(!calls.includes('get_history'));
  await toggle.trigger('click');
  assert.equal(panel.hidden, false);
  assert.equal(toggle.attributes.get('aria-expanded'), 'true');
  assert.equal(calls.filter(cmd => cmd === 'get_history').length, 1);
  assert.equal(rows.children.length, 4);
  assert.match(rows.textContent, /7[.,]5/);
  assert.match(rows.textContent, /12[.,]5/);
  assert.match(rows.children[0].textContent, /12[.,]5/);
  assert.doesNotMatch(rows.textContent, /\b(null|undefined|NaN)\b/);
  assert.match(summary.textContent, /12[.,]5/);

  for (const [kind, count, value] of [
    ['speed', 2, /7[.,]5/],
    ['dns', 1, /\b0\s*ms\b/],
    ['quality', 1, /\b95\s*ms\b/],
    ['all', 4, /12[.,]5/]
  ]) {
    filter.value = kind;
    await filter.trigger('change');
    assert.equal(rows.children.length, count, kind);
    assert.match(rows.textContent, value, kind);
  }
  assert.equal(calls.filter(cmd => cmd === 'get_history').length, 1);
  await toggle.trigger('click');
  assert.equal(panel.hidden, true);
  assert.equal(toggle.attributes.get('aria-expanded'), 'false');

  const empty = dashboard({ ok: true, data: { entries: [] } });
  await settle();
  await empty.get('historyToggle').trigger('click');
  assert.equal(empty.get('historyPanel').hidden, false);
  assert.match(empty.get('historySummary').textContent, /Henüz/);
  assert.doesNotMatch(empty.get('historySummary').textContent, /\b(null|undefined|NaN)\b/);
  assert(!/\d\s*(ms|Mbps)\b/.test(empty.get('historyRows').textContent));

  const dnsReply = latency_ms => ({ ok: true, data: { entries: [
    { kind: 'dns', timestamp_ms: 1000, latency_ms }
  ] } });
  let errorCalls = 0;
  const failure = dashboard(() => errorCalls++ === 0 ? dnsReply(22) :
    { ok: false, error: 'Geçmiş dosyası geçerli biçimde değil.' });
  await settle();
  await failure.get('historyToggle').trigger('click');
  assert.match(failure.get('historyRows').textContent, /22 ms/);
  await failure.get('historyRefresh').trigger('click');
  assert.match(failure.get('historySummary').textContent, /Geçmiş dosyası/);
  assert.equal(failure.get('historyRows').children.length, 0);
  failure.get('historyFilter').value = 'dns';
  await failure.get('historyFilter').trigger('change');
  assert.equal(failure.get('historyRows').children.length, 0);
  assert.match(failure.get('historySummary').textContent, /Geçmiş dosyası/);

  let completeOlder;
  let overlappingCalls = 0;
  const overlap = dashboard(() => overlappingCalls++ === 0
    ? new Promise(resolve => { completeOlder = resolve; }) : dnsReply(57));
  await settle();
  const older = overlap.get('historyToggle').trigger('click');
  await settle();
  await overlap.get('historyRefresh').trigger('click');
  assert.match(overlap.get('historyRows').textContent, /57 ms/);
  completeOlder(dnsReply(33));
  await older;
  assert.match(overlap.get('historyRows').textContent, /57 ms/);

  console.log('Geçmiş arayüzü OK · kısmi hız, sıfır DNS gecikmesi, filtreler, boş geçmiş, hata ve eşzamanlı yenileme');
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
