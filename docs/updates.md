# Updates

Device Center can find a new version by itself and install it. This page says what it does, and what the
project's owner has to do once before it installs anything.

## What it does

- **The one use of the network.** An HTTPS GET to `api.github.com` for the latest published release of
  `DevanshChoubey/device-center`, and, when this copy can install it, the download of `SHA256SUMS`,
  `SHA256SUMS.minisig` and one package from the release. Requests and redirects are refused outside
  `api.github.com`, `github.com`, `objects.githubusercontent.com` and `release-assets.githubusercontent.com`.
- **What is sent.** The User-Agent `device-center`. No version, system, id, account or device information.
  GitHub sees the IP address, as with any download.
- **When.** 30 seconds after the app starts, then once a day; the time of the last check is kept, so a restart
  does not repeat it. It is on by default. Settings, "Check for updates automatically", turns it off; "Check
  now" still works.
- **`dcx update check`** asks once and prints the answer (`--json`: [json.md](json.md)). `dcx` never checks by
  itself. A replay never uses the network.
- **Versions.** Drafts and pre-releases are ignored. Only a higher `X.Y.Z` counts; nothing is ever downgraded.

## When a file is installed

A downloaded file is used only when all of these hold:

1. `SHA256SUMS` carries a valid minisign (ed25519, prehashed) signature from the public key built into the app.
2. The signed list names the file exactly as the wanted version's file is named, once, so the signed files of an
   old release cannot be offered again as a newer one.
3. The file's SHA-256 is the listed one. It is checked again just before it is used.

Nothing is installed without a click.

| Installed with | What happens |
| --- | --- |
| Windows setup `.exe` | "Install and restart" runs the new setup, which closes the app and starts it again |
| macOS `.dmg` | "Install and restart" puts the new app in the place of the old one and starts it. Where that is not possible, "Open download" opens the disk image and you drag the app to Applications ([below](#macos)) |
| Linux `.deb` from the releases page | "Install and restart" asks for your password (`pkexec dpkg --install`) and starts the app again |
| `.tar.gz`, `.zip`, a build from source | Only told; "Update" opens the release page |
| Flatpak, Snap, AUR, RPM, a distribution's package, Homebrew, a Windows app package (MSIX) | Nothing is ever asked: "Updates come from your software centre" |

A `.deb` install is recognised by dpkg's own file list and by `/usr/share/device-center/installed-from`, which the
release's `.deb` carries. When in doubt, the app only tells. If a new `.deb` needs packages that are not
installed, the app does not install it.

### macOS

"Install and restart" does this, all of it after the checks above:

1. Next to the installed app it makes a hidden folder that only you can open, `.device-center-update`. What a crashed
   update left there is removed first.
2. It attaches the disk image there, read-only and out of sight, copies the app out of it and detaches it.
3. It checks the copy: its code signature is whole, it is Device Center, and it is the wanted version. The installed
   app must still be the version that is running, so one you put there yourself meanwhile is not replaced.
4. The old and the new app change places in one step, so there is always an app. It keeps the name you gave it.
5. The folder with the old app is deleted, and macOS starts the new one.

If anything fails before step 4, the installed app is as it was, and the disk image is opened for you to drag the app
yourself. One known reason: macOS protects apps from being changed by other apps ("App Management" in System
Settings, Privacy & Security), and may refuse this one, which has no Apple Developer ID. The app cannot know that
before it tries.

The button is "Open download" from the start when the app belongs to another user, when you may not change the folder
it is in, when it runs from the disk image, or when macOS runs it from a temporary place because it was never moved
after the download.

**The quarantine mark.** A disk image you drag from is marked as downloaded, so Gatekeeper asks as it does for a
browser's download. "Install and restart" sets no mark, so Gatekeeper does not ask again: the project's own signature
over the file was checked just before.

Good to know:

- 0.1.22 cannot do this yet. From there you drag the app one last time.
- The `dcx` you copied out of a disk image is not updated. Copy it again from the new one.
- After an update macOS may ask again for the permissions you gave, Bluetooth or Input Monitoring, because the app is
  not signed with an Apple Developer ID.
- We have not checked any of this on a real Mac. The swap is tested automatically on a hosted one, with a small
  made-up app.

A copy built without a key (0.1.20 and older check for nothing at all) **only tells about a new version and opens
its page**. It downloads and installs nothing.

## Owner: create the signing key (once)

Done on 2026-12-24: the public key is in `crates/dc-update/src/verify.rs`. These steps are for a new key.

Do this on your own computer. Never put the secret key in the repository, in a chat or in an issue.

1. Install minisign: `sudo apt install minisign`, `brew install minisign`, or
   <https://jedisct1.github.io/minisign/>.
2. Create the key, with a password you keep:

   ```sh
   minisign -G -p minisign.pub -s minisign.key
   ```

3. In the repository on GitHub, open **Settings**, **Secrets and variables**, **Actions**, **New repository
   secret**, and add:
   - `MINISIGN_SECRET_KEY`: the whole contents of `minisign.key` (both lines);
   - `MINISIGN_PASSWORD`: the password.

   Or with the GitHub CLI:

   ```sh
   gh secret set MINISIGN_SECRET_KEY < minisign.key
   gh secret set MINISIGN_PASSWORD     # asks for the value
   ```

4. Put the public key, the second line of `minisign.pub` (it starts with `RW`), into
   `crates/dc-update/src/verify.rs`:

   ```rust
   pub const PUBLIC_KEY: Option<&str> = Some("RW...");
   ```

   Keep it on one line: the release workflow reads it to check that the secret key matches. Commit and push.

5. Keep `minisign.key` and the password somewhere safe and offline, with a backup. If the key is lost, installed
   copies cannot take another signed update and users have to install the next version by hand. If it leaks,
   make a new one, replace both secrets and the constant, and say so in the release notes.

The key has to be in the app **before** the release people will update **from**. Copies built with no key only
ever tell about new versions, and 0.1.20 and older do not check at all.

After the next `v*` tag, the draft release should hold `SHA256SUMS.minisig`. Check it before publishing:

```sh
minisign -V -p minisign.pub -m SHA256SUMS
```

## Building without the update check

The check is the cargo feature `update` of `dc-app` and `dcx`. It is on by default; the release build asks for
it by name. A build with `--no-default-features` has no HTTP client and no update rows:

```sh
cargo build --release --locked --no-default-features -p dc-app -p dc-cli
```

On Linux the HTTPS client is rustls with ring; on Windows and macOS it uses the system's TLS. Both check
certificates against the system's trust store.
