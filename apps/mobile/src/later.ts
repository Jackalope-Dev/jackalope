import { useCallback, useState } from 'react';
import type { Item } from './useWork';

const KEY = 'jackalope-mobile:later';

type Later = Record<string, string>;

const keyOf = (row: Item) => `${row.host.id}:${row.id}`;

function read(): Later {
  try {
    const value = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return value && typeof value === 'object' ? value : {};
  } catch {
    return {};
  }
}

/**
 * Work the person set aside from the Inbox. An item stays aside only while its status is the
 * one they saw: when the agent asks something new or finishes, it comes back on its own.
 */
export function useLater() {
  const [later, setLater] = useState(read);
  const save = useCallback((next: Later) => {
    setLater(next);
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch {
      // Without storage the choice lasts for this visit only.
    }
  }, []);
  return {
    isLater: (row: Item) => later[keyOf(row)] === row.status.label,
    setAside: (row: Item) => save({ ...later, [keyOf(row)]: row.status.label }),
    bringBack: (row: Item) => {
      const { [keyOf(row)]: _, ...rest } = later;
      save(rest);
    },
  };
}
