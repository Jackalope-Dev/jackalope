---
name: onboarding-map
description: Use when starting in an unfamiliar repository, or when asked how a codebase is organized, where something lives or where to start, to produce a short map of what the project is, how to run and check it, its main parts and the path a request or command takes through them.
---

# Onboarding map

Produce a map someone can read in five minutes and trust. Every line in it comes from a file you opened, not from a folder name.

## 1. Read what the project says about itself

1. The top-level README, the contributor guide, agent instruction files (`AGENTS.md`, `CLAUDE.md` and similar) and any architecture document. Note what they claim; you will check the claims that matter.
2. The manifests that define the build: package and workspace files, lockfiles, build and task files, container and CI definitions. From them take the languages, package manager, pinned tool versions and the real commands.
3. List the top two levels of the tree, using the version-control file list so ignored and generated folders stay out.

## 2. Find the entry points

For each program the repository builds (app, service, command-line tool, library, site), find where execution starts: the main function, the server setup, the router, the exported module, the command table. Then find where configuration is read and where data is stored.

## 3. Trace one real path

Pick the most typical thing the project does (a request, a command, a user action) and follow it through the code from entry to effect, opening each file on the way. Name each step with its file. This shows the layers that are really there, and it is the part of the map people use most.

## 4. Find the rules

1. How to install, run, test, lint and build: the exact commands, and how to run a single test.
2. What CI checks, since that is what a change must pass.
3. Conventions that are enforced or repeated: formatting, naming, folder layout, error handling, how tests are organized.
4. What must not be touched or needs care: generated files, vendored code, migrations, public interfaces, secrets and environment files.

Run the cheap commands (list scripts, print versions) to confirm them. Do not start long builds, installs or anything that writes outside the repository just to make the map.

## 5. Write the map

Keep it to about one page, in this order:

1. **What it is**: one or two sentences on what the project does and for whom.
2. **Stack**: languages, frameworks, package manager and the versions that are pinned.
3. **Commands**: install, run, test (all and one), lint, build.
4. **Layout**: a table of the folders that matter, each with what lives there. Leave out the obvious and the generated.
5. **One path through the code**: the trace from step 3, as a numbered list with file paths.
6. **Rules and hazards**: conventions to follow and things not to touch.
7. **Where to start**: for the task at hand, or the three files that explain the most.
8. **Not checked**: what you inferred and did not confirm, and what you could not find.

Give paths relative to the repository root so they can be opened.

## Do not

- Do not describe a folder you have not opened. Leave it out or mark it as not looked at.
- Do not repeat the README. Say what it leaves out or gets wrong.
- Do not list every file or dependency. A map that is complete is too long to use.
- Do not read or print environment files, credentials or keys.
- Do not change any file. Offer to save the map only if the person asks.
