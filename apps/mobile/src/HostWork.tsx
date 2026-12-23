import { describeError } from '@jackalope/contracts/errors';
import {
  type RemoteAction,
  requestText,
  sessionStatus,
  taskStatus,
  workTitle,
} from '@jackalope/contracts/remote';
import { isActive, isDone, isRetryable } from '@jackalope/contracts/runs';
import {
  Badge,
  Button,
  FormField,
  InlineNotice,
  LoadingIcon,
  LoadingState,
  Select,
  SelectItem,
  Textarea,
} from '@jackalope/ui';
import { ArrowUp, FileDiff, ImagePlus, Pause, Play, RotateCcw, Square, X } from 'lucide-react';
import { type ReactNode, useCallback, useRef } from 'react';
import { useRemoteWorkspace } from '../../desktop/src/components/remote/useRemoteWorkspace';
import { withoutLeadingId } from '../../desktop/src/lib/task-title.ts';
import { Bar } from './Bar';
import { Deliver } from './Deliver';
import { workspaceKey } from './drafts';
import { type Host, request as nativeRequest } from './native';
import { preparePhoto } from './photo';
import { Question } from './Question';
import { Review } from './Review';
import { JumpToLatest, LiveActivity, Turns, useFollow } from './Thread';
import { resetLabel } from './timing';

type Workspace = ReturnType<typeof useRemoteWorkspace>;

/** What a computer's screen opens to: one item of its work, or the new-work form. */
export type Opening = { selected: string } | { composing: true };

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

function Composer({ work, label }: { work: Workspace; label: string }) {
  return (
    <form
      className="mobile-composer"
      onSubmit={(event) => {
        event.preventDefault();
        void work.submit();
      }}
    >
      <Photos work={work} />
      <div className="mobile-composer-row">
        {work.modern && <PhotoButton work={work} />}
        <Textarea
          aria-label={label}
          placeholder={label}
          value={work.draft}
          onChange={(event) => work.editDraft(event.target.value)}
          disabled={work.busy}
          maxLength={12000}
          rows={1}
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
function Notices({ work }: { work: Workspace }) {
  return (
    <>
      {work.error && <InlineNotice tone="error">{work.error}</InlineNotice>}
      {work.connectionError && <InlineNotice tone="warning">{work.connectionError}</InlineNotice>}
    </>
  );
}

function Conversation({
  work,
  host,
  showComputer,
  onBack,
}: {
  work: Workspace;
  host: Host;
  showComputer: boolean;
  onBack: () => void;
}) {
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
  // Until the detail loads, the list's short title stands in for the request.
  const turns = work.turns.length
    ? work.turns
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
  const last = turns.at(-1);
  const follow = useFollow(
    [
      turns.length,
      last?.id,
      last?.text.length,
      detail?.streaming?.length,
      detail?.activity.length,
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
  const actions: ReactNode[] = [];
  const act = (label: string, Icon: typeof Pause, action: RemoteAction) =>
    actions.push(
      <Button
        key={label}
        variant="outline"
        disabled={work.busy}
        onClick={() => void work.act(action)}
      >
        <Icon size={16} aria-hidden="true" />
        {label}
      </Button>,
    );
  if (task && working) act('Stop', Square, { action: 'stop', runId: task.id });
  if (session?.paused) act('Resume', Play, { action: 'resume', sessionId: session.id });
  else if (session) act('Pause', Pause, { action: 'pause', sessionId: session.id });
  if (task && !working && work.modern && isRetryable(task))
    actions.push(
      <Button key="retry" variant="outline" disabled={work.busy} onClick={() => void work.retry()}>
        <RotateCcw size={16} aria-hidden="true" />
        Retry
      </Button>,
    );
  if (task && !working)
    actions.push(
      <Button
        key="review"
        variant={isDone(task) ? 'primary' : 'outline'}
        disabled={work.busy}
        onClick={() => void work.loadReview()}
      >
        <FileDiff size={16} aria-hidden="true" />
        {work.modern && isDone(task) ? 'Review and merge' : 'Review changes'}
      </Button>,
    );
  const deliver = Boolean(
    work.review?.files.length && work.modern && task && isDone(task) && !working,
  );
  const dock = work.review ? deliver : actions.length > 0 || canSend;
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
                {status && <Badge variant={status.variant}>{status.label}</Badge>}
                {context && <span>{context}</span>}
              </span>
            )
          )
        }
        onBack={work.review ? work.closeReview : onBack}
      />
      {work.review ? (
        <Review review={work.review} />
      ) : (
        <div className="mobile-thread">
          {!work.snapshot && !work.connectionError && <LoadingState label="Loading…" />}
          <Turns
            turns={turns}
            hasOlder={work.hasOlder}
            loadingOlder={work.loadingOlder}
            onLoadOlder={() => void work.loadOlder()}
          />
          {!!session?.pending && (
            <p className="mobile-turn-note" role="status">
              {session.pending} message{session.pending === 1 ? '' : 's'} queued
              {session.paused ? ' · Paused' : ''}
            </p>
          )}
          {detail?.host && <p className="mobile-turn-note">Runs on {detail.host}</p>}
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
          {working && task && (
            <LiveActivity
              agent={task.agent}
              startedAt={task.startedAt}
              activity={detail?.activity ?? []}
              streaming={detail?.streaming}
              waiting={waiting}
            />
          )}
          {task?.sessionId && !session && !working && (
            <p className="mobile-turn-note">
              This conversation is closed. Start new work to continue.
            </p>
          )}
        </div>
      )}
      <footer className="mobile-dock mobile-glass" data-empty={!dock || undefined}>
        {follow.behind && !work.review && <JumpToLatest onJump={follow.jump} />}
        <Notices work={work} />
        {work.review ? (
          deliver && (
            <Deliver work={work} computer={host.label} title={title} onMerged={work.closeReview} />
          )
        ) : (
          <>
            {actions.length > 0 && <div className="mobile-dock-actions">{actions}</div>}
            {canSend && <Composer work={work} label={working ? 'Add a message' : 'Reply'} />}
          </>
        )}
      </footer>
    </main>
  );
}

