//! Embeds an `Info.plist` with the Bluetooth usage string into the macOS `dcx` binary, so a bare
//! command-line `dcx` prompts under TCC instead of being aborted when it touches Bluetooth.
//! On macOS a missing `OUT_DIR` or a failed plist write fails the build: a `dcx` without the
//! section would be aborted by TCC at its first Bluetooth access, and the bundle id is permanent
//! once users have granted it.
//!
//! On Windows, built on Windows, it embeds the version resource (product name and version) that
//! code signing checks (`packaging/windows/signpath/`); a failed resource compile fails the build.
//! A Windows check built on another system (`cargo check --target x86_64-pc-windows-msvc`) has
//! no resource compiler and embeds nothing; the release build runs on Windows and checks that the
//! resource is there. Other targets: nothing.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        return windows_version();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return ExitCode::SUCCESS;
    }
    macos_plist()
}

/// The Windows version resource, when the build runs on Windows (see the file comment).
fn windows_version() -> ExitCode {
    if !std::env::var("HOST").is_ok_and(|host| host.contains("windows")) {
        return ExitCode::SUCCESS;
    }
    let Ok(version) = std::env::var("CARGO_PKG_VERSION") else {
        return fail("CARGO_PKG_VERSION is not set, so dcx.exe would have no version resource");
    };
    let mut resource = winresource::WindowsResource::new();
    resource
        .set("ProductName", "device-center")
        .set("FileDescription", "dcx, the device-center command line")
        .set("InternalName", "dcx")
        .set("OriginalFilename", "dcx.exe")
        .set("CompanyName", "device-center contributors")
        .set(
            "LegalCopyright",
            "Copyright DevanshChoubey. AGPL-3.0-or-later.",
        )
        .set("ProductVersion", &version)
        .set("FileVersion", &version);
    match resource.compile() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&format!(
            "could not embed the dcx.exe version resource: {error}"
        )),
    }
}

/// The macOS `Info.plist` section (see the file comment).
fn macos_plist() -> ExitCode {
    let Ok(version) = std::env::var("CARGO_PKG_VERSION") else {
        return fail("CARGO_PKG_VERSION is not set, so the dcx Info.plist would have no version");
    };
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
<key>CFBundleIdentifier</key><string>me.devanshchoubey.device-center.dcx</string>\n\
<key>CFBundleName</key><string>dcx</string>\n\
<key>CFBundleVersion</key><string>{version}</string>\n\
<key>NSBluetoothAlwaysUsageDescription</key><string>device-center connects to the Bluetooth headphones you paired, to show their battery and change their settings. It does not scan for other devices, and nothing about them goes over the network.</string>\n\
</dict>\n</plist>\n"
    );
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return fail("OUT_DIR is not set, so the dcx Info.plist cannot be written");
    };
    let out = PathBuf::from(out_dir).join("Info.plist");
    if let Err(error) = std::fs::write(&out, plist) {
        return fail(&format!("could not write the dcx Info.plist: {error}"));
    }
    println!(
        "cargo::rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}",
        out.display()
    );
    ExitCode::SUCCESS
}

/// Fails the build with `message`: a dcx without the embedded plist is aborted by TCC, and one
/// without its version resource cannot be signed.
fn fail(message: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "dc-cli build.rs: {message}");
    ExitCode::FAILURE
}
