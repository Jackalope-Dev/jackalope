# UI guidelines

Use this guide for Jackalope interface changes, [ARCHITECTURE.md](ARCHITECTURE.md)
for code ownership and the [roadmap](ROADMAP.md) for future direction.

## Product experience

Keep the task's intent, project, account, workspace, context, evidence and
follow-ups together. Lead with the result and the next useful action. Keep
changes, checks and activity accessible; disclose implementation details when
they help someone make a decision.

Preserve expert controls without making basic capture a technical form.
Suggestions must explain their basis and remain editable or dismissible.
Model and account choices come from detected capabilities. Missing quota,
credentials or execution support must stay visibly unavailable.

Use real progress, errors and recorded outcomes. Worktrees isolate changes,
not process privileges. Tool connections and browser previews do not prove
task execution. Preserve the contracts in [CORE-WORKFLOW.md](CORE-WORKFLOW.md)
and [task outcomes](TASK-OUTCOMES.md).

Match the work to the request. A question should not wait on workspace preparation or
automatic checks; reserve full setup and verification for work that changes files. A
question-only turn is answered in the project folder, and the conversation moves to a
worktree when a turn asks for changes.
Non-code work, such as operating a web page or an attached window, skips the worktree,
preparation, checks and planning check, and Options → Treat as code work reverses an
inferred guess.

## Navigation and copy

The title bar holds Back and Forward (beside the app name), command search and the Help menu (help, Discord, feedback, keyboard shortcuts), the sidebar navigates projects and their work, and
the status bar shows the focused project's branch and activity; its branch menu switches
and creates branches. The status bar holds state and tools for the focused work, not links
to community or feedback. Peer workspace views use
WorkspacePage for gutters and scrolling,
WorkspaceHeading for the page title and actions, WorkspaceSectionHeading for
section titles, and WorkspaceSubnavigation for peer tabs. Keep page headers in
loading and empty states. Use the shared workspace spacing classes and tokens;
avoid page-specific padding, title margins and nested page containers. Compact
forms may constrain individual fields without moving the page header. Workspace pages
fill the available width with consistent gutters; do not add page-specific width caps
or change the page width between tabs. Scrollable page containers reserve scrollbar
space so content length does not shift headings or navigation.
Give each page a clear purpose and one primary action. Keep filters and details
near their content. Error and empty states should offer an actionable recovery path.

Use concise headings, familiar action labels and concrete explanations.
Remove repeated instructions, slogans, decorative status labels and normal-state
footnotes. Preserve accessible names, dialog descriptions and consequential
information about cost, permissions, data loss, consent and recovery.

Copy earns its place by changing what someone does next. Do not describe what a
control already shows, restate a heading, or reassure about what a feature will not
do unless that is a real risk. Explain things when they are created or when they
affect cost, permissions, data or reversibility. Express user-facing limits in
characters, not bytes.

Overview pages show identity, recent activity and the next action; configuration such
as agent, project and connections belongs in the edit flow. Offer each action in one
place, a row's options menu or the page header, not both. Setup with several decisions
walks through short steps with a few related choices each and validates per step;
editing something already set up shows every section on one page for quick changes.

A task is conversation first: Result, the conversation, stays on screen, and any other
section (Review, Preview, then the quieter Screen after a hairline) opens beside it as a
panel that scrolls on its own. Activity and Report open from the conversation and show as
a tab only while open. The terminal is a drawer under whichever view is open, toggled from
the tab row, and keeps its session while closed. Below the width that
fits both, the section takes the conversation's place. Choosing Result closes the panel,
and the panel's expand button gives it the full width for a long review. A conversation
follows the same rule: Review, Preview, Terminal and Screen open beside the transcript and
its composer when there is room, with the same expand button. A page or conversation header is one block with a single divider beneath it; stacked
bars share its surface instead of adding rules. Keep one primary action visible and
group secondary actions such as pause, stop and reopen in an options menu. Link to more
of a list with `NoticeRow` (quiet surface, info icon, arrow), not an underlined inline
link. A heading action that only leads to Review steps aside while Review is open, so the
view never shows two primary buttons. Beside the sidebar's queue the Inbox page does not
repeat the list: it lays out the next call in full, ready to answer or act on, with
alerts and each project's standing beside it. With the sidebar folded to icons it lists
every decision itself, each as one compact row: a mark
for its kind, the work's title (which opens the work), a line with the kind, project, age
and the call, and one action, so every row is the same height; the chevron beside the
action opens the full call, its evidence and risk in place. A row's action names what the
click does for that state, from the one mapping in
`lib/catch-up.ts`. A question is answered on its card with the conversation's own question
component, and a card that is resolved folds out of the list. Inbox also carries what is
running, how each project stands and accounts near a limit; there is no separate overview
page. Agent replies keep prose to a reading measure
while code and tables use the bubble's width, and headings inside a reply are sized as
section labels. Conversations put the person's messages on the right as tinted bubbles and
replies on the left beside the speaker's character, with agent Markdown rendered.
Pointing at an agent's character, in the header or beside a reply, shows its model, account
and how long that attempt ran. Lists that sit inside the conversation column, such as the
decision log, lay out by their container's width, not the window's.

