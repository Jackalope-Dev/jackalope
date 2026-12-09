import {
  Button,
  ConfirmDialog,
  ContextMenu,
  DialogCloseButton,
  DialogContent,
  DialogHeader,
  InlineNotice,
  LinkButton,
  type LiquidAction,
  LiquidActions,
  DropdownMenu as Menu,
  Popover,
  SearchField,
  SegmentedNav,
  Switch,
  Textarea,
} from '@jackalope/ui';
import * as Dialog from '@radix-ui/react-dialog';
import {
  AlarmClock,
  ArrowLeft,
  ArrowRight,
  ArrowRightLeft,
  Bot as BotIcon,
  Download,
  MessageSquare,
  MoreHorizontal,
  Plus,
  Sparkles,
  UserPlus,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { useShallow } from 'zustand/react/shallow';
import {
  botActivity,
  botConversations,
  continuableConversation,
  isUnread,
  lastReplyAt,
} from '../../lib/bot-conversations';
import {
  type BotNote,
  type BotProposal,
  botRequest,
  describeWake,
  forgetNote,
  type HubEvent,
  needsYou,
  resolveProposal,
  setWakeUpsPaused,
  useBotHubStore,
  type WakeState,
  wakeNow,
} from '../../lib/bot-hub';
import { groupTemplates } from '../../lib/bot-presentation';
import { BOT_TEMPLATES, type BotTemplate } from '../../lib/bot-templates';
import { type LiveSession, type SessionDraft, sessionCommand } from '../../lib/live-session';
import { plainMarkdown } from '../../lib/markdown-normalize';
import { isTauriEnvironment } from '../../lib/native/env';
import { invokeNative } from '../../lib/native/transport';
import type { TaskRun } from '../../lib/run-types';
import { useAgentConfigStore } from '../../stores/agentConfigStore';
import {
  BOT_STYLES,
  type Bot,
  type BotDraft,
  type BotWake,
  botProjectIds,
  rosterOrder,
  useBotStore,
} from '../../stores/botStore';
import { observeLiveSessions, useLiveSessionStore } from '../../stores/liveSessionStore';
import { agentAccountFor, type Project, useProjectStore } from '../../stores/projectStore';
import { LiveSessionView } from '../sessions/LiveSessionView';
import { OptionsMenu } from '../ui/OptionsMenu';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceSectionHeading } from '../ui/WorkspaceSectionHeading';
import { WorkspaceToolbar } from '../ui/WorkspaceToolbar';
import { BotAvatar } from './BotAvatar';
import { BotCardBody, BotCardView } from './BotCardView';
import { BotCastCard, BotHello } from './BotCast';
import { BotEditor } from './BotEditor';
import { BotProjects } from './BotProjects';
import { ImportBotsDialog, ShareBotsDialog } from './BotTeamDialogs';
import './bots.css';
import { describeError } from '@jackalope/contracts/errors';
import { agentAdapter } from '../../lib/agent-catalog';
import { listSchedules, type ScheduleLedger } from '../../lib/schedules';
import { trackAction } from '../../lib/usage-events';
import { ActionError } from '../ui/ActionError';

function randomStyle() {
  return BOT_STYLES[Math.floor(Math.random() * BOT_STYLES.length)].id;
}

function blankDraft(projectId: string, template?: BotTemplate): BotDraft {
  return {
    name: template?.name ?? '',
    role: template?.role ?? '',
    instructions: template?.instructions ?? '',
    agent: 'auto',
    model: null,
    projectId,
    connectionIds: null,
    appearance: template?.appearance ?? { style: randomStyle(), color: 'accent' },
    collaborate: true,
    // A template's suggested schedule starts off: templates never start work by themselves.
    wakes: template?.routine
      ? [
          {
            id: crypto.randomUUID(),
            name: template.routine.name,
            prompt: template.routine.prompt,
            enabled: false,
            trigger: {
              kind: 'schedule',
              expression: template.routine.expression,
              timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
            },
          },
        ]
      : [],
  };
}

function proposalDraft(proposal: BotProposal, projectId: string): BotDraft {
  return {
    ...blankDraft(projectId),
    name: proposal.name,
    role: proposal.role,
    instructions: proposal.instructions,
    wakes: proposal.wake
      ? [
          {
            id: crypto.randomUUID(),
            name: proposal.wake.name,
            prompt: proposal.wake.prompt,
            enabled: true,
            trigger: {
              kind: 'schedule',
              expression: proposal.wake.expression,
              timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
            },
          },
        ]
      : [],
  };
}

function profileFor(bot: Bot, project: Project) {
  return agentAccountFor(
    project,
    agentAdapter(bot.agent, useAgentConfigStore.getState().customAgents),
  );
}

/** How a conversation started when the person did not start it. */
function conversationOrigin(session: LiveSession) {
  const origin = session.messages[0]?.origin;
  if (!origin) return '';
  if (origin.kind === 'wake') return 'Woke up';
  if (origin.kind === 'card') return 'Your answer';
  return origin.label;
}

