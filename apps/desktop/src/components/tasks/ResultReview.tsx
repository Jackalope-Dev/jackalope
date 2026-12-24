import type { Review } from '@jackalope/contracts/runs';
import { Button, Disclosure, DisclosureSummary, InlineNotice } from '@jackalope/ui';
import {
  ArrowRight,
  Check,
  FileDiff,
  GitBranch,
  Images,
  ListChecks,
  RefreshCw,
} from 'lucide-react';
import { type ReactNode, useCallback, useEffect, useRef, useState } from 'react';
import { capturedPages, type ReviewCaptures } from '../../lib/review-captures';
import { reviewFingerprint } from '../../lib/review-fingerprint';
import type { TaskRun } from '../../lib/run-types';
import { mergeDestination } from '../../lib/task-workflow';
import { useProjectStore } from '../../stores/projectStore';
import { AgentReview } from './AgentReview';
import { ApproveWork } from './ApproveWork';
import { ChallengeFindings } from './ChallengeReview';
import { ChangedFiles } from './ChangedFiles';
import { DecisionAdvice } from './DecisionAdvice';
import { ProjectVerification } from './ProjectVerification';
import { ReviewActions } from './ReviewActions';
import { ReviewFeedback } from './ReviewFeedback';
import { ReviewScreenshots } from './ReviewScreenshots';
import './result-review.css';
import { describeError } from '@jackalope/contracts/errors';
import { taskReview } from '../../lib/task-client';

/** A part of the review a host can bring into view. */
export type ReviewSection = 'changes' | 'screenshots' | 'checks' | 'delivery';

const EMPTY_CAPTURES: ReviewCaptures = {
  capturedAt: '',
  beforeAvailable: false,
  pages: [],
  notes: [],
};

/** How the project checks stand for this result, in the words the readiness line uses. */
function checkState(run: TaskRun): { label: string; tone?: 'success' | 'warning' } {
  if (run.verificationError || run.verification?.result.success === false)
    return { label: 'Checks need attention', tone: 'warning' };
  if (run.finishing) return { label: 'Checks running' };
  if (!run.verification) return { label: 'No checks ran' };
  // A pass counts only with the files it ran on recorded, as in the catch-up summary.
  return run.verification.tree
    ? { label: 'Checks passed', tone: 'success' }
    : { label: 'Checks passed on an earlier version' };
}

/**
 * Reviewing a result, on one scrolling surface shared by tasks, conversations and planned
 * tasks: a readiness line (files changed, checks, where it merges) with the review and
 * merge actions, then the checks (open when they need attention), screenshots and the
 * changes themselves. `section` brings a part into view; nothing is behind a tab.
 */
