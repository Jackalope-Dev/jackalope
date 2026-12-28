import { describeError } from '@jackalope/contracts/errors';
import {
  type RemoteAction,
  requestText,
  type Snapshot,
  sessionStatus,
  taskStatus,
  workTitle,
} from '@jackalope/contracts/remote';
import { isActive, isDone, isRetryable } from '@jackalope/contracts/runs';
import { Button, InlineNotice, LoadingIcon, Select, SelectItem, Textarea } from '@jackalope/ui';
import {
  ArrowUp,
  Ellipsis,
  FileDiff,
  ImagePlus,
  Pause,
  Play,
  RotateCcw,
  Square,
  X,
} from 'lucide-react';
import {
  type ComponentPropsWithoutRef,
  type ReactNode,
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { useRemoteWorkspace } from '../../desktop/src/components/remote/useRemoteWorkspace';
import { agentProvider } from '../../desktop/src/lib/agent-provider';
import { withoutLeadingId } from '../../desktop/src/lib/task-title.ts';
import { Bar, BarButton } from './Bar';
import { BottomBar } from './BottomBar';
import { Deliver } from './Deliver';
import { workspaceKey } from './drafts';
import { haptic } from './haptics';
import { moveTo } from './motion';
import { type Host, request as nativeRequest } from './native';
import { preparePhoto } from './photo';
import { Question } from './Question';
import { Review } from './Review';
import { Sheet } from './Sheet';
import { SkeletonReply } from './Skeleton';
import { StatusPill } from './StatusMark';
import { changesLabel, connectionState, mayHaveChanges, statusMark } from './status';
import { ActivityStrip, JumpToLatest, LiveReply, type ShownTurn, Turns, useFollow } from './Thread';
import { resetLabel } from './timing';

type Workspace = ReturnType<typeof useRemoteWorkspace>;

/** What a computer's screen opens to: one item of its work, or the new-work form. */
export type Opening = (
  | { selected: string }
  /** `projectId` is the project new work was started from, already chosen in the form. */
  | { composing: true; projectId?: string }
) & {
  /** The computer's list as the previous screen held it, shown until this one's arrives. */
  snapshot?: Snapshot | null;
};

/** The host takes this many photos with one message. */
const MAX_PHOTOS = 4;

/** Adds photos or screenshots to the message being written; each is shrunk before it is sent. */
function PhotoButton({ work }: { work: Workspace }) {
  const input = useRef<HTMLInputElement>(null);
  const room = MAX_PHOTOS - work.attachments.length;
  const add = async (files: File[]) => {
    for (const file of files.slice(0, room)) {
      try {
        const photo = await preparePhoto(file);
        await work.attach(photo.data, photo.preview);
      } catch (cause) {
        work.setError(describeError(cause));
        return;
      }
    }
  };
  return (
    <>
      <input
        ref={input}
        type="file"
        accept="image/*"
        multiple
        hidden
        onChange={(event) => {
          const files = [...(event.target.files ?? [])];
          event.target.value = '';
          void add(files);
        }}
      />
      <button
        type="button"
        className="mobile-icon-button"
        aria-label={room > 0 ? 'Attach a photo' : `Up to ${MAX_PHOTOS} photos per message`}
        disabled={work.busy || work.attaching || room <= 0}
        onClick={() => input.current?.click()}
      >
        {work.attaching ? <LoadingIcon size={20} /> : <ImagePlus size={20} aria-hidden="true" />}
      </button>
    </>
  );
}

function Photos({ work }: { work: Workspace }) {
  if (!work.attachments.length) return null;
  return (
    <ul className="mobile-photos" aria-label="Attached photos">
      {work.attachments.map((photo, index) => (
        <li key={photo.name}>
          <button
            type="button"
            className="mobile-photo"
            aria-label={`Remove photo ${index + 1}`}
            disabled={work.busy}
            onClick={() => work.removeAttachment(photo.name)}
          >
            <img src={photo.preview} alt="" draggable={false} />
            <span className="mobile-photo-remove" aria-hidden="true">
              <X size={14} />
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

/**
 * A message field that grows with what is typed, up to the height its styles allow.
 * WebViews without `field-sizing: content` are sized from the text here instead.
 */
function GrowingTextarea(props: ComponentPropsWithoutRef<typeof Textarea>) {
  const field = useRef<HTMLTextAreaElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the height follows the text.
  useLayoutEffect(() => {
    const element = field.current;
    if (!element || CSS.supports('field-sizing', 'content')) return;
    element.style.height = 'auto';
    element.style.height = `${element.scrollHeight + element.offsetHeight - element.clientHeight}px`;
  }, [props.value]);
  return <Textarea ref={field} {...props} />;
}

function Composer({ work, label }: { work: Workspace; label: string }) {
  return (
    <form
      className="mobile-composer"
      onSubmit={(event) => {
        event.preventDefault();
        haptic();
        void work.submit();
      }}
    >
      <Photos work={work} />
      <div className="mobile-composer-row">
        {work.modern && <PhotoButton work={work} />}
        <GrowingTextarea
          aria-label={label}
          placeholder={label}
          value={work.draft}
          onChange={(event) => work.editDraft(event.target.value)}
          disabled={work.busy}
          maxLength={12000}
          rows={1}
          enterKeyHint="enter"
        />
        <button
          type="submit"
          className="mobile-send"
          aria-label="Send"
          disabled={work.busy || work.attaching || !work.draft.trim()}
        >
          <ArrowUp size={20} aria-hidden="true" />
        </button>
      </div>
    </form>
  );
}

/** Problems with the last action or the connection, beside the controls that caused them. */
function Notices({ work, computer }: { work: Workspace; computer: string }) {
  const offline = connectionState(work.connectionError) === 'offline';
  return (
    <>
      {work.error && <InlineNotice tone="error">{work.error}</InlineNotice>}
      {work.connectionError && (
        <InlineNotice
          tone="warning"
          action={
            <Button variant="outline" size="sm" onClick={() => void work.refresh()}>
              Retry
            </Button>
          }
        >
          <strong className="mobile-offline-title">
            {offline ? `${computer} is offline` : `Can’t connect to ${computer}`}
          </strong>
          <span className="mobile-offline-note">
            {offline
              ? 'Work keeps running there. This screen reconnects on its own.'
              : work.connectionError}
          </span>
        </InlineNotice>
      )}
    </>
  );
}

const capitalized = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

function Conversation({
  work,
  host,
  showComputer,
  backLabel,
  onBack,
}: {
  work: Workspace;
  host: Host;
  showComputer: boolean;
  backLabel: string;
  onBack: () => void;
}) {
  const [options, setOptions] = useState(false);
  const task = work.selectedTask;
  const session = work.selectedSession;
  const detail = work.currentDetail;
  const current = detail ?? task;
  const status = current ? taskStatus(current) : session && sessionStatus(session);
  const working = Boolean(task && isActive(task));
  const canSend = Boolean(session || (task && !task.sessionId));
  const waiting = !!detail?.prompts.some((prompt) => prompt.status === 'pending') && working;
  const title = withoutLeadingId(task ? workTitle(task.title) : session?.title || 'Conversation');
  const context = [task?.projectName, showComputer && host.label].filter(Boolean).join(' · ');
  const agentName = (agent?: string) =>
    work.snapshot?.agents?.find((item) => item.id === agent)?.name ??
    (agent ? capitalized(agentProvider(agent)) : 'Agent');
  // Until the detail loads, the list's short title stands in for the request.
  const turns: ShownTurn[] = work.turns.length
    ? [...work.turns]
    : !detail && (task || session)
      ? [
          {
            id: 'pending',
            kind: 'you' as const,
            text: requestText(task?.title ?? session?.title ?? ''),
            at: task?.startedAt ?? '',
          },
        ]
      : [];
  // A message on its way shows where the host's own copy of it will land.
  if (work.sending)
    turns.push({ id: 'sending', kind: 'you', text: work.sending, at: '', sending: true });
  const last = turns.at(-1);
  const follow = useFollow(
    [
      turns.length,
      last?.id,
      last?.text.length,
      detail?.streaming?.length,
      detail?.prompts.length,
      work.review ? 'review' : '',
    ].join(':'),
    turns[0]?.id,
  );
  // A failed attempt's error shows in its reply; anything else gets its own notice.
  const shownErrors = new Set(turns.map((turn) => turn.error).filter(Boolean));
  const errors = [...new Set([session?.error, detail?.error])].filter(
    (error): error is string => !!error && !shownErrors.has(error),
  );
  const act = (action: RemoteAction) => {
    haptic();
    void work.act(action);
  };
  const review = () => void work.loadReview();
  const closeReview = () => moveTo(work.closeReview, 'back');
  const done = Boolean(task && isDone(task) && !working);
  // The detail knows an ended attempt's changes; a list row only those of a result to review.
  const changes = working ? undefined : (detail?.changes ?? task?.changes);
  const reviewable = mayHaveChanges(changes);
  const retryable = Boolean(task && !working && work.modern && isRetryable(task));
  // The dock offers the one step this state calls for; the rest wait behind Options.
  const dockActions: ReactNode[] = [];
  const more: { label: string; note: string; icon: typeof Pause; run: () => void }[] = [];
  if (retryable)
    dockActions.push(
      <Button
        key="retry"
        disabled={work.busy}
        onClick={() => {
          haptic();
          void work.retry();
        }}
      >
        <RotateCcw size={18} aria-hidden="true" />
        Retry
      </Button>,
    );
  if (done && reviewable)
    dockActions.push(
      <Button
        key="review"
        variant={task?.status === 'review' ? 'primary' : 'outline'}
        disabled={work.busy}
        onClick={review}
      >
        <FileDiff size={18} aria-hidden="true" />
        {work.modern ? 'Review and merge' : 'Review changes'}
      </Button>,
    );
  if (session?.paused)
    dockActions.push(
      <Button
        key="resume"
        variant={dockActions.length ? 'outline' : 'primary'}
        disabled={work.busy}
        onClick={() => act({ action: 'resume', sessionId: session.id })}
      >
        <Play size={18} aria-hidden="true" />
        Resume
      </Button>,
    );
  else if (session)
    more.push({
      label: 'Pause conversation',
      note: 'Messages wait until you resume it.',
      icon: Pause,
      run: () => act({ action: 'pause', sessionId: session.id }),
    });
  // Work that ended early may have left changes; a host can't say so before it is asked.
  if (task && !working && !done && reviewable) {
    if (retryable)
      more.push({
        label: 'See changes',
        note: 'What this attempt changed before it ended, if anything.',
        icon: FileDiff,
        run: review,
      });
    else
      dockActions.push(
        <Button key="review" variant="outline" disabled={work.busy} onClick={review}>
          <FileDiff size={18} aria-hidden="true" />
          Review changes
        </Button>,
      );
  }
  const deliver = Boolean(work.review?.files.length && work.modern && done);
  const loadingReply = !detail && !work.connectionError && (!work.snapshot || Boolean(task));
  const dock = work.review
    ? deliver || Boolean(work.error || work.connectionError)
    : dockActions.length > 0 || canSend || working || Boolean(work.error || work.connectionError);
  return (
    <main className="mobile-screen mobile-conversation">
      <Bar
        title={work.review ? 'Changes' : title}
        subtitle={
          work.review ? (
            <span className="mobile-bar-meta">
              <span>{[title, context].filter(Boolean).join(' · ')}</span>
            </span>
          ) : (
            (status || context) && (
              <span className="mobile-bar-meta">
                {status && <StatusPill kind={statusMark(status).kind} label={status.label} />}
                {context && <span>{context}</span>}
              </span>
            )
          )
        }
        onBack={work.review ? closeReview : onBack}
        backLabel={work.review ? 'Conversation' : backLabel}
      >
        {!work.review && more.length > 0 && (
          <button
            type="button"
            className="mobile-icon-button"
            aria-label="Options"
            onClick={() => setOptions(true)}
          >
            <Ellipsis size={20} aria-hidden="true" />
          </button>
        )}
      </Bar>
      {work.review ? (
        <Review review={work.review} changes={changes} />
      ) : (
        <div className="mobile-thread">
          <Turns
            turns={turns}
            agentName={agentName}
            hasOlder={work.hasOlder}
            loadingOlder={work.loadingOlder}
            onLoadOlder={() => void work.loadOlder()}
          />
          {loadingReply && <SkeletonReply label="Loading the conversation…" />}
          {!!session?.pending && (
            <p className="mobile-turn-note" role="status">
              {session.pending} message{session.pending === 1 ? '' : 's'} queued
              {session.paused ? ' · Paused' : ''}
            </p>
          )}
          {detail?.host && <p className="mobile-turn-note">Runs on {detail.host}</p>}
          {changes && (done || changes.files > 0) && (
            <p className="mobile-turn-note">
              {changes.files ? `Changed ${changesLabel(changes)}` : 'No files changed'}
            </p>
          )}
          {detail?.prompts
            // Answers an agent gave on your behalf show read-only beside questions waiting on you.
            .filter((prompt) => prompt.status !== 'answered' || prompt.answeredBy)
            .map((prompt) => (
              <Question
                key={prompt.id}
                prompt={prompt}
                active={isActive(detail)}
                onAnswer={(text) => work.answer(detail.id, prompt.id, text)}
              />
            ))}
          {errors.map((error) => (
            <InlineNotice key={error} tone="error">
              {error}
            </InlineNotice>
          ))}
          {current?.limit && !working && (
            <InlineNotice tone="warning">
              <strong className="mobile-offline-title">Usage limit reached</strong>
              {resetLabel(current.limit.resetsAt) || 'Retry once the limit resets.'}
            </InlineNotice>
          )}
          {working && task && detail?.streaming && !waiting && (
            <LiveReply agent={task.agent} name={agentName(task.agent)} text={detail.streaming} />
          )}
          {task?.sessionId && !session && !working && (
            <p className="mobile-turn-note">
              This conversation is closed. Start new work to continue.
            </p>
          )}
        </div>
      )}
      {dock && (
        <BottomBar>
          {follow.behind && !work.review && <JumpToLatest onJump={follow.jump} />}
          <Notices work={work} computer={host.label} />
          {work.review ? (
            deliver && (
              <Deliver work={work} computer={host.label} title={title} onMerged={closeReview} />
            )
          ) : (
            <>
              {working && task && (
                <ActivityStrip
                  agent={task.agent}
                  startedAt={task.startedAt}
                  activity={detail?.activity ?? task.activity}
                  waiting={waiting}
                >
                  <Button
                    variant="outline"
                    className="mobile-strip-stop"
                    disabled={work.busy}
                    onClick={() => act({ action: 'stop', runId: task.id })}
                  >
                    <Square size={14} aria-hidden="true" />
                    Stop
                  </Button>
                </ActivityStrip>
              )}
              {dockActions.length > 0 && <div className="mobile-dock-actions">{dockActions}</div>}
              {canSend && <Composer work={work} label={working ? 'Add a message' : 'Reply'} />}
            </>
          )}
        </BottomBar>
      )}
      <Sheet open={options} onClose={() => setOptions(false)} title="Options" description={title}>
        <ul className="mobile-sheet-options">
          {more.map(({ label, note, icon: Icon, run }) => (
            <li key={label}>
              <button
                type="button"
                disabled={work.busy}
                onClick={() => {
                  setOptions(false);
                  run();
                }}
              >
                <Icon size={20} aria-hidden="true" />
                <span>
                  <strong>{label}</strong>
                  <small>{note}</small>
                </span>
              </button>
            </li>
          ))}
        </ul>
      </Sheet>
    </main>
  );
}

/** Radix selects need a value for every item, so "let the computer choose" has one. */
const AUTOMATIC = 'auto';

/** A row of the new-work form: its label, then the value chosen with a menu. */
function Choice({ label, children }: { label: string; children: ReactNode }) {
  return (
    <li className="mobile-choice">
      <span className="mobile-choice-label">{label}</span>
      {children}
    </li>
  );
}

/**
 * Starts work, as a form that rises over the list: what to do first, then where it runs
 * and with which agent, each a row whose value opens a menu. Start sits in the bar.
 */
function NewWork({
  work,
  host,
  hosts,
  onBack,
  onSwitch,
}: {
  work: Workspace;
  host: Host;
  hosts: Host[];
  onBack: () => void;
  onSwitch: (host: Host) => void;
}) {
  const projects = work.snapshot?.projects ?? [];
  const project = projects.find((item) => item.id === work.projectId) ?? projects[0];
  const usual = work.snapshot?.agents?.find((item) => item.id === project?.agent)?.name;
  const ready = !work.busy && !work.attaching && Boolean(work.draft.trim()) && projects.length > 0;
  return (
    <main className="mobile-screen mobile-compose">
      <Bar title="New work" leading={<BarButton onClick={onBack}>Cancel</BarButton>}>
        <BarButton strong type="submit" form="new-work" disabled={!ready}>
          {work.busy ? 'Starting…' : 'Start'}
        </BarButton>
      </Bar>
      <form
        id="new-work"
        className="mobile-new-work"
        onSubmit={(event) => {
          event.preventDefault();
          if (ready) void work.submit();
        }}
      >
        <div className="mobile-list mobile-new-work-text">
          <GrowingTextarea
            aria-label="What should we work on?"
            value={work.draft}
            onChange={(event) => work.editDraft(event.target.value)}
            disabled={work.busy}
            maxLength={12000}
            rows={6}
            placeholder="Describe the change, fix or question"
          />
          <div className="mobile-new-work-tools">
            <Photos work={work} />
            {work.modern && <PhotoButton work={work} />}
          </div>
        </div>
        <ul className="mobile-list mobile-choices" aria-label="Where it runs">
          {hosts.length > 1 && (
            <Choice label="Computer">
              <Select
                aria-label="Computer"
                value={host.id}
                onValueChange={(id) => {
                  const next = hosts.find((item) => item.id === id);
                  if (next && next.id !== host.id) onSwitch(next);
                }}
                disabled={work.busy}
              >
                {hosts.map((item) => (
                  <SelectItem value={item.id} key={item.id}>
                    {item.label}
                  </SelectItem>
                ))}
              </Select>
            </Choice>
          )}
          <Choice label="Project">
            <Select
              aria-label="Project"
              value={project?.id ?? ''}
              onValueChange={work.setProjectId}
              disabled={work.busy || !projects.length}
              placeholder={work.snapshot ? 'None shared' : 'Loading…'}
            >
              {projects.map((item) => (
                <SelectItem value={item.id} key={item.id}>
                  {item.hint ? `${item.name} (${item.hint})` : item.name}
                </SelectItem>
              ))}
            </Select>
          </Choice>
          {work.agents.length > 0 && (
            <Choice label="Agent">
              <Select
                aria-label="Agent"
                value={work.agent || AUTOMATIC}
                onValueChange={(id) => work.setAgent(id === AUTOMATIC ? '' : id)}
                disabled={work.busy}
              >
                <SelectItem value={AUTOMATIC}>
                  {usual ? `Automatic (${usual})` : 'Automatic'}
                </SelectItem>
                {work.agents.map((item) => (
                  <SelectItem value={item.id} key={item.id}>
                    {item.name}
                  </SelectItem>
                ))}
              </Select>
            </Choice>
          )}
          {work.agents.length > 0 && work.models.length > 0 && (
            <Choice label="Model">
              <Select
                aria-label="Model"
                value={work.model || AUTOMATIC}
                onValueChange={(id) => work.setModel(id === AUTOMATIC ? '' : id)}
                disabled={work.busy}
              >
                <SelectItem value={AUTOMATIC}>Its usual model</SelectItem>
                {work.models.map((item) => (
                  <SelectItem value={item.id} key={item.id}>
                    {item.name || item.id}
                  </SelectItem>
                ))}
              </Select>
            </Choice>
          )}
        </ul>
        <p className="mobile-section-footer">
          Runs on {host.label}. You can follow and answer it from Inbox.
        </p>
        <Notices work={work} computer={host.label} />
      </form>
    </main>
  );
}

/** One computer's open conversation or task, or the form that starts work on it. */
export function HostWork({
  host,
  hosts,
  opening,
  backLabel,
  onBack,
  onSwitch,
}: {
  host: Host;
  hosts: Host[];
  opening: Opening;
  /** Where Back leads from a conversation. */
  backLabel: string;
  onBack: () => void;
  onSwitch: (host: Host) => void;
}) {
  const request = useCallback(
    <T,>(action: RemoteAction) => nativeRequest<T>(host.id, action),
    [host.id],
  );
  const work = useRemoteWorkspace(request, workspaceKey(host.id), opening);
  if (work.composing)
    return <NewWork work={work} host={host} hosts={hosts} onBack={onBack} onSwitch={onSwitch} />;
  return (
    <Conversation
      work={work}
      host={host}
      showComputer={hosts.length > 1}
      backLabel={backLabel}
      onBack={onBack}
    />
  );
}
