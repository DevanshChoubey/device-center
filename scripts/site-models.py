#!/usr/bin/env python3
"""Makes site/models.js, the list behind "Does it work with mine?" on the website, from this repository's own data.

    python3 -B -I scripts/site-models.py            # write site/models.js
    python3 -B -I scripts/site-models.py --check    # say whether it is up to date, change nothing
    python3 -B -I scripts/site-models.py --counts   # how many per brand, to compare with the tables of README.md

Each model gets one of four states:

    tried    an owner tried it with this app (docs/confirmed.json; what was tried is the text of README.md)
    change   settings can be changed; no owner has tried that yet
    shown    the app shows something and changes nothing
    name     the app knows the name and nothing else

Where it comes from: headphones and headsets from the tables of docs/devices.md, with the names behind "the other 12 models"
from the lists in crates/dc-protocol; mice and keyboards from docs/input-id-audit.md, docs/popular-mice.md,
docs/research/input/rongyuan-models.md and the lists in crates/dc-protocol.

It never guesses. A row, a name or a number that it cannot read, or that does not fit the other source, ends it with an error
that says where. Then teach it the new form here, and add a test.
"""

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = "site/models.js"
PROTOCOL = "crates/dc-protocol/src"
STATES = ("name", "shown", "change", "tried")
HEAD = """\
// Made by scripts/site-models.py from the lists in this repository. Do not edit: run the script again.
// Brand, model, state (tried, change, shown, name), a limit such as the systems it works on, what was tried.
"""


class Unreadable(Exception):
    """Something in the sources is not in a form this script knows."""


def read(root, path):
    try:
        return (root / path).read_text(encoding="utf-8")
    except FileNotFoundError:
        raise Unreadable(f"{path}: not there") from None


def section(text, heading, path):
    """The lines below a heading, up to the next one of the same or a higher level."""
    level = len(heading) - len(heading.lstrip("#"))
    found = re.search(rf"^{re.escape(heading)}$", text, re.M)
    if not found:
        raise Unreadable(f"{path}: no heading '{heading}'")
    rest = text[found.end():]
    end = re.search(rf"^#{{1,{level}}} ", rest, re.M)
    return rest[: end.start()] if end else rest


def table(text, first, path):
    """The rows of the one table whose heading row starts with the cells `first`, as dictionaries."""
    lines = text.splitlines()

    def cells(line):
        return [c.strip() for c in line.strip().strip("|").split("|")]

    starts = [n for n, line in enumerate(lines) if line.startswith("|") and cells(line)[: len(first)] == list(first)]
    if len(starts) != 1:
        raise Unreadable(f"{path}: {len(starts)} tables that start with {' | '.join(first)}, expected one")
    head = cells(lines[starts[0]])
    rows = []
    for line in lines[starts[0] + 2:]:
        if not line.startswith("|"):
            break
        # An empty last cell must not be lost, so only one bar is taken from each end.
        row = [c.strip() for c in line.strip()[1:-1].split("|")]
        if len(row) != len(head):
            raise Unreadable(f"{path}: {len(row)} cells instead of {len(head)} in: {line}")
        rows.append(dict(zip(head, row)))
    if not rows:
        raise Unreadable(f"{path}: the table that starts with {' | '.join(first)} is empty")
    return rows


# --- Headphones, earbuds and gaming headsets: docs/devices.md -------------------------------------------------------

# Rows that stand for no model by name. The page has a sentence about them instead.
NO_MODEL = {
    ("Fast Pair (any maker)", "Fast Pair device"),
    ("Google", 'any other with the Maestro service (listed as "Pixel Buds")'),
}

# What the last column says, by state. Exactly one state has to fit.
SAYS = {
    "name": [
        r"named only: ",
        r"recognised only, nothing is read",
        r"no public source says how they talk",
    ],
    "shown": [
        r"change none\b",
        r"change nothing\b",
        r"none changed\b",
        r"read its battery only",
        r"(?:battery|batteries) and (?:firmware|earbud charging) only",
        r"; firmware only: ",
        r"; readings only: ",
        r"; batteries and charging; where the earbuds are",
    ],
    "change": [
        r"^the app and `dcx` change ",
        r"\bsettings in the app \(G\d+\)",
        r"\bchanged in the app \(G\d+\)",
        r"\bchanged in both",
        r"(?:noise control|noise cancelling|equalizer|equalizer preset|mono|multipoint|power off|level|modes?|off|gestures"
        r"|transparency|bass boost|low latency|detection|out|wind noise|voice prompts|game mode|Double Gold|settings) in the app \(G\d+\)",
        r"if the device reports it, noise control",
        r"what is refused is in the Samsung notes",
        r"what the model has of noise control\b.* in the app and `dcx`",
    ],
}

