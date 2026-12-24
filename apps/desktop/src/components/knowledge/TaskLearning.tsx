import { Button, InlineNotice, DropdownMenu as Menu } from '@jackalope/ui';
import { ChevronDown } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import type { KnowledgeEntry } from '../../lib/knowledge-types';
import type { TaskRun } from '../../lib/run-types';
import { runTitle } from '../../lib/task-title';
import { useExecutionStore } from '../../stores/executionStore';
import { KnowledgeEditor, newKnowledge } from './KnowledgeEditor';

/** The saved project context an attempt started with. Renders nothing when it used none. */
export function ContextReceipt({ run }: { run: TaskRun }) {
  const context = run.contextReceipt;
  if (!context?.entries.length) return null;
  return (
    <section aria-label="Saved context used">
      <h3 className="text-base font-medium">
        Saved context used · {context.entries.length}{' '}
        {context.entries.length === 1 ? 'entry' : 'entries'}
      </h3>
      <p className="task-muted">{context.bytes.toLocaleString()} bytes · first attempt</p>
      {context.entries.map((entry) => (
        <div key={entry.id} className="py-3">
          <h3 className="font-medium">
            {entry.title} · Revision {entry.revision}
          </h3>
          <p className="whitespace-pre-wrap break-words mt-2">{entry.content}</p>
          {context.reasons?.[entry.id] && <p className="task-muted">{context.reasons[entry.id]}</p>}
          <p className="task-muted">
            Saved {new Date(entry.updatedAt).toLocaleDateString()}
            {entry.sourceHead ? ` · repository ${entry.sourceHead.slice(0, 8)}` : ''}
          </p>
        </div>
      ))}
    </section>
  );
}

/**
 * Ways to keep what a result taught the project. `actions` fill a menu; `editor` holds the
 * dialog and the saved confirmation, and renders outside the menu so it outlives it.
 */
export function useSaveToProject(run: TaskRun): {
  actions: { id: string; label: string; onSelect: () => void }[];
  editor: ReactNode;
} {
  const [editing, setEditing] = useState<KnowledgeEntry | null>(null);
  const [saved, setSaved] = useState('');
  const hasEarlierAttempt = useExecutionStore((s) =>
    s.runs.some(
      (r) =>
        r.taskId === run.taskId &&
        r.id !== run.id &&
        r.startedAt < run.startedAt &&
        (r.contract?.step ?? 0) === (run.contract?.step ?? 0),
    ),
  );
  const project = { id: run.projectId, path: run.projectPath };
  const actions = [
    ...(hasEarlierAttempt
      ? [
          {
            id: 'correction',
            label: 'Turn this correction into a lesson',
            onSelect: () => {
              const entry = newKnowledge(project, 'memory', run.id);
              entry.title = 'Lesson from this correction';
              if (new TextEncoder().encode(run.prompt).length <= 800) entry.content = run.prompt;
              setEditing(entry);
            },
          },
        ]
      : []),
    {
      id: 'lesson',
      label: 'Save a lesson',
      onSelect: () => setEditing(newKnowledge(project, 'memory', run.id)),
    },
    {
      id: 'workflow',
      label: 'Save as a reusable workflow',
      onSelect: () => {
        const entry = newKnowledge(project, 'workflow', run.id);
        entry.title = runTitle(run).slice(0, 100);
        entry.process = {
          inputs: Object.keys(run.contract?.inputs ?? {}),
          steps: (run.contract?.requirements ?? []).filter((r) => r.checkpoint).map((r) => r.title),
          outcomes: (run.contract?.requirements ?? [])
            .filter((r) => !r.checkpoint)
            .map((r) => r.title),
        };
        const procedure =
          run.contextReceipt?.entries.find((e) => e.kind === 'workflow')?.content || run.prompt;
        const seed = `${procedure}\n\nVerification\n${run.verifyCommand || 'Describe how to verify the result.'}`;
        if (new TextEncoder().encode(seed).length <= 6000) entry.content = seed;
        setEditing(entry);
      },
    },
  ];
  const editor = (
    <>
      {saved && (
        <p role="status" className="task-muted">
          {saved} Manage it in Project → Context.
        </p>
      )}
      {editing && (
        <KnowledgeEditor
          entry={editing}
          onClose={() => setEditing(null)}
          onSaved={() => {
            setSaved(
              editing.kind === 'memory'
                ? 'Lesson saved for matching future tasks.'
                : 'Workflow saved. Select it when composing your next task.',
            );
            setEditing(null);
          }}
        />
      )}
    </>
  );
  return { actions, editor };
}

export function TaskLearning({ run }: { run: TaskRun }) {
  const save = useSaveToProject(run);
  return (
    <section className="my-5 space-y-3" aria-label="Project knowledge used by this task">
      {run.monitorChange && (
        <InlineNotice>
          Started after committed changes to {run.monitorChange.path || 'this project'} on{' '}
          {run.monitorChange.branch}. The agent received the before and after content revisions;
          inspect the recorded change in Recurring.
        </InlineNotice>
      )}
      <ContextReceipt run={run} />
      {run.status === 'reviewed' && (
        <Menu.Root>
          <Menu.Trigger asChild>
            <Button variant="outline">
              Save to project <ChevronDown size={16} aria-hidden="true" />
            </Button>
          </Menu.Trigger>
          <Menu.Portal>
            <Menu.Content
              className="workspace-menu"
              align="start"
              sideOffset={8}
              collisionPadding={12}
            >
              {save.actions.map((action) => (
                <Menu.Item
                  key={action.id}
                  className="workspace-menu-item"
                  onSelect={action.onSelect}
                >
                  {action.label}
                </Menu.Item>
              ))}
            </Menu.Content>
          </Menu.Portal>
        </Menu.Root>
      )}
      {save.editor}
    </section>
  );
}
