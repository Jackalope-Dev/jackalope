# Cross-platform release requirements

Released today: Jackalope is publicly available for Windows (Microsoft Store), macOS
(Apple silicon and Intel DMG, or the Homebrew cask) and Linux (x64 AppImage) at
[jackalope.dev/download](https://jackalope.dev/download/). This page covers the
acceptance work that remains for each platform; it does not mean a platform is unreleased.

Jackalope publishes downloads for macOS, Windows and Linux. Enable a download for a
new platform or package type only after its signing, secure storage, installation,
updates and real agent acceptance pass. Windows rehearsals do not establish acceptance on another OS.

## Distribution tooling

The [cloud tooling](CRABNEBULA-RELEASE.md) implements Windows x64 NSIS, macOS
Apple Silicon/Intel DMG and updater archives, and Linux x64 AppImage candidates.
The [release workflow](RELEASE-AUTOMATION.md) checks the complete target set before
publishing a channel, with signing, source-check and installed-acceptance gates.
Native signed builds and installed upgrades still need platform acceptance.
The [Store path](STORE-RELEASE.md) provides
MSIX packaging, branch-based submission and Store-backed in-app update controls
as the primary Windows channel. Cloud also publishes the
[direct Windows installer](#direct-windows-installer), which is Azure-signed or,
under an explicit opt-in, ships without Authenticode.

Accept the exact candidate's clean installation, real execution, account lifecycle,
saved-data recovery and older-to-newer update before distribution. An MSIX build
does not prove certification; an ephemeral updater signature does not prove publisher trust.

## GitHub Releases mirror

Each stable Cloud publication is mirrored to a public GitHub Release tagged
`vVERSION` at the published source commit. The `github-release` job runs after
the publication job succeeds in **Cloud release** (stable, `publish` mode,
including automatic runs) and in **Publish Cloud candidate** (from stable). Beta,
rehearsal, candidate and draft runs never create a GitHub Release.

The release attaches every installer the Cloud publication contains (the macOS
Apple silicon and Intel DMGs, the Linux x64 AppImage and, once enabled, the Windows
x64 NSIS installer) plus a `SHA256SUMS` file. Its notes are the version's
`releases/VERSION.md` notes, the same text Cloud and the in-app update notes show,
followed by a download list that also links the Microsoft Store build. An unsigned
Windows installer is labeled "not code-signed", and the notes add that SmartScreen
may warn ("More info", then "Run anyway") and point to `SHA256SUMS`.

The job reuses the run's candidate artifacts and never builds or signs. It reads
`cloud-release.json` from the publication job and requires the candidates' digest
to match the confirmed Cloud publication, so the attached bytes are the bytes Cloud
serves. A Windows installer is attached only with a valid, timestamped Jackalope
Digital LLC Authenticode signature (`azure-sign.ps1 -VerifyOnly`), or as an unsigned
installer while `WINDOWS_AUTHENTICODE=unsigned` is in effect; otherwise the job
fails. The job has no environment secrets, and its token can only write
repository contents (plus read Actions artifacts when promoting a candidate run).

Retries are safe. A new release stays a draft until every file is uploaded and its
size and SHA-256 digest match, and a retry resumes that draft. A published release
that already matches is left unchanged. A `vVERSION` tag at another commit, a
release without this publication's marker, or changed, missing or extra files stop
the job for an operator; it never overwrites or deletes a published release. Rerun
only the failed `github-release` job. `pnpm release:setup --apply` protects `v*`
tags from being moved or deleted.

## Direct Windows installer

Windows ships through Microsoft Store and, alongside it, as the NSIS installer
published through Cloud like macOS and Linux. The Tauri updater in the
EXE receives updates from the Cloud feed, and the GitHub Release mirror attaches
the installer. The release configuration lists all four Cloud targets:

```json
["darwin-aarch64","darwin-x86_64","linux-x86_64","windows-x86_64"]
```

Set that array in `CLOUD_RELEASE_TARGETS` and `CLOUD_ACCEPTED_TARGETS` together:
a normal publication needs the accepted set to match the release targets exactly,
so changing only one blocks every platform. Then choose how the EXE is signed:

| Variables | Windows installer |
| --- | --- |
| `CLOUD_SIGNING_READY=true` after [Azure signing setup](CRABNEBULA-RELEASE.md#optional-direct-windows-signing) | Azure Authenticode-signed; the build, Cloud publication and GitHub mirror each reject an installer without a valid Jackalope Digital LLC signature |
| `WINDOWS_AUTHENTICODE=unsigned`, `CLOUD_SIGNING_READY` not `true` | [Published without Authenticode](CRABNEBULA-RELEASE.md#unsigned-direct-windows-installer); SmartScreen may warn on download and first launch |
| Neither | Planning fails before any build when Windows is selected |

`CLOUD_SIGNING_READY=true` wins when both are set. In both modes the installer
carries the Tauri updater signature, and the installed app only accepts updates
signed with the release updater key. Switching from unsigned to signed takes
effect with the next candidate build; see
[switching to signing](CRABNEBULA-RELEASE.md#unsigned-direct-windows-installer).
The website download page stays Store-first.

The EXE runs the same app code as the Store MSIX, so Store acceptance covers
accounts, secure storage and agent behavior. After each stable release that
changes Windows packaging, and after the first one with the installer, check
only what differs:

1. Clean install on a fresh Windows 11 VM. For a signed installer,
   `Get-AuthenticodeSignature` reports `Valid` with signer Jackalope Digital LLC
   and a timestamp for the installer and the installed `jackalope-desktop.exe`;
   for an unsigned one it reports `NotSigned` and the SHA-256 matches `SHA256SUMS`.
   Record the SmartScreen result for the download and first launch.
2. Run a real task with one installed agent.
3. Update in place from the previous version: choose **Check for updates**, then
   **Restart to update**, and confirm the new version and saved work. The update
   must come from the Cloud stable feed through the Tauri updater.
4. Uninstall, and confirm the app, shortcuts and processes are gone.
5. Install alongside the Store build. Confirm both launch, each updates only
   through its own channel, and neither removes or overwrites the other.

## Platform acceptance

- Implement and accept secure native account storage; no plaintext fallback.
- Verify agent discovery, GUI login environment, PTY behavior, process-group ownership,
  descendants, cancellation, timeout, app exit and continuation with real installed CLIs.
- Verify filesystem permissions, Git worktrees, locking and interrupted-history recovery.
- Build on native runners and test supported architectures and package formats.
- Configure platform signing/notarization where applicable, protect signing keys
  and preserve updater trust continuity.
- Test clean installation, browser pairing, offline expiry, approved/revoked
  accounts, saved work, uninstall/reinstall and older-to-newer updates.
- Verify channel/target selection, downloaded artifact bytes and interrupted publication.

Remote execution is a separate effort, not a substitute for native checks.
See [native development](SELF-DEVELOPMENT.md) and [release acceptance](RELEASE.md).
Account enrollment, budgets, live configuration and rollout records are maintained privately.

## Platform contracts

Use this map to locate platform-specific behavior and the checks needed when changing it.

| Feature area | Current implementation and remaining checks |
| --- | --- |
| Commands and detection | GUI startup recovers the login shell's PATH with a three-second timeout, then adds common tool directories. Discovery checks executable permissions. Agents, Git, MCP, checks and previews inherit the same PATH. Test desktop launch with Homebrew, nvm, fnm, Volta, pnpm and native CLI installs, including paths with spaces. Aliases/functions are not executable files. |
| Agents and accounts | Adapter protocols, account bindings, routing and continuation are shared. Validate each supported CLI's real login, account isolation, models, quota reporting and resume. Gemini CLI execution is implemented but not validated with installed profiles on any platform. |
| Secure storage | Windows retains DPAPI. macOS uses Keychain; Linux uses persistent Secret Service with encrypted D-Bus transport. Files contain opaque references. Locked/unavailable stores fail without plaintext fallback. Valid legacy Unix API-key files migrate after validation; failed migration retains the original. Disconnect, profile deletion and reset remove referenced secrets. Test restart, locked stores, migration, reset and revocation. Copying a profile does not copy its OS keyring. |
| Processes and terminals | Commands, authentication probes, MCP, browsers and generic terminals retain owned process groups. A separate Unix guardian watches a close-on-exec pipe and kills the group if Jackalope exits abruptly; normal cleanup reaps the guardian. PTY parent exit also closes descendant pipes. Test stop, timeout, app exit, grandchildren and shell job control. Groups do not contain descendants that deliberately create new sessions, and the short interval before guardian attachment is not protected. Recovery remains conservative on Unix. |
| Browser automation | Chrome, Edge and Chromium detection includes native installation paths, PATH, and macOS system/user Applications folders. `JACKALOPE_BROWSER_EXECUTABLE` accepts an absolute executable override. Unix sockets use short, private directories. Jackalope launches Unix Chromium in its own guarded process group and connects the bundled helper to that disposable browser over loopback CDP. Cancellation tests inspect browser process groups after Stop. Test all actions and cleanup. Safari/Firefox are unsupported engines; Snap/Flatpak Chromium confinement needs separate validation. Do not disable Chromium's sandbox as a workaround. |
| Desktop control | Windows retains its guarded backend. macOS, Linux X11 and GNOME 46 Wayland have native integrations, visible Pause/Resume/Cancel controls, identity checks, accessibility, selected-window capture and guarded input. Devices reports readiness and explicitly installs the bundled GNOME extension or requests macOS permissions. Isolated Xvfb and GNOME fixtures exercise input and interruption. Other Wayland desktops that implement the RemoteDesktop portal (KDE Plasma 5.27+, GNOME 44+) offer app and desktop grants; wlroots desktops without that portal are unavailable, and XWayland alone is insufficient. macOS compilation and installed acceptance remain open. See [native control details](DESKTOP-CONTROL.md). |
| Notifications, window and tray | Task clicks use native callbacks on all three platforms. Unix response listeners expire after 24 hours, retain at most 64 notices and close on shutdown. macOS uses UserNotifications from a signed app bundle and asks for notification permission. Linux uses desktop notification actions; compositor focus policy still applies. Linux close-to-tray requires a registered StatusNotifier host and a hidden window reappears if that host disappears. macOS Dock reopening restores hidden windows. Test permission denial, DND, clicks, tray loss, window controls, focus and dialogs. |
| Jackalope account and settings sync | The account is optional on every platform. All platforms use the same approved-account, bounded offline lease (for account features only) and explicit sync-choice contracts, backed by their native credential store. Device names come from the Unix hostname API when no shell environment is present. Verify connection, restart, revocation, offline expiry and conflicts against an isolated service. |
| Files, Git and recovery | Worktree/checkpoint/integration safeguards, locks, atomic replacement, recovery, codebase watching and schedules are shared. Test case-sensitive volumes, symlinks, executable bits, Unicode paths, timezone/DST, restart, sleep/wake and interrupted writes. Scope comparisons remain conservative across case variants. |
| UI and optional services | WebView UI, MCP HTTP, account service, sync, feedback, lessons and helper actions need installed checks. Check WKWebView/WebKitGTK, clipboard, keyboard, dialogs, links, themes, reduced motion and narrow layouts. Command shortcuts accept Meta and their labels use Command on Mac and Control on other desktops. |
| Packages and updates | CI defines Linux x64 and macOS arm64/x64 verification, browser smoke tests and trial packages (Intel macOS and trial packages on release branches and manual runs). macOS 11 is the declared minimum; trial app/helper bundles are ad-hoc signed and archived with executable modes preserved. Developer ID signing/notarization, updater trust, AppImage/RPM, Linux arm64 and clean-machine acceptance remain open. Windows ARM uses the x64 browser helper and needs emulation validation. |

CI packages are review artifacts, not signed public release candidates. Run the
relevant native jobs and device checks before claiming platform acceptance.

### Workspace integrations

Settings → Editor & terminal controls interface zoom, task-terminal shell and font, editor
links, keyboard shortcuts and idle-sleep prevention. Windows uses a thread execution
state lease; macOS uses an IOKit power assertion; Linux uses a login1 inhibitor.
Failure is shown in the bottom status bar. Explicit user sleep, shutdown and lid
policies remain under the operating system's control. Validate acquisition and
release on work completion, setting changes and quit.

macOS uses native traffic lights and standard application menus. The Dock badge
reflects unread in-app notifications. Windows and Linux retain their existing
window controls. Verify title-bar drag regions, resizing, detached windows, menu
focus and unread transitions in installed builds.

On Windows, Hosts can pair with a Linux Jackalope instance already running inside
WSL. Enable Remote access in that Linux app, configure its Linux projects and
accounts, then choose its distribution and enter its port and pairing code in the
Windows app. Python 3 must be available in the distribution. Requests use a bounded
`wsl.exe --exec` helper with pairing data on standard input and loopback HTTP inside
Linux; shell selection alone does not change the agent execution environment.
The Linux host retains execution ownership. Remote task check-ins and dispatch use
the existing host protocol; terminal and embedded-preview controls stay in the
Linux app. Automatic host installation/startup and Windows path translation are
not provided.

Optional dictation transcribes on the computer with a Whisper model (base, small
or large-v3-turbo) downloaded on first use from a pinned, checksum-verified source.
An OpenAI-compatible transcription endpoint on a numeric loopback HTTP address is
used only when no voice model is selected. The user starts microphone recording
explicitly; recordings are limited to one minute and converted to 16 kHz mono WAV.
Text is inserted into the draft for editing. Jackalope stores no audio files and
the installer bundles no speech model. Windows Store packaging declares
the microphone capability; macOS declares its usage description and audio-input
entitlement. Test permission denial, model download and deletion, missing service,
cancellation and window closure on each target WebView.

### Native checks on your devices

Ubuntu 24.04/GNOME 46 Wayland is the first Linux acceptance target; repeat applicable
checks under X11. Its bundled extension observes compositor input and supplies
window identity, capture and the native control bar. Test extension install/enable,
disable, sign-out, physical input, IME engines and scaling on real devices. Other
compositors and GNOME versions require their own guarded integration. Standard
RemoteDesktop/ScreenCast portals and XWayland access alone do not satisfy the guard.

Follow [Tauri's native prerequisites](https://v2.tauri.app/start/prerequisites/).
Linux builds also need `libdbus-1-dev`; saved credentials require an unlocked
Secret Service such as GNOME Keyring or a Secret Service-enabled KWallet.
Storage uses [keyring 3.6.3](https://docs.rs/keyring/3.6.3/keyring/) with explicit
Apple Keychain / Secret Service features, not its mock default.

```sh
pnpm install --frozen-lockfile
RUST_TEST_THREADS=2 pnpm verify
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-default-features real_agent_browser_ -- --ignored --test-threads=1
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-default-features native_keyring_round_trip_update_and_delete -- --ignored --test-threads=1
```

Browser tests launch disposable sessions. The keyring check writes and deletes a
fixture secret in the active user's native store. Use an isolated OS login/profile;
mock storage tests do not establish native-store acceptance.
On Linux, `bash scripts/verification/linux-keyring.sh` exercises the same storage
test using a disposable HOME, private D-Bus session and GNOME Keyring. It starts
the Secret Service component and checks that the fixture login collection is
unlocked before testing. It needs `gnome-keyring`, `dbus-run-session`, `gdbus` and
the normal development tools, and never
uses the everyday login keyring. CI runs this check after the native suite.

macOS notification trials need the `.app` bundle with a valid signature; an
ad-hoc signature is sufficient for local testing. CI signs the bundled browser
helper and app for that purpose. This does not supply Developer ID, notarization
or distribution acceptance. Check notification permission denial, allow/retry,
body clicks, expiry, shutdown and hidden-window recovery from the Dock.

For a native app trial, use an absolute disposable profile, not everyday data:

```sh
pnpm build
cargo build --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
trial_profile=$(mktemp -d)
JACKALOPE_PROFILE_DIR="$trial_profile" apps/desktop/src-tauri/target/debug/jackalope-desktop
```

Repeat setup, real tasks, account switching, stop, tools, checks, review, integration
and restart from the installed trial package launched through Finder or the desktop
menu. Then check permissions and upgrades. Record OS/architecture, display server,
browser/CLI versions, package and failed step. Terminal launch does not validate
the GUI login environment.


### Desktop-control checks

Use [desktop-control verification](DESKTOP-CONTROL.md#macos-and-linux-preparation)
for helper prerequisites, X11/GNOME fixtures and macOS guard checks. Hardware acceptance
must cover permission attribution, physical interruption, multi-monitor/DPI,
nonstandard apps and clean-machine dependencies. Unsupported Wayland sessions remain unavailable; do
not enable an XWayland fallback that cannot observe the desktop input required by
the grant contract.
