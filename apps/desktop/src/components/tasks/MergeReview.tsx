import {
  Button,
  Checkbox,
  Disclosure,
  DisclosureBody,
  DisclosureSummary,
  FormField,
  InlineNotice,
  Input,
} from '@jackalope/ui';
import { ArrowRight, Check, GitMerge, GitPullRequest, RefreshCw } from 'lucide-react';
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { isTauriEnvironment } from '../../lib/native/env';
import { invokeNative } from '../../lib/native/transport';
import type { IntegrationPlan, QueueItem } from '../../lib/queue';
import { applyIntegration, integrationPlans, prepareIntegration } from '../../lib/queue';
import type { TaskRun, Verification } from '../../lib/run-types';
import { markReviewed } from '../../lib/task-client';
import { runTitle } from '../../lib/task-title';
import { mergeDestination } from '../../lib/task-workflow';
import { agentName } from '../../stores/agentConfigStore';
import { useExecutionStore } from '../../stores/executionStore';
import type { Project } from '../../stores/projectStore';
import { WorkspaceSectionHeading } from '../ui/WorkspaceSectionHeading';
import { ChangedFiles } from './ChangedFiles';
import { CommitSplit } from './CommitSplit';
import './project-queue.css';
import { describeError } from '@jackalope/contracts/errors';
import { isDone } from '@jackalope/contracts/runs';
import { commitCount } from '../../lib/commit-split';
import { ActionError } from '../ui/ActionError';

/**
 * Whether merging would be refused until the run's project checks pass: native integration
 * requires a passing check for the saved command. It also compares the checked files, which
 * only the native side can see, so a run this passes can still be refused as stale.
 */
function needsChecks(run: TaskRun) {
  const command = run.verifyCommand?.trim();
  const check = run.verification;
  if (!command && !check) return false;
  return !check?.result.success || (!!command && command !== check.command);
}

/** Whether an outcome the task promised still waits for the person to confirm it. */
function needsOutcomes(run: TaskRun) {
  return (run.contract?.requirements ?? []).some((item) => !item.receipt?.accepted);
}

