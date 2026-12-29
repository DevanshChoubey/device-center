// Facts only, from public projects read on 2026-12-21; no code is taken from them. See
// `docs/huawei-id-audit.md` for each project, its commit and its licence.

//! Huawei `FreeBuds`, `FreeClip` and `FreeLace`, and Honor earbuds: the batteries, the firmware
//! version, noise control, wearing detection, low latency and the equalizer preset. The link is
//! RFCOMM on the serial port service. The two makers share the frames, and each has its own list of
//! commands (`guard`): the same command number means different things on some of their earbuds.

pub mod evidence;
pub mod frame;
pub mod gestures;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
