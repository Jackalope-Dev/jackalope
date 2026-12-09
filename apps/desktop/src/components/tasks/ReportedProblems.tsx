import { InlineNotice } from '@jackalope/ui';
import type { ProblemReport } from '../../lib/task-outcomes';

/** Problems the agent reported with its task or environment and could not fix itself. */
export function ReportedProblems({ problems }: { problems?: ProblemReport[] }) {
  if (!problems?.length) return null;
  return (
    <InlineNotice tone="warning" aria-label="Problems the agent reported">
      <p className="font-medium">
        {problems.length === 1
          ? 'The agent reported a problem'
          : `The agent reported ${problems.length} problems`}
      </p>
      <ul className="space-y-1 text-sm">
        {problems.map((report) => (
          <li key={report.problem} className="break-words">
            {report.problem}
            {report.count > 1 && (
              <span className="task-muted"> · reported {report.count} times</span>
            )}
          </li>
        ))}
      </ul>
    </InlineNotice>
  );
}
