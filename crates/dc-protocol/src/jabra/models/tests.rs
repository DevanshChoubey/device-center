use super::super::forms::{FORMS, form};
use super::super::messages::Request;
use super::*;

fn model(name: &str) -> &'static JabraModel {
    model_by_name(name).unwrap()
}

// provenance: derived-doc, PairFree `docs/jabra/MODELS.md` L11-L61 (0ebba78): 34 names, of which `Jabra Speak2 75` is a speakerphone
// and left out. Counts typed out here.
#[test]
fn the_table_holds_every_name_once() {
    assert_eq!(JABRA_MODELS.len(), 33);
    for (i, m) in JABRA_MODELS.iter().enumerate() {
        assert!(m.name.starts_with("Jabra "));
        assert_eq!(!m.products.is_empty(), m.readable(), "{}", m.name);
        assert!(
            !JABRA_MODELS[..i].iter().any(|o| o.name == m.name),
            "{} is there twice",
            m.name
        );
    }
    // Since 2026-12-29 the seven with Qualcomm's frames are readable too; they have no form.
    assert_eq!(JABRA_MODELS.iter().filter(|m| !m.readable()).count(), 0);
    assert_eq!(JABRA_MODELS.iter().filter(|m| m.is_gaia()).count(), 7);
    // 42 products have a form, two of them the speakerphone; each belongs to one model.
    assert_eq!(FORMS.len(), 40);
    let forms = JABRA_MODELS.iter().filter(|m| !m.is_gaia());
    let mut all: Vec<_> = forms.flat_map(|m| m.products).collect();
    all.sort_unstable();
    let mut listed: Vec<_> = FORMS.iter().map(|f| &f.product).collect();
    listed.sort_unstable();
    assert_eq!(all, listed);
}

// Rule H2, per product and setting: each change has something official for exactly this product, two separate sources, or a real
// device.
#[test]
fn every_change_of_every_product_has_a_basis() {
    for m in JABRA_MODELS {
        // Those with Qualcomm's frames have other commands: `gaia::tests`.
        let Some(settings) = m.settings().filter(|_| !m.is_gaia()) else {
            continue;
        };
        let mut offered = vec![0x7D];
        offered.extend((!settings.modes.is_empty() || settings.level).then_some(0xBE));
        offered.extend(settings.switches.iter().map(|s| s.byte()));
        offered.extend(settings.extras.iter().map(|e| e.byte()));
        for product in m.products {
            for setting in &offered {
                let id = u16::from_be_bytes([0x13, *setting]);
                // recorded on a real Elite 8 Active, whose form is older than these three
                if *product == 11847 && matches!(setting, 0xF0 | 0xF1) {
                    assert!(form(*product).unwrap().basis(*setting).is_none());
                    continue;
                }
                let basis = basis(*product, *setting);
                let Some(basis) = basis else {
                    panic!("{} {product}: {setting:02X} has no basis", m.name);
                };
                assert_eq!(basis.lacks(id), None, "{} {id:04X}", m.name);
            }
        }
    }
    assert!(
        basis(9447, 0xF0).is_none(),
        "a form does not name everything"
    );
}

#[test]
fn no_model_has_two_lists_for_one_question() {
    for m in JABRA_MODELS {
        let asked = |e: &Extra| {
            if m.is_gaia() {
                crate::jabra::gaia::encode(Request::Extra(*e)).unwrap()
            } else {
                e.question().to_vec()
            }
        };
        let mut seen: Vec<_> = m.extras().iter().map(asked).collect();
        let count = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), count, "{}", m.name);
        // One noise control, not two.
        let older = m
            .extras()
            .iter()
            .any(|e| matches!(e, Extra::OlderNoiseControl | Extra::NoiseCancelling));
        assert!(!older || m.modes().is_empty(), "{}", m.name);
    }
}

// provenance: derived-doc, PairFree docs/jabra/SETTINGS.md (67877f4), the option columns of "SideTone_level" (L253, L305, L463,
// L653), "Sleep_delay", "Auto_sleep", "Power_Off_Timer" (L312, L394, L422) and "Control_for_pause_and_resume_music" (L255, L375).
#[test]
fn the_lists_that_differ_go_to_the_models_that_have_them() {
    let has = |name: &str, extra| model(name).extras().contains(&extra);
    for (name, small, long) in [
        ("Jabra Elite 65t", true, false),
        ("Jabra Elite Active 65t", true, false),
        ("Jabra Elite 75t", true, false),
        ("Jabra Elite Active 75t", true, false),
        ("Jabra Evolve 65t", true, false),
        ("Jabra Elite 85t", false, false),
        ("Jabra Elite 7 Pro", false, false),
        ("Jabra Elite 45h", false, false),
        ("Jabra Elite 85h", false, true),
        ("Jabra Evolve2 Buds", false, true),
        ("Jabra Evolve2 65", false, true),
    ] {
        assert_eq!(has(name, Extra::SmallSidetone), small, "{name}");
        assert_eq!(has(name, Extra::Sidetone), !small, "{name}");
        assert_eq!(has(name, Extra::LongSleepTimer), long, "{name}");
    }
    assert!(!has("Jabra Evolve 65t", Extra::PauseWhenApart));
    assert!(!has("Jabra Evolve 65t", Extra::CallerName));
}

// What was on offer before the forms were read stays: docs/jabra-id-audit.md, "Models".
#[test]
fn the_models_that_were_tried_keep_what_they_had() {
    let elite_8 = model("Jabra Elite 8 Active");
    assert_eq!(elite_8.products, [0x2E47]);
    assert!(elite_8.has_events() && elite_8.has_hear_through_level());
    assert_eq!(elite_8.switches(), Switch::ALL);
    assert_eq!((elite_8.modes().len(), elite_8.extras().len()), (3, 11));
    let elite_10 = model("Jabra Elite 10");
    assert_eq!(elite_10.products, [0x2E46]);
    assert!(elite_10.has_events() && elite_10.takes_curve_alone());
    assert!(elite_10.has_hear_through_level());
    assert_eq!(model("Jabra Elite 85t").modes().len(), 3);
    assert_eq!(
        model("Jabra Evolve2 55").modes(),
        [NoiseMode::Off, NoiseMode::Anc]
    );
    // Only on these two was the mask seen to be taken.
    let events = JABRA_MODELS.iter().filter(|m| m.has_events()).count();
    assert_eq!(events, 2);
}

#[test]
fn a_session_needs_the_whole_name_and_the_serial_port() {
    let found = |name, uuids: &[_]| {
        match_readable(&DeviceFacts {
            name,
            modalias: None,
            uuids,
        })
        .map(|m| m.name)
    };
    let spp = [SPP_UUID];
    assert_eq!(
        found(Some("Jabra Elite 8 Active"), &spp),
        Some("Jabra Elite 8 Active")
    );
    assert_eq!(found(Some("Jabra Elite 8 Active"), &[]), None);
    // The second generation is another product, 11866, with its own form.
    assert_eq!(
        found(Some("Jabra Elite 8 Active Gen 2"), &spp),
        Some("Jabra Elite 8 Active Gen 2")
    );
    assert_eq!(found(Some("My Jabra Elite 8 Active"), &spp), None);
    assert_eq!(found(Some("Jabra Elite 5"), &spp), Some("Jabra Elite 5"));
    assert_eq!(found(Some("Jabra"), &spp), None);
    assert_eq!(found(None, &spp), None);
}