SYSTEMS = {
    ("Linux", "Windows", "macOS"): "",
    ("Linux", "Windows"): "Linux and Windows",
    ("Linux",): "Linux only",
}

# --- Gaming headsets with a USB dongle: every word of the last column has to be known.

HEADSET = "Gaming headset (USB dongle)"
BY_HAND = "with access you give yourself"
# What the row says of the systems: the marks it needs, and the limit on the page.
HEADSET_SYSTEMS = {
    "Linux and Windows": (("Linux", "Windows"), "Linux and Windows"),
    'Linux and Windows, with the switch of the base on "PC"': (("Linux", "Windows"), 'Linux and Windows, with the switch of the base on "PC"'),
    "Linux and Windows, but the Xbox dongle on Linux only where you gave yourself access to it, because we have no rule for it yet":
        (("Linux", "Windows"), f"Linux and Windows; the Xbox dongle on Linux only {BY_HAND}"),
    "Windows, and Linux only where you gave yourself access": (("Linux", "Windows"), f"Windows; Linux only {BY_HAND}"),
    "Windows, and Linux with the receiver 0552, else only where you gave yourself access":
        (("Linux", "Windows"), f"Windows; Linux with the receiver 0552, else only {BY_HAND}"),
    "Linux only (Windows: its usage page is not one of the maker's own, so it is not opened)": (("Linux",), "Linux only"),
}
# What a headset can have: only read, or changed as well.
HEADSET_READS = [
    "battery in words", "battery", "the batteries of both earbuds and the case", "game and chat balance", "balance (read)", "balance",
    "the volume limiter only read",
]
HEADSET_CHANGES = [
    "sidetone on or off", "sidetone", "power-off timer", "equalizer preset", "equalizer", "noise filter of the microphone",
    "noise control with ambient level", "noise control", "what it does when switched on", "voice prompts", "block Bluetooth calls",
    "light of the dongle", "power saving", "microphone level", "noise gate", "levels of the stream port", "game sound during a call",
    "function key", "stored sidetone gain", "light brightness", "single and double presses on each earbud",
]
# What else is said about one of these, and adds or takes nothing.
HEADSET_ASIDES = [
    r"no battery level", r"both read", r"which the headset tells by itself when it is switched on and when the level changes",
]
# Whole clauses that say nothing of what it has.
HEADSET_NOTES = [
    r"(?:on the Nova 7 and 7X )?we know of nobody who tried the changes", r"nobody tried them with the headset switched on", r"no timer",
    r"(?:with|over) the (?:Xbox dongle|PlayStation dongle|receivers 0583 and 0A49) nobody is known to have tried a change",
    r"read every five minutes", r"the same", r"a change lasts until the base loses power", r"the base does not say whether the headset is on",
    r"asked only once, because asking often breaks the radio link",
    r"changes only with receiver 0A64",
]
# A part that only one headset of the row has: how it starts, whose it is, and what the page adds for that one.
HEADSET_ONLY = {
    "on the V3 Pro also ": ("BlackShark V3 Pro", ""),
    "on the V3 also the ": ("BlackShark V3", ""),
    "with the newer receiver of the Barracuda (0584) also ": ("Barracuda", "; changes only with the newer receiver, 0584"),
}

