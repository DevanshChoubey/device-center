// `node --test widgets/plasma/model.test.mjs`: the Plasma widget's logic on the recorded samples
// of `dcx batteries --watch --passive --json`. Expected values are written by hand from our rules A1 and A2
// and the 30% and 15% marks of design/mock/NOTES.md.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const here = new URL(".", import.meta.url);
const model = vm.createContext({});
vm.runInContext(readFileSync(new URL("package/contents/ui/model.js", here), "utf8"), model);
const sample = (name) => JSON.parse(readFileSync(
    new URL(`../../crates/dc-cli/tests/fixtures/batteries/${name}.jsonl`, here), "utf8"));
// Objects from the other context compare by their JSON.
const plain = (v) => JSON.parse(JSON.stringify(v));
const view = (name) => plain(model.view(sample(name)));

test("the panel shows the lowest current level", () => {
    const v = view("mixed");
    assert.equal(v.summary, "low");
    assert.equal(v.severity, "low");
    assert.deepEqual(v.devices.map((d) => [d.name, d.line, d.noise]), [
        ["Studio Buds", "left 80%, right 72%, case 45% charging", "Noise cancelling"],
        ["Desk Mouse", "low", ""],
        ["Old Keyboard", "—", ""],
    ]);
});

test("stale and unknown values are never current", () => {
    const stale = view("stale");
    assert.equal(stale.summary, "—");
    assert.equal(stale.devices[0].line, "left 80% (last known), right 72% (last known), case —");
    assert.equal(stale.devices[0].noise, "");
    const unknown = view("unknown");
    assert.equal(unknown.summary, "—");
    assert.ok(!JSON.stringify(unknown).includes("0%"));
});

test("critical, charging, empty and many", () => {
    assert.deepEqual([view("critical").summary, view("critical").severity], ["9%", "critical"]);
    assert.equal(view("charging").summary, "55% ⚡");
    assert.deepEqual([view("none").state, view("none").summary], ["empty", ""]);
    assert.equal(view("many").devices.length, 15);
});

test("a name is one line of plain text, markup left as typed", () => {
    const name = view("markup").devices[0].name;
    assert.ok(name.startsWith('Pad <b>&amp; "One"</b> '), name);
    assert.ok(!name.includes("\n"));
});

test("a failed dcx keeps no earlier value", () => {
    for (const [code, state] of [[127, "missing"], [2, "old"], [1, "unavailable"]]) {
        const r = plain(model.result(code, "", "Device Center was closed. Try again.\n"));
        assert.deepEqual([r.ok, r.rev, r.view.state, r.view.devices], [false, "0", state, []]);
    }
    assert.equal(model.result(0, "not json", "").view.state, "unavailable");
    assert.equal(model.view({ format: 2, devices: [] }).state, "old");
});

test("a finished dcx gives the next rev and the view", () => {
    const out = JSON.stringify({ rev: "0123456789abcdef", batteries: sample("charging") });
    const r = model.result(0, out, "");
    assert.equal(r.rev, "0123456789abcdef");
    assert.equal(r.view.state, "ok");
});

test("only a rev goes into the command line", () => {
    assert.equal(model.command("0123456789abcdef"), "exec dcx widget --after 0123456789abcdef");
    assert.equal(model.command("$(reboot)"), "exec dcx widget --after 0");
});

test("restarts slow down when dcx fails or cannot settle", () => {
    assert.equal(model.nextDelay(true, 60000, 8000), 0);
    assert.equal(model.nextDelay(true, 100, 0), 1000);
    assert.equal(model.nextDelay(true, 100, 1000), 2000);
    assert.equal(model.nextDelay(true, 100, 60000), 60000);
    assert.equal(model.nextDelay(false, 100, 0), 30000);
    assert.equal(model.nextDelay(false, 100, 900000), 900000);
});

test("the producer's sample is read", () => {
    const v = plain(model.view(JSON.parse(readFileSync(
        new URL("../../crates/dc-api/tests/fixtures/batteries_sample.json", here), "utf8"))));
    assert.equal(v.summary, "low");
    assert.equal(v.devices.length, 7);
    assert.equal(v.devices[0].noise, "Noise cancelling");
    assert.equal(v.devices[5].line, "48% (last known)");
});

test("without the app the system's figure is shown, and nothing is a fault", () => {
    const v = view("passive");
    assert.deepEqual([v.state, v.summary, v.severity, v.message], ["ok", "60%", "", ""]);
    assert.deepEqual(v.devices.map((d) => [d.line, d.noise]), [["60%", ""], ["—", ""]]);
});

test("a lost device is never current, and an unknown noise word is left out", () => {
    assert.deepEqual([view("lost").summary, view("lost").devices[0].line], ["—", "10% (last known)"]);
    assert.equal(view("odd-noise").devices[0].noise, "");
    assert.equal(view("odd-noise").summary, "55% ⚡");
});

test("an incomplete list says so, and is never no devices", () => {
    const why = "The batteries of other wireless devices cannot be read: the system's battery service "
        + "(UPower) is not installed or not running.";
    assert.deepEqual([view("no-service").summary, view("no-service").note], ["55% ⚡", why]);
    const none = view("no-service-none");
    assert.deepEqual([none.state, none.summary, none.message], ["incomplete", "—", why]);
    assert.equal(view("charging").note, "");
    const later = sample("charging");
    later.system = { state: "half-listed" };
    assert.notEqual(plain(model.view(later)).note, "");
});

test("the panel icon is headphones only when headphones or earbuds are shown", () => {
    // The lowest of "mixed" is a mouse; the others name their one device.
    assert.equal(view("mixed").icon, "battery");
    assert.equal(view("stale").icon, "audio-headphones");
    assert.equal(view("charging").icon, "audio-headphones");
    assert.equal(view("critical").icon, "battery"); // a headset on a dongle
    assert.equal(view("none").icon, "battery");
    const buds = sample("mixed");
    buds.devices.splice(1);
    assert.equal(model.view(buds).icon, "audio-headphones");
    assert.equal(model.result(127, "", "").view.icon, "battery");
});
