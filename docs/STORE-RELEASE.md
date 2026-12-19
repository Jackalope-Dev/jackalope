# Microsoft Store releases

The Store path packages the native desktop as a full-trust x64 MSIX. Microsoft
signs certified Store submissions; this does not supply a signed EXE/MSI for an
independent download. This is the primary Windows distribution path. macOS/Linux releases continue through
CrabNebula; both workflows use the same reviewed version and release-note commit.

## Build and review

Install the Windows SDK (MakeAppx and MakePRI), Node/pnpm and the repository Rust toolchain.
Packaging renders scaled and unplated light/dark taskbar icons from the shared
icon source and indexes them in `resources.pri`, so Windows can select the artwork
without adding a system-colored backplate.
Run from the repository root:

~~~powershell
pnpm verify
./scripts/release/store.ps1 -Mode rehearsal
~~~

Rehearsals build a debug executable with embedded frontend assets, required beta
access and Store-managed updates. A separate local package identity and desktop
data directory protect the everyday installation. Output goes to a fresh
`output/store/<id>/` directory: an unsigned MSIX, expanded package, generated
Tauri config and receipt recording source revision/dirty state and hashes.

Packages do not bundle a browser engine. They use the Evergreen WebView2 Runtime
that ships with Windows 11 and is installed on current Windows 10 through Edge;
Microsoft keeps it patched. On a machine without it, the app shows a dialog
linking to Microsoft's download page and exits instead of opening a blank window.

The **Store release** workflow defaults to a manually dispatched rehearsal.
Rehearsals verify and package without publication. Candidate mode builds real-identity
release packages without submitting; submission mode also calls the Store API.
Select beta or stable as the workflow branch; that selects beta or stable delivery.

For a submission, enroll at [Store developer registration](https://storedeveloper.microsoft.com/)
and reserve an MSIX product. Copy the exact package name, publisher identity and
publisher display name from Partner Center. Set these nonsecret values in the
current shell:

~~~powershell
$env:STORE_IDENTITY_NAME = '<Package/Identity/Name>'
$env:STORE_PUBLISHER = '<Package/Identity/Publisher>'
$env:STORE_PUBLISHER_DISPLAY_NAME = '<publisher display name>'
./scripts/release/store.ps1 -Mode submission
~~~

Submission builds use release optimization and require real identity inputs.
The app version must have three numeric parts; the Store package adds the reserved
fourth component `.0`. A build receipt is not Store certification or installation
evidence. Upload the first reviewed MSIX manually to Partner Center. Subsequent
updates can use the automated submission workflow below.

## Automatic beta and stable delivery

MSIX packages installed through Microsoft Store receive Store-managed automatic
updates, subject to the user's Store settings and Windows delivery timing. After
a successful submission, Microsoft certifies, signs and distributes the update.
No paid publisher certificate or public GitHub Release download is needed for this
Store path. Certification can fail and is not instantaneous.

One-time setup:

1. Reserve the product, complete its listing/age ratings/privacy/certification
   instructions, and publish the first submission to the intended private audience.
   Create a beta package flight and assign the intended tester group. Store flight
   membership uses Microsoft accounts; Jackalope approval is a separate decision.
   The listing's Store logos (the 1:1 app tile icon the installer shows, box art and
   poster art) come from
   `node apps/desktop/scripts/generate-store-assets.mjs <folder> --listing`: the
   brand mark on a full-bleed plate with no wordmark, at Partner Center's sizes.
2. Link an Entra tenant/application to Partner Center with access to this product,
   using Microsoft's submission API prerequisites. Store its client secret only in
   the `store-beta` and `store-stable` GitHub environment secrets as
   `STORE_CLIENT_SECRET`. Set an expiry reminder through your existing secret process.
3. Set repository variables `STORE_APP_ID`, `STORE_BETA_FLIGHT_ID`, `STORE_TENANT_ID`,
   `STORE_CLIENT_ID`, `STORE_IDENTITY_NAME`, `STORE_PUBLISHER`,
   `STORE_PUBLISHER_DISPLAY_NAME`.
4. Run `pnpm release:setup --apply` to configure protected branches, branch-scoped
   Store/Cloud environments and immutable release tags. It selects
   `RELEASE_DISTRIBUTION=store` and leaves Windows out of new Cloud target lists.
   Existing enablement flags and target choices are preserved. Keep them off until their prerequisites pass.
5. Prepare two increasing beta versions with `pnpm release:prepare patch`, review
   notes, set `Status: ready`, verify, commit and push each. Run **Store release**
   in candidate mode to inspect the package. After the first manual Partner Center
   submission is published, set `STORE_SUBMISSION_ENABLED=true` and
   `STORE_BETA_TEST_ENABLED=true` for manual beta submissions only. Install the
   older version through the Store and submit the newer version to its tester flight.
