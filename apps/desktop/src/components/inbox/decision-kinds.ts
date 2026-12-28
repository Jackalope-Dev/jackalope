import {
  AlertTriangle,
  CheckCheck,
  CircleAlert,
  GitPullRequest,
  LifeBuoy,
  type LucideIcon,
  MessageCircleQuestion,
  PauseCircle,
  StopCircle,
} from 'lucide-react';
import type { CatchUpDecision } from '../../lib/catch-up';
import type { WorkItem } from '../../lib/task-collection';
import { compactElapsed } from '../../lib/work-signals';

export const decisionKinds: Record<
  CatchUpDecision['kind'],
  { label: string; icon: LucideIcon; tone: 'accent' | 'warning' | 'success' }
> = {
  question: { label: 'Question', icon: MessageCircleQuestion, tone: 'accent' },
  review: { label: 'Ready to review', icon: CheckCheck, tone: 'success' },
  'failed-check': { label: 'Check failed', icon: AlertTriangle, tone: 'warning' },
  'pull-request': { label: 'Pull request', icon: GitPullRequest, tone: 'warning' },
  recovery: { label: 'Needs recovery', icon: LifeBuoy, tone: 'warning' },
  stopped: { label: 'Stopped', icon: StopCircle, tone: 'warning' },
  paused: { label: 'Paused', icon: PauseCircle, tone: 'accent' },
  other: { label: 'Needs you', icon: CircleAlert, tone: 'accent' },
};

/** A pull request that is ready reads as good news; every other kind keeps its own tone. */
export function decisionTone(decision: CatchUpDecision) {
  return decision.kind === 'pull-request' && decision.item.stage === 'review'
    ? 'success'
    : decisionKinds[decision.kind].tone;
}

/** When the item last produced something: a finished run, a conversation reply or its date. */
export function activityTime(item: WorkItem) {
  return item.run?.endedAt ?? item.session?.updatedAt ?? item.date;
}

export function ago(time: string | undefined, now: number) {
  if (!time) return '';
  const elapsed = compactElapsed(time, now);
  return elapsed ? (elapsed === '<1m' ? 'just now' : `${elapsed} ago`) : '';
}