export function MergeReview({
  project,
  runs,
  items,
  merged,
  onChanged,
  onlyRunId,
  onlyRunIds,
  managedTitle,
  changesReviewed = false,
}: {
  changesReviewed?: boolean;
  onlyRunIds?: string[];
  managedTitle?: string;
  onlyRunId?: string;
  project: Project;
  runs: TaskRun[];
  items: QueueItem[];
  merged: string[];
  onChanged: () => Promise<void>;
}) {
  const messageId = useId();
  const titleFor = (id: string) => {
    const run = runs.find((run) => run.id === id);
    const item = items.find((item) =>
      runs.some((original) => original.id === item.runId && original.taskId === run?.taskId),
    );
    return item?.title ?? (run ? runTitle(run) : id);
  };
  const [selected, setSelected] = useState<string[]>(onlyRunIds ?? (onlyRunId ? [onlyRunId] : []));
  const [plans, setPlans] = useState<IntegrationPlan[]>([]);
  const [plan, setPlan] = useState<IntegrationPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [message, setMessage] = useState(managedTitle ?? '');
  const [preparedMessage, setPreparedMessage] = useState(managedTitle ?? '');
  const [applying, setApplying] = useState(false);
  const [cleanup, setCleanup] = useState(true);
  const [splitting, setSplitting] = useState(false);
  const [checking, setChecking] = useState(false);
  const preparedSelection = useRef('');
  const normalizePath = (path: string) =>
    path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase();
  const candidates = runs.filter(
    (r) =>
      (!onlyRunId || r.id === onlyRunId) &&
      (!onlyRunIds || onlyRunIds.includes(r.id)) &&
      r.projectId === project.id &&
      isDone(r) &&
      r.workspace &&
      normalizePath(r.workspace) !== normalizePath(r.projectPath) &&
      !merged.includes(r.id) &&
      !runs.some((other) => other.taskId === r.taskId && other.startedAt > r.startedAt),
  );
  const candidateIds = candidates.map((run) => run.id);
  const chosen =
    managedTitle && onlyRunIds ? candidateIds : selected.filter((id) => candidateIds.includes(id));
  const completeSelection = !managedTitle || !onlyRunIds || chosen.length === onlyRunIds.length;
  const unchecked = candidates.filter((run) => chosen.includes(run.id) && needsChecks(run));
  const unconfirmed = candidates.filter((run) => chosen.includes(run.id) && needsOutcomes(run));
  const checkCommand = (run: TaskRun) => run.verifyCommand?.trim() || run.verification?.command;
  const destination = mergeDestination(candidates[0] ?? { targetBranch: null }, project);
  const candidateKey = candidateIds.join();
  // Approving a result changes no files, so it does not call for a fresh preparation.
  const reviewedSelection = candidates
    .map((run) => `${run.id}:${run.status === 'reviewed' ? 'review' : run.status}`)
    .join();
  const onlyRunIdsKey = onlyRunIds?.join(',');
  useEffect(() => {
    if (!onlyRunId || !candidateKey.split(',').includes(onlyRunId)) return;
    setSelected((current) => (current.includes(onlyRunId) ? current : [onlyRunId]));
  }, [onlyRunId, candidateKey]);
  const changeSelection = (next: string[]) => {
    setSelected(next);
    setPlan(null);
    setError('');
  };
  const planEligible =
    plan &&
    (plan.status === 'applied' ||
      plan.status === 'applying' ||
      ((!(managedTitle || onlyRunId) || message === preparedMessage) &&
        plan.runIds.every((id) => candidateIds.includes(id))));
  const load = useCallback(async () => {
    if (isTauriEnvironment()) {
      const next = await integrationPlans();
      setPlans(next);
      if (onlyRunId || (managedTitle && onlyRunIdsKey))
        setPlan(
          (current) =>
            current ??
            next.find(
              (item) =>
                item.status === 'applied' &&
                (onlyRunId
                  ? item.runIds.includes(onlyRunId)
                  : onlyRunIdsKey?.split(',').every((id) => item.runIds.includes(id))),
            ) ??
            null,
        );
    }
  }, [onlyRunId, managedTitle, onlyRunIdsKey]);
  useEffect(() => {
    void load().catch((error) => setError(describeError(error)));
  }, [load]);
  const prepare = async () => {
    setBusy(true);
    setError('');
    try {
      const next = await prepareIntegration(chosen, message);
      setPlan(next);
      setPreparedMessage(message);
      setCleanup(next.commitPolicy?.cleanupAfterMerge ?? true);
      await load();
    } catch (error) {
      setError(describeError(error));
    } finally {
      setBusy(false);
    }
  };
  const runChecks = async (run: TaskRun) => {
    setChecking(true);
    setError('');
    try {
      await invokeNative<Verification>('task_verify', { id: run.id, command: checkCommand(run) });
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      await useExecutionStore.getState().refresh();
      setChecking(false);
    }
  };
  const apply = async () => {
    if (!plan) return;
    setBusy(true);
    setApplying(true);
    setError('');
    try {
      // Merging accepts the work. Native integration has already checked outcomes and
      // project checks for these files, so a failed status update does not hold it back.
      const unapproved =
        plan.status === 'ready'
          ? runs.filter((run) => plan.runIds.includes(run.id) && run.status === 'review')
          : [];
      let approvalError = '';
      for (const run of unapproved)
        await markReviewed(run.id).catch((cause) => {
          approvalError = describeError(cause);
        });
      setPlan(await applyIntegration(plan.id, cleanup));
      setSelected([]);
      if (unapproved.length) await useExecutionStore.getState().refresh();
      await onChanged();
      await load();
      if (approvalError) setError(`Merged, but approval was not recorded: ${approvalError}`);
    } catch (error) {
      setError(describeError(error));
    } finally {
      setBusy(false);
      setApplying(false);
    }
  };

  useEffect(() => {
    if (
      !(managedTitle || onlyRunId) ||
      busy ||
      !completeSelection ||
      !chosen.length ||
      unchecked.length > 0 ||
      unconfirmed.length > 0 ||
      preparedSelection.current === reviewedSelection
    )
      return;
    preparedSelection.current = reviewedSelection;
    void prepare();
  });

  const applied = plan?.status === 'applied';
  const split = (plan?.commits?.length ?? 0) > 0;
  const localCommits = split ? `${plan?.commits?.length} local commits` : 'one local commit';
  const previousPlans = plans.filter(
    (previous) =>
      normalizePath(previous.projectPath) === normalizePath(project.path) &&
      (!managedTitle ||
        (previous.id !== plan?.id &&
          previous.runIds.length === onlyRunIds?.length &&
          onlyRunIds.every((id) => previous.runIds.includes(id)))),
  );
  return (
    <div className={`merge-review${managedTitle ? ' managed-merge-review' : ''}`} id="task-merge">
      {managedTitle ? (
        <WorkspaceSectionHeading
          title={applied ? `Integrated into ${plan.targetBranch}` : `Merge into ${destination}`}
          description={
            plan
              ? `${plan.files.length} ${plan.files.length === 1 ? 'file' : 'files'} · ${plan.targetBranch}`
              : undefined
          }
          action={
            candidates.length > 0 && (
              <Button
                variant="ghost"
                disabled={busy || checking || !completeSelection || unchecked.length > 0}
                onClick={() => void prepare()}
                loading={busy && !applying}
                loadingLabel="Preparing…"
              >
                <RefreshCw size={16} aria-hidden="true" />
                Refresh merge
              </Button>
            )
          }
        />
      ) : (
        <div className="queue-section-heading">
          <h2>{onlyRunId ? `Merge into ${destination}` : 'Review & merge'}</h2>
          {!onlyRunId && <GitPullRequest size={26} className="text-[var(--color-accent-ink)]" />}
        </div>
      )}
      {candidates.length > 0 ? (
        <>
          {!onlyRunId && !managedTitle && (
            <>
              <label className="queue-select-all">
                <Checkbox
                  disabled={busy}
                  checked={candidates.every((r) => chosen.includes(r.id))}
                  onChange={(e) =>
                    changeSelection(e.target.checked ? candidates.map((r) => r.id) : [])
                  }
                />
                Select all ready tasks
              </label>
              {candidates.map((run) => (
                <label className="queue-review-row" key={run.id}>
                  <Checkbox
                    disabled={busy}
                    checked={chosen.includes(run.id)}
                    onChange={(e) => {
                      changeSelection(
                        e.target.checked
                          ? [...chosen, run.id]
                          : chosen.filter((id) => id !== run.id),
                      );
                    }}
                  />
                  <span>
                    <strong>{titleFor(run.id)}</strong>
                    <small>
                      {agentName(run.agent)} · {run.branch} → {mergeDestination(run, project)}
                    </small>
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => useExecutionStore.getState().select(run.id)}
                  >
                    Read result
                    <ArrowRight size={13} />
                  </Button>
                </label>
              ))}
            </>
          )}
          {!managedTitle && !(onlyRunId && plan && plan.status !== 'ready') && (
            <label htmlFor={messageId} className="task-label block mt-4">
              Commit message
              <Input
                id={messageId}
                value={message}
                maxLength={4000}
                disabled={busy}
                placeholder={chosen.length === 1 ? titleFor(chosen[0]) : 'Complete selected tasks'}
                onChange={(event) => {
                  setMessage(event.target.value);
                  // A single result keeps its preview and asks for an update before merging.
                  if (!onlyRunId) setPlan(null);
                }}
              />
            </label>
          )}
          {/* A single result prepares on its own; the button stays to retry or update it. */}
          {!managedTitle &&
            !(onlyRunId && plan && planEligible && plan.status !== 'conflicted') && (
              <Button
                className="mt-5"
                disabled={
                  busy ||
                  checking ||
                  !chosen.length ||
                  !completeSelection ||
                  unchecked.length > 0 ||
                  unconfirmed.length > 0
                }
                onClick={() => void prepare()}
                loading={busy}
                loadingLabel="Preparing merge…"
              >
                {onlyRunId
                  ? plan
                    ? 'Update preview'
                    : error
                      ? 'Try again'
                      : 'Preview merge'
                  : `Preview ${chosen.length || ''} ${chosen.length === 1 ? 'task' : 'tasks'} together`}
                <GitMerge size={15} />
              </Button>
            )}
        </>
      ) : !plan ? (
        <p className="task-muted py-5">
          {onlyRunId
            ? 'This result is not ready to merge yet. Finish review, pass required checks, and keep the workspace available.'
            : 'Finished tasks arrive here with their results and changes.'}
        </p>
      ) : null}
      {!plan && unchecked.length > 0 && (
        <InlineNotice
          tone="warning"
          action={
            unchecked.length === 1 &&
            !unchecked[0].finishing &&
            checkCommand(unchecked[0]) && (
              <Button
                variant="outline"
                size="sm"
                disabled={busy || checking}
                loading={checking}
                loadingLabel="Checking…"
                onClick={() => void runChecks(unchecked[0])}
              >
                {unchecked[0].verification ? 'Run again' : 'Run checks'}
              </Button>
            )
          }
        >
          {unchecked.every((run) => run.finishing)
            ? 'Project checks are running. Merge when they pass.'
            : unchecked.length > 1
              ? `Run project checks for ${unchecked.map((run) => titleFor(run.id)).join(', ')} before merging.`
              : unchecked[0].verification && !unchecked[0].verification.result.success
                ? 'Project checks failed for this result. Fix them before merging.'
                : 'Run project checks before merging.'}
        </InlineNotice>
      )}
      {!plan && !error && unchecked.length === 0 && unconfirmed.length > 0 && (
        <InlineNotice tone="warning">
          {unconfirmed.length > 1
            ? 'Some selected tasks have outcomes to confirm. Open each one and confirm them before merging.'
            : 'Confirm this result’s outcomes before merging: open Checks, or choose Approve work under Changes.'}
        </InlineNotice>
      )}
      <ActionError error={error} />
      {managedTitle && !plan && busy && (
        <p className="task-muted" role="status">
          Preparing the combined changes…
        </p>
      )}
      {plan && (
        <section className="merge-preview" aria-label="Combined change review">
          {!managedTitle && !onlyRunId && (
            <div className="queue-section-heading">
              <div>
                <p className="task-eyebrow">
                  {plan.status === 'applied'
                    ? `Integrated into ${plan.targetBranch}`
                    : plan.status === 'conflicted'
                      ? 'Conflicts need attention'
                      : 'Review this integration'}
                </p>
                <h3>
                  {`${plan.runIds.length} ${plan.runIds.length === 1 ? 'task' : 'tasks'}`} →{' '}
                  {plan.targetBranch}
                </h3>
                <p className="task-muted mt-2">
                  {plan.files.length} {plan.files.length === 1 ? 'file' : 'files'} · starting at{' '}
                  {plan.masterHead.slice(0, 8)}
                </p>
                {!managedTitle && (
                  <ul className="task-muted mt-2">
                    {plan.runIds.map((id) => (
                      <li key={id}>{titleFor(id)}</li>
                    ))}
                  </ul>
                )}
              </div>
              {plan.status === 'applied' && <Check size={24} />}
            </div>
          )}
          {plan.commitMessage && !managedTitle && !onlyRunId && (
            <div className="my-4">
              {!split && (
                <>
                  <p className="task-label">Commit preview</p>
                  <pre className="whitespace-pre-wrap break-words task-muted mt-2">
                    {plan.commitMessage}
                  </pre>
                </>
              )}
              <p className="task-muted mt-2">
                Attribution:{' '}
                {plan.commitPolicy?.attribution === 'agent'
                  ? 'Agents'
                  : `${plan.commitPolicy?.name} <${plan.commitPolicy?.email}>`}
              </p>
            </div>
          )}
          {!!plan.cleanupResults?.length && (
            <div role="status" className="task-notice merge-cleanup-results">
              <p>
                Merged into {plan.targetBranch}
                {plan.cleanupResults.every((result) => result.removed)
                  ? '. The task workspace was removed.'
                  : '. The workspace is still here if you need it.'}
              </p>
              <ul>
                {plan.cleanupResults.map((result) => (
                  <li key={result.workspace} className="break-all">
                    {result.removed ? 'Removed workspace and local branch' : 'Kept for attention'}:{' '}
                    {result.workspace}
                    {result.error ? ` · ${result.error}` : ''}
                  </li>
                ))}
              </ul>
              {plan.cleanupResults.some((result) => !result.removed) && (
                <Button variant="outline" disabled={busy} onClick={() => void apply()}>
                  Retry cleanup
                </Button>
              )}
            </div>
          )}
          {plan.conflicts.length > 0 && (
            <div className="task-error">
              <p>
                These tasks cannot be combined automatically. Continue an affected task to resolve
                the overlap, then prepare a new review.
              </p>
              <ul className="mt-2">
                {plan.conflicts.map((name) => (
                  <li key={name}>{name}</li>
                ))}
              </ul>
            </div>
          )}
          {!planEligible && (
            <InlineNotice>
              {managedTitle && message !== preparedMessage
                ? 'Commit details changed. Refresh changes to update this review.'
                : onlyRunId && message !== preparedMessage
                  ? 'Commit message changed. Update the preview before merging.'
                  : 'A selected task changed or was integrated elsewhere. Prepare a fresh review before merging.'}
            </InlineNotice>
          )}

          {/* Collapsed when Changes already shows these files; the merge can open first. */}
          <Disclosure open={!changesReviewed || applied || undefined} className="my-4">
            <DisclosureSummary>
              Merge preview · {plan.files.length} {plan.files.length === 1 ? 'file' : 'files'}
            </DisclosureSummary>
            <ChangedFiles files={plan.files} patch={plan.patch} />
          </Disclosure>
          {managedTitle && (
            <Disclosure className="managed-commit-details">
              <DisclosureSummary>Commit details</DisclosureSummary>
              <DisclosureBody>
                {!applied && (
                  <FormField label="Commit message">
                    <Input
                      id={messageId}
                      value={message}
                      maxLength={4000}
                      disabled={busy}
                      onChange={(event) => setMessage(event.target.value)}
                    />
                  </FormField>
                )}
                {plan.commitMessage && !split && (applied || message === preparedMessage) && (
                  <div>
                    <p className="task-muted">Commit preview</p>
                    <pre className="whitespace-pre-wrap break-words task-muted mt-2">
                      {plan.commitMessage}
                    </pre>
                  </div>
                )}
                <p className="task-muted">
                  Attribution:{' '}
                  {plan.commitPolicy?.attribution === 'agent'
                    ? 'Agents'
                    : plan.commitPolicy?.name
                      ? `${plan.commitPolicy.name} <${plan.commitPolicy.email}>`
                      : 'Project commit settings'}
                  {' · '}Starting at {plan.masterHead.slice(0, 8)}
                </p>
              </DisclosureBody>
            </Disclosure>
          )}
          {planEligible && (plan.status === 'ready' || (applied && split)) && (
            <CommitSplit
              key={`${plan.id}:${plan.integrationHead}:${plan.status}`}
              plan={plan}
              disabled={busy}
              onBusyChange={setSplitting}
              onRefresh={chosen.length ? () => void prepare() : undefined}
              onApplied={async (next) => {
                setPlan(next);
                await load().catch(() => undefined);
              }}
            />
          )}
          {planEligible && ['ready', 'applying'].includes(plan.status) && (
            <div className="merge-approval">
              <p className="task-muted">
                {onlyRunId
                  ? `${plan.files.length} ${plan.files.length === 1 ? 'file' : 'files'} · ${localCommits} on ${plan.targetBranch}. Nothing is published.`
                  : managedTitle
                    ? `Creates ${localCommits} on ${plan.targetBranch}. Nothing is published.`
                    : `Creates ${split ? commitCount(plan.commits?.length ?? 0) : 'one commit'} on ${plan.targetBranch}. That checkout must be clean, and the reviewed files must still match. Publishing remains a separate step.`}
              </p>
              <label className="flex items-center gap-3 min-h-11">
                <Checkbox
                  checked={cleanup}
                  disabled={busy}
                  onChange={(event) => setCleanup(event.target.checked)}
                />
                {managedTitle
                  ? 'Remove completed workspaces after applying'
                  : 'Remove this workspace after merging'}
              </label>
              <Button
                disabled={busy || splitting}
                onClick={() => void apply()}
                loading={busy}
                loadingLabel={managedTitle ? 'Applying…' : 'Merging…'}
              >
                {managedTitle
                  ? `Apply changes to ${plan.targetBranch}`
                  : cleanup
                    ? `Merge into ${plan.targetBranch} and clean up`
                    : `Merge into ${plan.targetBranch}`}
                <GitMerge size={15} />
              </Button>
            </div>
          )}
        </section>
      )}
      {previousPlans.length > 0 && !onlyRunId && (
        <Disclosure className="mt-7">
          <DisclosureSummary className="task-summary">
            Previous integration reviews
          </DisclosureSummary>
          {previousPlans.map((p) => (
            <button
              type="button"
              className="queue-history"
              key={p.id}
              onClick={() => {
                setPlan(p);
                if (managedTitle) {
                  const savedMessage = p.commitMessage ?? managedTitle;
                  setMessage(savedMessage);
                  setPreparedMessage(savedMessage);
                }
              }}
            >
              {p.runIds.length} tasks · {new Date(p.createdAt).toLocaleString()}
              <span>{p.status === 'applied' ? 'Merged' : p.status}</span>
            </button>
          ))}
        </Disclosure>
      )}
    </div>
  );
}
