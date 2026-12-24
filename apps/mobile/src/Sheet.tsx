import { Dialog, DialogContent, DialogFooter, DialogHeader } from '@jackalope/ui';
import type { ReactNode } from 'react';

/**
 * A panel that rises from the bottom edge, where a thumb reaches its actions. While
 * `busy` it stays open, so a request in flight is never dismissed by a stray tap.
 */
export function Sheet({
  open,
  onClose,
  title,
  description,
  busy,
  children,
  actions,
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  description: ReactNode;
  busy?: boolean;
  children?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
    >
      <DialogContent
        className="mobile-sheet"
        onEscapeKeyDown={(event) => {
          if (busy) event.preventDefault();
        }}
        onInteractOutside={(event) => {
          if (busy) event.preventDefault();
        }}
      >
        <span className="mobile-sheet-grip" aria-hidden="true" />
        <DialogHeader title={title} description={description} />
        {children}
        {actions && <DialogFooter className="mobile-sheet-actions">{actions}</DialogFooter>}
      </DialogContent>
    </Dialog>
  );
}
