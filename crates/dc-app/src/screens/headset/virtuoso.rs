//! The page of a Corsair headset that changes settings in a short visit in software mode: the headset kit and a pop warning before changes.

use dc_api::headsets::{HeadsetSnapshot, HeadsetState, VirtuosoSetting, VirtuosoState};
use egui::{Color32, Context, Ui};

use crate::headsets::{HeadsetHub, VirtuosoIntent};
use crate::paint::svg::{Icon, Svgs};
use crate::screens::Intent;
use crate::screens::kit::draw_page;
use crate::theme::tokens::Palette;
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Group, Opt, Page, Range, Row, Slider, Value};
use crate::view::time::{Now, day_time};
use crate::widgets::banner::{BannerButton, BannerKind, banner, banner_with_actions};
use crate::widgets::button::BtnKind;
use crate::widgets::dialog::{DialogOutcome, DialogSpec, dialog};

const RECOVERY: &str = "The headset may still be in settings mode. Device Center will try to restore normal operation.";

type Change = (VirtuosoSetting, u8);

fn title(setting: VirtuosoSetting) -> &'static str {
    match setting {
        VirtuosoSetting::Sidetone => "Sidetone level",
        VirtuosoSetting::PowerOff => "Turn off when not used",
        VirtuosoSetting::Brightness => "Light brightness",
    }
}

fn words(setting: VirtuosoSetting, value: u8) -> String {
    match setting {
        VirtuosoSetting::PowerOff => match value {
            0 => "Never".to_owned(),
            1 => "1 minute".to_owned(),
            v => format!("{v} minutes"),
        },
        VirtuosoSetting::Sidetone | VirtuosoSetting::Brightness => format!("{value}%"),
    }
}

fn setting_row(
    xt: &VirtuosoState,
    setting: VirtuosoSetting,
    reading: Option<u8>,
    enabled: bool,
) -> Row<Change> {
    let title = title(setting).to_owned();
    let sub = Some(
        match setting {
            VirtuosoSetting::Sidetone => "How loudly you hear your own voice",
            VirtuosoSetting::PowerOff => "Minutes until an unused headset switches itself off",
            VirtuosoSetting::Brightness => "Brightness of the headset lights",
        }
        .to_owned(),
    );
    let Some(value) = reading else {
        return Row::Value(Value {
            title,
            sub,
            value: None,
        });
    };
    if setting == VirtuosoSetting::Brightness {
        return Row::Choice(Choice {
            title,
            sub,
            options: [(0, "Off"), (100, "Full")]
                .into_iter()
                .map(|(level, label)| Opt {
                    label: label.to_owned(),
                    on: value == level,
                    pending: false,
                    target: (setting, level),
                })
                .collect(),
            enabled,
            notes: if matches!(value, 0 | 100) {
                Vec::new()
            } else {
                vec![words(setting, value)]
            },
            line: WriteLine::None,
            retry: None,
        });
    }
    let (min, max) = if setting == VirtuosoSetting::Sidetone {
        (0, 100)
    } else {
        xt.power_off_range()
    };
    Row::Slider(Slider {
        title,
        sub,
        value: i32::from(value),
        words: words(setting, value),
        range: Range::new(i32::from(min), i32::from(max)),
        enabled,
        notes: Vec::new(),
        targets: (min..=max).map(|level| (setting, level)).collect(),
        line: WriteLine::None,
        retry: None,
    })
}

fn page(xt: &VirtuosoState, current: bool, pending: bool, now: &Now) -> Page<Change> {
    let read_at = xt.read_at.filter(|_| current && !xt.recovery_pending);
    let show = |value| if read_at.is_some() { value } else { None };
    let entries = [
        ("Microphone", VirtuosoSetting::Sidetone, xt.sidetone),
        ("Power", VirtuosoSetting::PowerOff, xt.power_off),
        ("Lights", VirtuosoSetting::Brightness, xt.brightness),
    ];
    let groups = entries
        .into_iter()
        .filter(|(_, setting, _)| xt.offers(*setting))
        .map(|(group, setting, value)| Group {
            title: group.to_owned(),
            rows: vec![setting_row(xt, setting, show(value), !pending)],
            note: None,
        })
        .collect();
    Page::Groups {
        groups,
        footnote: read_at.map(|at| format!("Settings read {}.", day_time(at, now))),
    }
}