# Lists of names in the code: the file, how a name stands there, and the brand's words before a model's name.
NAMES = {
    "Apple": ("airpods/models.rs", r'\bname: "([^"]+)"', ()),
    "Beats": ("airpods/models.rs", r'\bname: "([^"]+)"', ("Beats",)),
    "Apple and Beats": ("airpods/models.rs", r'\bname: "([^"]+)"', ("Beats",)),
    "Xiaomi": ("xiaomi/models.rs", r'(?:\b(?:plain|with|headphones)\(\s*|\bname: )"([^"]+)"', ()),
    "vivo": ("vivo/models.rs", r'(?:\b(?:run|listed)\(\s*|\bname: )"([^"]+)"', ("vivo", "iQOO")),
    "vivo and iQOO": ("vivo/models.rs", r'(?:\b(?:run|listed)\(\s*|\bname: )"([^"]+)"', ("vivo", "iQOO")),
    "Huawei": ("huawei/models.rs", r'(?:\b(?:named|honor)\(\s*|\bname: )"(HUAWEI [^"]+)"', ("HUAWEI",)),
    "Honor": ("huawei/models.rs", r'(?:\b(?:named|honor|honor_noise)\(\s*|\bname: )"(HONOR [^"]+)"', ("HONOR",)),
    "Jabra": ("jabra/models.rs", r'(?:\b(?:named|known|gaia|changes)\(\s*|\bname: )"(Jabra [^"]+)"', ("Jabra",)),
    "SOUNDPEATS and TRUEFREE": ("earbuds/models/soundpeats.rs", r'\b(?:peats|tried|truefree)\(&\["([^"]+)"', ("SOUNDPEATS", "TRUEFREE")),
    "EarFun": ("earbuds/models/earfun.rs", r'\bown\(&\["([^"]+)"', ("EarFun",)),
    "1MORE": ("earbuds/models/onemore.rs", r'\bonemore\(&\["([^"]+)"', ("1MORE",)),
    "Technics": ("earbuds/models/technics.rs", r'\btechnics\("([^"]+)"', ("Technics",)),
    "Moondrop": ("earbuds/models/moondrop.rs", r'\bmoondrop\("([^"]+)"', ("Moondrop",)),
    "Motorola": ("earbuds/models/motorola.rs", r'\bmoto\("([^"]+)"', ()),
    "QCY": ("earbuds/models/qcy.rs earbuds/models/qcy_items.rs", r'\b(?:qcy\(|items\(&\[)"([^"]+)"', ("QCY",)),
    "TOZO": ("earbuds/models/tozo.rs", r'\b(?:tozo|airoha)\("([^"]+)"', ("TOZO",)),
    "Baseus": ("earbuds/models/baseus.rs", r'\b(?:direct|wrapped)\(\s*&\[\s*"([^"]+)"', ("Baseus",)),
    "Shokz": ("earbuds/models/shokz.rs", r'\bshokz\(\s*&\[\s*"([^"]+)"', ()),
    "Skullcandy": ("earbuds/models/skullcandy.rs", r'\bskullcandy\(&\["([^"]+)"', ()),
    "Edifier": ("edifier/catalog.rs", r'\b(?:headphones|earbuds)\(\s*"([^"]+)"', ()),
    "Cambridge Audio": ("cambridge/models.rs", r'"(Melomania [^"]+)"', ("Melomania",)),
    "Sennheiser": ("sennheiser/models.rs", r'"([^"]+)"', ()),
    "Bose": ("bose/models.rs", r'"([^"]+)"', ()),
}
# Brands with fewer models than a list that was read right has otherwise.
FEWEST = {"Skullcandy": 2}
# Brands whose file has more than its models in quotes: good for checking a name, not for "the other ones".
NOT_WHOLE = {"Cambridge Audio", "Sennheiser", "Bose"}

# Cells that no rule can take apart. A change of one is an error, so this list cannot go stale unseen.
CELLS = {
    ("Apple", "5th Gen (both cases)"): ["AirPods 5th Gen", "AirPods 5th Gen with Wireless Charging Case"],
    ("Cambridge Audio", "M100 (T100)"): ["Melomania M100"],
    ("Bose", "QuietComfort Earbuds (2020)"): ["QuietComfort Earbuds"],
    ("SteelSeries", "Arctis Nova 7 and 7X (first firmware)"): ["Arctis Nova 7 (first firmware)", "Arctis Nova 7X (first firmware)"],
    ("SteelSeries", "Arctis Nova 7 and 7X (newer firmware)"): ["Arctis Nova 7 (newer firmware)", "Arctis Nova 7X (newer firmware)"],
    ("SteelSeries", "Arctis Nova 5 and 5X"): ["Arctis Nova 5", "Arctis Nova 5X"],
    ("SteelSeries", "Arctis 7P+ and 7X+"): ["Arctis 7P+", "Arctis 7X+"],
    ("SteelSeries", "Arctis Nova 3P and 3X Wireless"): ["Arctis Nova 3P Wireless", "Arctis Nova 3X Wireless"],
    ("Razer", "V3"): ["BlackShark V3"],
    ("Edifier", 'X5 Pro (listed as "Edifier headphones or earbuds")'): ["X5 Pro"],
}
# Names that the page writes otherwise than the code.
SHOWN_AS = {
    ("Cambridge Audio", "Melomania M100"): "Melomania M100 (T100)",
    ("Bose", "QuietComfort Earbuds"): "QuietComfort Earbuds (2020)",
}
# Not models of their own: one model with another name on the box.
KNOWN_TOO = {"Edifier": ["X5 Pro"]}


def state_of(brand, text, where):
    if not text:
        if brand == "Sony":  # The notes under the table say it for all of them: supported, not tried.
            return "change"
        raise Unreadable(f"{where}: the last column is empty")
    fits = [state for state, forms in SAYS.items() if any(re.search(form, text) for form in forms)]
    # "changed ...; shown only: ..." and the like name the state twice, which the forms above avoid. Two that fit is a doubt.
    if len(fits) != 1:
        raise Unreadable(f"{where}: {'no state fits' if not fits else ' and '.join(fits) + ' both fit'}: {text}")
    return fits[0]


