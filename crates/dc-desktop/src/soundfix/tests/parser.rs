use super::super::profile::{Filter, FilterKind, Parsed, ProfileError, parse};

fn filter(kind: FilterKind, freq: i64, gain: i64, q: i64) -> Filter {
    Filter {
        kind,
        freq,
        gain,
        q,
    }
}

fn parametric(text: &str) -> super::super::profile::Profile {
    match parse(text.as_bytes()) {
        Ok(Parsed::Parametric(p)) => p,
        other => panic!("{other:?}"),
    }
}

// provenance: derived-doc, the Equalizer APO configuration reference's filter lines
// (https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/, read 2026-12-22);
// numbers are made up.
const SAMPLE: &str = "\u{feff}# made up\r\nPreamp: -6.4 dB\r\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\r\nFilter 2: ON PK Fc 2150.5 Hz Gain -3.2 dB Q 1.41\r\nFilter 3: OFF PK Fc 100 Hz Gain 0.0 dB Q 1.00\r\n\r\nFilter 4: ON HSC Fc 10000 Hz Gain +2 dB Q 0.71\r\n";

#[test]
fn a_parametric_file_reads_every_filter_that_is_on() {
    let p = parametric(SAMPLE);
    assert_eq!(p.preamp, -6400);
    assert_eq!(
        p.filters,
        vec![
            filter(FilterKind::LowShelf, 105_000, 5500, 700),
            filter(FilterKind::Peaking, 2_150_500, -3200, 1410),
            filter(FilterKind::HighShelf, 10_000_000, 2000, 710),
        ]
    );
}

#[test]
fn the_written_form_reads_back_the_same() {
    let p = parametric(SAMPLE);
    assert_eq!(parametric(&p.text()), p);
}

#[test]
fn a_graphic_file_reads_its_points() {
    // provenance: derived-doc, the `GraphicEQ:` line of the same reference.
    let parsed = parse(b"GraphicEQ: 20 -5.1; 21 -5.1; 19871 -0.0\n");
    assert_eq!(
        parsed,
        Ok(Parsed::Graphic(vec![
            (20_000, -5100),
            (21_000, -5100),
            (19_871_000, 0)
        ]))
    );
}

#[test]
fn bad_files_are_refused_with_the_line() {
    let line = |f: &str| format!("Preamp: -1 dB\n{f}\n");
    let cases: &[(String, ProfileError)] = &[
        (String::new(), ProfileError::Empty),
        ("Preamp: -3 dB\n".into(), ProfileError::Empty),
        ("hello".into(), ProfileError::Line(1)),
        (line("Include: other.txt"), ProfileError::Line(2)),
        (
            line("Filter 1: ON PK Fc 1000 Hz Gain nan dB Q 1"),
            ProfileError::Line(2),
        ),
        (
            line("Filter 1: ON PK Fc 1e3 Hz Gain 1 dB Q 1"),
            ProfileError::Line(2),
        ),
        (
            line("Filter 1: ON PK Fc 1000 Hz Gain 1 dB"),
            ProfileError::Line(2),
        ),
        (
            line("Filter 1: ON NO Fc 1000 Hz Gain 1 dB Q 1"),
            ProfileError::Line(2),
        ),
        (
            line("Filter 1: ON PK Fc 1000 Hz Gain 1 dB Q 1 }"),
            ProfileError::Line(2),
        ),
        (
            "Preamp: -1 dB\nPreamp: -1 dB\n".into(),
            ProfileError::Line(2),
        ),
        (
            line("Filter 1: ON PK Fc 1000 Hz Gain 20.1 dB Q 1"),
            ProfileError::Range(2),
        ),
        (
            line("Filter 1: ON PK Fc 9 Hz Gain 1 dB Q 1"),
            ProfileError::Range(2),
        ),
        (
            line("Filter 1: ON PK Fc 24001 Hz Gain 1 dB Q 1"),
            ProfileError::Range(2),
        ),
        (
            line("Filter 1: ON PK Fc 1000 Hz Gain 1 dB Q 0"),
            ProfileError::Range(2),
        ),
        (
            line("Filter 1: ON PK Fc 99999999999999999999 Hz Gain 1 dB Q 1"),
            ProfileError::Range(2),
        ),
        ("Preamp: -41 dB\n".into(), ProfileError::Range(1)),
        (
            line("Filter 1: ON LSC Fc 100 Hz Gain 1 dB Q 1.2"),
            ProfileError::ShelfQ(2),
        ),
        (
            "Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n".repeat(33),
            ProfileError::TooMany,
        ),
        ("GraphicEQ: 30 1; 20 1".into(), ProfileError::Range(1)),
        (
            "GraphicEQ: 30 1\nGraphicEQ: 40 1".into(),
            ProfileError::Line(2),
        ),
        (
            format!(
                "GraphicEQ:{}",
                (20..2020).fold(String::new(), |all, f| all + &format!(" {f} 1;"))
            ),
            ProfileError::TooMany,
        ),
        ("x".repeat(70_000), ProfileError::TooLarge),
    ];
    for (text, error) in cases {
        let start: String = text.chars().take(60).collect();
        assert_eq!(parse(text.as_bytes()), Err(*error), "{start}");
    }
    assert_eq!(parse(&[0xff, 0xfe, 0x00]), Err(ProfileError::NotText));
}

proptest::proptest! {
    #[test]
    fn any_bytes_are_read_or_refused(bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..2000)) {
        let _ = parse(&bytes);
    }

    #[test]
    fn any_filter_line_is_read_or_refused(line in "(Filter [0-9]{0,3}:|Preamp:|GraphicEQ:)[ ONFPKLSCHz dBGainQ0-9.;+-]{0,120}") {
        let _ = parse(line.as_bytes());
    }
}
