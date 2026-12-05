# Sennheiser message audit

Every message the Sennheiser port sends or reads, checked against a second source. Written 2026-12-05. The lists are
in `crates/dc-protocol/src/sennheiser/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests check
it.

**Result.** Eight commands are sent, with eleven payloads. Six models are recognised from the model id they report,
and their batteries are read. On the Momentum 4 Wireless, noise cancelling, adaptive noise cancelling and anti-wind
are read, and noise cancelling and adaptive noise cancelling are changed in `dcx`. Everything else BudsLink supports
is left out, because no second source saw it on a real device. The owner has tested none of this.

## Facts only

BudsLink's Sennheiser ids trace to a file taken out of Sennheiser's app and published in a repository with no licence
(the `gaiaV3/m4.json` of the zaval/nikita36078 `sennheiser-desktop-client` forks, which BudsLink credits in
`senhBudsSocket.js:13-18`). The owner's ruling (2026-12-05): use the command numbers and values only, as facts. So:

- No code, structure, names or comments were copied from that file, and it was not opened for this port. Our code
  carries no BudsLink identifiers either: the guard names each command in our words and points at BudsLink's line.
- From BudsLink, which is GPL-3.0-or-later, only numbers and values were taken. The code is written fresh: the guard,
  the messages, the session and its tests have our own names and shape.
- Every id we send has a second source that saw it on a real device (below).

## Sources

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `senhBuds/` | `c7d169b` | GPL-3.0-or-later | The vendor-app file above, and captures (`hatemosphere/hdb630-control-macos`) |
| skurtz97/momentum-anc, `docs/protocol.md` | `cc9d4a1` | MIT | Probes of a real Momentum 4 (model id `M4AEBT PRIDE`, firmware 3.38.3) on Linux, with frames copied verbatim |
| sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol, `README.md` | `63021b5` | None (numbers only) | Bluetooth captures of the official app with a real Momentum True Wireless 4, and tests on it |
| rohit746/sennheiser-control-mac, `docs/PROTOCOL.md` | `9024a8b` | MIT | Reads of a real Accentum (model id `ACAEBT Black`); it says its writes were never tried |
| xndbogdan/sennheiser-control, `crates/protocol/src/product.rs` | `f96ff51` | MIT (declared in its manifest) | The model ids in Sennheiser's app (vendor-derived; the author owns a Momentum 4 only) |

All were read on 2026-12-05. Only numbers, names and single frames were taken, no code. Oein/sennheiser-desktop-client
was read but does not count: it shares the vendor-app origin and has no licence. PairFree and powerdock were not used;
powerdock vendors xndbogdan's crate.

## Frames

GAIA v3: `FF`, version, flags, length, vendor `0495`, command (2 bytes), payload. Requests go out as version `03`, as
in every captured request; the Momentum True Wireless 4 answers as version `04` (sandrolucy L241-L243), so any version
decodes. The decoder is the Cambridge Audio one, shared in `crates/dc-protocol/src/gaia.rs`. Answers are the request
plus `0100`, errors plus `0180`, reports plus `0080` (skurtz L41-L44, BudsLink `senhBudsSocket.js:97`).

The link opens on the control service `a2129ff3-081b-4c45-8afe-469d9c4842ec` only (BudsLink `senhBudsDevice.js:19`,
skurtz L12), never on a channel number: skurtz reports, from another author, that GAIA frames on the headset's iAP2
channel power it off.

## Sent

| Command | BudsLink line (`senhBudsConfig.js`) | Payloads | Second source (a real device) |
| :--- | :--- | :--- | :--- |
| `1206` | 32 | none | skurtz L80: `M4AEBT PRIDE` |
| `0007` | 35 | `03` battery, `0D` noise control | sandrolucy L241 (`00 07 03`), L113-L115 (`03` battery, `0D` noise control) |
| `0603` | 41 | none | skurtz L72 |
| `0602` | 45 | none; earbuds only | sandrolucy L121 |
| `1A05` | 53 | none; Momentum 4 only | skurtz L74 |
| `1A04` | 54 | `00`, `01`; Momentum 4 only | skurtz L73: sent and acknowledged, read back after |
| `1A01` | 59 | none; Momentum 4 only | skurtz L76 |
| `1A00` | 60 | `03 00`, `03 01` (adaptive); Momentum 4 only | skurtz L75: `1A 00 03 01` |

`1A00` with mode `01` (anti-wind) or `02` is refused: anti-wind was never seen changed on a real device, and mode `02`
means something different in each source (transparency in skurtz, "comfort" in BudsLink, unknown in xndbogdan).
Qualcomm's vendor (`001D`), which has the serial number and firmware update, cannot be built at all.

## Never sent

| Command | What | Why |
| :--- | :--- | :--- |
| `2C02`, `2C01` | Ring an earbud, stop ringing | A sensitive action this app does not offer |
| `1402`, `1403`, `1405` | Connect, disconnect, remove a paired device | Changes the device's connections or deletes data |
| `0040` | Factory reset | Deletes every setting |
| `1A02` | Transparency level | BudsLink drives it on the Momentum 4; skurtz found it dead there |

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| `1306` | Text up to a NUL; the first word is the model id | skurtz L80, rohit L138 |
| `0703`, `0683` | Headphones: one percent. Earbuds: left, right, case; `FF` none | skurtz L72; sandrolucy L123-L134 |
| `0702`, `0682` | Earbuds: left, right; `01` charging | sandrolucy L125, L201 |
| `1B05`, `1A85` | `00` off, `01` on | skurtz L74; sandrolucy L144-L145 |
| `1B01`, `1A81` | `(mode, state)` pairs: mode `01` anti-wind (`00` off, `01` max, `02` auto), mode `03` adaptive | skurtz L76, L96-L112 |
| `0107`, `1B04`, `1B00` | Empty acknowledgements | sandrolucy L243; skurtz L73, L75 |

A mode an answer leaves out is "not reported"; a report may carry only what changed, so a mode it leaves out keeps
its value. A level of `00` is taken for "not reported" too, to be safe. Charging `02` ("charged" in xndbogdan only) is unknown.
Charging of headphones and of the case is not read: only BudsLink and a vendor-derived source say how. The firmware is
not read: BudsLink asks `1202`, the other sources `1201`.

## Models

| Model id | Name | Batteries | Settings | Second source |
| :--- | :--- | :--- | :--- | :--- |
| `M4AEBT` | Momentum 4 Wireless | one | noise cancelling, adaptive, anti-wind (read) | skurtz (observed) |
| `ACAEBT` | Accentum Wireless | one | none | rohit (observed) |
| `ACPAEBT` | Accentum Plus Wireless | one | none | xndbogdan L77 (vendor-derived) |
| `ATW1` | Accentum True Wireless | left, right, case | none | xndbogdan L78 (vendor-derived) |
| `MTW3` | Momentum True Wireless 3 | left, right, case | none | xndbogdan L79 (vendor-derived) |
| `MTW4` | Momentum True Wireless 4 | left, right, case | none | xndbogdan L80 (vendor-derived); the battery layout is observed by sandrolucy |

The vendor-derived ids (xndbogdan) come from the same app as BudsLink's file, so for the Accentum Plus, Accentum True
Wireless, Momentum True Wireless 3 and 4 the id has one origin. This is accepted because nothing sent to these models
lacks a source that saw it on a real device: they get only the model id question, the battery reports and the battery
and charging questions, all seen on a Momentum 4 or a Momentum True Wireless 4. A wrong id would only leave a model
unrecognised or misnamed. The Momentum 4 and Accentum ids were seen on real devices.

HDB 630 (`HDBT`) and Momentum Wireless 5 are left out: BudsLink is their only source (and its Momentum Wireless 5 entry
names its id `modalais`, so BudsLink itself never matches it). A device with another model id is listed as "Sennheiser
headphones or earbuds" and nothing more is sent: the battery layout of an unknown model is not known.

The Accentum and the True Wireless models have no settings here, although Oein and sandrolucy saw noise cancelling and
transparency work on them: they use two separate switches, which interact (a change of transparency is not reported
as a change of noise cancelling), and nobody saw this app's single switch confirmed on them.

## What confirms a write

| Setting | Confirmed by | Limits |
| :--- | :--- | :--- |
| Noise cancelling | Reading `1A05` back after the acknowledgement, within 5 s | The acknowledgement is empty, and a report (`1A85`) may be lost (sandrolucy L145), so neither counts |
| Adaptive | Reading `1A01` back, the pair `03` | As above |

A change is sent once, after the request in flight. The value is read back after the acknowledgement; without an
acknowledgement the change runs out, and nothing more is sent. An answer with the old value asks again a second later; an error
answer (`1B84`, `1B80`) ends the change as not confirmed. An answer that may belong to an earlier question that went
unanswered confirms nothing. A change is refused unless the device reported the value on this link. The tests in
`crates/dc-api/src/session/sennheiser/tests.rs` cover devices that only acknowledge, refuse, keep the old value,
answer late and send reports nobody asked for.

## Open

- **Recognition.** skurtz says the control service is not in `bluetoothctl info` of their Momentum 4, which contradicts
  BudsLink, which matches it there. If BlueZ does not list it, the device is not recognised (it fails safe); no
  name-only match was added.
- **Silence check.** None (rule H6): nobody has shown that an idle device answers a request.
- **Reports.** The app asks for battery reports and, on the Momentum 4, noise control reports. A change made on the
  device shows when a report comes; sandrolucy saw reports get lost, so `dcx status` shows when each value was read.
- **Owner decisions.** Whether a vendor-derived second source (as for Sony) may cover the anti-wind change, the
  Accentum Plus, Accentum True Wireless and Momentum True Wireless 3 ids, and the HDB 630.
