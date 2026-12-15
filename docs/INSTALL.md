# Installing Teleprompter

Teleprompter isn't signed with a paid Apple or Microsoft certificate, so your computer
will warn you the first time you open it. That's expected. These steps get past the
warning once; after that it opens normally.

## macOS (Apple silicon and Intel, macOS 12.3 or later)

1. Download `Teleprompter-…-macos-universal.zip` and double-click it to unzip.
2. Drag **Teleprompter.app** into your **Applications** folder.
3. Double-click it. macOS says it "can't be opened" or "can't verify" it. Click **Done**
   (or **OK**). Don't move it to the Bin.
4. Open **System Settings › Privacy & Security**. Scroll down to the message about
   Teleprompter and click **Open Anyway**. Enter your password if asked.
5. Click **Open Anyway** once more in the dialog that appears.

On macOS 15 and later, Control-clicking the app and choosing Open no longer skips this
warning: use **Open Anyway** as above.

**Permissions** are only asked for when you use the feature that needs them:

- **Settings › Screen sharing › Test my share** asks for **Screen Recording**.
- Binding a **media key** (⏯ ⏭ ⏮) as a global hotkey asks for **Accessibility**.

Ordinary hotkeys such as ⌃⌥Space need no permission.

## Using it

Teleprompter is one window. Move the mouse over it to show the controls: drag the top bar
to move it, and use the bottom bar like a media player (play, jump back and forward, speed,
text size, see-through, and the progress bar). **Open** loads a `.md` or `.txt` Script, ✏
edits it in place, and ⚙ opens Settings. While a Reading plays and the mouse is elsewhere,
the controls fade away.

## Windows (Windows 10 or 11, 64-bit)

1. Download `Teleprompter-…-windows-x64.zip`, right-click it and choose **Extract All**.
2. Open the extracted folder and double-click **Teleprompter.exe**.
3. If **Windows protected your PC** appears, click **More info**, then **Run anyway**.

If Windows says **Smart App Control blocked** the app, it can't be run on that PC without a
signed build. Ask whoever sent it to you; signing is available if it's needed.

## Keeping it out of your screen share

- **Windows 10 version 2004 or later**: the app's window is hidden from screen shares and
  recordings.
- **macOS**: the window is hidden where macOS allows. When you share your **entire
  screen** on macOS 15 or later, some apps can still capture it. Share a window or an app
  instead, or keep Teleprompter on a display you don't share. **Settings › Screen sharing ›
  Test my share** checks your Mac.

Always glance at your call app's own preview before you present.

## Where your settings live

- macOS: `~/Library/Application Support/Teleprompter/`
- Windows: `%APPDATA%\Teleprompter\config\`

Delete that folder to start fresh.
