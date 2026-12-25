# The Microsoft Store

**Device Center is not in the Microsoft Store.** There is no account, no reserved name and nothing has been sent. This
page is for the project's owner: what is ready, the steps, and what has to be decided or tested first.

## What is ready

- [`packaging/windows/msix/`](../packaging/windows/msix): the package's manifest, its logos (made by
  `packaging/icon/render.py`) and `package.py`, which builds the package.
- The workflow **msix**, which builds the package on GitHub and runs only when you start it. It is no part of a release
  and sends nothing to the Store.

The programs are the same as in a release. In a package the app and `dcx` never ask for a new version: they see Windows'
`AppxManifest.xml` beside them and say "Updates come from your software centre".

## Decide first

1. **The licence.** Read [the licence and the Store's terms](#the-licence-and-the-stores-terms). Without a clear answer,
   do not publish.
2. **Your name.** An individual account shows a publisher name, checked with an identity document. A business needs a
   company account.
3. **Whether to wait.** Bluetooth on Windows has not been tried with real devices ([below](#what-nobody-has-tested)).
   A review may fail, and people may rate, an app that does not work for them.

## Steps

1. **Account.** Start at <https://storedeveloper.microsoft.com> and choose the individual account. It needs a personal
   Microsoft account, a government identity document and a selfie, and costs nothing.
   ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/publish/whats-new-individual-developer))
2. **Name.** In Partner Center choose **New product**, **MSIX or PWA app**, and reserve "Device Center". A name nobody
   publishes under is given up after three months. If it is taken, reserve another one and use it in step 4.
   ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/reserve-your-apps-name))
3. **Identity.** Open **Product management**, **Product identity** and copy the three values
   `Package/Identity/Name`, `Package/Identity/Publisher` and `Package/Properties/PublisherDisplayName`. They are no
   secret: every copy of the package shows them.
4. **Build.** On GitHub open **Actions**, **msix**, **Run workflow**, choose the release's tag and paste the values. The
   result is `device-center-msix-unsigned`. Do not sign it: the Store signs it after the review.
   ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements))