export function BotsWorkspace() {
  const { bots, selectedId, openId, projectView, seen, seenFloor } = useBotStore(
    useShallow((state) => ({
      bots: state.bots,
      selectedId: state.selectedId,
      openId: state.openSessionId,
      projectView: state.projectView,
      seen: state.seen,
      seenFloor: state.seenFloor,
    })),
  );
  const projects = useProjectStore((state) => state.projects);
  const activeProjectId = useProjectStore((state) => state.activeProjectId);
  const sessions = useLiveSessionStore((state) => state.sessions);
  const sessionRuns = useLiveSessionStore((state) => state.runs);
  const hub = useBotHubStore(
    useShallow((state) => ({
      cards: state.cards,
      proposals: state.proposals,
      events: state.events,
      notes: state.notes,
      wakes: state.wakes,
      paused: state.paused,
      error: state.error,
    })),
  );
  const [pickingTemplate, setPickingTemplate] = useState(false);
  const [team, setTeam] = useState<'share' | 'import' | null>(null);
  const [addingExisting, setAddingExisting] = useState(false);
  const newBot = useRef<HTMLDivElement>(null);
  const open = sessions.find((session) => session.id === openId && session.persona);
  useEffect(observeLiveSessions, []);
  // Reading a conversation, including replies that arrive while it is open, marks it read.
  const openSessionId = open?.id;
  const openReply = open ? lastReplyAt(open, sessionRuns) : null;
  useEffect(() => {
    if (openSessionId && openReply !== undefined) useBotStore.getState().markSeen(openSessionId);
  }, [openSessionId, openReply]);
  const [editing, setEditing] = useState<{
    bot?: Bot;
    draft: BotDraft;
    proposalId?: string;
  } | null>(null);
  const [deleting, setDeleting] = useState<Bot | null>(null);
  // An open conversation shows the project it runs in; otherwise the chosen project or every project.
  const scopeId = open?.request.projectId ?? projectView;
  const scope = projects.find((project) => project.id === scopeId);
  const roster = useMemo(
    () => rosterOrder(bots).filter((bot) => !scope || botProjectIds(bot).includes(scope.id)),
    [bots, scope],
  );
  const elsewhere = scope ? bots.filter((bot) => !botProjectIds(bot).includes(scope.id)) : [];
  const selected = roster.find((bot) => bot.id === selectedId) ?? roster[0];
  const defaultProject = scope?.id ?? activeProjectId ?? projects[0]?.id ?? '';
  useEffect(() => {
    if (isTauriEnvironment()) void useLiveSessionStore.getState().refresh(null);
  }, []);
  const conversationsFor = useCallback(
    (bot: Bot) =>
      botConversations(sessions, bot.id).filter(
        (session) => !scope || session.request.projectId === scope.id,
      ),
    [sessions, scope],
  );
  // Opening another bot's conversation, such as one a message came from, selects that bot too.
  const openSession = useCallback(
    (id: string) => {
      const botId = sessions.find((session) => session.id === id)?.persona?.botId;
      useBotStore.getState().openConversation(id, botId);
    },
    [sessions],
  );
  const [hello, setHello] = useState<Bot | null>(null);
  const dismissHello = useCallback(() => setHello(null), []);
  const startNew = (template?: BotTemplate, from?: HTMLElement) => {
    carryInto(from, () => setEditing({ draft: blankDraft(defaultProject, template) }));
  };
  // The tab above already says Bots, so the overview's heading names what is on the page.
  const overviewTitle = bots.length === 0 ? 'Start from a template' : 'Your bots';
  // Every way to bring a bot onto the page lives on the one New bot control.
  const creation: LiquidAction[] = [
    {
      id: 'blank',
      label: 'Blank bot',
      icon: <BotIcon size={16} aria-hidden="true" />,
      onSelect: () => startNew(),
    },
    {
      id: 'template',
      label: 'From a template…',
      icon: <Sparkles size={16} aria-hidden="true" />,
      onSelect: () => setPickingTemplate(true),
    },
    ...(scope
      ? [
          {
            id: 'import',
            label: 'Import bots…',
            icon: <Download size={16} aria-hidden="true" />,
            onSelect: () => setTeam('import'),
          },
        ]
      : []),
    ...(scope && elsewhere.length > 0
      ? [
          {
            id: 'existing',
            label: 'Add an existing bot…',
            icon: <UserPlus size={16} aria-hidden="true" />,
            onSelect: () => setAddingExisting(true),
          },
        ]
      : []),
  ];
  const sharing = scope && roster.length ? () => setTeam('share') : undefined;
  return (
    <WorkspacePage className="bots-page">
      <WorkspaceHeading
        title={
          scope ? (
            scope.name
          ) : (
            <>
              <span className="ui-sr-only">Bots: </span>
              {overviewTitle}
            </>
          )
        }
        eyebrow={
          scope ? (
            <LinkButton
              className="bots-back"
              onClick={() => useBotStore.getState().viewProject(null)}
            >
              <ArrowLeft size={14} aria-hidden="true" />
              All projects
            </LinkButton>
          ) : undefined
        }
        action={
          <div className="bots-heading-actions">
            {(sharing || (!hub.paused && bots.length > 0)) && (
              <HubMenu paused={hub.paused || bots.length === 0} onShare={sharing} />
            )}
            <Popover.Root open={addingExisting} onOpenChange={setAddingExisting}>
              <Popover.Anchor asChild>
                <LiquidActions
                  ref={newBot}
                  label="New bot"
                  icon={<Plus size={16} aria-hidden="true" />}
                  actions={creation}
                  disabled={!projects.length}
                />
              </Popover.Anchor>
              {scope && (
                <Popover.Portal>
                  <Popover.Content
                    className="bots-existing"
                    align="end"
                    aria-label="Add an existing bot"
                    onCloseAutoFocus={(event) => {
                      event.preventDefault();
                      newBot.current
                        ?.querySelector<HTMLButtonElement>('.ui-liquid-actions-trigger')
                        ?.focus();
                    }}
                  >
                    {elsewhere.map((bot) => (
                      <button
                        key={bot.id}
                        type="button"
                        className="workspace-menu-item"
                        onClick={() => {
                          setAddingExisting(false);
                          useBotStore.getState().update(bot.id, {
                            projectIds: [...(bot.projectIds ?? []), scope.id],
                          });
                          useBotStore.getState().openConversation(null, bot.id);
                        }}
                      >
                        <BotAvatar appearance={bot.appearance} agent={bot.agent} />
                        {bot.name}
                      </button>
                    ))}
                  </Popover.Content>
                </Popover.Portal>
              )}
            </Popover.Root>
          </div>
        }
      />
      {hub.paused && bots.length > 0 && (
        <InlineNotice
          tone="warning"
          action={
            <Button variant="outline" onClick={() => void setWakeUpsPaused(false)}>
              Resume wake-ups
            </Button>
          }
        >
          Wake-ups are paused. Bots only work when you message them or use Run now.
        </InlineNotice>
      )}
      {!projects.length && (
        <InlineNotice>Add a project first. Each bot works inside one project.</InlineNotice>
      )}
      <ActionError error={hub.error} />
      {hello && (
        <BotHello
          appearance={hello.appearance}
          agent={hello.agent}
          name={hello.name}
          role={hello.role}
          onDismiss={dismissHello}
        />
      )}
      {bots.length === 0 ? (
        <BotTemplates
          disabled={!projects.length}
          heading={false}
          onUse={(template, from) => startNew(template, from)}
        />
      ) : !scope ? (
        <BotProjects
          projects={projects}
          bots={bots}
          sessions={sessions}
          runs={sessionRuns}
          hub={hub}
          onOpen={(id) => useBotStore.getState().viewProject(id)}
        />
      ) : roster.length === 0 ? (
        <BotTemplates
          disabled={!projects.length}
          title={`No bots in ${scope.name} yet. Start from a template`}
          onUse={(template, from) => startNew(template, from)}
        />
      ) : (
        <div className="bots-layout">
          <nav className="bots-roster" aria-label="Bots">
            {roster.map((bot) => {
              const conversations = conversationsFor(bot);
              const latest = conversations[0];
              const waiting = needsYou(hub, bot.id).count;
              const unread = conversations.filter((session) =>
                isUnread(session, sessionRuns, seen, seenFloor),
              ).length;
              const activity = botActivity(conversations, sessionRuns);
              const label = [
                bot.name,
                activity === 'working'
                  ? 'working'
                  : activity === 'waiting'
                    ? 'needs an answer'
                    : '',
                unread ? `${unread} new ${unread === 1 ? 'reply' : 'replies'}` : '',
                waiting ? `${waiting} waiting on you` : '',
              ]
                .filter(Boolean)
                .join(', ');
              const latestReply = latest ? lastReplyAt(latest, sessionRuns) : null;
              const actions: BotActions = {
                bot,
                onEdit: () => setEditing({ bot, draft: bot }),
                onDelete: () => setDeleting(bot),
                onRead: unread
                  ? () => {
                      for (const session of conversations)
                        if (isUnread(session, sessionRuns, seen, seenFloor))
                          useBotStore.getState().markSeen(session.id);
                    }
                  : undefined,
                // Only a reply read tracking has seen arrive can become new again.
                onUnread:
                  latest && !unread && latestReply && latestReply > seenFloor
                    ? () => useBotStore.getState().markUnread(latest.id)
                    : undefined,
              };
              return (
                <ContextMenu.Root key={bot.id}>
                  <ContextMenu.Trigger asChild>
                    <div
                      className="bots-roster-item"
                      data-selected={bot.id === selected?.id || undefined}
                      data-unread={unread > 0 || undefined}
                    >
                      <button
                        type="button"
                        className="bots-roster-open"
                        aria-current={bot.id === selected?.id ? 'true' : undefined}
                        aria-label={label === bot.name ? undefined : label}
                        onClick={() => useBotStore.getState().openConversation(null, bot.id)}
                      >
                        <BotAvatar
                          appearance={bot.appearance}
                          agent={bot.agent}
                          state={activity}
                          unread={unread > 0}
                        />
                        <span className="bots-roster-copy">
                          <strong>{bot.name}</strong>
                          <small title={latest?.title ?? bot.role}>
                            {latest?.title ?? (bot.role || 'No conversations yet')}
                          </small>
                        </span>
                        {waiting > 0 && (
                          <small className="bots-roster-count" aria-hidden="true">
                            {waiting}
                          </small>
                        )}
                      </button>
                      <BotMenu {...actions} />
                    </div>
                  </ContextMenu.Trigger>
                  <ContextMenu.Portal>
                    <ContextMenu.Content className="workspace-menu min-w-52">
                      <BotMenuItems menu={ContextMenu} {...actions} />
                    </ContextMenu.Content>
                  </ContextMenu.Portal>
                </ContextMenu.Root>
              );
            })}
          </nav>
          {open ? (
            <div className="bots-conversation">
              <LiveSessionView
                key={open.id}
                session={open}
                runs={sessionRuns}
                onBack={() => useBotStore.getState().openConversation(null)}
                onOpenSession={openSession}
                simple
              />
            </div>
          ) : (
            selected && (
              <BotProfile
                key={selected.id}
                bot={selected}
                bots={bots}
                project={scope}
                conversations={conversationsFor(selected)}
                runs={sessionRuns}
                isUnread={(session) => isUnread(session, sessionRuns, seen, seenFloor)}
                notes={hub.notes.filter((note) => note.botId === selected.id)}
                proposals={hub.proposals.filter(
                  (item) => item.status === 'open' && item.fromBotId === selected.id,
                )}
                events={hub.events.filter(
                  (event) => event.botId === selected.id || event.otherBotId === selected.id,
                )}
                wakeStates={hub.wakes}
                onEdit={() => setEditing({ bot: selected, draft: selected })}
                onOpen={openSession}
                onReviewProposal={(proposal) =>
                  setEditing({
                    draft: proposalDraft(proposal, scope.id),
                    proposalId: proposal.id,
                  })
                }
              />
            )
          )}
        </div>
      )}
      {pickingTemplate && (
        <Dialog.Root open onOpenChange={(value) => !value && setPickingTemplate(false)}>
          <DialogContent className="bots-template-dialog">
            <DialogHeader title="New bot from template" />
            <DialogCloseButton />
            <BotTemplates
              disabled={!projects.length}
              heading={false}
              onUse={(template) => {
                setPickingTemplate(false);
                startNew(template);
              }}
            />
          </DialogContent>
        </Dialog.Root>
      )}
      {editing && (
        <BotEditor
          bot={editing.bot}
          initial={editing.draft}
          onClose={() => setEditing(null)}
          onSave={(draft) => {
            const store = useBotStore.getState();
            if (editing.bot) store.update(editing.bot.id, draft);
            else {
              const id = store.create(draft);
              trackAction('bot_created');
              if (editing.proposalId) void resolveProposal(editing.proposalId, 'accept', id);
              setHello(useBotStore.getState().bots.find((bot) => bot.id === id) ?? null);
            }
            setEditing(null);
          }}
        />
      )}
      {team === 'share' && scope && (
        <ShareBotsDialog project={scope} bots={roster} onClose={() => setTeam(null)} />
      )}
      {team === 'import' && scope && (
        <ImportBotsDialog project={scope} onClose={() => setTeam(null)} />
      )}
      {deleting && (
        <ConfirmDialog
          open
          onOpenChange={(open) => !open && setDeleting(null)}
          title={`Delete ${deleting.name}?`}
          description="Its conversations and routines stay. Its wake-ups stop, and other bots can no longer message it."
          label="Delete bot"
          onConfirm={() => {
            useBotStore.getState().remove(deleting.id);
            setDeleting(null);
          }}
        />
      )}
    </WorkspacePage>
  );
}

