import { describeError } from '@jackalope/contracts/errors';
import {
  Button,
  DialogCloseButton,
  DialogContent,
  DialogFooter,
  DialogHeader,
  Disclosure,
  DisclosureBody,
  DisclosureSummary,
  FormField,
  Input,
  useDialogFocus,
} from '@jackalope/ui';
import * as Dialog from '@radix-ui/react-dialog';
import { FolderOpen } from 'lucide-react';
import { useState } from 'react';
import { isTauriEnvironment } from '../../lib/native/env';
import { invokeNative } from '../../lib/native/transport';
import { isLocalFolder } from '../../lib/plugins';
import { usePluginStore } from '../../stores/pluginStore';
import { ActionError } from '../ui/ActionError';

export function AddMarketplaceDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const focus = useDialogFocus();
  const add = usePluginStore((state) => state.add);
  const [source, setSource] = useState('');
  const [reference, setReference] = useState('');
  const [path, setPath] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const local = isLocalFolder(source);
  const chooseFolder = async () => {
    setError('');
    try {
      const picked = await invokeNative<string | null>('task_pick_project');
      if (picked) setSource(picked);
    } catch (cause) {
      setError(describeError(cause));
    }
  };
  const submit = async () => {
    setBusy(true);
    setError('');
    try {
      await add({
        source: source.trim(),
        reference: local ? null : reference.trim() || null,
        path: local ? null : path.trim() || null,
      });
      setSource('');
      setReference('');
      setPath('');
      onClose();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && !busy && onClose()}>
      <DialogContent className="plugin-add" {...focus}>
        <DialogCloseButton label="Close add marketplace" disabled={busy} />
        <DialogHeader
          title="Add a marketplace"
          description="A marketplace is a list of plugins in a Git repository, at a link or in a folder on this computer. Adding one only reads its list; nothing runs until you install a plugin."
        />
        <form
          className="plugin-add-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (source.trim() && !busy) void submit();
          }}
        >
          <FormField
            label="Repository, link or folder"
            description={
              local
                ? 'A folder on this computer that holds .claude-plugin/marketplace.json. Jackalope reads it where it is, so your edits show after a refresh.'
                : 'A GitHub repository as owner/repo, a Git address, an HTTPS link to a marketplace.json, or the full path of a folder on this computer.'
            }
          >
            <div className="plugin-add-source">
              <Input
                value={source}
                maxLength={500}
                placeholder="owner/repo"
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                onChange={(event) => setSource(event.target.value)}
                autoFocus
              />
              <Button
                type="button"
                variant="outline"
                disabled={busy || !isTauriEnvironment()}
                onClick={() => void chooseFolder()}
              >
                <FolderOpen size={16} aria-hidden="true" />
                Choose folder…
              </Button>
            </div>
          </FormField>
          {!local && (
            <Disclosure>
              <DisclosureSummary>Branch or folder</DisclosureSummary>
              <DisclosureBody className="plugin-add-more">
                <FormField label="Branch or tag" description="Leave empty for the default branch.">
                  <Input
                    value={reference}
                    maxLength={200}
                    placeholder="main"
                    spellCheck={false}
                    onChange={(event) => setReference(event.target.value)}
                  />
                </FormField>
                <FormField
                  label="Folder"
                  description="The folder that holds .claude-plugin/marketplace.json, when it is not the repository root."
                >
                  <Input
                    value={path}
                    maxLength={300}
                    placeholder="plugins"
                    spellCheck={false}
                    onChange={(event) => setPath(event.target.value)}
                  />
                </FormField>
              </DisclosureBody>
            </Disclosure>
          )}
          <ActionError error={error} />
          <DialogFooter>
            <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={!source.trim()}
              loading={busy}
              loadingLabel="Reading the marketplace…"
            >
              Add marketplace
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog.Root>
  );
}
