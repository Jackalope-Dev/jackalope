---
name: dependency-update
description: Use when asked to update, upgrade or bump a dependency, apply a security advisory, or bring packages up to date, to upgrade one step at a time with the changelog read, the lockfile kept in step and the project's checks run.
---

# Dependency update

An upgrade is a code change written by someone else. Read what changed before you take it, and take it in steps small enough to explain.

## 1. Prepare

1. Find the package manager the project uses from its lockfile and contributor guide, and use only that one. Use its pinned version when the project pins it.
2. Start from a clean working tree and run the project's checks once. Record what already fails, so you do not blame the upgrade for it.
3. List what is outdated with the package manager's own command. For each package you will touch, note the current version, the target, and whether it is a patch, minor or major step.
4. Check how the project pins versions, and whether it carries overrides, resolutions or patches for the package. A patch may need rewriting or removing.

## 2. Read before upgrading

For each package, read the release notes or changelog for every version between current and target, from the package's own repository or registry page:

- breaking changes, removed or renamed APIs, changed defaults;
- new minimum runtime, compiler or peer dependency versions;
- security fixes (note the advisory ID) and known regressions in the target version;
- a migration guide or codemod for a major version.

Then search the code for each API the notes say changed. If the notes cannot be found, read the diff between the two tags for the parts this project uses.

## 3. Upgrade one step at a time

1. Change one package, or one family released together, per step. Take a major version on its own, never with unrelated upgrades.
2. Use the package manager's command so the manifest and lockfile change together. Do not edit the lockfile by hand.
3. Look at the lockfile diff. Expect the package and its own dependencies; question anything else, especially a new package, a changed registry or source address, or an unrelated package moving.
4. Make the code changes the release notes call for.
5. Run the checks: install from the lockfile as CI does, then type check, lint, test and build. For a runtime dependency, also start the app and exercise a path that uses it.
6. Regenerate anything derived from the dependency list (license notices, vendored copies, generated types) with the project's own script.
7. Record the step before starting the next, as its own commit if the project allows, so a bad upgrade can be undone alone.

## 4. When a step fails

Read the error against the release notes first. Fix the calling code if the change is documented. If it is a regression in the new version, stop at the last good version, pin it, and say why with a link to the upstream issue. Do not stack more upgrades on a failing one.

## Do not

- Do not upgrade everything in one command and fix what breaks.
- Do not delete the lockfile and regenerate it; that upgrades every transitive package at once.
- Do not add a package, replace one with a fork, or change a registry without saying so and saying why.
- Do not silence a new warning, type error or failing test to get a green run.
- Do not allow install scripts for a package that did not run them before without checking what they do.
- Do not take a version published in the last few days for anything other than an urgent security fix, unless the project's policy says otherwise.

## Report

For each package: from and to versions, why (feature, fix, advisory ID), what the notes said that mattered here, the code you changed, and the checks you ran with results. List what you held back and why, and anything already failing before you started.
