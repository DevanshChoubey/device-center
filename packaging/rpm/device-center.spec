# Repackages the published .deb files. Not submitted anywhere.
# Checksums: packaging/published/SHA256SUMS (checked by scripts/package_manifests.py).
%global sha256_amd64 3cd39086820651711d074c1f70cf8fe95b2da1f18255a66879dcda2e5168fdbd
%global sha256_arm64 2a56b684a77ba97e50a0a5602161b46c23bcf288173ffb1fd7ff356a438402d6
%ifarch x86_64
%global deb_arch amd64
%global deb_sha256 %{sha256_amd64}
%endif
%ifarch aarch64
%global deb_arch arm64
%global deb_sha256 %{sha256_arm64}
%endif
# The programs are prebuilt: there are no sources to make a debug package from.
%global debug_package %{nil}
%global __strip /bin/true

Name:           device-center
Version:        0.1.14
Release:        1%{?dist}
Summary:        Desktop app and command line for Bluetooth headphones
License:        AGPL-3.0-or-later
URL:            https://github.com/DevanshChoubey/device-center
Source0:        %{url}/releases/download/v%{version}/device-center_%{version}_amd64.deb
Source1:        %{url}/releases/download/v%{version}/device-center_%{version}_arm64.deb
ExclusiveArch:  x86_64 aarch64
BuildRequires:  binutils
BuildRequires:  tar
BuildRequires:  xz
# Opened by the app at run time, so rpm does not find them in the programs.
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXi.so.6()(64bit)
Recommends:     bluez
Recommends:     libEGL.so.1()(64bit)
Recommends:     libvulkan.so.1()(64bit)

%description
device-center shows the battery, noise control, equalizer and other settings
of Bluetooth headphones and earbuds and changes them, over BlueZ. It shows only
what the device reported, and a setting counts as changed only when the device
confirms it. Local only: no account, no network, no telemetry.

The device-center program is the desktop app; dcx is the command line.

%prep
echo "%{deb_sha256}  %{_sourcedir}/device-center_%{version}_%{deb_arch}.deb" | sha256sum --check

%build

%install
mkdir -p %{buildroot}
ar p %{_sourcedir}/device-center_%{version}_%{deb_arch}.deb data.tar.xz | tar -xJ --no-same-owner -C %{buildroot}

%files
%{_bindir}/device-center
%{_bindir}/dcx
%{_datadir}/applications/device-center.desktop
%{_datadir}/icons/hicolor/*/apps/device-center.*
%{_docdir}/device-center/
