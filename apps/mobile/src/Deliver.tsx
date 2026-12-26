import { describeError } from '@jackalope/contracts/errors';
import type { RemoteMergePlan } from '@jackalope/contracts/remote';
import { Button, InlineNotice, Input, Switch } from '@jackalope/ui';
import { ExternalLink, GitMerge, GitPullRequestArrow } from 'lucide-react';
import { useId, useState } from 'react';
import type { useRemoteWorkspace } from '../../desktop/src/components/remote/useRemoteWorkspace';
import { Sheet } from './Sheet';

type Workspace = ReturnType<typeof useRemoteWorkspace>;

const count = (files: number) => `${files} file${files === 1 ? '' : 's'}`;
const LISTED = 6;

function Files({ files }: { files: string[] }) {
  return (
    <ul className="mobile-sheet-files">
      {files.slice(0, LISTED).map((file) => (
        <li key={file}>{file}</li>
      ))}
      {files.length > LISTED && <li>and {files.length - LISTED} more</li>}
    </ul>
  );
}

/**
 * The two ways to take finished work: merge it into the project's branch on its computer,
 * or open a pull request. Each says exactly what it will do in a sheet and waits for a
 * second, explicit tap; both run through the computer's own guarded paths.
 */
export function Deliver({
  work,
  computer,
  title,
  onMerged,
}: {
  work: Workspace;
  computer: string;
  /** The work's short title, offered as the pull request's. */
  title: string;
  onMerged: () => void;
}) {
  const id = useId();
  const [preparing, setPreparing] = useState(false);
  const [plan, setPlan] = useState<RemoteMergePlan | null>(null);
  const [merged, setMerged] = useState<{ files: number; branch: string; notes: string[] } | null>(
    null,
  );
  const [asking, setAsking] = useState(false);
  const [name, setName] = useState(title.slice(0, 200));
  const [draft, setDraft] = useState(true);
  const [opened, setOpened] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setError('');
    try {
      await action();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  };
  const prepare = async () => {
    setPreparing(true);
    setError('');
    try {
      setPlan(await work.prepareMerge());
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setPreparing(false);
    }
  };
  const closeMerge = () => {
    const prepared = plan;
    setPlan(null);
    setError('');
    if (merged) {
      setMerged(null);
      onMerged();
    } else if (prepared) void work.cancelMerge(prepared);
  };
  const closeRequest = () => {
    setAsking(false);
    setOpened('');
    setError('');
  };
  const conflicted = !!plan?.conflicts.length;
  const sheetOpen = plan !== null || asking;
  return (
    <>
      {error && !sheetOpen && <InlineNotice tone="error">{error}</InlineNotice>}
      <div className="mobile-dock-actions">
        <Button variant="outline" disabled={preparing} onClick={() => setAsking(true)}>
          <GitPullRequestArrow size={18} aria-hidden="true" />
          Pull request
        </Button>
        <Button loading={preparing} loadingLabel="Checking…" onClick={() => void prepare()}>
          <GitMerge size={18} aria-hidden="true" />
          Merge
        </Button>
      </div>
      <Sheet
        open={plan !== null}
        onClose={closeMerge}
        busy={busy}
        title={
          merged
            ? `Merged into ${merged.branch}`
            : conflicted
              ? `This work conflicts with ${plan?.targetBranch}`
              : `Merge ${count(plan?.files.length ?? 0)} into ${plan?.targetBranch} on ${computer}`
        }
        description={
          merged
            ? `${count(merged.files)} ${merged.files === 1 ? 'is' : 'are'} now on ${merged.branch} on ${computer}. Nothing was pushed.`
            : conflicted
              ? `${plan?.targetBranch} changed the same lines. Resolve it on ${computer}, or reply to ask the agent to bring its work up to date.`
              : `Nothing is pushed.${plan?.cleanup ? ' The work’s own copy of the project is removed afterwards.' : ''}`
        }
        actions={
          merged || conflicted ? (
            <Button onClick={closeMerge}>{merged ? 'Done' : 'Close'}</Button>
          ) : (
            <>
              <Button variant="outline" disabled={busy} onClick={closeMerge}>
                Cancel
              </Button>
              <Button
                loading={busy}
                loadingLabel="Merging…"
                onClick={() =>
                  plan &&
                  void run(async () => {
                    const result = await work.applyMerge(plan);
                    setMerged({
                      files: result.files,
                      branch: result.targetBranch,
                      notes: result.cleanupErrors ?? [],
                    });
                  })
                }
              >
                Merge into {plan?.targetBranch}
              </Button>
            </>
          )
        }
      >
        {plan && !merged && <Files files={conflicted ? plan.conflicts : plan.files} />}
        {plan?.pausedHere && !merged && (
          <p className="mobile-note">The conversation is paused while you decide.</p>
        )}
        {merged?.notes.map((note) => (
          <InlineNotice key={note} tone="warning">
            {note}
          </InlineNotice>
        ))}
        {error && <InlineNotice tone="error">{error}</InlineNotice>}
      </Sheet>
      <Sheet
        open={asking}
        onClose={closeRequest}
        busy={busy}
        title={opened ? 'Pull request opened' : 'Create a pull request'}
        description={
          opened
            ? 'Its branch is pushed and the pull request is open. Nothing was merged.'
            : `${computer} commits this work, pushes its branch and opens a pull request. Nothing is merged.`
        }
        actions={
          opened ? (
            <>
              <a
                className="ui-button"
                data-variant="outline"
                data-size="md"
                href={opened.startsWith('https://') ? opened : undefined}
                target="_blank"
                rel="noreferrer"
              >
                View pull request
                <ExternalLink size={16} aria-hidden="true" />
              </a>
              <Button onClick={closeRequest}>Done</Button>
            </>
          ) : (
            <>
              <Button variant="outline" disabled={busy} onClick={closeRequest}>
                Cancel
              </Button>
              <Button
                disabled={!name.trim()}
                loading={busy}
                loadingLabel="Creating…"
                onClick={() =>
                  void run(async () => setOpened(await work.openPullRequest(name.trim(), draft)))
                }
              >
                Create pull request
              </Button>
            </>
          )
        }
      >
        {!opened && (
          <div className="mobile-sheet-fields">
            <label htmlFor={`${id}-title`}>Title</label>
            <Input
              id={`${id}-title`}
              value={name}
              maxLength={200}
              disabled={busy}
              onChange={(event) => setName(event.target.value)}
            />
            <div className="mobile-sheet-switch">
              <span>
                <strong>Open as a draft</strong>
                <small>Reviewers are not asked until you mark it ready.</small>
              </span>
              <Switch
                checked={draft}
                onCheckedChange={setDraft}
                disabled={busy}
                label="Open as a draft"
              />
            </div>
          </div>
        )}
        {error && <InlineNotice tone="error">{error}</InlineNotice>}
      </Sheet>
    </>
  );
}
