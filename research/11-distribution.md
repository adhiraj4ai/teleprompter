# 11 - Distribution: packaging and handing the app to a few people (macOS + Windows)

Researched 2026-12-15. Scope: an egui/eframe 0.38 desktop teleprompter, shared privately with a handful of people. No App Store, no auto-update.

## Conclusion (recommendation)

**Start free, and pay only if the friction gets annoying.**

1. **macOS: ship a universal `.app` (arm64 + x86_64), ad-hoc signed, inside a `.zip` (or a DMG). Don't pay for Developer ID yet.**
   - Build two targets, merge them with `lipo -create`, put the result in `Teleprompter.app/Contents/MacOS/`, then ad-hoc sign the bundle with `codesign --force --deep -s - Teleprompter.app`. Apple silicon will not run native arm64 code unless it has a valid signature, and an ad-hoc signature is enough.
   - Recipients go through Gatekeeper's one-time flow. They double-click the app and get blocked. Then they open **System Settings > Privacy & Security**, click **Open Anyway** (the button shows for about an hour after the blocked attempt), and enter their login password. After that the app opens normally. Since macOS 15 Sequoia, the old Control-click > Open shortcut no longer works.
   - Send them a three-line instruction note with the zip. Tech-comfortable recipients can skip the dialog by running `xattr -d com.apple.quarantine /path/to/Teleprompter.app`. Apple's DTS documents this, but it is a security bypass, so don't make it the default instruction.
   - **Upgrade path:** if the "Open Anyway" step causes too much support, pay the **Apple Developer Program fee (99 USD/year)**. Then sign with a Developer ID Application certificate, enable hardened runtime, notarize with `notarytool`, and staple. You can staple a DMG but not a zip, so a notarized DMG is the cleanest artifact. With that, recipients only see the normal "downloaded from the internet" confirmation.
2. **Windows: ship a plain unsigned `.exe` in a `.zip`. Skip the installer.**
   - An egui app is one self-contained exe, and an MSI or NSIS installer only adds a second unsigned file that triggers the same warnings. Recipients see SmartScreen's **"Windows protected your PC"** and must choose **Run anyway**. That is normal for unsigned files with no reputation.
   - **Caveat:** Windows 11 **Smart App Control** blocks unsigned apps outright, and there is *no per-app override*. A recipient with it on would have to turn Smart App Control off. If that happens, use **Microsoft Artifact Signing** (formerly Trusted Signing, from 9.99 USD/month), which Microsoft calls its recommended non-Store signing service. Signing shows a verified publisher name, but a new binary can still get a SmartScreen warning until it builds reputation. EV certificates no longer bypass SmartScreen.
3. **Tooling: use `cargo-packager` (0.11.8) if you want a tool, or a ~30-line shell step in CI. Don't use cargo-dist.**
   - cargo-packager builds `.app` and `.dmg` on macOS and NSIS `.exe` or WiX `.msi` on Windows. It has config keys for Developer ID signing and Windows signing, so it also covers the upgrade path.
   - cargo-bundle (0.12.0) can make `.app` bundles but calls itself "very early alpha" and has no DMG support.
   - cargo-dist / `dist` (0.33.1) targets CLI tools. Its installers are shell, PowerShell, npm, Homebrew, and MSI. `.app` and DMG are listed only as "future installers", so it doesn't fit a macOS GUI app.
4. **CI: yes, one GitHub Actions workflow can build both.** Use a matrix with `macos-latest` (arm64) and `windows-latest` (x64). On the macOS runner, add the `x86_64-apple-darwin` rustup target, cross-compile, and `lipo` the two binaries. Attach the zips to a GitHub Release. **Gotcha:** `actions/upload-artifact` does not keep file permissions inside its zip, so `tar` or `ditto`-zip the `.app` *before* uploading. Otherwise the executable bit can be lost.

## Details

### macOS

#### Signing requirement on Apple silicon
- Apple Platform Security: "A Mac with Apple silicon doesn't permit native arm64 code to execute unless a valid signature is attached." That signature "can be as simple as an ad hoc code signature", which is "simply an unauthenticated measurement of the binary". x86_64 code running under Rosetta needs no signature. [S3]
- *Unverified in this pass (no first-party page fetched):* Apple's linker reportedly ad-hoc signs arm64 executables automatically, so a raw `cargo build` binary already runs locally. Either way, **re-sign after `lipo`** and after you assemble the bundle, because merging or editing files invalidates signatures. Signing the whole `.app` with `codesign -s -` is the safe step.