/**
 * Opens the editor, carrying the chosen template's character into the editor's preview
 * with a view transition where the WebView supports one and motion is welcome.
 */
function carryInto(from: HTMLElement | undefined, open: () => void) {
  const stage = from?.querySelector<HTMLElement>('.bots-cast-stage');
  if (
    !stage ||
    !document.startViewTransition ||
    matchMedia('(prefers-reduced-motion: reduce)').matches
  ) {
    open();
    return;
  }
  stage.dataset.hero = '';
  document.startViewTransition(() => {
    // One element holds the name at a time: the card before, the editor's preview after.
    delete stage.dataset.hero;
    flushSync(open);
  });
}

function BotTemplates({
  disabled,
  onUse,
  heading = true,
  title = 'Start from a template',
}: {
  disabled: boolean;
  onUse: (template: BotTemplate, from?: HTMLElement) => void;
  heading?: boolean;
  title?: string;
}) {
  return (
    <section className="workspace-section workspace-stack bots-templates-section">
      {heading && <WorkspaceSectionHeading title={title} />}
      {groupTemplates(BOT_TEMPLATES).map((group) => (
        <section
          key={group.id}
          className="bots-template-group"
          aria-labelledby={`bots-group-${group.id}`}
        >
          <h3 id={`bots-group-${group.id}`} className="bots-template-group-title">
            {group.title}
          </h3>
          <ul className="bots-templates">
            {group.templates.map((template) => (
              <li key={template.id}>
                <button
                  type="button"
                  className="bots-template"
                  disabled={disabled}
                  aria-label={`Use ${template.name} template`}
                  aria-describedby={`bots-template-${template.id}`}
                  onClick={(event) => onUse(template, event.currentTarget)}
                >
                  <BotCastCard
                    appearance={template.appearance}
                    name={template.name}
                    line={template.role}
                    lineId={`bots-template-${template.id}`}
                  >
                    <span className="bots-template-use" aria-hidden="true">
                      Use template
                      <ArrowRight size={14} />
                    </span>
                  </BotCastCard>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </section>
  );
}

/**
 * Page options. Creating and importing live on New bot, and resuming lives on the paused
 * notice, so the menu only offers sharing and pausing.
 */
function HubMenu({
  paused,
  onShare,
}: {
  paused: boolean;
  /** Sharing works on one project's bots, so it appears inside a project. */
  onShare?: () => void;
}) {
  return (
    <Menu.Root>
      <Menu.Trigger asChild>
        <Button variant="outline" aria-label="Bot options">
          <MoreHorizontal size={16} aria-hidden="true" />
        </Button>
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Content className="workspace-menu" align="end" sideOffset={6}>
          {onShare && (
            <Menu.Item className="workspace-menu-item" onSelect={onShare}>
              Share these bots…
            </Menu.Item>
          )}
          {!paused && (
            <>
              {onShare && <Menu.Separator className="menu-separator" />}
              <Menu.Item
                className="workspace-menu-item"
                onSelect={() => void setWakeUpsPaused(true)}
              >
                Pause all wake-ups
              </Menu.Item>
            </>
          )}
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}

interface BotActions {
  bot: Bot;
  onEdit: () => void;
  onDelete: () => void;
  /** Marks the bot's new replies read; absent when there are none. */
  onRead?: () => void;
  /** Shows the latest reply as new again; absent when it already is or there is none. */
  onUnread?: () => void;
}

/**
 * A bot's actions, shared by its options button and its right-click menu so both offer
 * the same list. `menu` is the DropdownMenu or ContextMenu namespace.
 */
function BotMenuItems({
  menu: M,
  bot,
  onEdit,
  onDelete,
  onRead,
  onUnread,
}: BotActions & { menu: typeof Menu | typeof ContextMenu }) {
  return (
    <>
      <M.Item
        className="workspace-menu-item"
        onSelect={() => useBotStore.getState().togglePin(bot.id)}
      >
        {bot.pinned ? 'Unpin' : 'Pin to top'}
      </M.Item>
      {onRead && (
        <M.Item className="workspace-menu-item" onSelect={onRead}>
          Mark as read
        </M.Item>
      )}
      {onUnread && (
        <M.Item className="workspace-menu-item" onSelect={onUnread}>
          Mark as unread
        </M.Item>
      )}
      <M.Item className="workspace-menu-item" onSelect={onEdit}>
        Edit bot
      </M.Item>
      <M.Item
        className="workspace-menu-item"
        onSelect={() => useBotStore.getState().duplicate(bot.id)}
      >
        Duplicate
      </M.Item>
      <M.Separator className="menu-separator" />
      <M.Item className="workspace-menu-item" onSelect={onDelete}>
        Delete bot…
      </M.Item>
    </>
  );
}

function BotMenu(actions: BotActions) {
  return (
    <Menu.Root>
      <Menu.Trigger asChild>
        <button
          type="button"
          className="bots-roster-more"
          aria-label={`${actions.bot.name} options`}
        >
          <MoreHorizontal size={16} aria-hidden="true" />
        </button>
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Content className="workspace-menu" align="end" sideOffset={6}>
          <BotMenuItems menu={Menu} {...actions} />
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}

type ProfileView = 'conversations' | 'wakes' | 'memory' | 'activity';

/** Rows listed before Show all; longer conversation lists also get search. */
const LIST_LIMIT = 12;

/** The first readable line of the latest reply, for list previews. */
function replyPreview(session: LiveSession, runs: TaskRun[]) {
  const id = session.batches.at(-1)?.runId;
  const result = runs.find((run) => run.id === id)?.result ?? '';
  let fenced = false;
  let line = '';
  for (const raw of result.split('\n')) {
    if (/^\s{0,3}(?:```|~~~)/.test(raw)) fenced = !fenced;
    else if (!fenced) line = plainMarkdown(raw).replace(/^[|\s]+/, '');
    if (line) break;
  }
  return [...line].length > 140 ? `${[...line].slice(0, 139).join('')}…` : line;
}

function BotProfile({
  bot,
  bots,
  project,
  conversations,
  runs,
  isUnread,
  notes,
  proposals,
  events,
  wakeStates,
  onEdit,
  onOpen,
  onReviewProposal,
}: {
  bot: Bot;
  bots: Bot[];
  project?: Project;
  conversations: LiveSession[];
  runs: TaskRun[];
  isUnread: (session: LiveSession) => boolean;
  notes: BotNote[];
  proposals: BotProposal[];
  events: HubEvent[];
  wakeStates: WakeState[];
  onEdit: () => void;
  onOpen: (id: string) => void;
  onReviewProposal: (proposal: BotProposal) => void;
}) {
  const cards = useBotHubStore(useShallow((state) => needsYou(state, bot.id).cards));
  const draftKey = `jackalope-bot-draft:${bot.id}`;
  const [text, setText] = useState(() => {
    try {
      return localStorage.getItem(draftKey) ?? '';
    } catch {
      return '';
    }
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [fresh, setFresh] = useState(false);
  const [allEvents, setAllEvents] = useState(false);
  const [chosenView, setView] = useState<ProfileView>('conversations');
  const view = chosenView === 'activity' && !events.length ? 'conversations' : chosenView;
  const routines = project && bot.routineIds.length > 0;
  const latestOpen = continuableConversation(conversations);
  const continuing = fresh ? undefined : latestOpen;
  const pending = useRef<{
    id: string;
    messageId: string;
    text: string;
    continues: boolean;
  } | null>(null);
  useEffect(() => {
    try {
      if (text) localStorage.setItem(draftKey, text);
      else localStorage.removeItem(draftKey);
    } catch {}
  }, [draftKey, text]);
  const send = async () => {
    const value = text.trim();
    if (!value || !project || busy) return;
    if ([...value].length > 12000) {
      setError('Shorten this message to 12,000 characters. Your draft is preserved.');
      return;
    }
    // Retrying the same text to the same place reuses identifiers so a slow first attempt
    // cannot duplicate it.
    const target = continuing?.id;
    const previous = pending.current;
    if (
      !previous ||
      previous.text !== value ||
      previous.continues !== !!target ||
      (target && previous.id !== target)
    )
      pending.current = {
        id: target ?? crypto.randomUUID(),
        messageId: crypto.randomUUID(),
        text: value,
        continues: !!target,
      };
    const attempt = pending.current;
    if (!attempt) return;
    setBusy(true);
    setError('');
    try {
      if (attempt.continues)
        await sessionCommand<SessionDraft>('send', {
          id: attempt.id,
          messageId: attempt.messageId,
          text: value,
        });
      else {
        await sessionCommand('create', {
          id: attempt.id,
          request: botRequest(bot, project, attempt.id, value, true, profileFor(bot, project)),
          firstMessage: { id: attempt.messageId, text: value },
          limits: { maxBatches: null, pauseAtEstimatedUsd: null },
          persona: { botId: bot.id, name: bot.name, instructions: bot.instructions },
        });
      }
      setText('');
      setFresh(false);
      pending.current = null;
      await useLiveSessionStore.getState().refresh(attempt.id);
      onOpen(attempt.id);
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  };
  const nameOf = (id: string | null) => bots.find((item) => item.id === id)?.name;
  return (
    <section className="bots-profile" aria-label={bot.name}>
      <header className="bots-profile-header">
        <BotAvatar
          appearance={bot.appearance}
          agent={bot.agent}
          size="lg"
          state={botActivity(conversations, runs)}
          interactive
        />
        <div className="bots-profile-identity">
          <h2>{bot.name}</h2>
          {bot.role && <p>{bot.role}</p>}
        </div>
      </header>
      {!project && (
        <InlineNotice
          tone="warning"
          action={
            <Button variant="outline" onClick={onEdit}>
              Edit bot
            </Button>
          }
        >
          This bot’s project is no longer in Jackalope. Edit the bot to choose another project. Its
          wake-ups are paused until then.
        </InlineNotice>
      )}
      <form
        className="bots-composer"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <Textarea
          aria-label={`Message ${bot.name}`}
          aria-describedby={`bot-thread-${bot.id}`}
          placeholder={`Message ${bot.name}…`}
          rows={3}
          maxLength={12000}
          value={text}
          disabled={!project}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
              event.preventDefault();
              void send();
            }
          }}
        />
        <ActionError error={error} />
        <div className="bots-composer-actions">
          <span className="bots-composer-thread" id={`bot-thread-${bot.id}`}>
            {continuing ? (
              <>
                Continues <strong>{continuing.title}</strong>
              </>
            ) : (
              'Starts a new conversation'
            )}
          </span>
          {continuing ? (
            <Button type="button" variant="ghost" onClick={() => setFresh(true)}>
              New conversation
            </Button>
          ) : (
            latestOpen && (
              <Button type="button" variant="ghost" onClick={() => setFresh(false)}>
                Continue latest
              </Button>
            )
          )}
          <Button
            type="submit"
            disabled={!text.trim() || !project || !isTauriEnvironment()}
            loading={busy}
            loadingLabel="Sending…"
          >
            Send
          </Button>
        </div>
      </form>
      {(cards.length > 0 || proposals.length > 0) && (
        <section className="workspace-section workspace-stack">
          <WorkspaceSectionHeading title="Needs you" />
          <div className="bots-cards">
            {cards.map((card) => (
              <BotCardView key={card.id} card={card} onOpenConversation={onOpen} />
            ))}
            {proposals.map((proposal) => (
              <ProposalCard
                key={proposal.id}
                proposal={proposal}
                onReview={() => onReviewProposal(proposal)}
                onOpen={() => onOpen(proposal.sessionId)}
              />
            ))}
          </div>
        </section>
      )}
      <WorkspaceToolbar>
        <SegmentedNav
          label={`${bot.name} views`}
          value={view}
          onChange={setView}
          items={[
            { id: 'conversations', label: 'Conversations', count: conversations.length },
            { id: 'wakes', label: 'Wake-ups', count: bot.wakes.length },
            { id: 'memory', label: 'Memory', count: notes.length },
            ...(events.length ? [{ id: 'activity' as const, label: 'Activity' }] : []),
          ]}
        />
        {view === 'wakes' && (
          <Button variant="outline" onClick={onEdit}>
            <AlarmClock size={16} aria-hidden="true" />
            {bot.wakes.length ? 'Edit wake-ups' : 'Add wake-up'}
          </Button>
        )}
      </WorkspaceToolbar>
      {view === 'conversations' && (
        <ConversationList
          conversations={conversations}
          runs={runs}
          isUnread={isUnread}
          onOpen={onOpen}
        />
      )}
      {view === 'memory' && <BotMemory bot={bot} notes={notes} onOpen={onOpen} />}
      {view === 'wakes' && (
        <div className="workspace-sections">
          <BotWakeList bot={bot} project={project} states={wakeStates} onOpen={onOpen} />
          {routines && <BotRoutines bot={bot} />}
        </div>
      )}
      {view === 'activity' && (
        <section className="workspace-stack" aria-label="Activity">
          <ul className="bots-list bots-activity">
            {events
              .slice(allEvents ? 0 : -LIST_LIMIT)
              .reverse()
              .map((event) => (
                <li key={event.id}>
                  <ActivityRow
                    event={event}
                    other={nameOf(event.botId === bot.id ? event.otherBotId : event.botId)}
                    onOpen={onOpen}
                  />
                </li>
              ))}
          </ul>
          {events.length > LIST_LIMIT && (
            <Button variant="ghost" onClick={() => setAllEvents(!allEvents)}>
              {allEvents ? 'Show recent' : `Show all ${events.length}`}
            </Button>
          )}
        </section>
      )}
    </section>
  );
}

function ConversationList({
  conversations,
  runs,
  isUnread,
  onOpen,
}: {
  conversations: LiveSession[];
  runs: TaskRun[];
  isUnread: (session: LiveSession) => boolean;
  onOpen: (id: string) => void;
}) {
  const [all, setAll] = useState(false);
  const [query, setQuery] = useState('');
  const search = query.trim().toLowerCase();
  const matching = search
    ? conversations.filter((session) =>
        [session.title, ...session.messages.map((message) => message.text)].some((text) =>
          text.toLowerCase().includes(search),
        ),
      )
    : conversations;
  const shown = all || search ? matching : matching.slice(0, LIST_LIMIT);
  return (
    <section className="workspace-stack" aria-label="Conversations">
      {conversations.length > LIST_LIMIT && (
        <SearchField
          aria-label="Search conversations"
          placeholder="Search conversations…"
          maxLength={200}
          value={query}
          onValueChange={setQuery}
        />
      )}
      {shown.length ? (
        <ul className="bots-list">
          {shown.map((session) => {
            const origin = conversationOrigin(session);
            const unread = isUnread(session);
            const preview = replyPreview(session, runs);
            return (
              <li key={session.id}>
                <button
                  type="button"
                  className="bots-list-row bots-conversation-row"
                  data-unread={unread || undefined}
                  onClick={() => onOpen(session.id)}
                >
                  {origin === 'Woke up' ? (
                    <AlarmClock size={16} aria-hidden="true" />
                  ) : origin ? (
                    <ArrowRightLeft size={16} aria-hidden="true" />
                  ) : (
                    <MessageSquare size={16} aria-hidden="true" />
                  )}
                  <span className="bots-conversation-copy">
                    <span className="bots-conversation-title">
                      {session.title}
                      {unread && <span className="sr-only">, new reply</span>}
                    </span>
                    {preview && <small className="bots-conversation-preview">{preview}</small>}
                  </span>
                  <small>
                    {origin ? `${origin} · ` : ''}
                    {session.closed ? 'Finished · ' : session.paused ? 'Paused · ' : ''}
                    {new Date(session.updatedAt).toLocaleString()}
                  </small>
                </button>
              </li>
            );
          })}
        </ul>
      ) : (
        <p className="task-muted">
          {search ? 'No conversations match.' : 'Send a message to start the first conversation.'}
        </p>
      )}
      {!search && conversations.length > LIST_LIMIT && (
        <Button variant="ghost" onClick={() => setAll(!all)}>
          {all ? 'Show recent' : `Show all ${conversations.length}`}
        </Button>
      )}
    </section>
  );
}

/** Notes the bot saved for its future conversations; the person can remove any of them. */
function BotMemory({
  bot,
  notes,
  onOpen,
}: {
  bot: Bot;
  notes: BotNote[];
  onOpen: (id: string) => void;
}) {
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState('');
  return (
    <section className="workspace-stack" aria-label="Memory">
      <ActionError error={error} />
      {notes.length ? (
        <ul className="bots-list">
          {notes.map((note) => (
            <li key={note.id} className="bots-routine">
              <span>
                <span className="bots-note">{note.text}</span>
                <small>
                  {busy === note.id ? 'Removing…' : new Date(note.updatedAt).toLocaleString()}
                </small>
              </span>
              <OptionsMenu
                label={`Note options: ${note.text.slice(0, 60)}`}
                disabled={busy !== null}
              >
                {note.sessionId && (
                  <Menu.Item
                    className="workspace-menu-item"
                    onSelect={() => onOpen(note.sessionId ?? '')}
                  >
                    Open source conversation
                  </Menu.Item>
                )}
                <Menu.Item
                  className="workspace-menu-item"
                  onSelect={async () => {
                    setBusy(note.id);
                    setError('');
                    try {
                      await forgetNote(note.id);
                    } catch (cause) {
                      setError(describeError(cause));
                    } finally {
                      setBusy(null);
                    }
                  }}
                >
                  Remove note
                </Menu.Item>
              </OptionsMenu>
            </li>
          ))}
        </ul>
      ) : (
        <p className="task-muted">
          Nothing saved yet. {bot.name} saves preferences, decisions and progress here as it works.
        </p>
      )}
    </section>
  );
}

function ProposalCard({
  proposal,
  onReview,
  onOpen,
}: {
  proposal: BotProposal;
  onReview: () => void;
  onOpen: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  return (
    <article className="bot-card" data-kind="proposal">
      <header className="bot-card-header">
        <Sparkles size={16} aria-hidden="true" />
        <strong>Suggested bot: {proposal.name}</strong>
      </header>
      <BotCardBody text={proposal.reason} />
      {proposal.wake && (
        <p className="bot-card-body task-muted">
          Wakes up:{' '}
          {describeWake({
            id: '',
            name: proposal.wake.name,
            prompt: proposal.wake.prompt,
            enabled: true,
            trigger: { kind: 'schedule', expression: proposal.wake.expression, timezone: '' },
          })}{' '}
          · {proposal.wake.name}
        </p>
      )}
      <ActionError error={error} />
      <footer className="bot-card-footer">
        <OptionsMenu label={`${proposal.name} suggestion options`} disabled={busy}>
          <Menu.Item className="workspace-menu-item" onSelect={onOpen}>
            Open conversation
          </Menu.Item>
          <Menu.Item
            className="workspace-menu-item"
            onSelect={async () => {
              setBusy(true);
              setError('');
              try {
                await resolveProposal(proposal.id, 'dismiss');
              } catch (cause) {
                setError(describeError(cause));
              } finally {
                setBusy(false);
              }
            }}
          >
            Dismiss
          </Menu.Item>
        </OptionsMenu>
        <Button onClick={onReview} disabled={busy}>
          <BotIcon size={16} aria-hidden="true" />
          Review and create
        </Button>
      </footer>
    </article>
  );
}

function ActivityRow({
  event,
  other,
  onOpen,
}: {
  event: HubEvent;
  other?: string;
  onOpen: (id: string) => void;
}) {
  const content = (
    <>
      {event.kind === 'wake' || event.kind === 'skipped' ? (
        <AlarmClock size={16} aria-hidden="true" />
      ) : event.kind === 'message' || event.kind === 'reply' ? (
        <ArrowRightLeft size={16} aria-hidden="true" />
      ) : (
        <Sparkles size={16} aria-hidden="true" />
      )}
      <span>
        {plainMarkdown(event.text)}
        {other && event.kind === 'reply' ? ` to ${other}` : ''}
      </span>
      <small>{new Date(event.at).toLocaleString()}</small>
    </>
  );
  return event.sessionId ? (
    <button type="button" className="bots-list-row" onClick={() => onOpen(event.sessionId ?? '')}>
      {content}
    </button>
  ) : (
    <div className="bots-list-row" data-static>
      {content}
    </div>
  );
}

function BotWakeList({
  bot,
  project,
  states,
  onOpen,
}: {
  bot: Bot;
  project?: Project;
  states: WakeState[];
  onOpen: (id: string) => void;
}) {
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState('');
  const setWake = (id: string, patch: Partial<BotWake>) => {
    try {
      useBotStore.getState().update(bot.id, {
        wakes: bot.wakes.map((wake) => (wake.id === id ? { ...wake, ...patch } : wake)),
      });
    } catch (cause) {
      setError(describeError(cause));
    }
  };
  return (
    <section className="workspace-stack" aria-label="Wake-ups">
      <ActionError error={error} />
      {bot.wakes.length ? (
        <ul className="bots-list">
          {bot.wakes.map((wake) => {
            const state = states.find((item) => item.wakeId === wake.id);
            const status =
              busy === wake.id
                ? 'Waking…'
                : !wake.enabled
                  ? 'Off'
                  : [
                      state?.lastOutcome,
                      wake.trigger.kind === 'schedule' && state?.nextCheckAt
                        ? `Next ${new Date(state.nextCheckAt).toLocaleString()}`
                        : state?.lastCheckedAt
                          ? `Checked ${new Date(state.lastCheckedAt).toLocaleTimeString()}`
                          : 'Starting',
                    ]
                      .filter(Boolean)
                      .join(' · ');
            return (
              <li key={wake.id} className="bots-routine">
                <span>
                  <strong>{wake.name}</strong>
                  <small>{describeWake(wake)}</small>
                  <small>{status}</small>
                </span>
                <span className="bot-wake-actions">
                  <OptionsMenu label={`${wake.name} options`} disabled={busy !== null}>
                    <Menu.Item
                      className="workspace-menu-item"
                      disabled={!project || !isTauriEnvironment()}
                      onSelect={async () => {
                        setBusy(wake.id);
                        setError('');
                        try {
                          onOpen(await wakeNow(bot.id, wake.id));
                          await useLiveSessionStore.getState().refresh(null);
                        } catch (cause) {
                          setError(describeError(cause));
                        } finally {
                          setBusy(null);
                        }
                      }}
                    >
                      Run now
                    </Menu.Item>
                    {state?.lastSessionId && (
                      <Menu.Item
                        className="workspace-menu-item"
                        onSelect={() => onOpen(state.lastSessionId ?? '')}
                      >
                        Open latest conversation
                      </Menu.Item>
                    )}
                  </OptionsMenu>
                  <Switch
                    aria-label={`Turn on ${wake.name}`}
                    checked={wake.enabled}
                    onCheckedChange={(enabled) => setWake(wake.id, { enabled })}
                  />
                </span>
              </li>
            );
          })}
        </ul>
      ) : (
        <p className="task-muted">
          Wake {bot.name} on a schedule, when the project changes or when a connection has new data.
        </p>
      )}
    </section>
  );
}

/** Schedules created as routines before wake-ups existed. Timing and history stay in Schedules. */
function BotRoutines({ bot }: { bot: Bot }) {
  const [ledger, setLedger] = useState<ScheduleLedger | null>(null);
  const [error, setError] = useState('');
  const read = useCallback(async () => {
    if (!isTauriEnvironment()) return;
    try {
      setLedger(await listSchedules());
    } catch (cause) {
      setError(describeError(cause));
    }
  }, []);
  useEffect(() => {
    void read();
  }, [read]);
  const routines =
    ledger?.schedules.filter((schedule) => bot.routineIds.includes(schedule.definition.id)) ?? [];
  // Routines removed in Schedules are dropped from the bot once the ledger confirms it.
  useEffect(() => {
    if (!ledger) return;
    for (const id of bot.routineIds)
      if (!ledger.schedules.some((schedule) => schedule.definition.id === id))
        useBotStore.getState().forgetRoutine(id);
  }, [ledger, bot.routineIds]);
  if (!routines.length && !error) return null;
  return (
    <section className="workspace-section workspace-stack">
      <WorkspaceSectionHeading
        title="Routines"
        description="Manage timing and history in Schedules."
      />
      <ActionError error={error} />
      <ul className="bots-list">
        {routines.map((routine) => (
          <li key={routine.definition.id} className="bots-routine">
            <span>
              <strong>{routine.definition.name.replace(`${bot.name}: `, '')}</strong>
              <small>
                {routine.definition.enabled
                  ? `Next run ${new Date(routine.nextAt).toLocaleString()}`
                  : 'Paused'}
              </small>
            </span>
            <Switch
              aria-label={`Run ${routine.definition.name}`}
              checked={routine.definition.enabled}
              onCheckedChange={async (next) => {
                try {
                  await invokeNative('schedule_set_enabled', {
                    id: routine.definition.id,
                    enabled: next,
                  });
                  await read();
                } catch (cause) {
                  setError(describeError(cause));
                }
              }}
            />
          </li>
        ))}
      </ul>
    </section>
  );
}
