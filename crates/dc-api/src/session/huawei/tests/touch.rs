//! The touch controls of the `FreeBuds` Studio: on or locked.
//!
//! provenance: derived-upstream, PairFree 67877f47 docs/huawei/PROTOCOL.md L123 and `HuaweiTalk.kt` (the reading of AI Life
//! 11.0.2.305); the frames are assembled from its tags and values, none was captured.

use dc_protocol::huawei::messages::Request;
use dc_protocol::huawei::models::model_by_name;

use super::*;

const NAME: &str = "HUAWEI FreeBuds Studio";

/// A frame whose body `made` cannot build: these bytes as they are.
fn made_raw(direction: &str, command: u16, body: &[u8]) -> String {
    let mut raw = vec![0x5a];
    raw.extend(
        u16::try_from(body.len().saturating_add(3))
            .unwrap()
            .to_be_bytes(),
    );
    raw.push(0);
    raw.extend(command.to_be_bytes());
    raw.extend(body);
    let sum = crc(&raw).to_be_bytes();
    raw.extend(sum);
    raw.iter().fold(direction.to_owned(), |line, byte| {
        format!("{line} {byte:02x}")
    })
}

#[tokio::test(start_paused = true)]
async fn the_touch_controls_are_read_locked_and_read_back() {
    // The question declares one byte of its first tag and does not carry it.
    let model = model_by_name(NAME).unwrap();
    let asked = encode(model, Request::TouchControls).unwrap();
    assert_eq!(&asked[4..8], &[0x01, 0x2D, 0x01, 0x01]);
    let ask = || made_raw("out", 0x012D, &[1, 1]);
    let lines = vec![
        (0, ASK_INFO.to_owned()),
        (0, ASK_BATTERY.to_owned()),
        (100, info("BTFT0011-00003B")),
        (100, ask()),
        (110, BATTERY.to_owned()),
        (140, made("in", 0x012D, &[(1, &[1])])),
        (1000, made("out", 0x012C, &[(1, &[0])])),
        (1080, made("in", 0x012C, &[(127, &[0, 1, 0x86, 0xA0])])),
        (1080, ask()),
        (1120, made("in", 0x012D, &[(1, &[0])])),
    ];
    let borrowed: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let e = connect(NAME, &borrowed).await;
    e.check();
    assert_eq!(confirmed(&e.readings().touch_controls), Some(true));
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(HuaweiSetting::TouchControls(false)).await, CONFIRMED);
    assert_eq!(confirmed(&e.readings().touch_controls), Some(false));
    e.check();
}
