# `dcx batteries --json` samples

derived-doc: written by hand from the feature contract of 2026-12-22 (`{"format":1,"devices":[...]}`, with
reading objects as in docs/json.md). No file here was captured from a real device or from `dcx`.
All names are fictional.

`passive.jsonl` and `lost.jsonl` follow docs/json.md ("Batteries", "--passive"), feat/battery commit 8d10900f;
`system` is that file's too (feat/battery commit 38fd28ba), and `no-service.jsonl` and `no-service-none.jsonl` are its state
`service-missing`, with the message `dc_api::peripherals::SystemStatus` gives. `odd-noise.jsonl` has a noise word no version prints. The tests also read the producer's own sample,
`crates/dc-api/tests/fixtures/batteries_sample.json`, in place.