/** Radix selects need a value for every item, so "let the computer choose" has one. */
const AUTOMATIC = 'auto';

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
  return (
    <main className="mobile-screen mobile-compose">
      <Bar title="New work" onBack={onBack} />
      <form
        id="new-work"
        className="mobile-card mobile-glass mobile-new-work"
        onSubmit={(event) => {
          event.preventDefault();
          void work.submit();
        }}
      >
        {hosts.length > 1 && (
          <FormField label="Computer">
            <Select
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
          </FormField>
        )}
        <FormField label="Project">
          <Select
            value={project?.id ?? ''}
            onValueChange={work.setProjectId}
            disabled={work.busy || !projects.length}
            placeholder={work.snapshot ? 'No projects shared' : 'Loading…'}
          >
            {projects.map((item) => (
              <SelectItem value={item.id} key={item.id}>
                {item.hint ? `${item.name} (${item.hint})` : item.name}
              </SelectItem>
            ))}
          </Select>
        </FormField>
        {work.agents.length > 0 && (
          <div className="mobile-new-work-pair">
            <FormField label="Agent">
              <Select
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
            </FormField>
            {work.models.length > 0 && (
              <FormField label="Model">
                <Select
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
              </FormField>
            )}
          </div>
        )}
        <FormField label="What should we work on?">
          <Textarea
            value={work.draft}
            onChange={(event) => work.editDraft(event.target.value)}
            disabled={work.busy}
            maxLength={12000}
            rows={7}
          />
        </FormField>
        <Photos work={work} />
      </form>
      <footer className="mobile-dock mobile-glass">
        <Notices work={work} />
        <div className="mobile-composer-row">
          {work.modern && <PhotoButton work={work} />}
          <Button
            type="submit"
            form="new-work"
            size="lg"
            className="mobile-start"
            disabled={work.busy || work.attaching || !work.draft.trim() || !projects.length}
            loading={work.busy}
            loadingLabel="Starting…"
          >
            Start
          </Button>
        </div>
      </footer>
    </main>
  );
}

/** One computer's open conversation or task, or the form that starts work on it. */
export function HostWork({
  host,
  hosts,
  opening,
  onBack,
  onSwitch,
}: {
  host: Host;
  hosts: Host[];
  opening: Opening;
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
  return <Conversation work={work} host={host} showComputer={hosts.length > 1} onBack={onBack} />;
}
