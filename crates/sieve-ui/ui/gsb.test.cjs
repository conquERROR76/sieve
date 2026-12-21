// Run with node gsb.test.cjs. No network, WebView or installed service needed.
const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const html = fs.readFileSync(__dirname + '/index.html', 'utf8');
const js = html.match(/<script>([\s\S]+?)<\/script>/)[1];
const nodes = new Map();
function element() {
  return {
    classList: { add() {}, remove() {}, toggle() {}, contains() { return false } },
    style: {}, dataset: {}, value: '', textContent: '',
    appendChild() {}, setAttribute() {},
    addEventListener(type, fn) { this[type] = fn }
  };
}
for (const [, id] of html.matchAll(/\bid="([^"]+)"/g)) {
  assert(!nodes.has(id), id);
  nodes.set(id, element());
}
const get = id => { assert(nodes.has(id), id); return nodes.get(id) };
const document = {
  getElementById: get, querySelectorAll: () => [], addEventListener() {},
  createElement: element, documentElement: element()
};
let configured = false, portal = true, fail = false, updates = 0;
const calls = [];
const window = { addEventListener() {}, ipc: {
  postMessage(raw) {
    const { id, cmd, payload } = JSON.parse(raw);
    calls.push(cmd);
    let data = {}, ok = true;
    if (cmd === 'set_gsb_wifi') {
      updates++;
      if (portal) data = { portal: true };
      else if (fail) ok = false;
      else {
        configured = payload.enabled;
        data = { running: configured, provider: 'Test DNS', dns_ms: 28 };
      }
    }
    if (cmd === 'get_config' && configured) data = {
      gsb_restore: {}, operation_mode: 'smart_auto', configure_system_pac: true,
      ui_prefs: { onboarding_completed: true }
    };
    if (cmd === 'get_status') data = {
      running: configured, skip_system_dns: configured, isp_preset: configured ? 'gsb_wifi' : 'auto'
    };
    if (cmd === 'gsb_speed') data = { direct_mbps: null, sieve_mbps: 7 };
    queueMicrotask(() => window.__sieveReply({ id, ok, data, error: 'PAC hatası' }));
  }
}};
vm.runInNewContext(js, { document, window, setTimeout, clearTimeout, setInterval() {} });
setImmediate(async () => {
  assert.equal(get('gsbUndo').hidden, true);
  assert.equal(get('gsbSpeed').hidden, true);
  await Promise.all([get('gsbApply').click(), get('gsbApply').click()]);
  assert.equal(updates, 1);
  assert.equal(get('gsbApply').textContent, 'Tekrar dene');
  assert.equal(get('gsbUndo').hidden, true);
  await get('gsbLogin').click();
  assert(calls.includes('open_captive_portal'));
  portal = false;
  fail = true;
  await get('gsbApply').click();
  assert.equal(get('gsbFeedback').textContent, 'PAC hatası');
  assert.equal(get('gsbApply').disabled, false);
  fail = false;
  await get('gsbApply').click();
  assert.equal(get('gsbSpeed').hidden, false);
  assert.equal(get('gsbUndo').hidden, false);
  assert.match(get('gsbFeedback').textContent, /28 ms/);
  assert.equal(get('onboardingCard').style.display, 'none');
  await get('gsbSpeed').click();
  assert.match(get('gsbFeedback').textContent, /ölçülemedi · Sieve 7 Mbps/);
  await get('gsbUndo').click();
  assert.equal(get('gsbUndo').hidden, true);
  assert.equal(get('gsbSpeed').hidden, true);
  assert(!calls.includes('update_config'));
  console.log('GSBWiFi UI OK: portal, retry, double-click, failure, setup, speed, undo');
});
