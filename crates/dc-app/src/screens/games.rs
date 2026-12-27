//! Games (design/mock/games.js, approved 2026-12-27 by the coordinator, under the owner's delegation): what mouse, keyboard and
//! headset do while a game runs. The list, one game, adding one, the row in Settings and the line on Home. What the devices do
//! is chosen on `make`.

use dc_api::desktop::games::InstalledGame;
use dc_api::desktop::programs::NoList;
use dc_api::scenes::{Group, Left, Meant, Run, Scene, Sign, Stands, meant};
use egui::{Ui, WidgetInfo, WidgetType, vec2};

use super::Intent;
use super::actions::make::{SEARCH_LETTERS, field};
use super::headphones::footnote_of;
use super::scenes::{SceneIntent, ask, buttons, head, holds, item_row, lead, spec};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::scenes::{Kept, ScenesPage};
use crate::theme::size::CHECK_ACTIONS_TOP;
use crate::theme::tokens::Palette;
use crate::view::time::{Now, at_phrase};
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

pub mod make;

/// The page's head and the row's title in Settings.
pub const HEAD: &str = "Games";
/// The row's line in Settings.
pub const ROW_SUB: &str = "What your devices do while a game runs";
/// Under the head.
pub const LEAD: &str = "What your mouse, keyboard and headset do while a game runs. When it ends, the values from before go back.";
/// In its place while there is no game.
pub const EMPTY: &str = "What your mouse, keyboard and headset do while a game runs: another DPI, another light, noise \
                         cancelling. When the game ends, the values from before go back.";
/// Adds one, and the head of the pages that do.
pub const ADD: &str = "Add a game";
/// Under the list.
pub const RULES: &str = "They stay on while the game runs, also when another window is in front. When two of them run, the \
                         one that was started last counts. Meanwhile scenes do not switch by the program in front.";
/// Under the switch of a game.
pub const LOOKS: &str = "While this is on, Device Center looks every 5 seconds at the names of the programs you have running, \
                         and of a game from Steam at its number. It compares them with your games and keeps, shows and logs \
                         nothing else.";
/// What happens to what is not stored.
pub const AGAIN: &str = "This is not stored in the device. If it sleeps or is switched off during the game, it is set again \
                         when it wakes. A change you make with a button of the device just before it sleeps cannot be told \
                         from that.";
/// In a Flatpak, in place of the switch's note.
pub const SANDBOX: &str = "In this Flatpak, Device Center cannot see which programs run, so nothing changes with a game. The \
                           packages on the download page can.";
/// The head of the same on the list.
pub const SANDBOX_HEAD: &str = "Not possible in this Flatpak.";
/// When the system was asked and did not say.
pub const FAILED: &str =
    "The system did not say which programs run, so nothing changes with a game.";
/// The switch of a game.
pub const SWITCH: &str = "Change with this game";
/// Under it while it is off.
pub const SWITCH_OFF: &str = "Off. Until you turn it on, Device Center does not look at what runs.";
/// Under the noise control of a game.
pub const NOISE: &str = "Noise control changes at most once in 30 seconds this way, and what you change yourself stays.";
/// Under the head of the list to choose from.
pub const CHOOSE: &str = "Choose the game.";
/// While the games are looked for.
pub const LOOKING: &str = "Looking for games on this computer\u{2026}";
/// When there are none.
pub const NO_GAMES: &str =
    "No games were found on this computer. Start the game once, and Device Center adds it.";
/// The search.
pub const SEARCH: &str = "Search";
/// The two groups of the list.
pub const STEAM: &str = "From Steam";
/// The second, when there is a first.
pub const OTHERS: &str = "Other games";
/// Under them.
pub const LOCAL: &str =
    "Read from Steam's own list and the menu of this computer. Nothing is sent.";
/// A game that is there already.
pub const ADDED: &str = "Added";
/// Under it.
pub const ADDED_SUB: &str = "In your games already";
/// Leads to starting it once.
pub const NOT_LISTED: &str = "It is not in the list";
/// The same when there is no list.
pub const START: &str = "Start it once";
/// Under the head of that page.
pub const START_LEAD: &str =
    "Start the game now and wait until you see its first picture. Then come back here.";
/// While nothing was started.
pub const WAITING: &str = "Waiting for a program to start\u{2026}";
/// The group of what was started.
pub const STARTED: &str = "Started since then";
/// Under it.
pub const STARTED_NOTE: &str =
    "Choose the game. If you are not sure, take the name that is most like it.";
