use super::*;
use crate::input::{Family, ReportKind, find, models};

fn keyboard(product: u16) -> &'static Model {
    find(0x1038, product).unwrap()
}

const FW: Option<u16> = Some(0x0416);

// derived-upstream: Ven0m0/steelseriesgg-rs 15572915, .claude/rules/experimental-protocol.md L59,L61,
// src/devices/hid_reports.rs L1615-L1742 and milescoviello/apex-oled 192b519a README.md L21-L57.
#[test]
fn screen_pixels_on_the_top_page_boundary_and_last_corner() {
    // (0,0), (127,7), (0,8), (9,9), (127,39).
    let mut rows = [0; 640];
    rows[0] = 0x80;
    rows[127] = 1;
    rows[128] = 0x80;
    rows[145] = 0x40;
    rows[639] = 1;
    let tkl = screen(keyboard(0x1628), None, Some(&rows)).unwrap();
    assert_eq!(tkl.bytes().len(), 644);
    assert_eq!(&tkl.bytes()[..2], &[0x1F, 0x81]);
    assert_eq!(&tkl.bytes()[2..642], rows);
    assert_eq!(&tkl.bytes()[642..], &[0, 0]);
    let full = screen(keyboard(0x1640), FW, Some(&rows)).unwrap();
    let mut expected = [0; 642];
    expected[0] = 0x61;
    expected[1] = 1;
    expected[128] = 0x80;
    expected[129] = 1;
    expected[138] = 2;
    expected[640] = 0x80;
    assert_eq!(full.bytes(), expected);
}

#[test]
fn screen_reports_are_not_key_or_mouse_reports() {
    for (id, header) in [(0x1628, &[0, 0x1F, 0x82][..]), (0x1640, &[0, 0x69])] {
        let model = keyboard(id);
        let link = screen_model(model).unwrap();
        let image = screen(model, FW, Some(&[0xFF; 640])).unwrap();
        let release = screen(model, FW, None).unwrap();
        let mut expected = header.to_vec();
        expected.resize(65, 0);
        assert_eq!(release.bytes(), expected);
        assert_eq!(
            link.channel.kind_of(image.bytes()),
            Some(ReportKind::Feature)
        );
        assert_eq!(
            link.channel.kind_of(release.bytes()),
            Some(ReportKind::Output)
        );
        for frame in [image, release] {
            assert!(fits_screen_link(link, FW, &frame));
            assert!(!fits_screen_link(model, FW, &frame));
            let wrong = if id == 0x1628 { 0x1640 } else { 0x1628 };
            assert!(!fits_screen_link(
                screen_model(keyboard(wrong)).unwrap(),
                FW,
                &frame
            ));
            assert!(crate::sources::official(frame.command().proofs[0].url).is_some());
            assert!(frame.command().proofs[1].real);
            let bytes = frame.bytes().to_vec();
            assert!(Frame::unread(model, bytes.clone()).is_err());
            // settings.rs AIR_SLEEPS and mod.rs RADIO_SLEEP: the Aerox 9 receiver accepts the exact
            // release bytes as a zero sleep timer. Its listed command must not pass through either keyboard link.
            let ordinary = Frame::new(Family::SteelSeries, bytes.clone());
            if frame.command() == &GEN_3_RELEASE {
                let timer = ordinary.unwrap();
                assert_eq!(timer.command().command, 0x69);
                assert!(!fits_screen_link(link, FW, &timer));
                assert!(!fits_screen_link(model, FW, &timer));
            } else {
                assert!(ordinary.is_err());
            }
            for at in [0, 1, bytes.len().saturating_sub(1)] {
                if id == 0x1640 && bytes.len() == 642 && at == 1 {
                    continue; // a pixel
                }
                let mut wrong = bytes.clone();
                wrong[at] ^= 1;
                assert!(Frame::screen(model, FW, wrong).is_err());
            }
            let mut longer = bytes.clone();
            longer.push(0);
            assert!(Frame::screen(model, FW, longer).is_err());
            assert!(Frame::screen(model, FW, bytes[1..].to_vec()).is_err());
        }
    }
}

#[test]
fn screen_only_for_the_two_wired_models_on_their_own_channel() {
    for model in models() {
        let expected = model.vendor == 0x1038 && [0x1628, 0x1640].contains(&model.product);
        assert_eq!(has_screen(model), expected);
        for picture in [None, Some(&[0; 640])] {
            assert_eq!(screen(model, FW, picture).is_some(), expected);
        }
    }
    let full = keyboard(0x1640);
    let release = screen(full, FW, None).unwrap();
    for other in [None, Some(0x0415), Some(0x0417)] {
        assert!(screen(full, other, None).is_none());
        assert!(screen(full, other, Some(&[0; 640])).is_none());
        assert!(!fits_screen_link(
            screen_model(full).unwrap(),
            other,
            &release
        ));
    }
    assert_eq!(keyboard(0x1628).channel, Channel::Feature(644));
    assert!(matches!(full.channel, Channel::Interrupt { .. }));
}

#[test]
fn screen_release_never_passes_as_a_feature_or_a_profile_save() {
    for (product, length) in [(0x1628, 644), (0x1640, 642)] {
        let model = keyboard(product);
        let mut release = screen(model, FW, None).unwrap().bytes().to_vec();
        release.resize(length, 0);
        assert!(Frame::screen(model, FW, release).is_err());
        for command in [0x09, 0x38, 0x41, 0x65, 0x90] {
            let mut bytes = vec![command, 0x83];
            bytes.resize(length, 0);
            assert!(Frame::screen(model, FW, bytes).is_err());
        }
    }
    // 69 is shared with the sleep timer behind an Aerox receiver.
    let sleep = Frame::unread(keyboard(0x1838), packet(&[0x69])).unwrap();
    let full = screen_model(keyboard(0x1640)).unwrap();
    assert!(!fits_screen_link(full, FW, &sleep));
    assert!(fits_screen_link(keyboard(0x1838), None, &sleep));
}
