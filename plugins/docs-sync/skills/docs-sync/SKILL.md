---
name: docs-sync
description: Use when a code change alters behavior, a command, a flag, a setting, an API, a file path or a name that documentation mentions, or when asked to update the docs or find stale documentation, to find every place that describes it and correct it in the same change.
---

# Docs sync

Documentation that describes what the code used to do is worse than none. Find every statement the change makes false and fix it with the change.

## 1. List what changed for a reader

From the diff, write down each thing a reader could rely on that is now different:

- names: commands, flags, options, environment variables, settings, file and folder paths, function, type and route names;
- behavior: defaults, limits, order of steps, error messages, required versions;
- anything added that a reader needs in order to use it, and anything removed.

## 2. Find where each one is described

Search the whole repository for each old name and distinctive phrase, not only the `docs` folder:

- README files at every level, contributor and agent guides, changelogs that are still open;
- documentation sites and their navigation, sidebars and redirect lists;
- comments and docstrings on the changed code and its callers, command help text and usage strings;
- examples, sample configuration, templates, scripts, CI workflows and issue templates;
- user-facing strings and screenshots that show the old state.

Search with the project's fast search tool, for exact names first and then for the words people would use to describe the behavior. Keep the list of matches; you will report it.

## 3. Update

1. Fix each statement the change made false. Then read the rest of that page and fix anything else that is now wrong beside it.
2. Complete lists, tables and indexes the change makes incomplete, and add new pages to the navigation or index the project uses.
3. Run or re-read each example you touched. A code sample must work as written.
4. Follow the project's documentation rules if it has them (where content belongs, tone, line length, what is not allowed).
5. Write in the present tense about what the code does now. Leave history to the changelog and the commit message.

## 4. Check

1. Search again for each old name. Every remaining match is either intended (a changelog entry, a migration note) or still wrong.
2. Check links you added or moved: the target file and heading exist.
3. Run the project's documentation checks (link check, lint, site build) if it has them.

## Do not

- Do not document behavior you have not confirmed in the code. Read the code or run it.
- Do not invent version numbers, dates, benchmarks or promises about future work.
- Do not write a new page when an existing page is the home for the fact.
- Do not rewrite documentation the change did not affect. Report other stale pages you notice.
- Do not edit generated documentation by hand; change its source and regenerate it.

## Report

List the pages you changed and why, the matches you left alone on purpose, and anything that needs a person: a screenshot to retake, a published page outside the repository, a decision about wording.
