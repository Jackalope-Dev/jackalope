---
name: bug-hunt
description: Use when something is broken, failing, flaky or behaving unexpectedly (a bug report, a stack trace, a failing test, "it worked yesterday"), to reproduce it, find the cause, fix that cause and add a regression test. Use it before changing any code in response to a bug.
---

# Bug hunt

Do the four stages in order. Changing code before you can make the bug happen on demand is guessing.

## 1. Reproduce

1. Write down the report as three lines: what was done, what happened, what should have happened. Ask for whichever is missing.
2. Make it happen yourself with the smallest steps you can: a command, a request, or better, a failing test.
3. Record the exact error text, the versions involved and the input that triggers it.
4. If it will not reproduce, say so and say what you tried. Then narrow the difference between your setup and theirs: data, configuration, platform, timing, version. Do not fix a bug you have not seen.

For a flaky failure, find how to make it fail often before anything else: run it in a loop, run it alone and with its neighbours, vary the order, load and clock.

## 2. Isolate

1. State one hypothesis that could be proved wrong, then test it with one observation: a log line, a breakpoint, a smaller input. Keep a short list of what each observation ruled out.
2. Halve the search space each time. Remove half the input, half the steps or half the code path, and see whether the bug remains.
3. When it used to work, find the change that broke it: `git log` on the files involved, or `git bisect` with the reproduction as the test.
4. Read the code on the failing path; do not infer it from names. Follow the bad value back to where it first became wrong.
5. Stop when you can say "this happens because X", and X explains every symptom in the report, including the odd ones.

## 3. Fix

1. Fix the cause, where the value first goes wrong, not the place where the damage shows.
2. Keep the change as small as the cause allows. No refactoring, renaming or clean-up in the same change.
3. Search for the same mistake elsewhere (same pattern, same helper, copied code) and fix or list each instance.
4. Remove every temporary log line, skip and debugging edit.

## 4. Prove it

1. Add a test that fails without the fix and passes with it. Run it both ways and say that you did.
2. Run the original reproduction again, exactly as first recorded.
3. Run the surrounding tests and the project's checks for the files you changed.

## Do not

- Do not silence the symptom: no swallowed exception, widened type, added retry, raised timeout or special case for the failing input unless that is the cause.
- Do not weaken, skip or delete the test that exposed the bug.
- Do not change several things at once and keep whichever set made the error go away.
- Do not say "fixed" when the reproduction was never observed failing and then passing.

## Report

Give the cause in one or two sentences, the fix, the test that guards it, the other places you checked for the same mistake, and anything still unexplained.