pub(super) fn show(
    ui: &mut Ui,
    hub: &HeadsetHub,
    who: (String, Color32),
    (s, xt): (&HeadsetSnapshot, &VirtuosoState),
    now: &Now,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = s.peripheral.id;
    let pending = hub.virtuoso.pending(id);
    if xt.recovery_pending {
        let actions = [BannerButton {
            label: "Try now",
            kind: BtnKind::Plain,
            name: Some("Try restoring normal headset operation now"),
        }];
        let actions = if pending { &[][..] } else { &actions[..] };
        let (_, clicked) = banner_with_actions(
            ui,
            BannerKind::Warn,
            "Restore normal operation",
            RECOVERY,
            actions,
            svgs,
            pal,
        );
        if clicked.is_some() {
            return Some(Intent::Virtuoso(VirtuosoIntent::Restore(id)));
        }
    }
    banner(
        ui,
        BannerKind::Warn,
        "Before changing settings",
        &xt.warning(),
        svgs,
        pal,
    );
    if pending {
        banner(
            ui,
            BannerKind::Info,
            "",
            "Waiting for the headset to confirm…",
            svgs,
            pal,
        );
    } else if let Some(Err(error)) = hub.virtuoso.result(id) {
        let text = error.to_string();
        banner(ui, BannerKind::Warn, "", &text, svgs, pal);
    }
    let page = page(xt, s.state == HeadsetState::On, pending, now);
    draw_page(ui, id, who, &page, svgs, pal)
        .map(|(setting, value)| Intent::Virtuoso(VirtuosoIntent::Ask(id, setting, value)))
}

pub(in crate::screens) fn confirm(
    ctx: &Context,
    (headset, xt): (&HeadsetSnapshot, &VirtuosoState),
    (setting, value): Change,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let name = crate::view::headset::name(headset);
    let effect = format!("{} to {}", title(setting), words(setting, value));
    let model = format!("Corsair {}", xt.model);
    let warning = xt.warning();
    let facts = [
        ("Device", name.as_str()),
        ("Model", model.as_str()),
        ("Part", "Headset"),
        ("Effect", effect.as_str()),
    ];
    let spec = DialogSpec {
        icon: Icon::Warn,
        icon_color: pal.orange,
        title: "Change headset setting?",
        body: &[(warning.as_str(), false)],
        facts: &facts,
        cancel: "Cancel",
        confirm: "Apply change",
        confirm_kind: BtnKind::Primary,
    };
    match dialog(ctx, &spec, svgs, pal) {
        DialogOutcome::Confirm => Some(Intent::Virtuoso(VirtuosoIntent::Confirm)),
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(Intent::CancelDialog),
        DialogOutcome::Open => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offline_or_recovering_headset_does_not_show_a_current_value_or_allow_a_change() {
        // Fictional values; rule A2 requires missing values while disconnected or recovering.
        let at = dc_core::Timestamp::from_millis(0);
        let tz = jiff::tz::TimeZone::UTC;
        let now = Now { at, tz };
        for (current, recovery_pending) in [(false, false), (true, true)] {
            let xt = VirtuosoState {
                product: 0x0A64,
                model: "Virtuoso RGB Wireless XT",
                sidetone: Some(34),
                power_off: Some(16),
                brightness: Some(100),
                recovery_pending,
                read_at: Some(at),
            };
            let Page::Groups { groups, .. } = page(&xt, current, false, &now) else {
                panic!("expected settings groups");
            };
            assert_eq!(groups.len(), 3);
            assert!(
                groups
                    .iter()
                    .flat_map(|g| &g.rows)
                    .all(|row| matches!(row, Row::Value(Value { value: None, .. })))
            );
        }
    }

    #[test]
    fn a_pending_operation_locks_other_settings() {
        // The values are fictional. Rule A5 disables controls until the request is confirmed.
        let xt = VirtuosoState {
            product: 0x0A64,
            ..VirtuosoState::default()
        };
        let Row::Slider(timer) = setting_row(&xt, VirtuosoSetting::PowerOff, Some(16), false)
        else {
            panic!("expected timer slider");
        };
        assert_eq!(timer.value, 16);
        assert_eq!(timer.write(17), None);
    }

    #[test]
    fn a_headset_shows_only_the_settings_that_it_offers() {
        // The values are fictional.
        let at = dc_core::Timestamp::from_millis(0);
        let now = Now {
            at,
            tz: jiff::tz::TimeZone::UTC,
        };
        for (product, rows) in [(0x0A64, 3), (0x2A02, 2), (0x0A6B, 1)] {
            let xt = VirtuosoState {
                product,
                power_off: Some(16),
                read_at: Some(at),
                ..VirtuosoState::default()
            };
            let Page::Groups { groups, .. } = page(&xt, true, false, &now) else {
                panic!("expected settings groups");
            };
            assert_eq!(groups.len(), rows, "{product:04x}");
        }
    }
}
