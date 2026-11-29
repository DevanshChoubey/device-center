# Upstream sync

Upstreams are listed here before anything is ported from them (rule G6).

| Upstream | Licence | Covers | Owner agreed |
| :--- | :--- | :--- | :--- |
| BudsLink, https://github.com/maniacx/BudsLink | GPL-3.0-or-later | Headphones and earbuds | Yes, at repo creation |

## BudsLink

Upstream: https://github.com/maniacx/BudsLink (GPL-3.0-or-later). Rules: section G of
`docs/engineering-rules.md`.

Reference commit when this repo was created: `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`
(2026-11-27).

## Brand modules

| Brand module | BudsLink source | Synced to commit | Notes |
| :--- | :--- | :--- | :--- |
| `dc-transport` BlueZ backend (`bluez.rs`) | `profileManager.js`, `socketByProfile.js` | `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5` | Linux RFCOMM through a BlueZ `Profile1` |

## Local deviations from upstream

| What | Why | Upstream issue / PR |
| :--- | :--- | :--- |
| BlueZ backend registers the profile per `open` with `AutoConnect` off | BlueZ must never hand us a connection the user did not ask for; the registration lives exactly as long as the link | Local design, not an upstream bug |
| BlueZ backend tries `ConnectProfile` once within 10 s; upstream retries on a 700 ms timer for up to about 12 s | `dc-api` owns reconnects and retries (no silent retries, rule A5); `br-connection-busy` surfaces as `ProfileBusy` | Local design, not an upstream bug |
| BlueZ backend closes a link by closing the RFCOMM socket and unregistering the profile; upstream also calls `Device1.DisconnectProfile` | Closing the fd ends the channel without touching the device's other profiles; to be checked on hardware (fast reopen after close) | Local design, not an upstream bug |
