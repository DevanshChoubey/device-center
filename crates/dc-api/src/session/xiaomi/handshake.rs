// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js
// (_handleAuthentication :236-282) and redmiBudsAuthenticator.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The handshake as a small state machine with no I/O: messages in, steps out.
//!
//! Upstream answers the earbuds' challenge whenever it arrives, validates the response to ours
//! and confirms. We do the same, and a response that is not the one our challenge calls for is a
//! typed failure (plan call 3), where upstream only logs it.

use dc_protocol::xiaomi::auth::challenge_response;
use dc_protocol::xiaomi::messages::{Message, Request};

/// What the session does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Step {
    /// Send this request.
    Send(Request),
    /// The earbuds confirmed the link: ask for the device info.
    AskInfo,
    /// The response to our challenge was wrong.
    Failed,
}

/// The handshake of one link.
#[derive(Debug)]
pub(super) struct Handshake {
    expected: [u8; 16],
    confirmed: bool,
    /// A confirm request that came before the response to our challenge: held, and answered once
    /// the response is verified (review I1).
    early_confirm: Option<u8>,
}

impl Handshake {
    /// A handshake for `challenge`, the one we send first.
    pub(super) fn new(challenge: &[u8; 16]) -> Self {
        Self {
            expected: challenge_response(challenge),
            confirmed: false,
            early_confirm: None,
        }
    }

    /// Whether the earbuds showed they can answer our challenge. Until then nothing but the
    /// handshake messages is acted on.
    pub(super) fn confirmed(&self) -> bool {
        self.confirmed
    }

    /// What `message` calls for. Messages that are not part of the handshake call for nothing.
    pub(super) fn on(&mut self, message: &Message) -> Vec<Step> {
        match message {
            Message::AuthChallenge { seq, challenge } => vec![Step::Send(Request::AuthAnswer {
                seq: *seq,
                response: challenge_response(challenge),
            })],
            // A repeat of an answer already accepted changes nothing.
            Message::AuthResponse(_) if self.confirmed => Vec::new(),
            Message::AuthResponse(response) if *response == self.expected => {
                self.confirmed = true;
                let mut steps = vec![Step::Send(Request::AuthConfirm)];
                if let Some(seq) = self.early_confirm.take() {
                    steps.push(Step::Send(Request::AuthConfirmAck { seq }));
                    steps.push(Step::AskInfo);
                }
                steps
            }
            Message::AuthResponse(_) => vec![Step::Failed],
            // Held until our challenge was answered (plan call 3; review I1).
            Message::AuthConfirmRequest { seq } if !self.confirmed => {
                self.early_confirm = Some(*seq);
                Vec::new()
            }
            Message::AuthConfirmRequest { seq } => {
                vec![
                    Step::Send(Request::AuthConfirmAck { seq: *seq }),
                    Step::AskInfo,
                ]
            }
            Message::AuthConfirmed
            | Message::DeviceInfo(_)
            | Message::RunInfo { .. }
            | Message::Report { .. }
            | Message::Notify { .. }
            | Message::Config(_)
            | Message::SetAck { .. }
            | Message::Unknown { .. } => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ours() -> [u8; 16] {
        let mut c = [0u8; 16];
        for (i, b) in c.iter_mut().enumerate() {
            *b = u8::try_from(i).unwrap();
        }
        c
    }

    // derived-upstream: computeChallengeResponse (redmiBudsAuthenticator.js) of 00..0f, c7d169b,
    // computed by `fixtures/xiaomi/gen_auth_vectors.mjs` (the upstream function under Node, Gio
    // import removed).
    const RESPONSE_OURS: [u8; 16] = [
        0x87, 0x13, 0x91, 0x3c, 0x41, 0x43, 0x4e, 0x09, 0x1c, 0xad, 0x79, 0x4a, 0x1b, 0x5d, 0x95,
        0xc4,
    ];
    // The same, for the challenge 0f 1f 2f .. ff.
    const RESPONSE_THEIRS: [u8; 16] = [
        0x54, 0xef, 0xb0, 0xee, 0x9f, 0x54, 0x13, 0xba, 0xc3, 0x65, 0xa8, 0xde, 0xff, 0x39, 0x4e,
        0xf1,
    ];

    fn theirs() -> [u8; 16] {
        let mut c = [0u8; 16];
        for (i, b) in c.iter_mut().enumerate() {
            *b = u8::try_from(i).unwrap().wrapping_mul(16) | 0x0f;
        }
        c
    }

    // derived-upstream: _handleAuthentication :236-282, c7d169b: the earbuds' challenge is
    // answered whenever it arrives, with the response to that challenge at their sequence number.
    #[test]
    fn handshake_answers_earbuds_challenge_any_time() {
        let mut h = Handshake::new(&ours());
        let ask = Message::AuthChallenge {
            seq: 0x20,
            challenge: theirs(),
        };
        let want = vec![Step::Send(Request::AuthAnswer {
            seq: 0x20,
            response: RESPONSE_THEIRS,
        })];
        // before our own response, and again after it
        assert_eq!(h.on(&ask), want);
        assert_eq!(
            h.on(&Message::AuthResponse(RESPONSE_OURS)),
            vec![Step::Send(Request::AuthConfirm)]
        );
        assert_eq!(h.on(&ask), want);
    }

    // our rule A1 (plan call 3): a wrong response is a failure, not a silent log line.
    #[test]
    fn handshake_rejects_wrong_response() {
        for i in 0..16 {
            let mut bad = RESPONSE_OURS;
            if let Some(b) = bad.get_mut(i) {
                *b ^= 0x01;
            }
            let mut h = Handshake::new(&ours());
            assert_eq!(h.on(&Message::AuthResponse(bad)), vec![Step::Failed]);
        }
    }

    // derived-upstream: _handleAuthentication :262-279, c7d169b: a confirm request is answered at
    // its sequence number, then the device info is asked for.
    #[test]
    fn confirm_request_is_acked_then_info_asked() {
        let mut h = Handshake::new(&ours());
        h.on(&Message::AuthResponse(RESPONSE_OURS));
        assert_eq!(
            h.on(&Message::AuthConfirmRequest { seq: 0x21 }),
            vec![
                Step::Send(Request::AuthConfirmAck { seq: 0x21 }),
                Step::AskInfo
            ]
        );
    }

    // our rule (plan call 3, review I1): a confirm request before our challenge was answered
    // asks for nothing; it is answered, and the info asked, once the response is verified.
    #[test]
    fn an_early_confirm_request_waits_for_the_response() {
        let mut h = Handshake::new(&ours());
        assert_eq!(h.on(&Message::AuthConfirmRequest { seq: 0x21 }), Vec::new());
        assert!(!h.confirmed());
        assert_eq!(
            h.on(&Message::AuthResponse(RESPONSE_OURS)),
            vec![
                Step::Send(Request::AuthConfirm),
                Step::Send(Request::AuthConfirmAck { seq: 0x21 }),
                Step::AskInfo
            ]
        );
    }

    // our rule: a repeated good response is not confirmed twice.
    #[test]
    fn a_repeated_good_response_is_not_confirmed_twice() {
        let mut h = Handshake::new(&ours());
        assert_eq!(h.on(&Message::AuthResponse(RESPONSE_OURS)).len(), 1);
        assert_eq!(h.on(&Message::AuthResponse(RESPONSE_OURS)), Vec::new());
    }
}
