//! Expected bytes are the makers' apps' own writes.
//!
//! derived-upstream: PairFree 67877f47, `data/soundpeats/test_vectors.json` (`eq_layout`: complete writes of `PeatsAudio` to real earbuds,
//! from the phone's Bluetooth log) and `data/earfun/emulator_vectors.json` (`saved_profile_recall`: what `EarFun`'s app sent for an Air
//! Pro 4 that was only imitated). Made with a script from those files; nothing here was computed by this crate.

use std::fmt::Write as _;

use crate::earbuds::eq::{self, Curve};
use crate::earbuds::guard::{self, Refused};
use crate::earbuds::models::{Maker, Model, all, model_by_name};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").expect("a string");
        out
    })
}

fn named(name: &str) -> &'static Model {
    model_by_name(name).expect(name)
}

fn with_code(code: &str) -> &'static Model {
    all()
        .find(|m| matches!(m.maker, Maker::Soundpeats | Maker::Truefree) && m.codes.contains(&code))
        .expect(code)
}

fn frames(model: &'static Model, code: Option<&str>, steps: &[i8]) -> Vec<String> {
    let curve = Curve::new(steps).expect("a curve");
    let frames = guard::curve(model, code, &curve).expect("sent");
    frames.iter().map(|f| hex(f)).collect()
}