#### Gatekeeper, quarantine, and "Open Anyway" (macOS 15 Sequoia, 26 Tahoe, and current)
- Apple developer news on Sequoia: "users will no longer be able to Control-click to override Gatekeeper when opening software that isn't signed correctly or notarized. They'll need to visit System Settings > Privacy & Security to review security information for software before allowing it to run." [S1]
- Current Mac User Guide steps for "Open a Mac app from an unknown developer": Privacy & Security > Security > Open > **Open Anyway**. "This button is available for about an hour after you try to open the app." Then enter the **login password**. The app is saved as an exception and opens normally after that. The page's version selector reaches macOS 27, so the flow is current. [S2]
- Apple Support "Safely open apps on your Mac" describes the same flow, with a second confirmation dialog in which you click Open. [S4]
- Quarantine mechanics, from Apple DTS (Quinn, developer forums):
  - Browsers set `com.apple.quarantine`, and Archive Utility (Finder double-click) carries it onto the unzipped files.
  - Opening a quarantined app always invokes Gatekeeper.
  - `curl`, `scp`, `tar`, and `unzip` do not quarantine or propagate quarantine.
  - Removing the attribute with `xattr` is mentioned as an option. [S5]
- Eclectic Light (independent, Aug 2026, macOS 26) tested this. With Gatekeeper's "Anywhere" option, a quarantined ad-hoc-signed app showed a warning and launched after confirmation. An unquarantined ad-hoc app launched with no warning. Code with a *broken* signature was blocked in every condition. [S6, secondary]
- **Unverified:** exactly which alert text a quarantined ad-hoc-signed app gets on 15/26 ("could not verify ... free of malware" versus "damaged"). Apple says the wording "varies depending on the specific problem, and from release to release". [S5] Test the downloaded zip on a real Mac before you send it out.

#### Developer ID + notarization (paid path)
- Apple Developer Program fee: **99 USD/year**. [S7]
- Notarization requirements [S8]:
  - Sign with a **Developer ID** certificate. Ad-hoc, Mac Distribution, or development certificates are not accepted.
  - Enable **hardened runtime** and include a **secure timestamp**.
  - Don't include `get-task-allow`.
  - Notarization is required for Developer-ID software since macOS 10.15.
- Workflow [S9]:
  - Use `xcrun notarytool submit <zip|dmg|pkg> --keychain-profile ... --wait` (`altool` has been dead since 2023-11-01).
  - Credentials: an Apple ID with an app-specific password, a stored keychain profile, or the Notary REST API.
  - It "typically takes less than an hour": most submissions finish within 5 minutes, and 98% within 15.
  - Then run `xcrun stapler staple` on the `.app`, `.dmg`, or `.pkg`. **"While you can notarize a ZIP archive, you can't staple to it directly"**: staple the `.app`, then re-zip it.
  - The ticket is also published online, so an unstapled notarized app still passes when the Mac is online.

#### Universal binary and Intel
- Apple's universal binary guide: build each architecture separately, then `lipo -create -output universal_app x86_app arm_app`, and check with `lipo -archs`. [S10]
- Rust: `x86_64-apple-darwin` was demoted to **Tier 2 with host tools** in Rust 1.90 (because GitHub ended free x86_64 macOS runners for public repos), but rustup **still ships the std library and compiler**. [S11] `rustup target add x86_64-apple-darwin` on an arm64 runner remains the standard cross-compile route.
- Apple: **macOS 27 is the final release to support Rosetta** for general apps, and from 26.4 users get notifications for apps that need Rosetta. Apple advises shipping a universal binary. [S12] This matters only if a recipient runs an Intel build on Apple silicon. A universal build avoids it.
- Practical note: if everyone you share with is on Apple silicon, an arm64-only build is fine. Universal costs one extra `cargo build` and a `lipo` call, so it's cheap insurance for Intel Macs, which macOS 26 still supports.

