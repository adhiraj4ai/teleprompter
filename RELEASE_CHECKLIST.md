# Release checklist

Run through this by hand before sharing a new version. Automated tests can't see a
screen share, judge smoothness, or open a downloaded app the way a recipient does.

## 1. Cut the release

- [ ] `Cargo.toml` version bumped and `cargo test` green on `main`.
- [ ] Tag pushed: `git tag vYYYY.MM.N && git push origin vYYYY.MM.N`.
- [ ] The **Release** workflow finished, and the GitHub release has the DMG and both zips:
      `Teleprompter-vYYYY.MM.N-macos-universal.dmg`, `…-macos-universal.zip` and
      `…-windows-x64.zip`.

## 2. First launch from the downloaded zip

On a machine (or user account) that has never run the app:

- [ ] macOS: unzip, move to Applications, **Open Anyway** works as `docs/INSTALL.md` says.
- [ ] macOS: `lipo -info Teleprompter.app/Contents/MacOS/teleprompter` lists `x86_64 arm64`.
- [ ] Windows: unzip, **More info › Run anyway** works; no console window opens behind the app.
- [ ] The first-launch screen-share tip appears once (macOS) and not again after relaunch.

## 2b. Voice follow

- [ ] Turning on **Voice** asks for a model file the first time, then (macOS) asks for the
      Microphone with the text from `assets/macos/Info.plist`.
- [ ] Reading a page aloud keeps the spoken line on the Reading line; pausing to talk
      off-script holds the Script still; skipping a paragraph catches up.
- [ ] On the Intel half of the universal app (or an Intel Mac), Voice follow still
      recognises speech.

## 3. Screen-share exclusion, per OS

Share and watch from a second device. Note the OS version and app version tested.

| Call app | Share mode | macOS | Windows |
|---|---|---|---|
| Zoom | Entire screen | [ ] | [ ] |
| Zoom | Single window/app | [ ] | [ ] |
| Google Meet (browser) | Entire screen | [ ] | [ ] |
| Google Meet (browser) | Window/tab | [ ] | [ ] |
| Microsoft Teams | Entire screen | [ ] | [ ] |
| Microsoft Teams | Window | [ ] | [ ] |

- [ ] Neither the editor nor the Prompter shows in any share where the status line says
      "Hidden from screen shares".
- [ ] Where it says "Hidden where macOS allows", note which modes leak and check that the
      tip and README still describe it truthfully.
- [ ] macOS: **Help › Test my share** asks for Screen Recording only when clicked, and its
      result matches what the second device saw.

## 4. Reading

- [ ] Scrolling is smooth at speeds 1, 5 and 20, at font sizes 24 and 80.
- [ ] Countdown, pause, resume, end of Script and the wheel (each mouse option) behave.
- [ ] Jumps by paragraph and Section land on the Reading line.

## 5. Look

- [ ] Transparency from 0 to 1: only the background fades, the text stays solid.
- [ ] Text and background colours apply; mirror mode reads correctly in a mirror.
- [ ] Always-on-top on/off; click-through on/off (and it starts off after relaunch).
- [ ] Position presets, dragging, and an off-screen saved spot resetting to top-centre.

## 6. Hotkeys

- [ ] Every default global hotkey works with another app focused (⌃⌥ / Ctrl+Alt).
- [ ] Space plays and pauses only when the Prompter window is focused.
- [ ] Rebinding works, a taken combination is refused, and a clash shows an error.
- [ ] macOS: binding a media key explains the Accessibility permission first.
- [ ] A keyboard-style foot pedal or clicker works after rebinding, if one is at hand.

## 7. Settings survive

- [ ] Quit and relaunch: appearance, speed, countdown, mouse choices and hotkeys are kept.
- [ ] Open Recent lists the last Scripts; reopening one offers "Resume from …".