The board lays the work stages out as lanes on a sunken surface with cards on the raised
one; lanes never wrap under each other. A card's secondary action, such as archive, sits
in its corner and appears with hover or focus rather than taking a row.

Everything in the work list is work; label its shape (Conversation, Task, Planned task or
Draft) rather than giving it its own place. Say "conversation" in copy, never "chat" or
"session", and open work through `openWork` (built on `selectWork`) so only one item is open at a time and its project is focused.

Task titles should be short objectives, with original instructions in task details under Activity.
Results lead with output. Review gives the changed-file browser the full content
width on one surface, below readiness and checks. Put approval and optional
review actions in the readiness bar; never in a competing side panel. The readiness
section holds only what decides the merge; receipts such as saved context belong with task
details, and saving a lesson sits under More.
File review markers are optional tracking, not acceptance or merge gates. Task, planned-task
and conversation review reuse `ResultReview`; file navigation and diffs reuse `ChangedFiles`.
Keep check failures visible in review navigation rather than in a task's headline status
or primary action. Preserve review inputs when switching views,
and load optional tools on first use. Keep one follow-up composer per task. Worker links resolve to their parent task instead of a second result screen.
Use `WorkspaceTabs` for keyboard-navigable task and review panels with the same
appearance as workspace navigation. Keep the task agent beside its heading.
Use outlined buttons for secondary actions, visible selected tabs, and open sections
for results, checks and next actions. Keep follow-up compact so the result remains usable
at 960 by 640. Existing work should be visible before opening new-task capture.
Work leads with its composer and places work needing attention underneath. Keep
optional conversation limits, workflow starters and context controls in its options menu;
keep the agent choice, including comparisons, and attachments visible beside Send.

Visible content is the default. Use short headings, spacing, compact lists and clear
buttons to make a page scannable. Do not build pages from stacks of accordions or
collapsed sections. Remove low-value content and repeated copy instead of hiding it
behind an expander.

Keep the current state, main output, required inputs, next action and blocking checks
or errors visible without expanding anything. Tabs can separate distinct views;
an options menu can hold secondary commands. Neither should conceal the information
needed to understand the current view or make its main decision.

Reserve disclosures for optional detail such as long logs, raw records or rarely used
advanced settings. Give each one a specific label and keep any useful summary visible.
Avoid nested disclosures and repeated expand-to-reach-an-action flows. A short section
with only one or two controls should normally remain open. Use shared keyboard and
focus behavior whenever an optional disclosure is justified.

Marketing can be expressive while showing actual product workflows. Keep
availability and limitations beside the claims they qualify. Avoid invented
activity, unsupported capability claims and implementation jargon in product copy.

## Shared appearance

Derive colors, typography, surfaces and motion from packages/brand and shared
controls from `@jackalope/ui`. Its Button, Input, Textarea, Select, FormField,
InlineNotice and Dialog components are browser-safe and include their CSS without
requiring Tailwind. Keep native bridges, API clients and app state out of this package.
Desktop imports these controls from `@jackalope/ui` directly. Use the local font stacks and established size tokens. Favor clear
hierarchy, generous space and restrained surfaces over repeated metric cards.

Use semantic action and accent tokens with their matching text colors, and
success, warning and danger for status. `pnpm check:tokens` rejects undefined
color tokens and fixed Tailwind palette shades. Keep
normal text contrast at least 4.5:1. Text on an accent fill uses `--color-action` and
`--color-on-action`, which deepen the accent so white text reaches 4.5:1 where it can;
never put text on raw `--color-accent`. Selection and status need non-color cues,
and focus must remain visible in every theme. Use shared Select, input and button
primitives so opened menus, disabled states and keyboard behavior stay consistent.

