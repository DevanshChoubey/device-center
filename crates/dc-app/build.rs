//! On Windows, built on Windows, embeds the version resource (product name and version) that code
//! signing checks (`packaging/windows/signpath/`); a failed resource compile fails the build. A
//! Windows check built on another system (`cargo check --target x86_64-pc-windows-msvc`) has no
//! resource compiler and embeds nothing; the release build runs on Windows and checks that the
//! resource is there. Other targets: nothing.

use std::io::Write as _;
use std::process::ExitCode;

fn main() -> ExitCode {
    println!("cargo:rerun-if-changed=build.rs");
    // The main thread draws everything. Windows gives it 1 MiB of stack, Linux and macOS 8.
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "windows" && target("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || !std::env::var("HOST").is_ok_and(|host| host.contains("windows"))
    {
        return ExitCode::SUCCESS;
    }
    let Ok(version) = std::env::var("CARGO_PKG_VERSION") else {
        return fail(
            "CARGO_PKG_VERSION is not set, so device-center.exe would have no version resource",
        );
    };
    let mut resource = winresource::WindowsResource::new();
    resource
        .set("ProductName", "device-center")
        .set("FileDescription", "Device Center")
        .set("InternalName", "device-center")
        .set("OriginalFilename", "device-center.exe")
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
            "could not embed the device-center.exe version resource: {error}"
        )),
    }
}

/// Fails the build with `message`: an exe without its version resource cannot be signed.
fn fail(message: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "dc-app build.rs: {message}");
    ExitCode::FAILURE
}
