# Jackalope website

The product site is a React/Vite application prerendered to static HTML.
It imports shared branding from `packages/brand`; native task execution and
private service credentials are not part of the website bundle.

Run from the repository root:

~~~powershell
pnpm install --frozen-lockfile
pnpm dev:website
pnpm build:website
pnpm --filter @jackalope/website preview
~~~

Development and preview use `http://localhost:5180`. Root `pnpm build` and
`pnpm typecheck` include both frontends. See [Contributing](../../CONTRIBUTING.md)
for toolchain versions and the combined verification gate.

## Content and media

`src/content.ts` owns the current tour's video, poster, captions, duration and
transcript. It combines articles, marketing pages and knowledge guides with the
dated milestones in `src/changelog.json`. Update the shared source when content
changes; route metadata, structured data, sitemap, RSS and LLM-readable discovery
files are generated from it.

Changelog entries carry no status. `pnpm build` fetches the `beta-v*` and
`stable-v*` tags (only their tips in a shallow clone) and labels each app entry
Released, In beta or Coming soon from the first release whose `src/changelog.json`
contains its id (`scripts/release/changelog-releases.mjs`). Missing tags can only
make an entry read Coming soon, and a build that can read no release tags stops;
set `CHANGELOG_RELEASES=skip` to build without them. Labels refresh on the next
website deploy after a release. The dev server reads local tags.

LopeBase publishes field notes as Markdown files in `content/blog/<slug>.md`
through pull requests that `.github/workflows/lopebase-posts.yml` approves and
merges once the required checks pass. `src/blog-markdown.ts` loads them alongside
the hand-written posts; a file whose front matter or slug does not parse, or a slug
that another post already uses, fails the build so it never merges. Their bodies
render as Markdown with raw HTML dropped. An `author` slug from `src/authors.ts`
signs the post with that byline and lists it on the author page. An `image` (an
https URL; anything else fails the build) becomes the post's og:image, twitter:image
and structured-data image, with `image_alt` (the title by default) as its alt text.
`image_kind: artwork`, or no kind, also shows it above the post; a `title_card`
repeats the heading, so it only serves link previews. Both kinds are 1200x630.
A paragraph that is only a link to a YouTube video renders as a thumbnail that loads
the youtube-nocookie player when clicked; a YouTube link inside a sentence stays a link.
Images in the body load lazily, and the ones LopeBase hosts carry their 1536x1024 size.

The landing page's terminal demo (`src/TerminalDemo.tsx`) imitates the `jackalope`
terminal UI with scripted replies. It copies the terminal's layout, glyphs, copy and
command names, so update it when the terminal's visible behavior changes.

Keep article publication dates stable when editing. Use a field note's `updated`
date for a substantive revision, and keep comparison `published` dates separate
from `reviewed` source dates. Visible bylines, article metadata and sitemap dates
must agree; ordinary builds do not refresh editorial dates. Discovery availability
uses the same platform configuration as the download page, including Store links.

`public/media` contains runtime screenshots and the current 64-second tour.
The recording uses fictional sample projects, accounts, activity and check results,
with an instrumental soundtrack and English captions. It demonstrates the frontend,
not native task execution or desktop-control acceptance. The player has native
controls and error recovery; a text transcript is available on the tour page.
The soundtrack was synthesized for this project without third-party recordings or
samples. Retain the files in `public/licenses` when redistributing the website:
they include Jackalope's Apache-2.0 license, the bundled font licenses and the
website's production dependency notices. Refresh them with `pnpm licenses:generate`.

Keep only media used by the current site here. Campaign exports, editable film
masters, submission kits and generation scratch belong outside the public source
tree. Inspect images, video frames, captions, audio and embedded metadata before
replacing an asset, and retain applicable license notices.

For fresh screenshots, start the desktop browser frontend and use a new disposable
Playwright session. The setup callback replaces that session's sample local storage
and intercepts native calls; never run it against an everyday desktop/account session.

~~~powershell
pnpm --filter @jackalope/desktop dev --port 5175
npx --yes --package @playwright/cli playwright-cli -s=website-capture open http://localhost:5175
npx --yes --package @playwright/cli playwright-cli -s=website-capture run-code --filename apps/website/scripts/capture-setup.js
npx --yes --package @playwright/cli playwright-cli -s=website-capture run-code --filename apps/website/scripts/capture-tour.js
~~~

`node apps/website/scripts/capture-feature-media.mjs` refreshes `recurring*.png` from
the same preview; set `JACKALOPE_CAPTURE_ORIGIN` to its URL and, without Edge,
`JACKALOPE_CAPTURE_BROWSER` to a Chromium executable.

