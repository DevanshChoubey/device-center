//! Embeds an `Info.plist` with the Bluetooth usage string into the examples on macOS, so the
//! `runloop_probe` example prompts under TCC instead of aborting.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
<key>CFBundleIdentifier</key><string>me.devanshchoubey.device-center.probe</string>\n\
<key>CFBundleName</key><string>runloop_probe</string>\n\
<key>CFBundleVersion</key><string>{version}</string>\n\
<key>NSBluetoothAlwaysUsageDescription</key><string>device-center connects to the Bluetooth headphones you paired, to show their battery and change their settings. It does not scan for other devices, and nothing about them goes over the network.</string>\n\
</dict>\n</plist>\n"
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("Info.plist");
    if std::fs::write(&out, plist).is_err() {
        println!("cargo:warning=could not write the probe Info.plist");
        return;
    }
    println!(
        "cargo::rustc-link-arg-examples=-Wl,-sectcreate,__TEXT,__info_plist,{}",
        out.display()
    );
}
