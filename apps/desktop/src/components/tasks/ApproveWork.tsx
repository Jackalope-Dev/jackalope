import { describeError } from '@jackalope/contracts/errors';
import {
  Button,
  DialogCloseButton,
  DialogContent,
  DialogFooter,
  DialogHeader,
  FormField,
  Textarea,
} from '@jackalope/ui';
import * as Dialog from '@radix-ui/react-dialog';
import { Check } from 'lucide-react';
import { useState } from 'react';
import { useNativeResource } from '../../hooks/useNativeResource';
import { invokeNative } from '../../lib/native/transport';
import type { TaskRun } from '../../lib/run-types';
import { markReviewed } from '../../lib/task-client';
import { useExecutionStore } from '../../stores/executionStore';
import { ActionError } from '../ui/ActionError';

/**
 * Accepts a result without merging it. Outcomes the task promised need a note on what was
 * verified, bound to the current files, so they open a dialog; a result with none is
 * approved on the first click, since approval moves nothing and merging stays separate.
 */
export function ApproveWork({
  run,
  onApproved,
  secondary = false,
}: {
  run: TaskRun;
  onApproved: () => void;
  /** Shown beside a stronger next step, such as continuing to the merge. */
  secondary?: boolean;
}) {
  const variant = secondary ? 'outline' : undefined;
  const [open, setOpen] = useState(false);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  const requirements = run.contract?.requirements ?? [];
  const step = run.contract?.step ?? 0;
  const currentRequirements = requirements.filter(
    (item, index) => !item.checkpoint || index === step,
  );
  const snapshot = useNativeResource(
    () => invokeNative<string>('task_outcome_snapshot', { id: run.id }),
    [run.id],
    { enabled: open && currentRequirements.length > 0 },
  );
  const tree = snapshot.data ?? null;
  const direct = currentRequirements.length === 0;
  const error = failure || snapshot.error;
  const approve = async () => {
    if (busy || (!direct && !tree)) return;
    setBusy(true);
    setFailure('');
    try {
      for (const item of currentRequirements) {
        if (!tree || (item.receipt?.accepted && item.receipt.tree === tree)) continue;
        await invokeNative('task_outcome_review', {
          review: {
            runId: run.id,
            requirementId: item.id,
            expectedTree: tree,
            accepted: true,
            evidence: 'manual',
            note,
          },
        });
      }
      await markReviewed(run.id);
      await useExecutionStore.getState().refresh();
      setOpen(false);
      onApproved();
    } catch (cause) {
      setFailure(describeError(cause));
      // A direct approval has no dialog yet: open it so the reason and a retry are in view.
      setOpen(true);
    } finally {
      setBusy(false);
    }
  };
  const needsEvidence = currentRequirements.some(
    (item) => !item.receipt?.accepted || item.receipt.tree !== tree,
  );
  return (
    <Dialog.Root
      open={open}
      onOpenChange={(value) => {
        if (busy) return;
        setOpen(value);
        if (!value) setFailure('');
      }}
    >
      {direct ? (
        <Button
          variant={variant}
          loading={busy && !open}
          loadingLabel="Approving…"
          onClick={() => void approve()}
        >
          <Check size={16} /> Approve work
        </Button>
      ) : (
        <Dialog.Trigger asChild>
          <Button variant={variant}>
            <Check size={16} /> Approve work
          </Button>
        </Dialog.Trigger>
      )}
      <DialogContent
        onEscapeKeyDown={(event) => {
          if (busy) event.preventDefault();
        }}
        onPointerDownOutside={(event) => {
          if (busy) event.preventDefault();
        }}
      >
        <DialogCloseButton disabled={busy} />
        <DialogHeader
          title="Approve work"
          description="Confirm that the result meets your expectations. Merging is a separate step."
        />
        {currentRequirements.length > 0 && (
          <div className="space-y-4">
            <p>You’re approving these outcomes:</p>
            <ul className="list-disc pl-5 space-y-2">
              {currentRequirements.map((item) => (
                <li key={item.id}>{item.title}</li>
              ))}
            </ul>
            {needsEvidence && (
              <FormField label="What did you verify?">
                <Textarea
                  value={note}
                  onChange={(event) => setNote(event.target.value)}
                  maxLength={2000}
                  rows={3}
                  disabled={busy}
                />
              </FormField>
            )}
          </div>
        )}
        {!direct && !tree && !error && <p role="status">Checking the current files…</p>}
        <ActionError error={error} />
        <DialogFooter>
          <Button
            variant="outline"
            disabled={busy}
            onClick={() => {
              setOpen(false);
              setFailure('');
            }}
          >
            Cancel
          </Button>
          <Button
            disabled={busy || (!direct && !tree) || (needsEvidence && !note.trim())}
            loading={busy}
            loadingLabel="Approving…"
            onClick={() => void approve()}
          >
            Approve work
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog.Root>
  );
}