def headset_has(text, where):
    """Whether a list such as "battery, sidetone and power-off timer" has something that can be changed."""
    changes, rest = False, text
    while rest:
        known = [w for w in HEADSET_READS + HEADSET_CHANGES if re.match(rf"{re.escape(w)}(?=, | and |$)", rest)]
        if known:
            word = max(known, key=len)
            changes |= word in HEADSET_CHANGES
        else:
            aside = next((m for m in (re.match(rf"(?:{a})(?=, |$)", rest) for a in HEADSET_ASIDES) if m), None)
            if aside is None:
                raise Unreadable(f"{where}: not known what this is: {rest}")
            word = aside[0]
        rest = re.sub(r"^(?:, | and )", "", rest[len(word):])
    return changes


def headsets(names, text, systems, where):
    """State and limit of each headset of a row. Every clause has to be one that is known."""
    said = re.fullmatch(r"not tested on hardware by us; (.*) \(\[headset-id-audit\.md\]\(headset-id-audit\.md\)\)", text)
    if not said:
        raise Unreadable(f"{where}: not in the form of a headset with a dongle: {text}")
    on, *clauses = said[1].split("; ")
    if on not in HEADSET_SYSTEMS:
        raise Unreadable(f"{where}: these systems are not known: {on}")
    marks, limit = HEADSET_SYSTEMS[on]
    if marks != systems:
        raise Unreadable(f"{where}: the systems of the row are {', '.join(systems)}, and it says: {on}")
    lists = [c for c in clauses if not any(re.fullmatch(note, c) for note in HEADSET_NOTES)]
    if len(lists) != 1:
        raise Unreadable(f"{where}: {len(lists)} clauses say what it has, expected one: {lists}")
    if "changes only with receiver 0A64" in clauses:
        limit += "; changes only with receiver 0A64"
    whole, only = lists[0], {}
    for start, (name, adds) in HEADSET_ONLY.items():
        if f", {start}" in whole:
            whole, part = whole.split(f", {start}")
            if name not in names:
                raise Unreadable(f"{where}: '{start}' is about {name}, which is not in the row")
            only[name] = (headset_has(part, where), adds)
    changes = headset_has(whole, where)
    out = {}
    for name in names:
        more, adds = only.get(name, (False, ""))
        out[name] = ("change" if changes or more else "shown", limit + adds)
    return out


def names_in_code(root, brand):
    path, form, _ = NAMES[brand]
    text = "\n".join(read(root, f"{PROTOCOL}/{one}") for one in path.split()).split("#[cfg(test)]")[0]
    text = re.sub(r"^\s*//.*$", "", text, flags=re.M)
    found = list(dict.fromkeys(re.findall(form, text))) + KNOWN_TOO.get(brand, [])
    if len(found) < FEWEST.get(brand, 3):
        raise Unreadable(f"{PROTOCOL}/{path}: found {len(found)} names")
    return found


def take_apart(cell, brand, known, where):
    """The models of a cell such as "Redmi Buds 4, 4 Active; Xiaomi Buds 3", each by its whole name in the code."""
    parts = [p.strip() for p in re.split(r"[,;]", cell)]
    if known is None:
        # No list to check against: a cell with one name is that name. With more, each must be a whole name.
        out = []
        for part in parts:
            special = CELLS.get((brand, part))
            if special is None and re.search(r"\band\b|\bother\b|[\[\]]", part):
                raise Unreadable(f"{where}: cannot take apart: {part}")
            out += special or [part]
        return out
    out, last = [], ""
    for part in parts:
        special = CELLS.get((brand, part))
        if special:
            out += special
            last = special[-1]
            continue
        words = last.split()
        before = [" ".join(words[:n]) for n in range(len(words), -1, -1)] + list(NAMES[brand][2])
        whole = next((w for w in (f"{b} {part}".strip() for b in before) if w in known), None)
        if whole is None:
            # Cells and code differ in one space: "Xiaomi Open Wear" and "Xiaomi OpenWear".
            raise Unreadable(f"{where}: '{part}' is not a name in {NAMES[brand][0]}")
        out.append(whole)
        last = whole
    if len(set(out)) != len(out):
        raise Unreadable(f"{where}: a name is there twice: {cell}")
    return out