6. Complete the installed update checks below. Set `STORE_ACCEPTED=true`, clear
   `STORE_BETA_TEST_ENABLED`, and enable `STORE_AUTOMATION_ENABLED=true`.

Ready release commits pushed to beta or stable automatically build and submit after
verification. Beta targets the configured flight; stable targets the base product,
preserving its audience and listings, and requires `store-stable` approval after
packaging. Neither requires a Jackalope account, and publication does not change the
product's Partner Center audience. Required source checks must succeed
before any Store write. Publication reserves `store-beta/vX.Y.Z` or
`store-stable/vX.Y.Z` automatically at the source commit. Do not manually push tags
to trigger releases, move them or delete them. See [release automation](RELEASE-AUTOMATION.md).

Use increasing three-part versions across both channels. The fourth MSIX part is
always zero. A stable release should be newer than the latest beta if beta testers
should move to it; the Store does not downgrade installed packages. The app's own
channel selector cannot change Store flight membership.

The submission script never deletes a draft. An existing pending submission stops
the run. Failures after creation preserve a `submission.json` with the ID for
recovery. Inspect its status in Partner Center or with the Microsoft Store CLI
before retrying; do not edit API-created submissions in the portal or blindly
resubmit after an uncertain network result. Resolve failed drafts deliberately.
`Submitted` means processing started, not certified or published. Partner Center
notifications/status remain the source for certification success or rejection.

The workflow exits after submission, avoiding Windows runner charges while Store
certification runs. It caches Rust dependencies/build outputs and retains package
artifacts for 30 days. Review current GitHub runner, cache and artifact-storage billing for the
repository's visibility and plan before enabling frequent packaging jobs. The same scripts work on another Windows CI runner:

~~~powershell
./scripts/release/store.ps1 -Mode submission -Channel beta
# Set EXPECTED_SOURCE, EXPECTED_CHANNEL, GITHUB_REF_NAME, GITHUB_REPOSITORY,
# authenticated GH_TOKEN and the same Store submission/acceptance gates as Actions.
node scripts/release/store-submit.mjs 'C:\path\to\output\store\id'
~~~

Fixture and build success do not establish live Store submission or certification.

## In-app updates and installed acceptance

Store builds check for available packages through Windows `StoreContext`, including
startup/periodic checks controlled by the app's automatic-check preference. The
Store manages its own background update setting independently. App updates offers
**Check for updates** and **Install update**; installation asks for Store consent
and can close the app. Store package APIs do not provide a reliable target app
version, so the UI announces an available Store update without inventing a version
or Cloud release notes. Reopen the app to verify the installed version.

The native installation guard blocks app-initiated installation while tasks,
verification/integration or interrupted work remain, and flushes task history.
New task execution is blocked while the installation request is active. Cancellation,
low battery, network and Store failures remain retryable. Store-owned background
updates are outside this app guard. Packaged Store identity is required; a browser
fixture, unpackaged executable or local rehearsal is not a live Store update test.
The Store chooses eligible packages by account/flight membership; the in-app Cloud
channel selector is not available in Store builds.

Store builds show a **Beta** badge on the App updates version line and in the
What's new dialog when they were built for the beta channel. Approved accounts can
request to join or leave the beta flight from App updates by entering the Microsoft
account they use in the Store app. Requests (`0018_beta_requests.sql`) appear under
**Beta requests** in the admin console, where pending emails can be copied for the
Partner Center flight group. The operator adds or removes the account there, then
marks the request done; the app then reports that the next Store update changes
channel. One pending request per account is kept, and members can withdraw it.
Leaving the beta does not downgrade: the account receives the next stable package
whose version is newer than its installed beta.

On a disposable Windows user/profile, install the older published Store package,
execute a real task without an account, then connect an approved account, save work
and restart. After the
newer flight is certified and available to that Microsoft account, check from the
app, exercise cancellation and retry, and install while idle. Confirm the new version,
saved work and account connection after reopening. Also check task blocking,
offline recovery, denied Store sign-in and Store Library updates. Complete these
checks before setting `STORE_ACCEPTED`; retain evidence privately.

[Microsoft Store update APIs](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/package-updates-from-store).

## Access and invitations

The Store listing is public. Website builds link the `/download/` page's Windows
option to it through `MICROSOFT_STORE_URL` in `@jackalope/contracts/release` unless
`VITE_WINDOWS_STORE_URL` overrides it; an empty value falls back to
`VITE_WINDOWS_DOWNLOAD_URL` or Coming soon. A reserved product ID or successful
package build is not availability, so point the override only at a listing the
intended audience can use.