/// What that page looks at.
pub const START_LOOKS: &str = "While this page is open, Device Center looks at the names of all programs you start and shows \
                               them here. It forgets them when you leave the page.";
/// Asks whether to remove a game.
pub const REMOVE_ASK: &str = "Remove\u{2026}";
/// Removes it.
pub const REMOVE: &str = "Remove";
/// What that leaves alone.
pub const REMOVE_SUB: &str = "The game stays on your computer. Your devices stay as they are.";
/// Puts back what a device kept from a game.
pub const PUT_BACK: &str = "Put back";
const CANCEL: &str = "Cancel";

/// What the pages of the games ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameIntent {
    /// Open the list to choose from.
    Pick,
    /// What is typed over it.
    Search(String),
    /// Wait for a program to start.
    Start,
    /// Add this one, called so.
    Add(String, Sign),
    /// Open its page.
    Open(String),
    /// Let the open one change the devices, or stop.
    Switch(bool),
    /// Put back what did not go back.
    PutBack,
}

fn game(intent: GameIntent) -> Intent {
    ask(SceneIntent::Game(intent))
}

const fn to(page: ScenesPage) -> Intent {
    Intent::Go(Route::Scenes(page))
}

/// Whether the page "New" is about a game.
#[must_use]
pub fn is_new(core: &AppCore) -> bool {
    core.scenes.draft().is_some_and(|d| d.group == Group::Games)
}

/// Draws a page of the games.
pub(super) fn show(
    ui: &mut Ui,
    core: &AppCore,
    page: ScenesPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match page {
        ScenesPage::PickGame => pick(ui, core, svgs, pal),
        ScenesPage::StartGame => started(ui, core, svgs, pal),
        ScenesPage::Game => one(ui, core, svgs, pal),
        ScenesPage::Games
        | ScenesPage::List
        | ScenesPage::One
        | ScenesPage::New
        | ScenesPage::Import => list(ui, core, svgs, pal),
    }
}

/// The row in Settings, in a group of its own.
pub(super) fn settings_group(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, HEAD, pal);
    group(ui, pal, |ui| {
        let link = RowSpec {
            chevron: true,
            ..spec(HEAD, Some(ROW_SUB))
        };
        if row(ui, svgs, &link, pal).clicked() {
            intent = Some(to(ScenesPage::Games));
        }
    });
    intent
}

/// Whether Home has a line: a game is on, or something did not go back.
#[must_use]
pub fn on_home(core: &AppCore) -> bool {
    core.left_by_game().is_some()
        || matches!(core.game_stands(), Stands::On(..) | Stands::GoingBack(..))
}

/// The line on Home, in a group that is open.
pub(super) fn home_row(
    ui: &mut Ui,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let running = matches!(core.game_stands(), Stands::On(..) | Stands::GoingBack(..));
    if let Some((name, left)) = core.left_by_game().filter(|_| !running) {
        let title = format!("{name} has ended");
        let sub = not_back(&left);
        row_with(ui, svgs, &spec(&title, Some(&sub)), pal, |ui| {
            if btn(ui, PUT_BACK, BtnKind::Plain, true, true, pal).clicked() {
                intent = Some(game(GameIntent::PutBack));
            }
        });
        return intent;
    }
    let (title, sub) = match core.game_stands() {
        Stands::On(name, ..) => {
            let now = core.game_standing()?;
            let words = [Some(now.line()), now.end().map(str::to_owned)];
            let words = words.into_iter().flatten().chain(now.notes);
            let sub = words.collect::<Vec<_>>().join(" ");
            (format!("{name} is running"), sub)
        }
        Stands::GoingBack(name, run) => (format!("{name} has ended"), going(run)),
        Stands::Nothing | Stands::Ended(..) => return None,
    };
    let link = RowSpec {
        chevron: true,
        ..spec(&title, Some(&sub))
    };
    if row(ui, svgs, &link, pal).clicked() {
        intent = Some(to(ScenesPage::Games));
    }
    intent
}

/// "Putting back: 1 of 3…".
fn going(run: &Run) -> String {
    let (back, of) = run.count();
    format!("Putting back: {back} of {of}\u{2026}")
}

/// "Not put back: Noise control on Studio Cans."
#[must_use]
pub fn not_back(left: &[Left]) -> String {
    let each = left.iter().map(|l| format!("{} on {}", l.title, l.device));
    format!("Not put back: {}.", each.collect::<Vec<_>>().join(", "))
}