Choose the desired appearance before capturing. The script writes `*-light.png`
for light mode and the corresponding unsuffixed files for dark mode. The home page shows
WebP copies of the inbox, tasks (as `board`) and review stills in `public/media/home`,
named `<still>-<dark|light>-<width>.webp` at widths 800, 1400 and 2200. Encode them from
captures taken at a device scale factor of 2, for example
`cwebp -q 80 -m 6 -resize 1400 0 review.png -o review-dark-1400.webp`, and keep
`inbox*.png` out of `public/media`, which the home page alone uses through its WebP copies.
`public/media/*.png` stay 1440 by 840.
`record-tour.js` can capture raw frontend interactions into ignored output;
it does not reproduce the edited film. Select reviewed runtime exports and update
all fields in `tour` together when replacing the film.

`scripts/social-preview.html` is the source for `public/social-preview.png`, the
Open Graph image, drawn from the landing page hero with the mark and agent logos from
`@jackalope/brand`. After changing it, regenerate it with
`node apps/website/scripts/capture-social.mjs` and bump `SOCIAL_IMAGE` in `src/seo.ts` so
link previews fetch the new image.

## Verification

Against the website preview, the browser callback checks responsive layout,
keyboard controls, dialog focus, appearance, the scroll story, the terminal demo and
reduced motion:

~~~powershell
npx --yes --package @playwright/cli playwright-cli -s=website-check open http://localhost:5180
npx --yes --package @playwright/cli playwright-cli -s=website-check run-code --filename apps/website/scripts/verify-page.js
~~~

`verify-page.js` expects the default signup configuration. `verify-contrast.js` measures
text contrast across palettes and appearances against a preview on port 5182.
`verify-launch.js` exercises
routes, discovery output and mocked signup validation, rate limits, retry and focus.
Those signup requests are intercepted; fixtures do not prove email delivery.
Run callbacks from the checkout being verified.

## Signup and public configuration

With `VITE_ACCESS_API` configured, signup uses the optional Jackalope service.
Without it, forms use the legacy saved-form endpoints in `src/signup-config.ts`;
the no-JavaScript form action also uses that route. Public form IDs are not API
credentials. Forks must configure their own endpoints and consent settings before
accepting signups. See the [service README](../server/README.md).

Service-backed signup queues a transactional email confirmation. With the service's
open signup on, confirming that email approves the account and signs the person in;
in waitlist mode, approval and access links arrive separately. Optional newsletter consent syncs independently to
Sequenzy, whose private API credential stays on the server. Legacy saved-form
submissions use Sequenzy's confirmation settings and bypass that queue. The popup
uses the site's shared dialog; it does not inject a hosted provider widget.

Open signup or waitlist mode is the service's `OPEN_SIGNUP` setting, not a website
build variable. Prerendered pages are the same in both modes; `/waitlist/`, `/access/`
and the signup confirmation read `GET /v1/access/status` (`useSignupMode` in
`src/access-api.ts`) and show waitlist or pass copy only in waitlist mode. Signed-in
member pages use the `openSignup` field of their own responses.

Production builds for the canonical origin (`https://jackalope.dev`) add LopeBase's
cookieless page counter to every page's head (`vite.config.ts`); the dev server and
builds with another `VITE_SITE_URL` do not. `reportConversion` in `src/analytics.ts`
reports `signup`, `signup_confirmed` and `download` once per page load, without
personal data. The site sends no Content-Security-Policy; if one is added, allow
`https://app.lopebase.com` for scripts and connections and the inline queue stub.
Keep the privacy page's description of the counter accurate when it changes.

Before enabling signup, verify the sending domain, reply-to and mailing addresses,
audience, consent settings and email sequences in the provider account. Keep account
records and subscriber exports private. Live checks require an operator-controlled
address and may send email; remove temporary subscribers afterwards.