Listing audience and discoverability are Partner Center settings. A **Private
audience** needs the personal Microsoft-account emails of a known group and
Partner Center's special authenticated listing link; work/school identities are not
accepted for that mode. **Public audience → available but not discoverable → direct
link only** keeps the listing out of search; a hidden link can be forwarded and
permits installation. Private-to-public audience is a one-way change for that
product. Removing a tester from the Store private audience does not revoke an
installed app. The Jackalope email used inside the app can differ from the Store
account email.

Store installation and the Jackalope account are independent. The app runs without
an account; one adds account features such as settings sync. With the service's
open signup on (the tracked production setting), a person signs up on the website
and connects the app. In waitlist mode, approve
members through the existing administration flow; the referral system also grants
invitations to approved members, so approval does not cap the cohort at an
operator-chosen size. Membership and device revocation are handled by Jackalope's
service.

The private server setting `ACCESS_STORE_URL` takes the exact Microsoft product link
(`https://apps.microsoft.com/detail/<id>` or `https://www.microsoft.com/store/apps/<id>`)
for signed-in members. The admin page reports the Store link as configured; the
authenticated download endpoint redirects there without an R2 installer, preserving
download milestones. This is configuration readiness, not a live Store availability
probe. The link takes precedence over `ACCESS_INSTALLER_KEY`; keep it blank until the
listing is usable. Approval emails point to `/download/`, where members confirm their
email and see platform availability. Pass `STAGING_ACCESS_STORE_URL` /
`PRODUCTION_ACCESS_STORE_URL` through deployment configuration, or include
`ACCESS_STORE_URL` in the private community configuration. No raw installer download
is needed for this path.

## Account features

Every build, including Store and local development builds, runs local work without
an account. The `beta-access` feature remains compatible with existing build scripts
but does not control any account behavior. Changing build features, a renderer
preference or update channel cannot unlock account features.

Account features start denied until the encrypted account record is checked. Only a
successful server verification supplies an authorization timestamp. The lease lasts
at most 72 hours from that verification and never beyond device expiry. Background
checks run once per minute; failures cannot extend the lease. Clock rollback before
verification, missing/corrupt storage and unverified legacy records fail closed.
Confirmed revocation removes the credential and turns account features off; tasks,
schedules, terminals and saved work are unaffected. This is account admission
control for service features, not tamper-proof DRM against someone modifying a
local binary or running a separately built client.
See [DESKTOP-ACCOUNT.md](DESKTOP-ACCOUNT.md) for the gated features and credential storage.

Store discovery and installation do not grant account features. With open signup, a
new person can create a free account on the website and connect the app. In waitlist
mode, verified waitlist members can connect to view queue position, referral
progress and sharing while using the app locally. Describe the account as optional
in the listing; installed acceptance covers no account, approved accounts and, for
waitlist mode, waiting accounts.

## Remaining acceptance

- Provide Partner Center identity and reproducible agent instructions. Reviewers can
  continue without an account; if they test account features, give them a working
  certification account whose magic-link sign-in they can complete.
- Test the expanded package in a disposable Windows user/VM with Developer Mode,
  using `Add-AppxPackage -Register <expanded-package>\AppxManifest.xml`. For testing
  the actual MSIX installation, use a test certificate trusted only in the disposable
  machine, or install a certified private Store submission. Do not install local
  signing certificates or replace an everyday installation as part of a build.
- Test installed clean-profile startup, the missing-WebView2 dialog, continuing
  without an account, approved/pending/revoked accounts, grace expiry/restart, project creation, Git worktrees, agent
  discovery and execution, provider credentials, PTY, cancellation, scheduled work,
  browser pairing and saved-data persistence. MSIX file/registry virtualization
  must be tested with real supported agent CLIs.
- Test Store update/restart during and after active work, uninstall/reinstall and
  data retention. Store updates are not controlled by the direct installer's
  task-aware update button; native interrupted-history recovery must be accepted.
- Verify light/dark, keyboard/focus, reduced motion and both supported window sizes.
- No claim of certification or Store-installed acceptance follows from a successful
  package build or browser fixture.

## References

- [Microsoft packaging instructions](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-manual-conversion)
- [Store audience and direct-link options](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/visibility-options)
- [WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)
- [Store certification requirements](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies-and-code-of-conduct)

- [Store submission API setup](https://learn.microsoft.com/en-us/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services)
- [App submissions](https://learn.microsoft.com/en-us/windows/uwp/monetize/manage-app-submissions)
- [Flight submissions](https://learn.microsoft.com/en-us/windows/uwp/monetize/manage-flight-submissions)
- [GitHub Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing)
