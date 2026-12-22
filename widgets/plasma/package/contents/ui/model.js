// What the Plasma widget shows for one result of `dcx widget`. No Qt in here, so `node --test`
// runs it (../../../model.test.mjs). Same rules as `dcx waybar`: a value is current only when its
// reading says so and the device is connected, unknown is a dash and never 0%, and a level word
// is never turned into a number. Every text is shown as plain text.

var LOW = 30;
var CRITICAL = 15;
var WORDS = { critical: 5, low: 20, normal: 55, high: 80, full: 100 };
var NOISE = {
    "noise-cancelling": "Noise cancelling", ambient: "Ambient", transparency: "Transparency",
    adaptive: "Adaptive", wind: "Wind", off: "Noise control off"
};
var KINDS = {
    mouse: "Mouse", keyboard: "Keyboard", headset: "Headset",
    "game-controller": "Game controller", tablet: "Tablet", stylus: "Stylus",
    speaker: "Speaker", phone: "Phone", headphones: "Headphones", earbuds: "Earbuds"
};

function blank(state, summary, message) {
    return { state: state, summary: summary, message: message, severity: "", icon: "battery", devices: [], note: "" };
}

function starting() {
    return blank("starting", "…", "Reading the batteries…");
}

// The shell command that waits for the next change. `rev` goes into a command line, so only the
// form `dcx widget` prints is let through.
function command(rev) {
    return "exec dcx widget --after " + (/^[0-9a-f]{16}$/.test(rev) ? rev : "0");
}

function clean(name) {
    return String(name).replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\u2066-\u2069]/g, " ").trim();
}

function has(table, key) {
    return Object.prototype.hasOwnProperty.call(table, key);
}

function charge(value) {
    if (!value)
        return null;
    var charging = value.charging === true;
    if (value.percent !== undefined) {
        var p = value.percent;
        if (!Number.isInteger(p) || p < 0 || p > 100)
            return null;
        return { text: p + "%", figure: p, percent: p, charging: charging };
    }
    if (!has(WORDS, value.level))
        return null;
    return { text: value.level, figure: WORDS[value.level], percent: null, charging: charging };
}

function part(raw, connected) {
    var reading = raw.reading || {};
    // Only the app could read it and it is not running: nothing to say, and no fault.
    if (reading.state === "unsupported" || reading.error === "app-not-running")
        return null;
    var label = ["left", "right", "case"].indexOf(raw.part) < 0 ? "" : raw.part;
    var c = charge(reading.value);
    var current = (reading.state === "live" || reading.state === "read") && connected;
    var old = reading.state === "stale" || reading.state === "live" || reading.state === "read";
    if (c && current)
        return { label: label, state: "current", charge: c, text: c.text + (c.charging ? " charging" : "") };
    if (c && old)
        return { label: label, state: "stale", charge: c, text: c.text + " (last known)" };
    return { label: label, state: "unknown", charge: null, text: "—" };
}

function device(raw) {
    var link = typeof raw.link === "string" ? raw.link : (raw.link || {}).state;
    var connected = link === undefined || link === "connected";
    var parts = (raw.parts || []).map(function (p) { return part(p, connected); })
        .filter(function (p) { return p !== null; });
    var noise = raw.noise;
    var mode = connected && noise && (noise.state === "live" || noise.state === "read")
        && has(NOISE, noise.value) ? NOISE[noise.value] : "";
    var lowest = null;
    [false, true].forEach(function (isCase) {
        parts.forEach(function (p) {
            if (p.state !== "current" || (p.label === "case") !== isCase)
                return;
            if (lowest === null || (lowest.isCase === isCase && p.charge.figure < lowest.charge.figure))
                lowest = { isCase: isCase, charge: p.charge };
        });
    });
    var line = parts.map(function (p) { return p.label ? p.label + " " + p.text : p.text; }).join(", ");
    return {
        name: clean(raw.name || "") || (has(KINDS, raw.kind) ? KINDS[raw.kind] : "Device"),
        line: line || "—",
        noise: mode,
        lowest: lowest ? lowest.charge : null,
        icon: raw.kind === "headphones" || raw.kind === "earbuds" ? "audio-headphones" : "battery",
        stale: parts.some(function (p) { return p.state === "stale"; }),
        severity: severity(lowest ? lowest.charge : null)
    };
}

function severity(c) {
    if (c === null)
        return "";
    return c.figure <= CRITICAL ? "critical" : c.figure <= LOW ? "low" : "";
}

// What to say when the list of the other devices is not complete (docs/json.md, `system`). Any state
// but "listed" counts, one this version does not know included.
function incomplete(system) {
    if (!system || system.state === "listed")
        return "";
    return clean(system.message || "") || "The other devices are not all read yet.";
}

function view(batteries) {
    if (!batteries || batteries.format !== 1 || !Array.isArray(batteries.devices))
        return blank("old", "—", "This widget cannot read what dcx printed. Update both.");
    var devices = batteries.devices.map(device);
    var note = incomplete(batteries.system);
    // Nothing listed because nothing could be read is not "no devices".
    if (devices.length === 0)
        return note ? blank("incomplete", "—", note) : blank("empty", "", "No devices with a battery");
    var urgent = null;
    devices.forEach(function (d) {
        if (d.lowest && (urgent === null || d.lowest.figure < urgent.lowest.figure))
            urgent = d;
    });
    // The device the panel speaks for: the lowest, else one with old values, else the first.
    var named = urgent || devices.find(function (d) { return d.stale; }) || devices[0];
    return {
        state: "ok",
        icon: named.icon,
        summary: urgent ? urgent.lowest.text + (urgent.lowest.charging ? " ⚡" : "") : "—",
        message: "",
        severity: urgent ? urgent.severity : "",
        devices: devices,
        note: note
    };
}

// What a finished `dcx widget` means: `ok`, the `rev` to wait from, and the view. A failed one
// keeps no earlier value.
function result(exitCode, stdout, stderr) {
    var why = clean(String(stderr || "").split("\n")[0]);
    if (exitCode === 127)
        return failed("missing", "dcx is not installed or not on the PATH.");
    if (exitCode === 2)
        return failed("old", "This dcx is too old for the widget. Update Device Center.");
    if (exitCode !== 0)
        return failed("unavailable", why || "Cannot read the batteries.");
    var out;
    try {
        out = JSON.parse(stdout);
    } catch (e) {
        return failed("unavailable", "dcx printed something unreadable.");
    }
    return { ok: true, rev: String(out.rev), view: view(out.batteries) };
}

function failed(state, message) {
    return { ok: false, rev: "0", view: blank(state, "—", message) };
}

// Milliseconds to wait before the next `dcx widget`. After a change there is nothing to wait for.
// One that ends at once again and again, or fails, is started less and less often, so a source
// that cannot settle never keeps the computer awake.
function nextDelay(ok, ranMs, previous) {
    if (!ok)
        return Math.min(Math.max(previous * 2, 30000), 900000);
    if (ranMs >= 5000)
        return 0;
    return Math.min(Math.max(previous * 2, 1000), 60000);
}
