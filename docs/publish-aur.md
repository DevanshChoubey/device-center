# Publishing to the AUR (Arch Linux)

**Not published yet.** No Device Center package of this project is on the AUR. This page is for the project's owner.

The files are ready in `packaging/aur/`:

| Folder and AUR name | What it does |
| --- | --- |
| `device-center-bin` | Installs the programs of the release. Made from the release's `.deb`, the only Linux file with the desktop file and icons |
| `device-center` | Builds the programs on the user's computer, from the release's `-vendor.tar.gz`, without network |

A user installs one or the other. pacman updates it: the app never does that itself there, and says "Updates come from your
software centre". The older `packaging/aur/PKGBUILD` is not for the AUR.

## Once

1. Register at <https://aur.archlinux.org/register>. The user name is public.
2. Make a key for the AUR only, and paste the line of `~/.ssh/aur.pub` into "SSH Public Key" of your account there:

   ```sh
   ssh-keygen -t ed25519 -f ~/.ssh/aur -C aur
   cat ~/.ssh/aur.pub
   ```

3. Add this to `~/.ssh/config`:

   ```
   Host aur.archlinux.org
     IdentityFile ~/.ssh/aur
     User aur
   ```

4. You need an Arch Linux system for the test below, also in a virtual machine:
   `sudo pacman -S --needed base-devel git namcap`.

## The first time, for each package

These steps are for `device-center-bin`. Do that one first, then the same with `device-center`.

1. Write the files for the newest release, as in "At each release", step 1.
2. Clone. The folder is empty, and git says so. The first push makes the package.

   ```sh
   git clone ssh://aur@aur.archlinux.org/device-center-bin.git ~/aur/device-center-bin
   cd ~/aur/device-center-bin
   ```

   If it is not empty, somebody else has the name: stop.
3. Your name and address in a commit are public. Use GitHub's address that hides yours:

   ```sh
   git config user.name "Device Center contributors"
   git config user.email "<your GitHub name>@users.noreply.github.com"
   ```

4. Copy, test and push, as in "At each release", steps 2 to 4.

## At each release

After the release is public:

1. In this repository, with the new version. It downloads the release's `SHA256SUMS` and writes both `PKGBUILD` and `.SRCINFO`.
   Commit the change.

   ```sh
   python3 -B -I scripts/aur.py 0.1.29
   ```

2. Copy both files:

   ```sh
   cp packaging/aur/device-center-bin/{PKGBUILD,.SRCINFO} ~/aur/device-center-bin/
   ```

3. Test on Arch, as a normal user:

   ```sh
   cd ~/aur/device-center-bin
   makepkg --syncdeps --install      # builds and installs it
   namcap PKGBUILD *.pkg.tar.zst     # advice; read it, not all of it applies
   makepkg --printsrcinfo | diff - .SRCINFO    # prints nothing
   dcx --version
   dcx update check                  # "Updates come from your software centre."
   device-center
   ```

   `device-center` builds for a long time and needs several GB of disk.
4. Push only these two files, to the branch `master` (the AUR takes no other):

   ```sh
   git add PKGBUILD .SRCINFO
   git commit -m "0.1.29"
   git push origin HEAD:master
   ```

If only the `PKGBUILD` changes and not the version, raise `pkgrel` by one and run the script again with the same version.

## Not checked yet

- Nothing was installed or built on Arch Linux. The files were packed with Ubuntu's `makepkg` 6.0.2 without a check of the
  dependencies, and `device-center` with the release's programs in place of a build.
- The names of the Arch packages in `depends` and `optdepends` were not looked up. `makepkg --syncdeps` finds a wrong one in
  `depends`.
- `device-center` needs `share/doc/rust/COPYRIGHT-library.html` of the Rust that builds it. rustup's Rust has it. Whether
  Arch's own `rust` has it there is not known; without it the build stops at once and says so. Do not publish
  `device-center` before it built with Arch's `rust`.
- aarch64 (Arch Linux ARM): only the checksum was checked.