#### zip vs DMG
- **zip**: zero tooling. Make it with `ditto -c -k --keepParent Teleprompter.app Teleprompter.zip`, which is Apple's own recommended command in the notarization docs [S9]. Finder unzips it with a double-click.
- **DMG**: the familiar drag-to-Applications experience, and it can carry a stapled notarization ticket [S9]. cargo-packager can build one [S13], or use `hdiutil`. For an unsigned app, a DMG adds no Gatekeeper benefit (not verified by test).

### Windows

#### SmartScreen (Microsoft Learn, "SmartScreen reputation") [S14]
- Unsigned: "SmartScreen reputation must build for each new version of your files, starting with zero reputation". The user sees "Windows protected your PC" and must choose **Run anyway**. Enterprise policy can block this entirely.
- Signed (OV/EV): still flagged as unrecognized until it builds reputation, but shows the verified publisher.
- "EV certificates no longer bypass SmartScreen."
- **Artifact Signing** (formerly Trusted Signing): Microsoft's recommended non-Store signing service. It "starts at $9.99/month", needs identity validation, needs no hardware token, and integrates with GitHub Actions.
- The page lists only "Run anyway". The familiar **More info > Run anyway** two-click path is widely documented, but this page does not spell it out.

#### Smart App Control (Windows 11) [S15]
- "If the app is unsigned, or the signature is invalid, Smart App Control will consider it untrusted" and blocks it.
- "There is currently no way to bypass Smart App Control protection for individual apps." The user can only turn it off, or the developer can sign the app.
- It is on in some consumer setups and off on managed, developer-mode, or no-optional-diagnostics devices. Recent updates let users re-enable it without a clean install.
- **Before relying on unsigned, ask recipients whether Smart App Control is on.**