/// How it stands with the game that runs, or with the last one.
fn status(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let left = core.left_by_game();
    let (kind, bold, rest) = match core.game_stands() {
        Stands::GoingBack(name, run) => {
            let text = format!("{name} has ended. {}", going(run));
            waits(ui, &text, pal);
            return None;
        }
        Stands::On(name, run, not_kept) => running(core, name, run, not_kept, &now),
        Stands::Ended(name, run) => ended(name, run, left.as_ref().map(|(_, left)| &left[..])),
        Stands::Nothing => {
            let (name, left) = left.as_ref()?;
            let bold = format!("{name} has ended.");
            (BannerKind::Warn, bold, not_back(left))
        }
    };
    let back = [BannerButton {
        label: PUT_BACK,
        kind: BtnKind::Plain,
        name: None,
    }];
    let on = matches!(core.game_stands(), Stands::On(..));
    let actions = if left.is_some() && !on {
        &back[..]
    } else {
        &[]
    };
    let clicked = banner_with_actions(ui, kind, &bold, &rest, actions, svgs, pal).1;
    clicked.map(|_| game(GameIntent::PutBack))
}

fn running(
    core: &AppCore,
    name: &str,
    run: &Run,
    not_kept: bool,
    now: &Now,
) -> (BannerKind, String, String) {
    if not_kept {
        let bold = format!("{name} is running, but nothing was changed.");
        let rest = "The values from before could not be saved on this computer, and without them they could not be put back.";
        return (BannerKind::Warn, bold, rest.to_owned());
    }
    let kind = if run.all_set() {
        BannerKind::Info
    } else {
        BannerKind::Warn
    };
    let mut rest = Vec::new();
    if let Some(standing) = core.game_standing() {
        rest.push(standing.line());
        rest.extend(standing.end().map(str::to_owned));
        rest.extend(standing.notes);
    }
    if let Some((device, at)) = core.set_again() {
        let when = at_phrase(at, now);
        rest.push(format!(
            "{device} was away and got its values again {when}."
        ));
    }
    let others = core.other_games();
    if !others.is_empty() {
        let run = if others.len() == 1 { "runs" } else { "run" };
        rest.push(format!(
            "{} {run} too: the game that was started last counts.",
            others.join(", ")
        ));
    }
    (kind, format!("{name} is running."), rest.join(" "))
}

/// "Back as it was, but for DPI now on Basilisk V3 Pro: you changed that yourself."
fn but_for(changed: &[String]) -> String {
    let all = changed.join(", ");
    format!("Back as it was, but for {all}: you changed that yourself.")
}

fn ended(name: &str, run: &Run, left: Option<&[Left]>) -> (BannerKind, String, String) {
    let bold = format!("{name} has ended.");
    let failures = run.failures();
    if failures.is_empty() {
        let rest = "Everything is back as it was. Each device confirmed it.";
        return (BannerKind::Info, bold, rest.to_owned());
    }
    match left {
        None => {
            let rest = run
                .only_changed()
                .map_or_else(|| failures.join(" "), |all| but_for(&all));
            (BannerKind::Info, bold, rest)
        }
        Some(left) => {
            let rest = format!(
                "{} {} Nothing is tried again by itself.",
                failures.join(" "),
                not_back(left)
            );
            (BannerKind::Warn, bold, rest)
        }
    }
}

fn waits(ui: &mut Ui, text: &str, pal: &Palette) {
    group(ui, pal, |ui| {
        let line = StatusLine {
            text,
            error: false,
            spinning: true,
            retry: Retry::None,
        };
        status_line_in_card(ui, &line, pal);
    });
}