def headphones(root):
    path = "docs/devices.md"
    text = read(root, path)
    rows = table(text, ("Class", "Brand", "Model", "Linux"), path)
    said, others, out = {}, [], []
    for row in rows:
        brand, cell = row["Brand"], row["Model"].replace("`", "")
        where = f"{path}, {brand} {cell}"
        if (brand, cell) in NO_MODEL:
            continue
        marks = {s: row[s] for s in ("Linux", "Windows", "macOS")}
        if set(marks.values()) - {"✅", "🟡", "—"}:
            raise Unreadable(f"{where}: a mark that is not one of the three: {marks}")
        on = tuple(s for s, m in marks.items() if m != "—")
        if row["Class"] == HEADSET and "✅" not in marks.values():
            for name, (state, limit) in headsets(take_apart(cell, brand, None, where), row["What was checked"], on, where).items():
                said.setdefault(brand, set()).add(name)
                out.append((brand, name, state, limit))
            continue
        systems = SYSTEMS.get(on)
        if systems is None:
            raise Unreadable(f"{where}: these systems were not expected: {marks}")
        state = "tried" if "✅" in marks.values() else state_of(brand, row["What was checked"], where)
        other = re.match(r"(?:the other )?(\d+)(?: other)? (?:models|Xiaomi and Redmi earbuds) \(\[[\w-]+\.md\]\([\w-]+\.md\)\)$", cell)
        if other:
            others.append((brand, int(other[1]), state, systems, where))
            continue
        known = names_in_code(root, brand) if brand in NAMES else None
        for name in take_apart(cell, brand, known, where):
            said.setdefault(NAMES[brand][0] if brand in NAMES else brand, set()).add(name)
            out.append((brand, name, state, systems))
    for brand, count, state, systems, where in others:
        if brand not in NAMES or brand in NOT_WHOLE:
            raise Unreadable(f"{where}: no list of the names behind it")
        left = [n for n in names_in_code(root, brand) if n not in said.get(NAMES[brand][0], ())]
        if len(left) != count:
            raise Unreadable(f"{where}: {len(left)} names are left in {NAMES[brand][0]}: {', '.join(left)}")
        out += [(brand, name, state, systems) for name in left]
        said.setdefault(NAMES[brand][0], set()).update(left)
    # Whatever the code names must have a row.
    for brand in NAMES.keys() - NOT_WHOLE:
        missing = set(names_in_code(root, brand)) - said.get(NAMES[brand][0], set())
        if missing:
            raise Unreadable(f"{path}: no row for {', '.join(sorted(missing))} ({brand})")
    out = [branded(*entry) for entry in out] + nothing(text, path)
    names = [f"{brand} {name}".lower() for brand, name, *_ in out]
    twice = sorted({n for n in names if names.count(n) > 1})
    if twice:
        raise Unreadable(f"{path}: there twice: {', '.join(twice)}")
    return out


def branded(brand, name, state, systems):
    """The maker's name is said once: in the brand, not again in the model."""
    name = SHOWN_AS.get((brand, name), name)
    if brand in ("Apple", "Beats", "Apple and Beats"):
        brand = "Beats" if "beats" in name.lower() else "Apple"
    elif brand == "Xiaomi" and name.startswith("Redmi "):
        brand = "Redmi"
    elif brand in ("vivo", "vivo and iQOO", "SOUNDPEATS and TRUEFREE"):
        brand = name.split()[0]
    elif brand == "Realme":
        brand = "realme"
    for maker in (brand, brand.upper()):
        name = name.removeprefix(f"{maker} ")
    return brand, name, state, systems


def nothing(text, path):
    """Nothing and CMF have a table of their own, by setting."""
    part = section(text, "## Nothing and CMF", path)
    if "Low latency mode can be changed on every model." not in part:
        raise Unreadable(f"{path}, Nothing and CMF: the sentence about low latency is not as expected")
    out = []
    for row in table(part, ("Class", "Model", "Ids"), path):
        name = row["Model"]
        where = f"{path}, Nothing and CMF, {name}"
        noise, ear, latency = row["Noise control"], row["In-ear"], row["Low latency"]
        if not (noise in ("disabled", "none") or re.fullmatch(r"(high, |mid, |low, |adaptive, |on, )+transparency, off", noise)):
            raise Unreadable(f"{where}: noise control: {noise}")
        if {ear, latency} - {"yes", "—", "disabled"}:
            raise Unreadable(f"{where}: in-ear {ear}, low latency {latency}")
        changes = "transparency" in noise or ear == "yes" or latency == "yes"
        if not changes:
            raise Unreadable(f"{where}: cannot tell whether anything can be changed")
        out.append((name, "change"))
    result = []
    for name, state in out:
        maker = name.split()[0] if name.split()[0] in ("Nothing", "CMF") else "Nothing and CMF"
        result.append((maker, name.removeprefix(f"{maker} "), state, ""))
    return result


# --- Mice and keyboards ----------------------------------------------------------------------------------------------

AUDIT = "docs/input-id-audit.md"
STR = r'"(?P<text>[^"]+)"|(?P<const>[A-Z][A-Z0-9_]*)'


