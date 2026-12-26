# Repackages the published .deb files. Not submitted anywhere.
# Checksums: packaging/published/SHA256SUMS (checked by scripts/package_manifests.py).
%global sha256_amd64 700b3ca34fe5b1c7628a1630f04da588ce7f32e8c559ce0f5c22110da88417fa
%global sha256_arm64 aa45c4c547218e165cf1a8658f1ac4815f20bd4c7d3b8318a9db35834ad6f37e
%ifarch x86_64
%global deb_sha256 %{sha256_amd64}
%endif
%ifarch aarch64
%global deb_sha256 %{sha256_arm64}
%endif
# The programs are prebuilt: there are no sources to make a debug package from.
%global debug_package %{nil}
%global __strip /bin/true

Name:           device-center
Version:        0.1.19
Release:        1%{?dist}
Summary:        Desktop app and command line for Bluetooth headphones
License:        AGPL-3.0-or-later
URL:            https://github.com/DevanshChoubey/device-center
Source0:        %{url}/releases/download/v%{version}/device-center_%{version}_amd64.deb
Source1:        %{url}/releases/download/v%{version}/device-center_%{version}_arm64.deb
ExclusiveArch:  x86_64 aarch64
%ifarch aarch64
%global deb %{SOURCE1}
%else
%global deb %{SOURCE0}
%endif
BuildRequires:  binutils
BuildRequires:  tar
BuildRequires:  xz
Requires:       hicolor-icon-theme
# Opened by the app at run time, so rpm does not find them in the programs.
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXi.so.6()(64bit)
Recommends:     bluez
# Starts the program for mice whose settings come with their keys.
Recommends:     %{_bindir}/pkexec
Recommends:     libEGL.so.1()(64bit)
Recommends:     libvulkan.so.1()(64bit)
# Run by the app for the default output, and the headset microphone and codec.
Recommends:     %{_bindir}/pw-dump
Recommends:     %{_bindir}/wpctl

%description
device-center shows the battery, noise control, equalizer and other settings
of Bluetooth headphones and earbuds and changes them, over BlueZ. It shows only
what the device reported, and a setting counts as changed only when the device
confirms it. No account, no cloud, no telemetry. This package never uses the network.

The device-center program is the desktop app; dcx is the command line.

%prep
echo "%{deb_sha256}  %{deb}" | sha256sum --check

%build

%install
mkdir -p %{buildroot}
ar p %{deb} data.tar.xz | tar -xJ --no-same-owner -C %{buildroot}
# The .deb's note that it may update itself; an RPM's updates come from the package manager.
rm -rf %{buildroot}%{_datadir}/device-center
# Under %%license, so that an install without documentation still has the licence texts.
mkdir -p %{buildroot}%{_defaultlicensedir}/device-center
cd %{buildroot}%{_docdir}/device-center
mv LICENSE LICENSING.md NOTICE THIRD-PARTY-LICENSES.md licenses %{buildroot}%{_defaultlicensedir}/device-center/

# The program for mice whose settings come with their keys, and its policy file. The .deb files up to 0.1.29 lack both.
: > %{_builddir}/mouse-helper.files
if [ -e %{buildroot}%{_libexecdir}/device-center/mouse-helper ]; then
  echo '%{_libexecdir}/device-center/' > %{_builddir}/mouse-helper.files
  echo '%{_datadir}/polkit-1/actions/io.github.DevanshChoubey.device-center.mouse-helper.policy' >> %{_builddir}/mouse-helper.files
fi

%files -f %{_builddir}/mouse-helper.files
%{_bindir}/device-center
%{_bindir}/dcx
%{_datadir}/applications/device-center.desktop
# Access to the listed USB devices, for the logged-in user: headset dongles (since 0.1.19), mice and
# keyboards (releases after 0.1.19). A pattern, so that the .deb of 0.1.19, without the second, still builds.
/usr/lib/udev/rules.d/60-device-center-*.rules
%{_datadir}/icons/hicolor/*/apps/device-center.*
%license %{_defaultlicensedir}/device-center/
%{_docdir}/device-center/
