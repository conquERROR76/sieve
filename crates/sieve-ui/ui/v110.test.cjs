// Run with node v110.test.cjs. No network, WebView or installed service needed.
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
    appendChild() {}, setAttribute(key,value) { this[key] = value; },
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
let download;
document.createElement = () => ({click(){ download = this.download; }});
const context = vm.createContext({
  document, window: {addEventListener(){}, ipc:{postMessage(){}}},
  setInterval(){}, setTimeout(){}, clearTimeout(){}, assert, get, Blob, URL,
});

async function exerciseDashboard() {
  assert.equal(SUPPORTED_LANGS.length, 12);
  for (const lang of SUPPORTED_LANGS) {
    currentLang = normalizeLang(lang.toLowerCase());
    assert.equal(currentLang, lang);
    for (const key of ["Sorun işaretle", "Maskelenmiş JSON indir", "Sosyal medya kriz modu", "Eduroam / Kampüs oyun modu"]) {
      assert.equal(translateStaticText(key) === key, lang === "tr", lang + key);
    }
    if (SUPPORTED_LANGS.indexOf(lang) >= 4) {
      assert.notEqual(getTabTitles().home, "Home & Health");
      assert.notEqual(translateStaticText("Ayarlar"), "Settings");
    }
  }
  for (const [key, row] of Object.entries(LOCALIZED)) {
    assert.ok([8,11].includes(row.length) && row.every(Boolean), key);
  }
  const invariant = ["Buy Me a Coffee ✨", "https://github.com/user/repo", "2. DNS (DoH)"];
  for (const key of Object.values(EN_STATIC)) {
    assert.ok(invariant.includes(key) || LOCALIZED[key], key);
  }
  for (const item of EN_RICH) assert.ok(LOCALIZED[item.sel], item.sel);
  for (const item of GLOSSARY_TERMS) assert.ok(LOCALIZED[item.en], item.term);
  const calls = [];
  lastStatus = { eduroam_gaming_mode: false, social_media_crisis_mode: false, metrics: {} };
  applyConfigToUi = () => {};
  applyStatusToUi = st => {lastStatus = st;};
  toast = () => {};
  rpc = async (cmd, payload) => {
    calls.push({cmd,payload});
    if (cmd === "export_config") return {json:'{}'};
    if (cmd === "export_diag_archive") return {path:"report.txt"};
    if (cmd === "get_config") return {};
    const mode = quickModes.find(m => m[2] === cmd);
    if (mode) return {...lastStatus, [mode[1]]:payload.enabled};
  };
  for (const [id,field,command] of quickModes) {
    renderQuickModes(lastStatus);
    await Promise.all([get(id).click(), get(id).click()]);
    assert.equal(calls.filter(c => c.cmd === command).length, 1);
    assert.equal(get(id)["aria-checked"], "true");
  }
  get("issueNote").value = " test ";
  await get("markIssue").click();
  assert.equal(calls.at(-1).payload.note, "test");
  await get("exportArchive").click();
  assert.equal(get("archivePath").textContent, "report.txt");
  const target = {files: [{size: 2, text: async () => "{}"}]};
  await get("importFile").change({target});
  assert.equal(get("importJsonInput").value, "{}");
  refreshStatus = async () => {};
  await importConfig();
  assert.equal(calls.find(c => c.cmd === "import_config").payload.json, "{}");
  await exportConfig();
}
vm.runInContext(js.replace("\ninit();", "\nreturn (" + exerciseDashboard.toString() + ")();"), context).then(() => {
  assert.equal(download, "Sieve-config.json");
  console.log("Dashboard OK: languages, quick modes, issue marker, archive and JSON export");
});
