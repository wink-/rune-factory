// Optional DOM smoke test for this checkout's freshly generated, trusted guide.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const { JSDOM } = require("../build/gallery-test/node_modules/jsdom");

test("offline guide filters Rust, switches scenes and offers a clipboard fallback", async (t) => {
  const file = path.join(__dirname, "../templates/desktop-app/build/gallery.html");
  const { window } = new JSDOM(fs.readFileSync(file, "utf8"), {
    url: "file:///gallery.html",
    runScripts: "dangerously",
  });
  t.after(() => window.close());
  const element = id => window.document.getElementById(id);
  const data = JSON.parse(element("catalog").textContent);
  function query(value) {
    element("search").value = value;
    element("search").dispatchEvent(new window.Event("input"));
    return [...element("items").children];
  }

  assert.equal(query("on_sort table")[0].textContent, "Import history");
  assert(!query("table").some(b => b.textContent === "Search and saved notes"));
  assert.equal(query("empty TextInput")[0].textContent, "Search and saved notes");
  assert.equal(query("no-such-keyword").length, 0);
  query("Combobox")[0].click();
  assert.equal(window.location.hash, "#preferences");
  assert.equal(query("").length, data.samples.length);

  for (const sample of data.samples) {
    const choice = [...element("items").children].find(b => b.textContent === sample.title);
    choice.click();
    assert.equal(element("heading").textContent, sample.title);
    assert.equal(element("code").textContent, sample.code);
    for (const scene of sample.scenes) {
      const button = [...element("scenes").children].find(b => b.textContent === scene);
      button.click();
      assert.equal(button.getAttribute("aria-pressed"), "true");
      assert.equal(element("preview").src, "data:image/png;base64," + data.images[scene]);
      assert(element("summary").textContent.includes("checked controls"));
      assert(element("layout").textContent.length > 10);
    }
  }

  await element("copy").onclick();
  assert.equal(window.getSelection().toString(), element("code").textContent);
  let copied;
  window.navigator.clipboard = { writeText: async text => { copied = text; } };
  await element("copy").onclick();
  assert.equal(copied, element("code").textContent);
});