5. **Try it on your own Windows PC.** Turn on **Developer Mode** in Windows' settings, unpack the `.msix` like a `.zip`
   into a folder, delete `AppxBlockMap.xml` and `[Content_Types].xml` there, and in PowerShell run
   `Add-AppxPackage -Register .\AppxManifest.xml`. Go through [the list below](#what-nobody-has-tested). Uninstall it
   in the Start menu afterwards.
6. **Check it** with the Windows App Certification Kit, which comes with the Windows SDK.
7. **Fill in the submission**:
   - **Price**: free.
   - **Restricted capability** `runFullTrust`: "A desktop program (Win32) that talks to paired headphones over Bluetooth
     and to mice, keyboards and dongles over USB HID with Windows' own functions."
   - **Privacy policy**: required for desktop programs. See [the text](#privacy-policy).
   - **Age rating**: a questionnaire about the app's content. Answer it as it is: no content, no purchases, no chat.
   - **Pictures**: at least one PNG of 1366 x 768 or more, four are better, showing the Windows app. Add
     `packaging/windows/msix/store-tile-300.png` as the app tile icon.
   - **Licence terms**: the link to `LICENSE` and to the source, if you decided for it. Left empty, Microsoft's standard
     terms hold between you and the users.
   - **Notes for certification**: "Without headphones the app shows an empty list and says so. Lists of supported
     devices: docs/devices.md in the repository." A reviewer probably has none of the devices.
   - Say in the description that the app is not made or approved by the makers of the devices, and use no brand as a
     search term.
8. **Submit.** Microsoft says the review takes up to three business days.

For each later version, build the package from the new tag and make a new submission. The package's version is the app's
with 1 added to the first number: 0.1.27 is 1.1.27.0. The Store refuses a first number of 0 and keeps the last one.

## The licence and the Store's terms

Nobody here is a lawyer. Read the current
[App Developer Agreement](https://go.microsoft.com/fwlink/?linkid=528905): what is written about it here comes from
excerpts of version 8.10 in a web search, not from the whole text.

- The agreement speaks of open-source software and does not forbid it in what we saw. You must keep to the licence
  yourself, the source included. The package carries `LICENSE.txt`, `NOTICE.txt`, `SOURCE.txt` and all other licences.
- **Open: the standard terms.** Without terms of your own, users get Microsoft's, which forbid copying the app for others
  and taking it apart. AGPL-3.0 section 10 forbids such further restrictions. So give the AGPL as your terms, and find
  out whether the agreement lets them replace the standard ones completely.
- **Open: Microsoft's own rules for users**, such as those about the devices an app may be installed on. It is disputed
  whether a store's rules are further restrictions in the sense of the AGPL.
- **Open: you cannot allow an exception alone.** The app contains code derived from BudsLink (GPL-3.0-or-later) and,
  through it, from projects under AGPL-3.0 (`LICENSING.md`). If the two do not fit, their authors have to agree too.
- **Open: the rights you give Microsoft.** The agreement makes you promise that Microsoft may distribute the app.
  Check that the AGPL already gives all of them.
- We found no rule against apps written with the help of AI. The rule about "live generative AI" is for apps that make
  such content while they run; this one does not.
  ([Store policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies), 11.16)

Asking the authors of the projects in `NOTICE`, or a lawyer, is the way to close these points.

## Privacy policy

The one in [code-signing-policy.md](code-signing-policy.md#privacy-policy) describes the update check, which the Store
version does not have. For the Store version, this should fit the code as it is today; read it against the app before you publish it:

> Device Center has no account, no telemetry and no cloud service, and this version uses no network. It reads the names,
> addresses, battery and settings of the Bluetooth and USB devices of this computer and shows them to you. Its settings and logs stay on this computer; addresses and names do not appear in
> full in the logs. Nothing is sent to us or to anyone else. Removing the app deletes what this version saved.
> Questions: https://github.com/DevanshChoubey/device-center/issues

Links you click open in your browser. Put the text on a page with an address of its own, or into Partner Center.

## What is different in a package

| | In a package |
| --- | --- |
| Settings and logs | New files in `AppData` go to a folder of the package that only it sees, and are deleted with the app. Files that the setup version left are used and changed in place. |
| Start with Windows | The app's own switch is not offered: Windows keeps a package's `Run` key private and never runs it. Instead, Windows' settings, **Apps**, **Startup** has a Device Center entry, off at first, which starts the app in the tray. |
| Updates | Only the Store. An open app is closed for it. |
| `dcx` | Works in every terminal. Windows can turn the name off under **App execution aliases**. |
| Shortcuts, tray, one app at a time | Same code. We know no reason why they should differ. |

## Known problems to solve before a submission

- **Notifications name the wrong program.** They are sent under PowerShell's name, in the setup version too
  (`crates/dc-desktop/src/notify.rs`). The Store forbids hiding where a notification comes from (policy 10.9.2). In a
  package the app has a name of its own that the code must use.
- **"Bluetooth settings" starts `cmd`** (`crates/dc-app/src/bluetooth_settings.rs`). Windows in S mode has no `cmd`, and
  Microsoft asks that Store apps work there.
  ([Microsoft](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-prepare))

## What nobody has tested

The workflow has never run, so nobody has seen the package being built or installed. The manifest was checked against the
schemas in Microsoft's Windows SDK, and the scripts with stand-ins for Microsoft's tools. To try on a real Windows PC:

- [ ] The workflow builds the package, installs it on the runner and runs `dcx`.
- [ ] The app starts from the Start menu, on Windows 10 (2004 or later) and on Windows 11, and the logo looks right in the
      Start menu, the taskbar (light and dark) and the task switcher.
- [ ] Headphones connect over Bluetooth. Windows may ask for a permission it does not ask the setup version for.
- [ ] Mice, keyboards and dongles are listed and can be changed.
- [ ] The microphone, the default output and pausing the music work.
- [ ] Settings are kept after a restart and after an update of the package, with and without files of the setup version.
- [ ] The tray icon, global shortcuts, notifications and closing to the tray.
- [ ] The Startup entry starts the app in the tray.
- [ ] `dcx list` prints in PowerShell, `cmd` and Windows Terminal, and reaches the running app.
- [ ] Starting the setup version while the Store version runs opens no second app.
- [ ] Settings show "Updates come from your software centre".
- [ ] S mode, and the Windows App Certification Kit.
