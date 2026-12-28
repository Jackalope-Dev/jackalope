import { useEffect } from 'react';
import {
  detectProjectLogo,
  detectProjectWebsite,
  fetchProjectFavicon,
} from '../lib/project-favicon';
import { useHostContextStore } from '../stores/hostContextStore';
import { isGeneralProject, useProjectStore } from '../stores/projectStore';

/** Only an image data URL is ever stored as a mark. */
const isImage = (value: unknown): value is string =>
  typeof value === 'string' && value.startsWith('data:image/');

/** Projects looked at since launch, so a render never starts the same search twice. */
const looking = new Set<string>();

/**
 * Gives a project without a chosen mark its own logo, once: a logo file kept in the
 * project, else the icon of the site its files or README name. A project whose mark was
 * chosen, or that has been looked at before, is left alone, so removing a logo sticks.
 * Only this computer's projects are searched.
 */
export function useProjectLogos() {
  const projects = useProjectStore((state) => state.projects);
  const remote = useHostContextStore((state) => Boolean(state.host));
  useEffect(() => {
    if (remote) return;
    const pending = projects.filter(
      (project) =>
        !project.icon &&
        !project.iconChecked &&
        !isGeneralProject(project) &&
        !looking.has(project.id),
    );
    if (!pending.length) return;
    for (const project of pending) looking.add(project.id);
    void (async () => {
      // One at a time: the search is a courtesy and never competes with real work.
      for (const project of pending) {
        let found: { iconImage: string; website?: string } | null = null;
        try {
          const logo = await detectProjectLogo(project.path);
          if (isImage(logo)) found = { iconImage: logo };
          else {
            const site = await detectProjectWebsite(project.path);
            const icon = typeof site === 'string' && site ? await fetchProjectFavicon(site) : null;
            if (icon && isImage(icon.dataUrl))
              found = { iconImage: icon.dataUrl, website: site ?? undefined };
          }
        } catch {
          // The search could not finish (offline, or the site has no usable icon). The
          // project stays unmarked and unrecorded, and is looked at again next launch.
          continue;
        }
        const current = useProjectStore.getState().projects.find((item) => item.id === project.id);
        // The person may have chosen a mark while the search ran.
        if (current && !current.icon)
          useProjectStore.getState().updateProject(project.id, {
            ...(found && { icon: 'website', ...found }),
            iconChecked: true,
          });
      }
    })();
  }, [projects, remote]);
}