fn list(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, HEAD, pal);
    match core.scenes.kept() {
        Kept::Reading => {
            waits(ui, "Reading your games\u{2026}", pal);
            return None;
        }
        Kept::Failed(error) => {
            let rest = format!("{error} It is left as it is, and nothing is changed in it.");
            let bold = "Your games could not be read.";
            banner_with_actions(ui, BannerKind::Warn, bold, &rest, &[], svgs, pal);
            return None;
        }
        Kept::Ready => {}
    }
    let mut intent = None;
    if core.no_games() {
        banner_with_actions(ui, BannerKind::Warn, SANDBOX_HEAD, SANDBOX, &[], svgs, pal);
    } else if core.games_failed() {
        banner_with_actions(ui, BannerKind::Warn, FAILED, "", &[], svgs, pal);
    } else {
        intent = status(ui, core, svgs, pal);
    }
    let games = &core.scenes.library().games;
    lead(ui, if games.is_empty() { EMPTY } else { LEAD }, pal);
    if !games.is_empty() {
        let places = core.scene_places();
        group(ui, pal, |ui| {
            for one in games {
                let what = holds(Group::Games, one, &core.scene_devices(one, &places));
                let sub = format!("{what}{}", mark(core, one));
                let link = RowSpec {
                    chevron: true,
                    ..spec(&one.name, Some(&sub))
                };
                let clicked = ui.push_id(&one.name, |ui| row(ui, svgs, &link, pal).clicked());
                if clicked.inner {
                    intent = Some(game(GameIntent::Open(one.name.clone())));
                }
            }
        });
    }
    if !core.no_games() {
        if buttons(ui, &[(ADD, BtnKind::Primary, true)], pal).is_some() {
            intent = Some(game(GameIntent::Pick));
        }
        if !games.is_empty() {
            footnote_of(ui, RULES, pal);
        }
    }
    intent
}

/// " · running" or " · off" behind what a game does.
fn mark(core: &AppCore, one: &Scene) -> &'static str {
    let on = matches!(core.game_stands(), Stands::On(name, ..) if name == one.name);
    if on || core.other_games().contains(&one.name.as_str()) {
        " \u{b7} running"
    } else if one.by_program {
        ""
    } else {
        " \u{b7} off"
    }
}

fn pick(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, ADD, pal);
    let all = match core.scenes.found_games() {
        None => {
            lead(ui, CHOOSE, pal);
            waits(ui, LOOKING, pal);
            return None;
        }
        Some(Err(NoList::Sandbox)) => {
            lead(ui, SANDBOX, pal);
            return None;
        }
        Some(Err(NoList::Nothing)) => {
            lead(ui, NO_GAMES, pal);
            let all = [
                (START, BtnKind::Primary, true),
                (CANCEL, BtnKind::Plain, true),
            ];
            return after(buttons(ui, &all, pal), GameIntent::Start);
        }
        Some(Ok(all)) => all,
    };
    lead(ui, CHOOSE, pal);
    let mut intent = None;
    group(ui, pal, |ui| {
        let pad = egui::Margin::symmetric(16, 12);
        egui::Frame::NONE.inner_margin(pad).show(ui, |ui| {
            let size = vec2(ui.available_width(), 30.0);
            let now = core.game_search();
            if let Some(text) = field(ui, SEARCH, now, size, SEARCH_LETTERS, pal) {
                intent = Some(game(GameIntent::Search(text)));
            }
        });
    });
    let wanted = core.game_search().trim().to_lowercase();
    let fits = |g: &&InstalledGame| g.name.to_lowercase().contains(&wanted);
    let (steam, others): (Vec<&InstalledGame>, Vec<&InstalledGame>) = all
        .iter()
        .filter(fits)
        .partition(|g| matches!(Sign::from(g.sign.clone()), Sign::Steam { .. }));
    let rest = if steam.is_empty() { HEAD } else { OTHERS };
    for (title, games) in [(STEAM, &steam), (rest, &others)] {
        if !games.is_empty() {
            group_title(ui, title, pal);
            intent = rows(ui, core, games, svgs, pal).or(intent);
        }
    }
    if steam.is_empty() && others.is_empty() {
        let text = format!("No game has \u{201c}{wanted}\u{201d} in its name.");
        footnote_of(ui, &text, pal);
    }
    footnote_of(ui, LOCAL, pal);
    let all = [
        (NOT_LISTED, BtnKind::Plain, true),
        (CANCEL, BtnKind::Plain, true),
    ];
    after(buttons(ui, &all, pal), GameIntent::Start).or(intent)
}

/// The first button does `first`, the other one leads back.
fn after(clicked: Option<usize>, first: GameIntent) -> Option<Intent> {
    Some(match clicked? {
        0 => game(first),
        _ => to(ScenesPage::Games),
    })
}

fn rows(
    ui: &mut Ui,
    core: &AppCore,
    games: &[&InstalledGame],
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    group(ui, pal, |ui| {
        for (at, one) in games.iter().enumerate() {
            let sign = Sign::from(one.sign.clone());
            let there = core.scenes.library().of_game(&sign).is_some();
            let line = RowSpec {
                value: there.then_some(ADDED),
                chevron: !there,
                ..spec(&one.name, there.then_some(ADDED_SUB))
            };
            let clicked = ui
                .push_id(at, |ui| row(ui, svgs, &line, pal).clicked())
                .inner;
            if clicked && !there {
                intent = Some(game(GameIntent::Add(one.name.clone(), sign)));
            }
        }
    });
    intent
}