Provider reference: [Sequenzy saved forms](https://docs.sequenzy.com/widgets/signup-form).

Copy `.env.example` to `.env.local`, or configure these public build variables.
They are embedded in static output and must never contain secrets.

| Variable | Purpose |
| --- | --- |
| `VITE_ACCESS_API` | Optional account access service URL. |
| `VITE_WINDOWS_DOWNLOAD_URL` | Verified, published HTTPS Windows x64 installer URL. |
| `VITE_WINDOWS_STORE_URL` | Usable Microsoft Store product URL; takes precedence over the Windows installer. |
| `VITE_MACOS_DOWNLOAD_URL` | Verified, published HTTPS macOS download URL. |
| `VITE_LINUX_DOWNLOAD_URL` | Verified, published HTTPS Linux download URL. |
| `VITE_RELEASE_VERSION` | Matching version, required with an installer URL; not required for the Store. |
| `VITE_SITE_URL` | Optional HTTPS origin for canonical, social and discovery URLs. |

The public `/download/` page lists all three desktop platforms. macOS and Linux
offer the public release CDN builds, with a Stable or Beta choice, unless a
download URL is configured; signed-in members get the access service's equivalent
links so first downloads are recorded. Windows without a configured URL shows
Coming soon. The desktop account gate, not the download link, controls who can use
the app. Browser platform hints only reorder the options;
mobile devices and unknown platforms keep the neutral ordering. Visiting the page
never starts a download or opens a Store link automatically.

Approval and direct-invitation emails link to `/download/#token=...`. The page removes
the token from the address bar and requires an explicit confirmation before exchanging
it for the existing account session. Expired links offer the account sign-in route.
The ordinary account and waitlist email links keep their existing destinations.
Approved members use the authenticated Store download endpoint when configured,
preserving download milestones; public visitors use the configured listing link.

A platform without a configured download shows Coming soon, and signup stays
available. Enable a download only
after the relevant [release gates](../../docs/RELEASE.md). The build rejects insecure
or incomplete download configuration. Update the privacy notice whenever hosting,
tracking, storage or email behavior changes.

Run `node apps/website/scripts/verify-download.mjs` from the repository root against
a website preview with `VITE_ACCESS_API=https://download-fixture.example.test`.
Set `JACKALOPE_TEST_URL` to the preview origin. The browser check intercepts account
requests with fixtures and covers platform ordering, themes, narrow layouts, signup
focus and email confirmation; it does not send emails or establish live delivery.

## Hosting

Serve `apps/website/dist` at the domain root on a static host. Review the checked-in
Cloudflare configuration and replace its Worker name and domain for your deployment;
do not deploy a fork with the upstream identifiers.

Serve each generated directory's `index.html`, normalize trailing slashes and return
`404.html` with HTTP 404 for unknown routes. The build writes `dist/_redirects` (a 301
from each page without its trailing slash, plus the retired URLs in `movedPages` in
`src/seo.ts`) and appends rules to `dist/_headers` that serve every Markdown mirror and
`llms*.txt` file with `X-Robots-Tag: noindex` and a canonical `Link` to its HTML page.
Hosts that ignore those files need equivalent rules. Avoid a catch-all 200 SPA rewrite.

On Cloudflare, `worker/index.ts` runs in front of the assets (`run_worker_first`,
skipping `/assets/*` and `/media/*`). A page request whose `Accept` header prefers
`text/markdown` gets the page as Markdown: the guide's `index.md` mirror when one
exists, otherwise the prerendered `<main>` converted at request time. HTML pages gain
`Vary: Accept` and discovery `Link` headers, and `/.well-known/api-catalog` is served
as `application/linkset+json`. The Worker also serves a read-only website content
MCP server at `/api/mcp` (stateless Streamable HTTP, `worker/mcp.ts`) and an A2A
agent at `/api/a2a` (JSON-RPC 1.0 and 0.3, keyword routing, `worker/a2a.ts`). Both run
the tools in `worker/tools.ts`, which read only `llms.txt`, `knowledge/llms.txt`,
`changelog.json` and page assets, with bounded arguments, a 64 KiB body cap and the
`API_LIMITER` per-IP rate limit. `src/agent-discovery.ts` generates the agent skills
index and SKILL.md files, the MCP server card, the A2A agent card, the API catalog,
`openapi.json`, the ARD `ai-catalog.json` and `poppy.json`; keep them limited to what
the site really serves. `src/webmcp.ts`
registers read-only WebMCP tools in browsers that support them. Static hosts without
the Worker serve the discovery files but not Markdown negotiation.
Subdirectory hosting is not configured. Serve MP4 as `video/mp4`, WebM as
`video/webm` and VTT as `text/vtt`; preserve byte-range requests for video seeking.
Use immutable caching for hashed assets and revalidate HTML and named public media.
Fonts are bundled locally with their OFL notices.

After Workers Builds deploys master, `.github/workflows/website-indexnow.yml` submits
new and changed sitemap pages to IndexNow with `scripts/indexnow.mjs`. A page counts
as changed when its title, description, robots, canonical or `<main>` content differs
from the hashes saved at the last accepted submission; shared chrome and structured
data do not. The key is `public/<key>.txt`; keep it when replacing public files.
Forks should remove the key file and workflow or use their own.

Configure CSP for the service/form origins you actually use, including any
no-JavaScript form action, structured data and initial theme styles. Private email
and deployment credentials belong in server/hosting configuration.
See [deployment boundaries](../../docs/DEPLOYMENT-AND-SOURCE.md).
