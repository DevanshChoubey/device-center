//! The icon and art assets are the mock's SVG, character for character.

use dc_app::paint::svg::{Art, Icon};

fn mock() -> std::io::Result<String> {
    // derived-doc: design/mock/index.html, commit 3c2d043 (approved 2026-11-29); `I.wind` from the
    // Wind change, commit 2428585 (owner, 2026-11-30).
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../design/mock/index.html");
    std::fs::read_to_string(path)
}

/// The icons of the Batteries page as `design/mock/batteries.js` writes them (approved 2026-12-22):
/// `S16('<paths>')`, its frame being the one `S16` of that file, put around `<paths>` here.
fn batteries_mock() -> std::io::Result<String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../design/mock/batteries.js"
    );
    Ok(framed(&std::fs::read_to_string(path)?))
}

/// Every `S16('<paths>')` of a script in the frame of its own `S16`.
fn framed(script: &str) -> String {
    let frame = script
        .split_once("const S16 = p => `")
        .and_then(|(_, rest)| rest.split_once('`'))
        .and_then(|(frame, _)| frame.split_once("${p}"));
    let (before, after) = frame.unwrap_or_default();
    script
        .split("S16('")
        .skip(1)
        .filter_map(|rest| rest.split_once("')"))
        .map(|(paths, _)| [before, paths, after, "\n"].concat())
        .collect::<Vec<_>>()
        .concat()
}

/// The mice and keyboards of the mock, whose drawings (`ART_IN`) are in a file of their own.
fn inputs_mock() -> std::io::Result<String> {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../design/mock/inputs.js"
    ))
}

fn without_xmlns(svg: &str) -> String {
    svg.replacen(r#" xmlns="http://www.w3.org/2000/svg""#, "", 1)
}

#[test]
fn icon_sources_appear_verbatim_in_mock() -> std::io::Result<()> {
    let inputs = inputs_mock()?;
    let mock = mock()? + &batteries_mock()? + &inputs + &framed(&inputs);
    for icon in Icon::ALL {
        let src = icon.source();
        assert!(
            src.contains(r#"xmlns="http://www.w3.org/2000/svg""#),
            "{icon:?}"
        );
        assert!(
            mock.contains(&without_xmlns(src)),
            "{icon:?} is not in the mock"
        );
    }
    for art in Art::ALL {
        let src = art.source();
        if art == Art::Buttons {
            // The mock draws it in a box of its own size and fills it with a colour of its own: the shapes are
            // compared one by one.
            let body = src.replace("var(--card)", "var(--in-body)");
            let shapes = body.split_inclusive("/>").filter_map(|s| {
                let start = s.rfind("<path").or_else(|| s.rfind("<rect"))?;
                s.get(start..)
            });
            let shapes: Vec<&str> = shapes.collect();
            assert_eq!(shapes.len(), 7);
            for shape in shapes {
                assert!(mock.contains(shape), "{shape} is not in the mock");
            }
            continue;
        }
        assert!(
            mock.contains(&without_xmlns(src)),
            "{art:?} is not in the mock"
        );
    }
    Ok(())
}

// Every file under assets/ belongs to a variant, so none is left stale after a rename.
#[test]
fn every_asset_file_is_used() -> std::io::Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
    for (dir, expected) in [("icons", Icon::ALL.len()), ("art", Art::ALL.len())] {
        let n = std::fs::read_dir(format!("{root}/{dir}"))?.count();
        assert_eq!(n, expected, "{dir}");
    }
    Ok(())
}

#[test]
fn variants_are_the_mocks_42_icons_and_7_drawings() {
    // derived-doc: the first mock's 27 icons plus the Add flow's `bt`, `check`, `cross` and `dot`
    // (design/mock/index.html:1123-1128, `I2`, commit ad7aa27), the tray's `unlink`, the
    // Microphone row's `mic` (`IF`, New features, approved by the owner 2026-12-05) and the
    // OnePlus strip's `adaptive` (`I.adaptive`, G105, drawn at the owner's request 2026-12-16),
    // and the six kinds of device of the Batteries page (design/mock/batteries.js `ICON`,
    // approved by the owner 2026-12-22). The drawings: the first mock's four, a mouse and a keyboard
    // (design/mock/inputs.js `ART_IN`, approved by the owner 2026-12-23), and the mouse with the numbers of
    // its buttons (`mouseArt`). That file also has the icons for "put back" and for the depth of a key (`ICO`).
    assert_eq!(Icon::ALL.len(), 42);
    assert_eq!(Art::ALL.len(), 7);
}