def rust_table(root, path, start, calls):
    """Product id and name of each entry of a Rust list. Every line that has an id must have been understood."""
    text = re.sub(r"//.*$", "", read(root, f"{PROTOCOL}/{path}").split("#[cfg(test)]")[0], flags=re.M)
    consts = dict(re.findall(r'^const (\w+): &str = "([^"]+)";', text, re.M))
    if start not in text:
        raise Unreadable(f"{path}: no '{start}'")
    body = text.split(start, 1)[1].split("\n];", 1)[0]
    out = []
    for found in re.finditer(rf"\b(?:{calls})\(\s*(0x[0-9A-Fa-f]{{4}}),\s*(?:{STR})", body):
        name = found["text"] or consts.get(found["const"])
        if name is None:
            raise Unreadable(f"{path}: the name {found['const']} is not in the file")
        out.append((int(found[1], 16), name))
    entries = len(re.findall(rf"\b(?:{calls})\(", body))
    if entries != len(out) or not out:
        raise Unreadable(f"{path}: read {len(out)} of {entries} entries")
    return out


def razer(root):
    names = []
    for path in ("mice", "wired", "keyboards"):
        names += rust_table(root, f"input/razer/{path}.rs", "pub static MODELS: &[Model] = &[", "mouse|device|keyboard")
    path = f"{PROTOCOL}/input/razer/has.rs"
    text = re.sub(r"//.*$", "", read(root, path), flags=re.M)
    changed, only_read = set(), set()
    entries = re.split(r"\bHas::new\(", text)[1:]
    for entry in entries:
        ids = re.match(r"&\[((?:0x[0-9A-F]{4}(?:, )?)+)\]", entry)
        if not ids:
            raise Unreadable(f"{path}: an entry without ids: {entry[:60]!r}")
        ids = {int(i, 16) for i in ids[1].split(", ")}
        if re.search(r"\.(?:change|untried|lights)\(", entry):
            changed |= ids
        elif ".read(" in entry:
            only_read |= ids
        else:
            raise Unreadable(f"{path}: nothing is read or changed in: {entry[:60]!r}")
    unknown = (changed | only_read) - {i for i, _ in names}
    if unknown:
        raise Unreadable(f"{path}: ids without a name: {', '.join(f'{i:04X}' for i in sorted(unknown))}")
    return [("Razer", name, "change" if i in changed else "shown", "") for i, name in names if not name.endswith(" Dongle")]


def steelseries(root):
    path = "input/steelseries/models.rs"
    text = read(root, f"{PROTOCOL}/{path}")
    apex = re.search(r"pub(?:\(\w+\))? const PRODUCT: u16 = (0x[0-9A-F]{4});", read(root, f"{PROTOCOL}/input/steelseries/apex.rs"))
    if not apex:
        raise Unreadable("input/steelseries/apex.rs: no product id")
    body = re.sub(r"//.*$", "", text, flags=re.M).split("pub static MODELS: &[Model] = &[")[-1].split("\n];")[0]
    third = re.search(r"pub(?:\(\w+\))? const GEN_3: u16 = (0x[0-9A-F]{4});", read(root, f"{PROTOCOL}/input/steelseries/apex.rs"))
    body = body.replace("apex::PRODUCT", apex[1]).replace("apex::GEN_3", third[1] if third else "apex::GEN_3")
    names = [(int(i, 16), n) for i, n in re.findall(r'\b(?:receiver|cable|model|keyboard|analog|rival_5)\(\s*(0x[0-9A-F]{4}),\s*"([^"]+)"', body)]
    if not names or len(names) != len(re.findall(r"\b(?:receiver|cable|model|keyboard|analog|rival_5)\(", body)):
        raise Unreadable(f"{path}: not every entry could be read")
    states = {}
    for row in table(section(read(root, AUDIT), "## SteelSeries", AUDIT), ("USB ids (receiver, cable)", "Model"), AUDIT):
        settings = row["Settings"]
        if settings == "none":
            state = "shown"
        elif "**changed" in settings:
            state = "change"
        else:
            raise Unreadable(f"{AUDIT}, SteelSeries {row['Model']}: settings: {settings}")
        for i in re.findall(r"\b[0-9A-F]{4}\b", row["USB ids (receiver, cable)"]):
            states[int(i, 16)] = state
    missing = {i for i, _ in names} ^ states.keys()
    if missing:
        raise Unreadable(f"{AUDIT}, SteelSeries: not in both the table and {path}: {', '.join(f'{i:04X}' for i in sorted(missing))}")
    return [("SteelSeries", name, states[i], "") for i, name in names]