#### Plain .exe vs MSI/NSIS
- An eframe app compiles to one `.exe` with no runtime to install (Rust statically links its std). A zip with the exe works for a handful of people. *(Not independently verified in this pass: whether eframe 0.38's default wgpu or glow backend needs any redistributable on stock Windows 10/11. I know of none.)*
- An installer adds Start-menu shortcuts and uninstall support. cargo-packager can produce NSIS (`.exe`) and WiX (`.msi`) [S13]. Without signing, the installer itself triggers SmartScreen and Smart App Control just like the app.

### Rust packaging tools (versions as of Dec 2026)

| Tool | Latest | macOS output | Windows output | Signing | Fit |
|---|---|---|---|---|---|
| **cargo-packager** (CrabNebula) | 0.11.8 (crates.io, updated 2025-11-27) | `.app`, `.dmg` | NSIS `.exe`, WiX `.msi` | `macos.signingIdentity` (Developer ID); `windows.certificateThumbprint` / `windows.signCommand` | **Best fit** [S13][S16] |
| **cargo-bundle** | 0.12.0 (crates.io, updated 2026-09-20; repo `burtonageo/cargo-bundle`) | `.app` | `.msi` (experimental) | not documented | Works for `.app` only; "very early alpha" [S17] |
| **dist / cargo-dist** (axo) | 0.33.1 (2026-10-21) | none (`.app`/DMG listed as "future") | `.msi`, PowerShell installer | Azure Artifact Signing, x86_64 Windows only (0.33.0) | CLI-oriented; poor fit [S18][S19] |

- cargo-packager docs do **not** document ad-hoc signing, notarization environment variables, or a universal-binary switch (checked: configuration page and README) [S13][S16]. Plan to `lipo` the binary yourself and point packager at it (`binariesDir`), or skip the packager and build the bundle by hand. *(Unverified: whether cargo-packager reads Tauri-style `APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID` env vars for notarization. The config page only lists `macos.providerShortName`.)*
- Hand-rolled alternative (no tool):
  - Write a minimal `Info.plist` with `CFBundleExecutable`, `CFBundleIdentifier`, `CFBundleName`, `CFBundleIconFile`, and `LSMinimumSystemVersion`.
  - Add an `.icns` icon in `Contents/Resources/`.
  - Put the universal binary in `Contents/MacOS/`.
  - Run `codesign -s -` on the bundle, then `ditto` it into a zip.
  - For a single-binary egui app this is fully transparent.

### GitHub Actions: one repo, both platforms
- Hosted runners [S20]:
  - macOS **arm64**: `macos-latest`, `macos-15`, `macos-26`.
  - macOS **Intel**: `macos-15-intel`, `macos-26-intel`.
  - Windows x64: `windows-latest`, `windows-2025`, `windows-2022`.
  - Windows arm64: `windows-11-arm`.
  - Standard runners are free for public repos. Private repos draw on included minutes, then are billed.
- Matrix sketch:
  - `macos-latest`: `rustup target add x86_64-apple-darwin aarch64-apple-darwin`, build both, `lipo`, assemble the `.app`, run `codesign -s -`, `ditto` it into a zip.
  - `windows-latest`: `cargo build --release`, then `Compress-Archive` the exe.
  - Then a release job attaches both zips (for example with `gh release create` or upload).
- `actions/upload-artifact` (v7): "File permissions are not maintained during zipped artifact upload". Directories become 755 and files 644. Pre-pack with `tar` and upload with `archive: false` [S21], or zip with `ditto` before uploading.
- For the paid path later, store the Developer ID `.p12` and the notarytool credentials as Actions secrets. Import them into a temporary keychain on the runner. *(Standard practice; no first-party GitHub page was fetched for this pass.)*

## Sources

Primary / first-party:
- [S1] Apple Developer News, "Updates to runtime protection in macOS Sequoia": https://developer.apple.com/news/?id=saqachfa
- [S2] Apple Mac User Guide, "Open a Mac app from an unknown developer": https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac
- [S3] Apple Platform Security guide (Apple silicon signing): https://support.apple.com/guide/security/secebb113be1/web
- [S4] Apple Support, "Safely open apps on your Mac": https://support.apple.com/en-au/102445
- [S5] Apple Developer Forums (DTS), "Resolving Trusted Execution Problems": https://developer.apple.com/forums/thread/706442 ; "Resolving Gatekeeper Problems": https://developer.apple.com/forums/thread/706379
- [S7] Apple Developer, Account Help / enrollment (99 USD fee): https://developer.apple.com/support/enrollment/
- [S8] Apple, "Notarizing macOS software before distribution": https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
- [S9] Apple, "Customizing the notarization workflow": https://developer.apple.com/documentation/security/customizing-the-notarization-workflow
- [S10] Apple, "Building a universal macOS binary": https://developer.apple.com/documentation/apple-silicon/building-a-universal-macos-binary
- [S11] Rust Blog, "Demoting x86_64-apple-darwin to Tier 2 with host tools": https://blog.rust-lang.org/2025/08/19/demoting-x86-64-apple-darwin-to-tier-2-with-host-tools
- [S12] Apple Developer News, "Upcoming changes to Rosetta support for Intel-based macOS apps": https://developer.apple.com/news/?id=w5ngl9k2
- [S13] cargo-packager docs: https://docs.crabnebula.dev/packager/ and https://docs.crabnebula.dev/packager/configuration ; README: https://docs.rs/crate/cargo-packager/latest/source/README.md
- [S14] Microsoft Learn, "SmartScreen reputation": https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation
- [S15] Microsoft Support, "Smart App Control FAQ": https://support.microsoft.com/windows/smart-app-control-faq-285ea03d-fa88-4d56-882e-6698afdb7003
- [S16] cargo-packager on crates.io / GitHub: https://crates.io/crates/cargo-packager , https://github.com/crabnebula-dev/cargo-packager
- [S17] cargo-bundle on crates.io / GitHub: https://crates.io/crates/cargo-bundle , https://github.com/burtonageo/cargo-bundle
- [S18] dist (cargo-dist) releases: https://github.com/axodotdev/cargo-dist/releases
- [S19] dist installers docs: https://axodotdev.github.io/cargo-dist/book/installers/
- [S20] GitHub Docs, "GitHub-hosted runners": https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- [S21] actions/upload-artifact README: https://github.com/actions/upload-artifact

Secondary (used only for behaviour observations, flagged in text):
- [S6] Eclectic Light Co., "How can you run code that hasn't been notarised?" (2026-08-11): https://eclecticlight.co/2026/08/11/how-can-you-run-code-that-hasnt-been-notarised/