fn started(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, ADD, pal);
    lead(ui, START_LEAD, pal);
    let names = core.started_programs();
    let mut intent = None;
    if names.is_empty() {
        waits(ui, WAITING, pal);
    } else {
        group_title(ui, STARTED, pal);
        group(ui, pal, |ui| {
            for name in &names {
                let link = RowSpec {
                    chevron: true,
                    ..spec(name, None)
                };
                let clicked = ui.push_id(name, |ui| row(ui, svgs, &link, pal).clicked());
                if clicked.inner {
                    let sign = Sign::Program(name.clone());
                    intent = Some(game(GameIntent::Add(name.clone(), sign)));
                }
            }
        });
        footnote_of(ui, STARTED_NOTE, pal);
    }
    footnote_of(ui, START_LOOKS, pal);
    if buttons(ui, &[(CANCEL, BtnKind::Plain, true)], pal).is_some() {
        intent = Some(to(ScenesPage::Games));
    }
    intent
}

fn one(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (_, scene) = core.scenes.opened()?;
    head(ui, &scene.name, pal);
    let mine = match core.game_stands() {
        Stands::On(name, ..) | Stands::GoingBack(name, _) | Stands::Ended(name, _) => {
            name == scene.name
        }
        Stands::Nothing => core
            .left_by_game()
            .is_some_and(|(name, _)| name == scene.name),
    };
    let mut intent = mine.then(|| status(ui, core, svgs, pal)).flatten();
    ui.add_space(CHECK_ACTIONS_TOP);
    intent = switch_row(ui, core, scene, svgs, pal).or(intent);
    let note = if core.no_games() {
        SANDBOX
    } else if core.games_failed() {
        FAILED
    } else {
        LOOKS
    };
    footnote_of(ui, note, pal);
    let places = core.scene_places();
    for part in &scene.parts {
        let place = match meant(part, &places) {
            Meant::One(place) => Some(place),
            Meant::None | Meant::Several => None,
        };
        let model = part.model.as_deref().unwrap_or("A device");
        group_title(ui, place.map_or(model, |p| p.name.as_str()), pal);
        group(ui, pal, |ui| {
            for item in &part.items {
                item_row(ui, Group::Games, item, place, svgs, pal);
            }
        });
        if super::scenes::untried(&part.items, place) {
            footnote_of(ui, super::scenes::UNTRIED, pal);
        }
        if let Some(note) = make::note(&part.items, place) {
            footnote_of(ui, note, pal);
        }
        if place.is_none() {
            footnote_of(ui, &super::scenes::not_here(part, &places), pal);
        }
    }
    let asks = core.scenes.asks_to_delete();
    if asks {
        ui.add_space(CHECK_ACTIONS_TOP);
        group(ui, pal, |ui| {
            let title = format!("Remove {}?", scene.name);
            row_with(ui, svgs, &spec(&title, Some(REMOVE_SUB)), pal, |ui| {
                if btn(ui, REMOVE, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(ask(SceneIntent::Delete));
                }
                if btn(ui, super::scenes::KEEP, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(ask(SceneIntent::AskDelete(false)));
                }
            });
        });
        return intent;
    }
    let all = [
        (super::scenes::AGAIN, BtnKind::Plain, true),
        (REMOVE_ASK, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(SceneIntent::Again)),
        Some(_) => Some(ask(SceneIntent::AskDelete(true))),
        None => intent,
    }
}

fn switch_row(
    ui: &mut Ui,
    core: &AppCore,
    scene: &Scene,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let on = scene.by_program;
    let possible = !core.no_games();
    let sub = if on || !possible {
        format!("On when {} starts, back when it has ended", scene.name)
    } else {
        SWITCH_OFF.to_owned()
    };
    let mut intent = None;
    group(ui, pal, |ui| {
        let line = RowSpec {
            value: (!possible).then_some("\u{2014}"),
            ..spec(SWITCH, Some(&sub))
        };
        row_with(ui, svgs, &line, pal, |ui| {
            if !possible {
                return;
            }
            let state = if on {
                SwitchState::On
            } else {
                SwitchState::Off
            };
            let drawn = switch(ui, state, false, true, pal);
            drawn.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, SWITCH));
            if drawn.clicked() {
                intent = Some(game(GameIntent::Switch(!on)));
            }
        });
    });
    intent
}