App and project appearance share directly available theme controls, without an
inheritance toggle. Preserve existing saved inheritance,
saved overrides and automatic light/dark switching. Preview is temporary;
confirming persists it, while cancellation or leaving an unconfirmed preview
restores the saved appearance. Invalid color input must not change global styles.

Show selection with a subtle tinted fill (`--color-accent-subtle`); avoid accent rings and
one-sided accent borders. Options people choose from look selectable: a bordered row
with a radio or check indicator (`Choice`, or its `ui-choice` classes around a native input),
not bare text. Text actions and links to other sites use `LinkButton`. Focus rings on fields sit just inside
the control so scrolling dialogs and panels never clip them. Contained dialogs pad their
own body and footer to line up with the header, and content sits on the dialog surface
rather than nested background panels.
Surfaces that belong together join as one card with a divider and no inner corner
radius; separate surfaces keep the page gap. Use the shared radius scale
(`--radius-xs` through `--radius-3xl` and `--radius-full`) rather than raw pixel radii;
Tailwind `rounded-*` utilities read the same scale. Repeated tiles in a grid share one
row height, and list rows keep one height with single-line truncation, so longer copy
never makes neighbours uneven. The vertical workspace navigation is its own rounded
panel on `--color-navigation`. Pages use one vertical rhythm from their
layout gap rather than per-section margins. Transient notices, previews and errors the
user can clear have a visible close control.

Sign-in, project setup and the workspace render `WindowGlass`, which turns on the OS window
material (Acrylic on Windows 11, vibrancy on macOS) and sets `data-window-glass` unless the
Frosted window setting is off; other platforms and reduced transparency keep the opaque look.
On glass, text and icons sit only on panes or title bar capsules tinted enough to keep 4.5:1
over any backdrop: at least 85% where text is primary, secondary or accent and 90% where muted
text appears. Panes and pages use `--glass-pane` and `--glass-page` at the 90% floor. Window chrome
(sidebar, status bar, title bar capsules) uses `--glass-chrome` at 85% and maps muted text to
secondary inside it. Use the shared `--glass-*` values; screens without
`WindowGlass` paint an opaque background.
Buttons share one translucent plastic material from `@jackalope/ui`: theme-tinted bodies the
page shows through, a hairline moulded lip, a faint corner highlight and fine grain, with no
glow. Primary is tinted plastic with a dense core: a see-through rim and a 90% band of the action
colour, shaded 10% away from `--color-on-action`, behind the label, which holds 4.5:1 on every
preset; don't thin the band. Secondary and outline are clear plastic, and
ghost keeps a hairline edge at rest, so every button reads as a button; text-only actions
inline with copy use `LinkButton`. Unavailable primaries turn neutral rather than fading the
accent. Reduced transparency drops the blur and forced colours drop the grain.

Setup and settings screens that walk through a task use the `@jackalope/ui` setup kit.
`SetupLayout` keeps the steps at a reading measure and, on wide panes, puts the intro, a
`FlowDiagram` of the real connection state and a `SetupSummary` of the choices so far in a
sticky aside on the right; narrow panes stack it on top. Done steps fold to a summary that
states the choice, with a Change button; upcoming steps show their title and hint; optional
steps carry a tag and never hold the flow. Don't nest numbered steps inside a step; use a
checklist. Pick several items from a `ChoiceGrid` of tiles rather than a column of checkboxes,
and size inputs to what they hold, such as a short code.

