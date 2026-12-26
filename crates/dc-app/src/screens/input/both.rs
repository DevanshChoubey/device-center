//! Actions and macros on one button. A button does one thing: either the device stores the key of an action, or it stores
//! which macro plays. So the page says what goes away before the other one is given. Only a macro that presses the key of an
//! action does two things, and that is said too.

use dc_api::actions::Action;
use dc_api::input_devices::{KeyAction, MacroPress, MacroStep};

use crate::core::AppCore;
use crate::core::actions::key_of;
use crate::screens::actions::key_words;
use crate::view::input::macros::{Line, NewView};

/// The action whose key this is.
fn action(core: &AppCore, now: Option<KeyAction>) -> Option<&Action> {
    core.actions.library().with_key(key_of(now?)?)
}

/// Under "Macros", for a button that has an action.
pub(super) fn instead_of_action(core: &AppCore, now: Option<KeyAction>) -> Option<String> {
    let name = &action(core, now)?.name;
    Some(format!(
        "It does the action {name} now. A macro takes its place; the action stays in Device Center."
    ))
}

/// Under "Actions", for a button that plays the macro `name`.
pub(crate) fn instead_of_macro(name: &str) -> String {
    format!(
        "It plays the macro {name} now. An action takes its place; the macro stays in the mouse."
    )
}

/// The actions that are done too when these keys are played, because one of them is theirs.
pub(super) fn also_does(core: &AppCore, steps: &[MacroStep]) -> Option<(String, String)> {
    let library = core.actions.library();
    let keys = steps.iter().filter_map(|step| match step.press {
        MacroPress::Key(key) => key_of(KeyAction::Key(key)),
        MacroPress::Mouse(_) | MacroPress::Media(_) => None,
    });
    let (key, action) = keys
        .filter_map(|key| Some((key, library.with_key(key)?)))
        .find(|(_, action)| action.on)?;
    Some((
        format!("It also does the action {}", action.name),
        format!(
            "It presses {}, the key of that action. While Device Center runs, both happen.",
            key_words(key)
        ),
    ))
}

/// Has the page of a new macro say so, and call the key of an action by the name of the action.
pub(super) fn name(
    view: &mut NewView,
    core: &AppCore,
    now: Option<KeyAction>,
    steps: &[MacroStep],
) {
    let sub = view.button.as_mut().and_then(|line| line.sub.as_mut());
    if let Some((sub, action)) = sub.zip(action(core, now)) {
        let key = action.key.map_or_default(key_words);
        let named = format!(
            "Does now: the action {}. The macro takes its place; the action stays in Device Center.",
            action.name
        );
        *sub = sub.replacen(&format!("Does now: {key}."), &named, 1);
    }
    view.notes
        .extend(also_does(core, steps).map(|(title, sub)| Line {
            title,
            sub: Some(sub),
            wrong: false,
            value: None,
        }));
}