def corsair(root):
    text = read(root, AUDIT)
    wireless = section(text, "## Corsair", AUDIT)
    section(wireless, "### Settings, read only over a receiver", AUDIT)
    wired = section(text, '## Corsair wired mice without a battery ("NXP")', AUDIT)
    if "**What can be changed:** the DPI stages" not in wired:
        raise Unreadable(f"{AUDIT}, Corsair wired mice: it does not say any more that the DPI stages can be changed")
    products = table(section(wireless, "### Product ids", AUDIT), ("Id", "Name"), AUDIT)
    in_code = dict(re.findall(r'0x([0-9A-F]{4}) => \("Corsair ([^"]+)"', read(root, f"{PROTOCOL}/input/corsair/products.rs")))
    if in_code != {row["Id"]: row["Name"] for row in products}:
        raise Unreadable(f"{AUDIT}, Corsair, Product ids: not the same as in input/corsair/products.rs")
    cable = table(section(wireless, "### Cabled settings", AUDIT), ("Id", "Setting access"), AUDIT)
    limits = {row["Id"]: row["Setting access"] for row in cable}
    if limits.keys() - in_code.keys() or len(limits) != len(cable):
        raise Unreadable(f"{AUDIT}, Corsair, Cabled settings: unknown or duplicate product id")
    out = [
        ("Corsair", row["Name"], "change", limits[row["Id"]]) if row["Id"] in limits
        else ("Corsair", row["Name"], "shown", "")
        for row in products
    ]
    return out + [("Corsair", row["Model"], "change", "") for row in table(wired, ("USB id", "Model"), AUDIT)]


DEPENDS = "What can be changed depends on what the device says it has"


def logitech(root):
    path = "docs/popular-mice.md"
    names = rust_table(root, "input/logitech/models.rs", "pub static MODELS: &[Model] = &[",
                       "receiver|mouse|on_second|model|bluetooth")
    text = read(root, f"{PROTOCOL}/input/logitech/models.rs")
    bluetooth = {int(i, 16) for i in re.findall(r"\bbluetooth\((0x[0-9A-F]{4})", text)}
    out = [("Logitech", name, "change", f"{DEPENDS}. Over Bluetooth on Linux and Windows only" if i in bluetooth else DEPENDS)
           for i, name in names if not name.endswith(" receiver")]
    # More mice at a receiver, which the code knows by what they say themselves.
    by_name = {}
    for row in table(section(read(root, path), "## Logitech", path), ("Mouse, connection",), path):
        name = re.match(r"(G[^,(]*?)(?:,| \()", row["Mouse, connection"])
        can = re.match(r"(?:\*\*)?(yes|read|no)\b", row["DPI, stages"])
        if not name or not can:
            raise Unreadable(f"{path}, Logitech: {row['Mouse, connection']} | {row['DPI, stages']}")
        by_name.setdefault(name[1], set()).add(can[1])
    for name, cans in by_name.items():
        out.append(("Logitech", name, "change" if "yes" in cans else "shown" if "read" in cans else "name", DEPENDS))
    return out


# The makers of mice that the table has without one: docs/devices.md, "Mice on the same hardware", and docs/input-id-audit.md.
MICE_BY = {"R2": "Attack Shark", "R3": "Attack Shark"}
UNNAMED = "Mouse, maker not listed"


def rongyuan(root):
    path = "docs/research/input/rongyuan-models.md"
    text = read(root, path)
    out, seen = [], set()
    for heading in ("## Newer keyboards", "## Older keyboards", "## Mice"):
        for row in table(section(text, heading, path), ("Model",), path):
            found = re.fullmatch(r"(\d+) (\S.*)", row["Model"])
            if not found:
                raise Unreadable(f"{path}: {row['Model']}")
            seen.add(int(found[1]))
            settings = [v for k, v in row.items() if k not in ("Model", "Seen", "Sensor")]
            if any(not v for v in settings):
                raise Unreadable(f"{path}, {row['Model']}: an empty cell")
            state = "shown" if all(v == "-" for v in settings) else "change"
            if heading == "## Mice":
                name = found[2]
                maker = "AJAZZ" if re.match(r"AJ\d", name) else MICE_BY.get(name)
                maker = maker or ("KYSONA" if name.startswith("KYSONA ") else UNNAMED)
                out.append((maker, name.removeprefix(f"{maker} "), state, ""))
            else:
                out.append((*maker_of(found[2]), state, ""))
    names = re.findall(r'^    \((\d+), "([^"]+)"\),', read(root, f"{PROTOCOL}/input/rongyuan/names.rs"), re.M)
    if len(names) < 50:
        raise Unreadable(f"{PROTOCOL}/input/rongyuan/names.rs: found {len(names)} names")
    out += [(*maker_of(name), "shown", "") for i, name in names if int(i) not in seen]
    return out


def maker_of(name):
    for maker in ("Attack Shark", "Keydous", "KiiBoom"):
        if name.startswith(f"{maker} "):
            return maker, name.removeprefix(f"{maker} ")
    maker, _, model = name.partition(" ")
    return (maker, model) if model else ("RongYuan", name)