export function ResultReview({
  run,
  onCorrect,
  onContinue,
  outcomes,
  evidence,
  visible = true,
  review: suppliedReview,
  onRefresh,
  delivery,
  unavailable,
  section,
  onSectionChange,
  onOpenPreview,
  canApprove = true,
}: {
  run: TaskRun;
  onCorrect?: (prompt: string) => void | Promise<void>;
  /** Continues the task with a prompt in one step, such as fixes from an agent review. */
  onContinue?: (prompt: string) => Promise<void>;
  outcomes?: ReactNode;
  evidence?: ReactNode;
  visible?: boolean;
  review?: Review;
  onRefresh?: () => void | Promise<void>;
  /** Merging and delivery for this result; it sits with the readiness line. */
  delivery?: ReactNode;
  unavailable?: ReactNode;
  section?: ReviewSection;
  onSectionChange?: (section: ReviewSection) => void;
  /** Shows the task's live preview, from the screenshots view. */
  onOpenPreview?: () => void;
  canApprove?: boolean;
}) {
  const root = useRef<HTMLDivElement>(null);
  const hasChecks = !unavailable || !!outcomes || !!evidence;
  const capturing = !!run.reviewCapturing;
  const captures = run.reviewCaptures ?? (capturing ? EMPTY_CAPTURES : undefined);
  const shots = capturedPages(captures).length;
  const hasScreenshots = capturing || (!!captures && (shots > 0 || captures.notes.length > 0));
  const checks = checkState(run);
  const [checksOpen, setChecksOpen] = useState(checks.tone === 'warning' || section === 'checks');
  const [shotsOpen, setShotsOpen] = useState(section === 'screenshots');
  const [feedbackSlot, setFeedbackSlot] = useState<HTMLDivElement | null>(null);
  const [loadedReview, setReview] = useState<Review | null>(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);
  const review = suppliedReview ?? loadedReview;
  const project = useProjectStore((state) =>
    state.projects.find((entry) => entry.id === run.projectId),
  );
  const workflowSteps = run.contract?.requirements.filter((item) => item.checkpoint).length ?? 0;
  const unfinishedWorkflow = (run.contract?.step ?? 0) + 1 < workflowSteps;

  /** Opens a part that is folded and scrolls it into view. */
  const reveal = useCallback((target: ReviewSection) => {
    if (target === 'checks') setChecksOpen(true);
    if (target === 'screenshots') setShotsOpen(true);
    requestAnimationFrame(() =>
      root.current?.querySelector(`[data-review-section="${target}"]`)?.scrollIntoView({
        block: 'start',
        behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
      }),
    );
  }, []);
  const show = (target: ReviewSection) => {
    reveal(target);
    onSectionChange?.(target);
  };
  // A host's request for a part other than the top of the page.
  const requested = useRef(section);
  useEffect(() => {
    if (section && section !== requested.current && visible) reveal(section);
    requested.current = section;
  }, [section, visible, reveal]);
  // Checks that start failing while the review is open come into view unfolded.
  useEffect(() => {
    if (checks.tone === 'warning') setChecksOpen(true);
  }, [checks.tone]);

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      if (suppliedReview) await onRefresh?.();
      else setReview(await taskReview(run.id));
    } catch (error) {
      setError(describeError(error));
    } finally {
      setLoading(false);
    }
  }, [run.id, suppliedReview, onRefresh]);
  useEffect(() => {
    if (visible && !suppliedReview && !unavailable) void load();
  }, [load, visible, suppliedReview, unavailable]);
  return (
    <div className="task-review" ref={root}>
      <DecisionAdvice run={run} />
      <section className="review-readiness" aria-label="Readiness" data-review-section="delivery">
        <div className="review-readiness-bar">
          <ul className="review-facts">
            {!unavailable && (
              <li>
                <button type="button" onClick={() => show('changes')}>
                  <FileDiff size={15} aria-hidden="true" />
                  {review
                    ? `${review.files.length} ${review.files.length === 1 ? 'file' : 'files'} changed`
                    : 'Changes'}
                </button>
              </li>
            )}
            {hasChecks && (
              <li data-tone={checks.tone}>
                <button type="button" aria-expanded={checksOpen} onClick={() => show('checks')}>
                  <ListChecks size={15} aria-hidden="true" />
                  {checks.label}
                </button>
              </li>
            )}
            {hasScreenshots && (
              <li>
                <button type="button" aria-expanded={shotsOpen} onClick={() => show('screenshots')}>
                  <Images size={15} aria-hidden="true" />
                  {shots > 0
                    ? `${shots} ${shots === 1 ? 'screenshot' : 'screenshots'}`
                    : 'Screenshots'}
                </button>
              </li>
            )}
            {delivery && !unavailable && (
              <li className="review-fact-target">
                <GitBranch size={15} aria-hidden="true" />
                <span>
                  Merges into <strong>{mergeDestination(run, project)}</strong>
                </span>
              </li>
            )}
          </ul>
          {!unavailable && (
            <div className="task-review-actions">
              <div ref={setFeedbackSlot} className="review-feedback-slot" />
              {!!review?.diff && (
                <AgentReview
                  run={run}
                  verifyCommand={run.verifyCommand ?? project?.preferences?.verifyCommand}
                  onApply={onContinue}
                  onCorrect={onCorrect}
                />
              )}
              {review ? (
                <ReviewActions
                  run={run}
                  review={review}
                  onRefresh={() => void load()}
                  onChallengeStarted={() => show('checks')}
                />
              ) : (
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label="Refresh changes"
                  title="Refresh changes"
                  disabled={loading}
                  aria-busy={loading || undefined}
                  onClick={() => void load()}
                >
                  <RefreshCw size={16} aria-hidden="true" />
                </Button>
              )}
              {/* Merging accepts the work, so approval alone is the quieter choice. */}
              {canApprove && run.status === 'review' && !unfinishedWorkflow && (
                <ApproveWork
                  run={run}
                  secondary={!!delivery}
                  onApproved={() => show(delivery ? 'delivery' : 'checks')}
                />
              )}
              {canApprove && unfinishedWorkflow && (
                <Button onClick={() => show('checks')}>
                  Review outcomes <ArrowRight size={16} />
                </Button>
              )}
              {canApprove && run.status === 'reviewed' && !delivery && (
                <span className="task-muted">
                  <Check size={16} /> Work approved
                </span>
              )}
            </div>
          )}
        </div>
        {delivery && <div className="task-review-delivery">{delivery}</div>}
      </section>
      {hasChecks && (
        <Disclosure
          className="review-part"
          data-review-section="checks"
          data-tone={checks.tone}
          open={checksOpen}
          onToggle={(event) => setChecksOpen(event.currentTarget.open)}
        >
          <DisclosureSummary>
            Checks <span className="review-part-state">{checks.label.replace(/^Checks /, '')}</span>
          </DisclosureSummary>
          <Visited when={checksOpen}>
            <section className="task-review-checks" aria-label="Review checks">
              {!unavailable && (
                <ProjectVerification
                  run={run}
                  command={project?.preferences?.verifyCommand}
                  onCorrect={onCorrect}
                />
              )}
              <ChallengeFindings run={run} onCorrect={onCorrect} />
              {outcomes}
              {evidence}
            </section>
          </Visited>
        </Disclosure>
      )}
      {hasScreenshots && captures && (
        <Disclosure
          className="review-part"
          data-review-section="screenshots"
          open={shotsOpen}
          onToggle={(event) => setShotsOpen(event.currentTarget.open)}
        >
          <DisclosureSummary>
            Screenshots{' '}
            <span className="review-part-state">
              {capturing ? 'Being taken' : shots > 0 ? shots : 'Notes'}
            </span>
          </DisclosureSummary>
          <Visited when={shotsOpen}>
            <ReviewScreenshots
              runId={run.id}
              captures={captures}
              capturing={capturing}
              onOpenPreview={onOpenPreview}
            />
          </Visited>
        </Disclosure>
      )}
      <section
        className="task-review-output"
        aria-label="Changed files"
        data-review-section="changes"
      >
        {unavailable || (
          <>
            {error && <InlineNotice tone="error">{error}</InlineNotice>}
            {loading && (
              <p role="status" className="task-muted">
                Reading changes from this task’s workspace…
              </p>
            )}
            {review && (
              <>
                <ReviewFeedback
                  taskId={run.taskId}
                  revision={reviewFingerprint(review.diff)}
                  files={review.files}
                  onFeedback={onCorrect}
                  toolbarTarget={feedbackSlot}
                >
                  <ChangedFiles
                    files={review.files}
                    patch={review.diff}
                    visible={visible}
                    reviewId={run.id}
                  />
                </ReviewFeedback>
                {review.note && (
                  <Disclosure>
                    <DisclosureSummary>About these changes</DisclosureSummary>
                    <p className="task-muted">{review.note}</p>
                  </Disclosure>
                )}
              </>
            )}
          </>
        )}
      </section>
    </div>
  );
}

/** Mounts its children the first time `when` holds and keeps them, so a folded part costs nothing until opened. */
function Visited({ when, children }: { when: boolean; children: ReactNode }) {
  const [visited, setVisited] = useState(when);
  useEffect(() => {
    if (when) setVisited(true);
  }, [when]);
  return visited || when ? children : null;
}
