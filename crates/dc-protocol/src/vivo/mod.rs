// The numbers, layouts and values are facts from public projects that ran on real earbuds; each is
// named with its commit and licence in `docs/vivo-id-audit.md`. No code is taken from them.

//! vivo TWS and iQOO TWS earbuds. Five models were tried on real hardware by public projects, in
//! four protocol generations that differ in frame version and in the noise control payload; only
//! those five are spoken to. Every other model is known by name and sent nothing
//! (`docs/vivo-id-audit.md`).

pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
