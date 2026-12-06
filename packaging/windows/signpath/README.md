# Windows code signing with SignPath

The release workflow signs the Windows programs and installer through SignPath Foundation's free
signing for open-source projects (`docs/code-signing-policy.md`). Until the steps below are done,
the workflow skips signing and the Windows release is unsigned, exactly as before.

## One-time setup (owner)

1. Apply at <https://signpath.org/apply> for device-center. Use multi-factor authentication on
   GitHub and on SignPath.
2. Once accepted, in SignPath:
   - Create the project with the slug `device-center`, linked to this GitHub repository.
   - Add the GitHub.com trusted build system to the project, so SignPath accepts files only from
     this repository's GitHub Actions runs.
   - Add two artifact configurations, pasting the files here: slug `binaries` from
     [binaries.xml](binaries.xml), slug `installer` from [installer.xml](installer.xml).
   - Add the signing policy with the slug `release-signing`, using the SignPath Foundation
     certificate, with manual approval and yourself as approver.
   - Create a CI user, give it submitter rights on `release-signing`, and create an API token for
     it.
3. In this repository's GitHub settings (Settings > Secrets and variables > Actions):
   - secret `SIGNPATH_API_TOKEN`: the CI user's API token;
   - variable `SIGNPATH_ORGANIZATION_ID`: the SignPath organization id.
4. Update the Status section of `docs/code-signing-policy.md`.

## Each release

Push the `v*` tag as usual. The Windows build job sends `device-center.exe` and `dcx.exe` to
SignPath and waits up to an hour: approve the request in SignPath. It then builds the archive and
the installer from the signed programs, sends the installer, and waits again: approve that one
too. Each file's signature is checked before it is used. A request that is denied or not approved
within the hour fails the job, and no draft release is made; push the tag again (delete the old
one first) to retry.

If you change either XML file here, change the copy in SignPath too.
