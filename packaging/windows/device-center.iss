; Inno Setup script for the Windows installer. packaging/windows/package.ps1 builds it and passes
; AppVersion, SourceDir, InfoBefore (packaging/windows/before-install.txt with the version filled in)
; and the output folder on the iscc command line. SourceDir is the staged
; release directory (scripts/package-release.sh), so the installer ships the same binaries,
; licences and SOURCE as the .zip. No certificate: the installer and programs are not signed.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #error SourceDir must be given (/DSourceDir=...)
#endif
#ifndef InfoBefore
  #error InfoBefore must be given (/DInfoBefore=...)
#endif

[Setup]
AppId={{2DF54579-A78B-4BAA-BAFD-B6E0640F4691}
AppName=Device Center
AppVersion={#AppVersion}
AppVerName=Device Center {#AppVersion}
AppPublisher=device-center contributors
AppPublisherURL=https://github.com/DevanshChoubey/device-center
AppSupportURL=https://github.com/DevanshChoubey/device-center/issues
; The setup .exe's own version resource: the product name and version code signing checks
; (packaging/windows/signpath/installer.xml), the same as device-center.exe and dcx.exe carry.
VersionInfoProductName=device-center
VersionInfoProductVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
VersionInfoDescription=Device Center setup
VersionInfoCompany=device-center contributors
DefaultDirName={autopf}\Device Center
DefaultGroupName=Device Center
DisableProgramGroupPage=yes
OutputBaseFilename=device-center-{#AppVersion}-x86_64-pc-windows-msvc-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile={#SourceDir}\LICENSE
InfoBeforeFile={#InfoBefore}
SetupIconFile=device-center.ico
UninstallDisplayName=Device Center
UninstallDisplayIcon={app}\device-center.ico

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#SourceDir}\device-center.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\dcx.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "device-center.ico"; DestDir: "{app}"; Flags: ignoreversion
; The picture of the app's notifications (crates/dc-desktop/src/notify/app_id.rs).
Source: "..\icon\png\device-center-64.png"; DestDir: "{app}"; DestName: "device-center.png"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#SourceDir}\NOTICE"; DestDir: "{app}"; DestName: "NOTICE.txt"; Flags: ignoreversion
Source: "{#SourceDir}\SOURCE"; DestDir: "{app}"; DestName: "SOURCE.txt"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSING.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD-PARTY-LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Device Center"; Filename: "{app}\device-center.exe"; IconFilename: "{app}\device-center.ico"
Name: "{autodesktop}\Device Center"; Filename: "{app}\device-center.exe"; IconFilename: "{app}\device-center.ico"; Tasks: desktopicon

[Registry]
; The app writes this key, with the name its notifications show; uninstalling removes it.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\DevanshChoubey.DeviceCenter"; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\device-center.exe"; Description: "Start Device Center"; Flags: nowait postinstall skipifsilent
; The app's own update ran this setup silently: start it again, as the user and not as the administrator.
Filename: "{app}\device-center.exe"; Flags: nowait runasoriginaluser; Check: RestartAsked

[Code]
// /RESTARTAPP=1 is what "Install and restart" passes (crates/dc-update/src/install.rs).
function RestartAsked: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:RESTARTAPP|0}') = '1');
end;