Sizes come from one scale in `@jackalope/ui` (`foundation.css`). Desktop is dense: 13px
body text (`--text-sm`), 12px meta (`--text-xs`), controls at `--control-height` (32px) and
menu rows, segments, sidebar and navigation rows at `--control-height-compact` (28px);
coarse pointers raise both to 44px. New gaps and paddings use the `--space-*` steps
(2, 4, 6, 8, 12, 16, 24, 32, 48) rather than one-off values. On the phone, dragging an
Inbox row left sets it aside under "Later" until its status changes; every swipe has the
same action as a focusable button, and a short or vertical drag does nothing. The phone companion sets its
own larger text sizes and radii over the same tokens. The sidebar
has two readings of the same work, chosen on one track under New work. Inbox is a queue
across every project in the order it needs the person: what waits on them (with the key
that jumps to the next one), what is running, then what waits on someone else; a row is
two lines (title, then kind, project and age) and opens its work beside the queue, so the
list stays put while they work down it, and arrow keys move between rows. Projects files
the work: favorite projects and work as tiles, then project folders and the projects
outside them, each project with its pinned work, folders, live work and an "N more" row that brings the quiet rest into the list in place.
At the sidebar's foot, one row of icons holds the pages visited now and then: Library,
Agents and Settings. A settled call in the Inbox queue (answered, merged, or the agent
moved on) hands over to the next one after a beat unless the person opened something else.
Command search is also the way around: before anything is typed it leads with the places
to go (Inbox, Work, the project's Changes and Plans, Library, the Agents pages, Settings),
then the open task's actions and recent work.
A section's tab row lists the views used daily; the rest sit under "More" beside it and
show as a tab only while open (a project lists Overview, Changes and Plans). Agents is one section for who does the work and what they can use
(Installed, Bots, Schedules, Tools, Usage); a bot waiting on the person opens it at Bots.
Tools holds Connections, Marketplace, Apps, Skills and Plugins as pages linked by one row
under the heading. Work's home is the composer: while the sidebar lists the work, the page
holds one centred column with the composer, "All work" and the project's starting points,
and the full list and board open from "All work" (the list's menu hides it again). With
the sidebar folded to icons the page lists the work itself. Do not add a top-level destination for a page that fits a section.
The sidebar is part of the window, not a second card: only the content beside it is a raised
surface. Its rows are one line and one height with a small agent mark, the tooltip carries
a title too long to fit, row actions lie over the row's end instead of moving the title, and a collapsed project shows its counts by status (needs
you, to review, running). Open work has no tab strip: the sidebar is the list, and the
open-work shortcuts follow its order. A sidebar row that waits on the person ends in
a mark whose shape names why: a question, a result to review or a problem. Prefer
compact layouts that keep this in view over extra padding. Native
window chrome can follow platform sizing. Dialogs retain viewport space and scroll on
small windows. Respect reduced motion, including preference changes while open.

## Setup, settings and accounts

Settings keeps people in Settings: a category that is also a workspace page (Agents,
Routing, Tools, Connected apps, Devices) renders that page in the settings column instead
of linking away. Only search-only entries for per-project pages open elsewhere. Back and
Forward step through pages, projects and settings categories.

Keep setup provisional until workspace entry. Preserve project choice, task
drafts and explicit preferences across Back, retry and reload. First-run project
onboarding has no cancel exit; users reach the final step before entering the workspace.
Adding another project from the workspace offers Back to workspace, which discards the
provisional setup.
The first task remains optional on that final step. Give slow or failed checks a
clear retry path.

Project setup is project → agents → first task. The agents step picks one default agent
for every project the setup added, with the account picker only under the chosen agent;
every installed agent stays available, and per-project choices live in Project settings.
Decisions, commit behavior and
appearance use defaults and are edited in Project settings, not added as setup steps.
Show every step in the progress list and preserve saved setup on reload.
Detect workspace command defaults in
the background without a manual inspection step. Preserve explicit choices, including
empty commands, and ignore stale results after changing projects or leaving setup.
Detected defaults are provisional until entry and never run commands during setup.
Inspection failure must not block setup.

Defaults aim at the best first experience and stay easy to turn off: a new project checks
finished work with its saved check command (`checksAutomatically` is the one reader of
that setting), reflects on finished work with the default agent within its hourly and
daily caps, keeps the computer awake while agents work, restores a stopped terminal's
output, and downloads a found update for the next restart. People rarely find a setting
that starts off, so a useful one starts on. What stays off until chosen: anything that
writes into the person's repository, publishes, shares data beyond what sign-in
disclosed, lets an agent decide in the person's place, or starts something at login.

App appearance/privacy and the optional account precede the project setup steps;
continuing without an account is always available. Preserve settings-sync
disclosure, pre-connection opt-out and deletion choices. Waitlist membership does
not unlock account features. Gate an account feature with `RequiresAccount` (a card
in place of the feature) or `AccountRequiredNotice` (inline beside local controls),
never with a blocking dialog. Suggest connecting at most once, after a real
milestone, through `AccountSuggestion`; remember snooze and dismissal.

Provider-reported account identity is separate from custom labels. Keep account
names and credentials local. A different default applies to future tasks;
continuations retain their original binding. Retain saved model IDs when
discovery fails and offer recovery without claiming those IDs were verified.

## Tools and review

Keep task project, agent, model, account, workspace, context and tool choices
inspectable. Preserve manual selections when applying inferred defaults.
Scope and permissions belong beside the action they authorize.

Review is one scrolling surface with no tabs inside it, shared by tasks, conversations
and planned tasks through `ResultReview`: a readiness header (files changed, checks,
merge target and the merge or pull request action), checks collapsed unless they fail,
then the patch. It shows the patch, checks, attribution and editable commit message before
integration. Make worktree removal explicit. Cleanup failure must retain its
receipt and recovery path without implying that a successful merge failed.
Never infer success from a fixture or agent-reported status alone.

## Branding and motion

Shared vector geometry in packages/brand/src/character.ts owns the mark and
mascot. Keep the compact mark legible. After geometry changes, regenerate
desktop assets with pnpm --filter @jackalope/desktop brand:generate.

The mascot's five moods reflect actual app activity. Keep pointer reactions,
blinks and acknowledgments subtle. Pause idle motion offscreen, when unfocused
and during activity moods. Reduced motion retains a readable static expression.
Do not introduce fabricated activity or persistent decorative status indicators.

Jackalope speaks only through `MascotSpeech`: a bubble above the mascot with its tail
pointing at it, never covering the status bar. Identify agents and providers with their
product marks (`ProviderMark`) wherever people choose or recognize them; animated
characters belong to bots, live activity and the mascot. Bots keep the character and
colour their owner chose everywhere they appear. Development builds and the beta
channel append " - dev" or " - Beta" to the title bar; stable shows only the name.

Use motion to explain changes, acknowledge input or express the mascot's
personality. Avoid competing animation, ambient pulses and unnecessary delays.
`@jackalope/ui` owns shared motion: dialogs, menus, popovers, selects and tooltips
animate in and out, tab panels and opened pages settle into place, and segmented
controls slide their selection to the chosen item. Menus, popovers and tooltips use
`--motion-fast` (100ms) because they open many times a day; `--motion-base` (150ms) is for a
surface that appears and `--motion-slow` (220ms) for dialogs and panels. Reuse its `--motion-*` durations and `--ease-*` curves
instead of adding feature keyframes, and keep reduced motion static.
Maintain the existing setup acknowledgment and workspace-entry behavior.

`@jackalope/ui` also owns the activity effects, and each one runs only while its state is
real. `BorderBeam` rides the edge of the element doing the work: a travelling beam on a
composer while its agent works, a bottom line on a field while it searches or sends, and a
pulse that follows the voice level while dictating. Keep a handful per screen, never on
list rows, and never two on one element. `ThinkingOrb` replaces spinners where an agent or
other long AI wait is behind them, with the state that names the activity (searching,
solving, composing, planning, connecting, working, breathing) beside a text label; it
unmounts when the work ends. `playDistortionWave` carries a view into its result from the
control that caused it, such as Send opening the new conversation, and never plays for a
failed action or more than once at a time. `Liquid` and `LiquidActions` merge touching
pieces into one surface for small groups such as a creation menu. Effects take their
colours from the theme tokens, pause offscreen and in hidden windows, and fall back to a
static cue under reduced motion.

## Components and verification

Import portable controls from @jackalope/ui. The library includes Button,
IconButton, LinkButton, Input, Textarea, FormField, Select, Checkbox, Choice, Switch, Badge, Tooltip,
DropdownMenu, ContextMenu, Popover, Tabs, SegmentedControl, SegmentedNav, dialogs, CopyButton, InlineNotice,
LoadingState, EmptyState, ErrorState, PageHeader, SectionHeader, Toolbar, Stat,
DefinitionList, Table, SearchField, Disclosure, SettingRow, SettingGroup and Panel.
Reuse desktop compositions such as WorkspaceHeading,
WorkspaceSubnavigation and RunStatus for their app-specific context. Component
ownership and runtime boundaries are documented in the architecture guide.

Standard dialogs compose DialogContent, DialogHeader, DialogCloseButton and
DialogFooter. ConfirmDialog owns pending guards, failure feedback, focus return and stacking above
other dialogs and the command palette (`layer="confirm"` on DialogContent) for a single confirmation; its children can collect feature-specific acknowledgments.
The feature supplies the actual operation and eligibility. Custom dialogs retain
their own dismissal and focus-return policies. Use contained layout for editors with a scrolling body
and fixed actions. Specialized canvases and command palettes may retain their
own layouts.

Use FormField with Input, Textarea or Select for labelled controls and associated
help or validation text. SettingRow and SettingGroup own preference rows, dividers
and responsive control placement. Settings pages are stacks of SettingGroup cards: use its
title, description and action for a card heading, SettingBody for forms, pickers or lists
inside a card, SettingActions for a card's buttons and `tone="danger"` for destructive
settings. Do not place loose headings, rows or buttons between cards. Use InlineNotice for inline feedback, choosing
the tone from the actual outcome; use its action slot for recovery controls.
WorkspaceToolbar owns filter/action wrapping and spacing. SegmentedControl represents
pressed filter choices; WorkspaceSubnavigation represents navigation between views.
Every row of peer choices uses the shared segmented track: SegmentedControl for
filters, SegmentedNav for views (it marks the open view with aria-current) and
`Tabs.List appearance="segmented"` for panels with arrow-key navigation. Put counts in
an item's `count` rather than the label text, and do not hand-roll tab rows.

SearchField uses a controlled string value and onValueChange, forwards its input
ref and native attributes, and returns focus to the input after clearing. Use
FormField or an accessible label; keep filtering, debouncing and form reset state
with the feature. Its containerClassName adjusts placement, while shared styles
reserve space for the search and clear icons.

Disclosure and DisclosureSummary render native details/summary elements, retaining
open, name and onToggle behavior. The shared chevron and focus style
replace local markers. Wrap expanded content in DisclosureBody for consistent spacing
between paragraphs and controls. Table owns cell padding and its
keyboard-scrollable container; avoid recreating table gutters in page styles.
Use workspace-sections for section gaps, workspace-section with workspace-stack for
heading/content spacing, and workspace-card-grid for responsive grids of up to three cards.
Panel, PanelHeader, PanelBody and PanelFooter provide optional
surface and section layouts; use the plain variant for open page sections.

Set Button loading and loadingLabel for asynchronous actions. Idle and pending
labels share space to avoid width changes, and pending buttons are disabled and
expose aria-busy. The feature still owns duplicate-operation guards, cancellation
and error recovery. Reduced motion disables the shared loading animation.

Use Badge for short status labels and metadata, choosing soft or plain appearance
and an optional Lucide icon. Keep state-to-label and tone mappings in the feature.
Badge labels stay on one line; their containing row may wrap. Shared Icon uses
16, 20 and 24 pixel sizes, with semantic RefreshIcon, FeedbackIcon, MailIcon and
ExternalLinkIcon exports for common actions. Decorative icons are hidden from
assistive technology; standalone meaningful icons need an accessible label.
Keep branded artwork and data visualizations in their owning packages.

Checkbox retains native name/value, required and form-reset behavior. Switch is
an immediate controlled preference, not a serialized form field. Wrap a checkbox
in a label with a comfortable hit area or use FormField. Keep specialized file,
color, range and editor controls local when their interaction requires it.
DropdownMenu and Popover keep Portal explicit so nested overlays can choose their
container. Release builds turn off the webview's own right-click menu outside text fields
and selections; right-click actions use ContextMenu and repeat a visible options menu's items. Tabs use arrow-key panel navigation; SegmentedControl uses pressed
buttons for filtering and SegmentedNav uses aria-current for view navigation. CopyButton accepts a custom clipboard function, shows
failure beside the action and clears stale feedback when its text changes.

Add app-level shortcuts as actions in lib/keybindings.ts rather than window key listeners, so
Settings, the ? sheet and command search show the person's keys. Contexts keep a focused
terminal's keys, typing keys in text fields and `data-own-find` views' own find. Composer
forms carry `data-composer` and register their actions with `useComposerKeybindings`.
Pickers opened from the keyboard start on the current choice and move with the arrow keys.

Use the standalone gallery with `pnpm ui:dev` at http://127.0.0.1:5190 to inspect
shared controls without a native bridge or account service. `pnpm ui:build` checks
the package and builds the gallery; `pnpm ui:test` exercises form semantics,
keyboard/focus, async confirmation, copy feedback and responsive appearance.
It uses installed Edge on Windows or Chrome elsewhere; set UI_BROWSER_CHANNEL
to choose another Playwright browser channel. Gallery samples remain local.

The /design-lab.html preview uses fictional fixtures and does not execute tasks.
Verify the actual workspace at 1280 by 840 and 960 by 640, including pointer and
keyboard controls, Escape/focus return, screen-reader labels, both themes,
automatic appearance, preview rollback, persistence and reduced motion.
Follow [CONTRIBUTING.md](../CONTRIBUTING.md) for automated checks and
[SELF-DEVELOPMENT.md](SELF-DEVELOPMENT.md) for isolated native testing.
