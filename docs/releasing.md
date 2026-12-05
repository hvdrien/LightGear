# Releasing

Checklist for maintainers.

## 1. Prepare

1. Bump `version` in `Cargo.toml`, then run `cargo build --release` so `Cargo.lock` follows.
2. In `CHANGELOG.md`, rename *Unreleased* to the new version with today's date, and update the links at the bottom. The release notes are taken from this section.
3. Check locally, with the same Rust as CI (the latest stable: a new Clippy can add lints):
   ```powershell
   rustup update stable
   cargo fmt --check
   cargo clippy --release --all-targets --locked -- -D warnings
   cargo build --release --locked
   ```
4. Try the build on real hardware: both tray icons, the flyout in light and dark themes, and the interface in English and French (`$env:LIGHTGEAR_LANG='en'`).

## 2. Publish

```powershell
git commit -am "LightGear X.Y.Z"
git tag vX.Y.Z
git push origin main vX.Y.Z
```

The *Release* workflow checks that the tag matches `Cargo.toml`, builds `lightgear.exe`, computes its SHA-256 and publishes the GitHub release with the changelog section as notes.

## 3. After the release

- **Antivirus.** An unsigned tray app that talks to HID devices and starts with Windows can trip heuristics. Upload `lightgear.exe` to [VirusTotal](https://www.virustotal.com). If Microsoft Defender flags it, submit it as a false positive on the [Microsoft file submission page](https://www.microsoft.com/wdsi/filesubmission), choosing *Software developer*.
- **winget.** Generate the manifests, check them, then open a pull request on [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) (by hand, or with `wingetcreate submit <folder>`):
  ```powershell
  ./packaging/winget/make-manifests.ps1 -Version X.Y.Z
  winget validate packaging/winget/out/X.Y.Z
  winget install --manifest packaging/winget/out/X.Y.Z
  ```
  For later versions, `wingetcreate update hvdrien.LightGear --version X.Y.Z --urls <exe url> --submit` does the same in one step.

## Code signing

Releases are not signed yet, so SmartScreen warns on first launch until the file builds up reputation. Options, cheapest first:

1. **SignPath Foundation**: free code signing for open-source projects, with signing done from GitHub Actions. Requires a public repository and an application on [signpath.org](https://signpath.org).
2. **Azure Trusted Signing**: a few euros a month. Check that individual developers in your country are eligible.
3. A classic certificate (for example Certum's open-source developer certificate), stored on a hardware token, so signing is done locally.

Once a signing method is in place, add a signing step to `.github/workflows/release.yml` before the checksum step, and remove the SmartScreen note from the release notes and the READMEs.