/// S2: Reset: the base curve alone.
#[test]
fn soundpeats_s2_0() {
    assert_eq!(
        frames(with_code("S2"), Some("S2"), &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        [
            "ff040009001d0e01a1fd30006000961000",
            "ff040009001d0e01a2fd3000c300b41800",
            "ff040009001d0e01a3fd30021cfe981333",
            "ff040009001d0e01a4fd3005dc001e1800",
            "ff040009001d0e01a5fd300960003c1800",
            "ff040009001d0e01a6fd30151801e01333",
            "ff040009001d0e01a7fd302a3000d23000",
            "ff040009001d0e01a8fd304074fed42000",
            "ff040009001d0e01a9fd305dc0ff4c3800",
            "ff040009001d0e01aafd308ca001e01800",
        ]
    );
}

/// S2: lowest band all the way up.
#[test]
fn soundpeats_s2_1() {
    assert_eq!(
        frames(
            with_code("S2"),
            Some("S2"),
            &[60, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        ),
        [
            "ff040009001d0e01a1fd30006001fe1000",
            "ff040009001d0e01a2fd3000c300b41800",
            "ff040009001d0e01a3fd30021cfe981333",
            "ff040009001d0e01a4fd3005dc001e1800",
            "ff040009001d0e01a5fd300960003c1800",
            "ff040009001d0e01a6fd30151801e01333",
            "ff040009001d0e01a7fd302a3000d23000",
            "ff040009001d0e01a8fd304074fed42000",
            "ff040009001d0e01a9fd305dc0ff4c3800",
            "ff040009001d0e01aafd308ca001e01800",
        ]
    );
}

/// S2: highest band all the way down.
#[test]
fn soundpeats_s2_2() {
    assert_eq!(
        frames(
            with_code("S2"),
            Some("S2"),
            &[0, 0, 0, 0, 0, 0, 0, 0, 0, -60]
        ),
        [
            "ff040009001d0e01a1fd30006000961000",
            "ff040009001d0e01a2fd3000c300b41800",
            "ff040009001d0e01a3fd30021cfe981333",
            "ff040009001d0e01a4fd3005dc001e1800",
            "ff040009001d0e01a5fd300960003c1800",
            "ff040009001d0e01a6fd30151801e01333",
            "ff040009001d0e01a7fd302a3000d23000",
            "ff040009001d0e01a8fd304074fed42000",
            "ff040009001d0e01a9fd305dc0ff4c3800",
            "ff040009001d0e01aafd308ca000781800",
        ]
    );
}

/// S22: C30: Reset: the base curve alone (SOUNDPEATS Classic in the recording, issue #10).
#[test]
fn soundpeats_s22_3() {
    assert_eq!(
        frames(with_code("S22"), Some("S22"), &[0, 0, 0, 0, 0, 0, 0, 0, 0]),
        [
            "ff04000a001d0e020901fef2003cfda81800",
            "ff04000a001d0e020902fef201e0fe201666",
            "ff04000a001d0e020903fef20384fed40ccc",
            "ff04000a001d0e020904fef20960ff4c1000",
            "ff04000a001d0e020905fef2151800ba1800",
            "ff04000a001d0e020906fef220d000b41800",
            "ff04000a001d0e020907fef23a98ff101000",
            "ff04000a001d0e020908fef25dc000f01333",
            "ff04000a001d0e020909fef2bb8000f00800",
        ]
    );
}

/// T2: Clip C10: a custom curve, +6 dB on the 1 kHz slider (the user's second recording, issue #9).
#[test]
fn soundpeats_t2_4() {
    assert_eq!(
        frames(with_code("T2"), Some("T2"), &[0, 0, 0, 0, 60, 0, 0, 0]),
        [
            "ff04000a001d0e021001ff88009600000e66",
            "ff04000a001d0e021002ff88010e00060b33",
            "ff04000a001d0e021003ff8803a2ff101000",
            "ff04000a001d0e021004ff880708ffc41000",
            "ff04000a001d0e021005ff88122a00b41800",
            "ff04000a001d0e021006ff881e3cfda80ccc",
            "ff04000a001d0e021007ff8848a8fe5c2800",
            "ff04000a001d0e021008ff885bc2fe202ccc",
            "ff04000a001d0e021009ff8800ba00001ccc",
            "ff04000a001d0e02100aff88017700001ccc",
            "ff04000a001d0e02100bff8802ee00001ccc",
            "ff04000a001d0e02100cff8805dc00001ccc",
            "ff04000a001d0e02100dff880bb801681ccc",
            "ff04000a001d0e02100eff88177000001ccc",
            "ff04000a001d0e02100fff882ee000001ccc",
            "ff04000a001d0e021010ff885dc000001ccc",
        ]
    );
}

/// S7: Reset: the base curve alone.
#[test]
fn soundpeats_s7_5() {
    assert_eq!(
        frames(with_code("S7"), Some("S7"), &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        [
            "ff04000a001d0e021401ff4c007800001000",
            "ff04000a001d0e021402ff4c00f000781000",
            "ff04000a001d0e021403ff4c02eefee01666",
            "ff04000a001d0e021404ff4c0708ffc41000",
            "ff04000a001d0e021405ff4c122a00961800",
            "ff04000a001d0e021406ff4c1770ffca1000",
            "ff04000a001d0e021407ff4c1e3cfde40ccc",
            "ff04000a001d0e021408ff4c48a8fe202800",
            "ff04000a001d0e021409ff4c5bc2fd6c2ccc",
            "ff04000a001d0e02140aff4c86c4003c3000",
            "ff04000a001d0e02140bff4c005d00061ccc",
            "ff04000a001d0e02140cff4c00ba00061ccc",
            "ff04000a001d0e02140dff4c017700061ccc",
            "ff04000a001d0e02140eff4c02ee00061ccc",
            "ff04000a001d0e02140fff4c05dc00061ccc",
            "ff04000a001d0e021410ff4c0bb800061ccc",
            "ff04000a001d0e021411ff4c177000061ccc",
            "ff04000a001d0e021412ff4c2ee000061ccc",
            "ff04000a001d0e021413ff4c5dc000061ccc",
            "ff04000a001d0e021414ff4cbb8000061ccc",
        ]
    );
}

/// `EarFun` Air Pro 4: a saved curve of its app, 6, -4, 6, -4, 6, -4, 6, -4, 6, -4.
#[test]
fn earfun_air_pro_4() {
    assert_eq!(
        frames(
            named("EarFun Air Pro 4"),
            None,
            &[60, -40, 60, -40, 60, -40, 60, -40, 60, -40]
        ),
        [
            "ff040009001d0e01a1fe98005e01680b33",
            "ff040009001d0e01a2fe9800bdff100b33",
            "ff040009001d0e01a3fe98017701680b33",
            "ff040009001d0e01a4fe9802eeff100b33",
            "ff040009001d0e01a5fe9805dc01680b33",
            "ff040009001d0e01a6fe980bb8ff100b33",
            "ff040009001d0e01a7fe98177001680b33",
            "ff040009001d0e01a8fe982ee0ff100b33",
            "ff040009001d0e01a9fe985dc001680b33",
            "ff040009001d0e01aafe98bb80ff100b33",
        ]
    );
}

#[test]
fn a_curve_out_of_the_apps_range_or_of_another_size_is_refused() {
    let h3 = with_code("S5");
    for steps in [
        [70, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, -70],
        [5, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ] {
        let curve = Curve::new(&steps).expect("a curve");
        assert_eq!(
            guard::curve(h3, Some("S5"), &curve),
            Err(Refused::NotOnModel)
        );
    }
    let short = Curve::new(&[0; 8]).expect("a curve");
    assert_eq!(
        guard::curve(h3, Some("S5"), &short),
        Err(Refused::NotOnModel)
    );
}

#[test]
fn soundpeats_goes_by_the_code_that_the_earbuds_told() {
    let h3 = with_code("S5");
    let flat = Curve::flat(10).expect("a curve");
    for code in [None, Some("S2")] {
        assert_eq!(
            guard::curve(h3, code, &flat),
            Err(Refused::NotOnModel),
            "{code:?}"
        );
    }
}

#[test]
fn a_maker_without_a_source_has_no_curve() {
    for model in
        all().filter(|m| !matches!(m.maker, Maker::Soundpeats | Maker::Truefree | Maker::Earfun))
    {
        assert!(
            eq::spec(model, model.codes.first().copied()).is_none(),
            "{}",
            model.name
        );
    }
}

/// Every curve the table holds is sent whole at both ends of its sliders, every frame under a command of the equalizer.
#[test]
fn every_model_takes_its_own_range() {
    let mut count = 0;
    for model in all() {
        let codes: Vec<Option<&str>> = if model.codes.is_empty() {
            vec![None]
        } else {
            model.codes.iter().map(|c| Some(*c)).collect()
        };
        for code in codes {
            let Some(spec) = eq::spec(model, code) else {
                continue;
            };
            let bands = spec.frequencies().count();
            let (low, high) = spec.range();
            assert!(
                low < 0 && high > 0 && high <= 10 && low >= -10,
                "{}",
                model.name
            );
            for step in [low * 10, 0, high * 10] {
                let curve = Curve::new(&vec![step; bands]).expect("a curve");
                let frames = guard::curve(model, code, &curve).expect(model.name);
                assert!(frames.len() >= bands, "{}", model.name);
            }
            count += 1;
        }
    }
    // 75 SOUNDPEATS and TRUEFREE firmware codes and 17 EarFun models (`table.rs`).
    assert_eq!(count, 92);
}

#[test]
fn every_source_is_a_pinned_reading() {
    for (app, url) in eq::SOURCES {
        assert!(
            !app.is_empty() && url.contains("/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/"),
            "{url}"
        );
    }
}

// The maker's app was recorded writing curves to these (PairFree 67877f47 `data/soundpeats/`), so nobody is told that nobody
// tried it.
#[test]
fn a_code_with_a_recorded_write_is_not_untried() {
    for code in ["S2", "S5", "S7", "T2", "S19", "S22"] {
        assert!(!crate::earbuds::eq::untried(Some(code)), "{code}");
    }
    assert!(crate::earbuds::eq::untried(Some("S1")));
    assert!(crate::earbuds::eq::untried(None));
}