# --- What owners tried -----------------------------------------------------------------------------------------------


def tried(root):
    """What an owner tried, by the name in docs/confirmed.json, in the words of README.md."""
    path = "README.md"
    part = section(read(root, path), "## Does it work with mine?", path)
    if "**Tried by an owner with this app**, all on Linux:" not in part:
        raise Unreadable(f"{path}: the sentence before the table of tried devices is not as expected")
    said = {row["Device"]: row["What was tried"] for row in table(part, ("Device", "What was tried"), path)}
    models = json.loads(read(root, "docs/confirmed.json"))["models"]
    out = {}
    for model in models:
        name = model["model"]
        if model["systems"] != ["Linux"]:
            raise Unreadable(f"docs/confirmed.json, {name}: tried on {model['systems']}; the page says that it was Linux only")
        row = [d for d in said if d == name or d.startswith(f"{name}, by ")]
        if len(row) != 1:
            raise Unreadable(f"{path}: {name} is in docs/confirmed.json and not in the table of tried devices")
        out[name] = plain(said.pop(row[0]), row[0].removeprefix(name).lstrip(", "))
    if said:
        raise Unreadable(f"docs/confirmed.json: not there, but in README.md: {', '.join(said)}")
    return out


def plain(text, how):
    text = re.sub(r"[*`]", "", text).strip().rstrip(".")
    if text.startswith("The same, but not"):
        text = text.replace("The same, but", "Every feature the app had on 2026-12-07, but", 1)
    if "[" in text or "|" in text:
        raise Unreadable(f"README.md: a link in the table of tried devices: {text}")
    return f"{how[0].upper()}{how[1:]}: {text[0].lower()}{text[1:]}." if how else f"{text}."


def models(root):
    found = {}
    order = []
    for brand, name, state, systems in (
        headphones(root) + razer(root) + logitech(root) + steelseries(root) + corsair(root) + rongyuan(root)
    ):
        if state not in STATES or not brand or not name:
            raise Unreadable(f"{brand} {name}: {state}")
        # Receiver and cable, or two versions of one name: the entry says what the better known one can do, and the page
        # says that versions can differ.
        key = (brand.lower(), name.lower())
        if key not in found:
            order.append(key)
            found[key] = [brand, name, state, systems]
            continue
        before = found[key]
        if STATES.index(state) > STATES.index(before[2]):
            before[2] = state
        # A limit of one of the two is not one of both. The shorter one says less.
        before[3] = min(before[3], systems, key=len)
    by_owners = tried(root)
    out = []
    whole = {f"{b} {n}".lower(): (b, n) for b, n in ((found[k][0], found[k][1]) for k in order)}
    for name, what in by_owners.items():
        entry = whole.get(name.lower())
        if entry is None:
            raise Unreadable(f"docs/confirmed.json: {name} is in none of the lists")
        found[tuple(p.lower() for p in entry)][2:] = ["tried", "", what]
    for key in order:
        entry = found[key]
        if entry[2] == "tried" and len(entry) != 5:
            raise Unreadable(f"docs/devices.md: {entry[0]} {entry[1]} is marked as tried and not in docs/confirmed.json")
        out.append(entry)
    return sorted(out, key=lambda e: (e[0].lower(), natural(e[1])))


def natural(text):
    return [(0, int(p), "") if p.isdigit() else (1, 0, p) for p in re.split(r"(\d+)", text.lower()) if p]


def javascript(entries):
    lines = []
    for entry in entries:
        entry = list(entry)
        while not entry[-1]:
            entry.pop()
        lines.append(json.dumps(entry, ensure_ascii=False, separators=(",", ":")))
    return HEAD + "window.siteModels = [\n" + ",\n".join(lines) + "\n];\n"


def main(argv=None, root=ROOT):
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    kind = parser.add_mutually_exclusive_group()
    kind.add_argument("--check", action="store_true", help="only say whether site/models.js is up to date")
    kind.add_argument("--counts", action="store_true", help="print how many of each state every brand has")
    args = parser.parse_args(argv)
    try:
        entries = models(root)
    except Unreadable as error:
        print(f"site-models: {error}", file=sys.stderr)
        return 2
    if args.counts:
        for brand in dict.fromkeys(e[0] for e in entries):
            counts = [sum(e[0] == brand and e[2] == s for e in entries) for s in reversed(STATES)]
            print(brand, sum(counts), *(f"{s} {n}" for s, n in zip(reversed(STATES), counts) if n), sep="\t")
        return 0
    text = javascript(entries)
    out = root / OUT
    if args.check:
        if not out.exists() or out.read_text(encoding="utf-8") != text:
            print(f"site-models: {OUT} is not up to date. Run: python3 -B -I scripts/site-models.py", file=sys.stderr)
            return 1
        return 0
    out.write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
