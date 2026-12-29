import { describeError } from '@jackalope/contracts/errors';
import { isActive } from '@jackalope/contracts/runs';
import {
  Button,
  DefinitionList,
  Disclosure,
  DisclosureSummary,
  InlineNotice,
  DropdownMenu as Menu,
} from '@jackalope/ui';
import {
  BookmarkPlus,
  ChevronDown,
  ChevronRight,
  ClipboardCopy,
  CloudUpload,
  GitBranch,
  GitPullRequest,
  ListChecks,
  Rocket,
  ShieldCheck,
  Smartphone,
  Sparkles,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { useProjectHost } from '../../hooks/useProjectHost';
import { openSettings } from '../../lib/app-events';
import { type TestflightAvailability, testflightAvailability } from '../../lib/app-store-connect';
import { isTauriEnvironment } from '../../lib/native/env';
import { invokeNative } from '../../lib/native/transport';
import { checkName, isOpenPullRequest, type PullRequestView } from '../../lib/pull-requests';
import type { TaskRun } from '../../lib/run-types';
import { hostTerms } from '../../lib/source-control';
import { mergeDestination } from '../../lib/task-workflow';
import { isUploading, TESTFLIGHT_GOAL, TESTFLIGHT_PREPARATION } from '../../lib/testflight';
import { useProjectStore } from '../../stores/projectStore';
import { usePullRequestStore } from '../../stores/pullRequestStore';
import { useSaveToProject } from '../knowledge/TaskLearning';
import { ActionError } from '../ui/ActionError';
import { CreatePullRequest } from './CreatePullRequest';
import { LocalDelivery } from './LocalDelivery';
import { TaskPullRequest } from './TaskPullRequest';
import { TestflightUpload, uploadSummary, useTestflightUpload } from './TestflightUpload';

interface DeliveryStatus {
  head: string;
  branch: string;
  changed: boolean;
  upstream: string | null;
  ahead: number | null;
  behind: number | null;
  pullRequest: PullRequestView | null;
  remoteNote: string;
  checkedAt: string;
}

/** A delivery step that choosing its menu item asks the agent to carry out. */
type DeliveryStep = 'publish' | 'deploy';

/**
 * What the agent can be asked to prepare; `goal` completes the handoff sentence. Goals
 * with a `step` are carried out by the agent; the others are prepared for the person.
 */
const prepareGoals = (
  noun: string,
  Noun: string,
): { goal: string; label: string; icon: typeof Rocket; step?: DeliveryStep }[] => [
  { goal: `a ${noun}`, label: Noun, icon: GitPullRequest, step: 'publish' },
  { goal: 'CI verification', label: 'CI verification', icon: ShieldCheck },
  { goal: 'a deployment', label: 'Deployment', icon: Rocket, step: 'deploy' },
  { goal: TESTFLIGHT_GOAL, label: 'TestFlight', icon: Smartphone },
];

/**
 * The handoff for a finished result. Without `step` it asks for preparation only and
 * leaves every delivery action to the person, which is what copying it or continuing in
 * a new chat needs.
 */
export function deliveryHandoff(
  run: TaskRun,
  integrated: boolean,
  goal: string,
  short = 'PR',
  step?: DeliveryStep,
) {
  const branch = run.branch || 'the task branch';
  const opening =
    step === 'publish'
      ? `Open ${goal} for this result`
      : step === 'deploy'
        ? 'Deploy this result'
        : `Prepare ${goal} for this result`;
  const limits = `Do not force-push, rewrite published history, or use remotes, accounts or environments this project does not already use; ask before any delivery step beyond ${goal}.`;
  const action =
    step === 'publish'
      ? `Commit only this task's work, push ${branch} to the project's existing remote and open the ${short} against the target; do not merge it. ${limits}`
      : step === 'deploy'
        ? `Commit only this task's work and deploy it the way the repository instructions and delivery configuration describe, to an environment this project already deploys to; if they do not make the environment and steps clear, ask before deploying. ${limits}`
        : `Prepare concrete changes and a reviewable handoff with exact branch, environment, commands and expected effects. Do not commit, push, open or merge a ${short}, deploy, send messages, or change remote state until the user explicitly approves that concrete action.`;
  return `${opening}. First inspect the current project and the preserved work; use the recorded details as context, not proof of current state.\n\nProject: ${run.projectPath}\nTask workspace: ${run.workspace}\nTask branch: ${run.branch}\nTarget: ${run.targetBranch || 'Inspect project default'}\nLocal integration receipt: ${integrated ? 'Recorded; recheck current ancestry' : 'Not recorded'}\n\nRequested outcome:\n${run.prompt.slice(0, 4000)}\n\nPrevious result:\n${run.result.slice(0, 4000)}\n\nChecks: ${run.verification ? `${run.verification.command}: ${run.verification.result.success ? 'passed for the recorded tree only' : 'failed'}` : 'Not recorded'}\n\nPreserve unrelated and uncommitted work. Check the current diff, requirements, configured checks, repository contribution rules, and delivery configuration. ${action} Report local integration, remote publication, CI results and deployed behavior separately, with evidence and remaining uncertainties.${goal === TESTFLIGHT_GOAL ? `\n\n${TESTFLIGHT_PREPARATION}` : ''}`;
}

export function TaskDelivery({
  run,
  integrated = false,
  onHandoff,
  onFollowUp,
  allowSave = false,
}: {
  run: TaskRun;
  integrated?: boolean;
  /** Offers saving a lesson or workflow from this result under More. */
  allowSave?: boolean;
  onHandoff: (text: string) => void | Promise<void>;
  /** Drafts a follow-up for this task's own agent; pull request fixes prefer it. */
  onFollowUp?: (text: string) => void | Promise<void>;
}) {
  const [status, setStatus] = useState<DeliveryStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [landed, setLanded] = useState('');
  const [available, setAvailable] = useState<TestflightAvailability | null>(null);
  const [uploading, setUploading] = useState(false);
  const testflight = useTestflightUpload(run.id);
  const setUpload = testflight.setUpload;
  const save = useSaveToProject(run);
  // TestFlight is optional: a project without Xcode or without the native command offers nothing.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a finished attempt may have added the project.
  useEffect(() => {
    if (!isTauriEnvironment()) return;
    let current = true;
    void testflightAvailability(run.id)
      .then((next) => {
        if (!current) return;
        setAvailable(next);
        setUpload(next.upload);
      })
      .catch(() => current && setAvailable(null));
    return () => {
      current = false;
    };
  }, [run.id, run.status, setUpload]);
  const xcode = !!available?.xcodeProject;
  const canUpload = xcode && !!available?.connection;
  const pullRequest = usePullRequestStore((state) => state.tracked[run.taskId]);
  const ids = { taskId: run.taskId, runId: run.id };
  const project = useProjectStore((state) => state.projects.find((p) => p.id === run.projectId));
  const { data: host } = useProjectHost(run.projectPath);
  const terms = hostTerms(host?.kind);
  const goals = prepareGoals(terms.noun, terms.Noun).filter(
    ({ goal }) => goal !== TESTFLIGHT_GOAL || xcode,
  );
  const gitlab = host?.kind === 'gitlab';
  // GitHub's access is not checked ahead; GitLab and Bitbucket say what is missing up front.
  const access =
    host && host.kind !== 'github' && host.access.state !== 'ready' ? host.access : null;
  const target = run.targetBranch?.trim() || mergeDestination(run, project);
  const path = (value: string) => value.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase();
  // Worktree tasks merge through the integration above; these worked in the project checkout.
  const inCheckout = !!run.workspace && path(run.workspace) === path(run.projectPath);
  const onTarget = inCheckout && run.branch === target;
  const mergeable =
    inCheckout && !integrated && !!run.branch && !onTarget && target !== mergeDestination({});
  const inspect = async (remote: boolean) => {
    setBusy(true);
    setError('');
    try {
      const next = await invokeNative<DeliveryStatus>('task_delivery_status', {
        id: run.id,
        project: integrated,
        remote,
      });
      setStatus(next);
      // A pull request found on the branch is followed from here on.
      if (next.pullRequest)
        usePullRequestStore.getState().track(ids, next.pullRequest.url, next.pullRequest);
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  };
  const prepare = async (goal: string, step?: DeliveryStep) => {
    setError('');
    try {
      await onHandoff(deliveryHandoff(run, integrated, goal, terms.short, step));
    } catch (cause) {
      setError(describeError(cause));
    }
  };
  return (
    <section className="task-delivery space-y-4" aria-label="Delivery">
      {access && (
        <InlineNotice
          tone="warning"
          action={
            host?.kind === 'bitbucket' ? (
              <Button variant="outline" onClick={() => openSettings('Connected work')}>
                Connection settings
              </Button>
            ) : undefined
          }
        >
          {access.message}
        </InlineNotice>
      )}
      {pullRequest && (
        <TaskPullRequest
          run={run}
          pullRequest={pullRequest}
          disabled={busy || isActive(run)}
          onHandoff={onFollowUp ?? onHandoff}
        />
      )}
      <div className="flex flex-wrap gap-2">
        {onTarget && !integrated && (
          <LocalDelivery
            run={run}
            target={target}
            mode="commit"
            disabled={busy || isActive(run)}
            onDone={(summary) => {
              setLanded(summary);
              void inspect(false);
            }}
          />
        )}
        {mergeable && (
          <LocalDelivery
            run={run}
            target={target}
            mode="merge"
            disabled={busy || isActive(run)}
            onDone={(summary) => {
              setLanded(summary);
              void inspect(false);
            }}
          />
        )}
        {!(pullRequest && isOpenPullRequest(pullRequest)) &&
          !onTarget &&
          !integrated &&
          host?.capabilities.create !== false && (
            <CreatePullRequest
              run={run}
              provider={host?.kind}
              disabled={busy || isActive(run)}
              onCreated={(url) => {
                const store = usePullRequestStore.getState();
                store.track(ids, url);
                void store.refresh(run.taskId);
              }}
            />
          )}
        <Menu.Root>
          <Menu.Trigger asChild>
            <Button variant="outline" disabled={busy} loading={busy} loadingLabel="Inspecting…">
              More <ChevronDown size={16} aria-hidden="true" />
            </Button>
          </Menu.Trigger>
          <Menu.Portal>
            <Menu.Content
              className="workspace-menu"
              align="start"
              sideOffset={8}
              collisionPadding={12}
            >
              <Menu.Item className="workspace-menu-item" onSelect={() => void inspect(false)}>
                <GitBranch size={16} aria-hidden="true" />
                Check local status
              </Menu.Item>
              <Menu.Item className="workspace-menu-item" onSelect={() => void inspect(true)}>
                <ListChecks size={16} aria-hidden="true" />
                {gitlab ? 'Check merge request and pipeline' : 'Check pull request and CI'}
              </Menu.Item>
              {canUpload && (
                <Menu.Item
                  className="workspace-menu-item"
                  disabled={isActive(run)}
                  onSelect={() => setUploading(true)}
                >
                  <CloudUpload size={16} aria-hidden="true" />
                  Upload to TestFlight…
                </Menu.Item>
              )}
              <Menu.Separator className="menu-separator" />
              <Menu.Sub>
                <Menu.SubTrigger className="workspace-menu-item workspace-menu-sub">
                  <Sparkles size={16} aria-hidden="true" />
                  <span className="flex-1">Ask the agent to prepare…</span>
                  <ChevronRight size={14} aria-hidden="true" />
                </Menu.SubTrigger>
                <Menu.Portal>
                  <Menu.SubContent className="workspace-menu">
                    {goals.map(({ goal, label, icon: Icon, step }) => (
                      <Menu.Item
                        key={goal}
                        className="workspace-menu-item"
                        onSelect={() => void prepare(goal, step)}
                      >
                        <Icon size={16} aria-hidden="true" />
                        {label}
                      </Menu.Item>
                    ))}
                  </Menu.SubContent>
                </Menu.Portal>
              </Menu.Sub>
              <Menu.Item
                className="workspace-menu-item"
                onSelect={() =>
                  void navigator.clipboard
                    .writeText(deliveryHandoff(run, integrated, 'a delivery handoff', terms.short))
                    .catch((cause) => setError(describeError(cause)))
                }
              >
                <ClipboardCopy size={16} aria-hidden="true" />
                Copy delivery handoff
              </Menu.Item>
              {allowSave && (
                <Menu.Sub>
                  <Menu.SubTrigger className="workspace-menu-item workspace-menu-sub">
                    <BookmarkPlus size={16} aria-hidden="true" />
                    <span className="flex-1">Save to project…</span>
                    <ChevronRight size={14} aria-hidden="true" />
                  </Menu.SubTrigger>
                  <Menu.Portal>
                    <Menu.SubContent className="workspace-menu">
                      {save.actions.map((action) => (
                        <Menu.Item
                          key={action.id}
                          className="workspace-menu-item"
                          onSelect={action.onSelect}
                        >
                          {action.label}
                        </Menu.Item>
                      ))}
                    </Menu.SubContent>
                  </Menu.Portal>
                </Menu.Sub>
              )}
            </Menu.Content>
          </Menu.Portal>
        </Menu.Root>
      </div>
      {status && (
        <>
          <DefinitionList
            items={[
              { label: 'Inspected branch', value: status.branch || 'Detached HEAD' },
              { label: 'Local revision', value: status.head.slice(0, 12) },
              {
                label: 'Uncommitted changes',
                value: status.changed ? 'Present' : 'None at inspection',
              },
              {
                label: 'Local upstream reference',
                value: status.upstream
                  ? `${status.upstream} · ${status.ahead ?? '?'} ahead / ${status.behind ?? '?'} behind`
                  : 'Not configured',
              },
              { label: 'Deployment', value: 'Not verified' },
            ]}
          />
          <p className="task-muted">
            {status.remoteNote} Checked {new Date(status.checkedAt).toLocaleString()}.
          </p>
          {status.pullRequest && (
            <div className="space-y-2">
              {!(
                status.pullRequest.headRefOid &&
                status.head.startsWith(status.pullRequest.headRefOid)
              ) && (
                <InlineNotice>
                  The {terms.short} head differs from the inspected local revision. Its checks do
                  not verify this local result.
                </InlineNotice>
              )}
              <Disclosure>
                <DisclosureSummary>
                  {gitlab ? 'Pipeline jobs' : 'CI checks'} (
                  {status.pullRequest.statusCheckRollup?.length ?? 0})
                </DisclosureSummary>
                {status.pullRequest.statusCheckRollup?.length ? (
                  <ul>
                    {status.pullRequest.statusCheckRollup.map((check) => (
                      <li key={checkName(check)}>
                        {checkName(check)} ·{' '}
                        {check.conclusion || check.state || check.status || 'Unknown'}
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p>{gitlab ? 'No pipeline jobs reported.' : 'No CI checks reported.'}</p>
                )}
              </Disclosure>
            </div>
          )}
        </>
      )}
      {testflight.upload && (
        <InlineNotice
          tone={
            testflight.upload.phase === 'failed'
              ? 'error'
              : testflight.upload.phase === 'done'
                ? 'success'
                : 'info'
          }
          role="status"
          action={
            <Button variant="outline" size="sm" onClick={() => setUploading(true)}>
              {isUploading(testflight.upload) ? 'Show progress' : 'Show upload'}
            </Button>
          }
        >
          TestFlight: {uploadSummary(testflight.upload)}
          {testflight.upload.processing ? ` · ${testflight.upload.processing}` : ''}
        </InlineNotice>
      )}
      {(canUpload || testflight.upload) && (
        <TestflightUpload
          run={run}
          open={uploading}
          onOpenChange={setUploading}
          upload={testflight.upload}
          onUpload={setUpload}
          pollError={testflight.error}
        />
      )}
      <ActionError error={error} />
      {landed && <InlineNotice tone="success">{landed}</InlineNotice>}
      {save.editor}
    </section>
  );
}
