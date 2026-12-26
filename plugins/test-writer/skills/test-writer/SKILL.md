---
name: test-writer
description: Use when asked to write, add or improve tests, when a change adds or alters behavior that no test covers, or when a bug fix needs a regression test, to write focused tests in the project's existing framework and style and show that each one can fail.
---

# Test writer

A useful test fails when the behavior breaks and at no other time. Write the fewest tests that pin the behavior down.

## 1. Learn how this project tests

1. Find the test command in the contributor guide, the package scripts or CI. Find how to run one file or one test by name.
2. Read two or three existing tests near the code: where they live, how files and cases are named, which helpers, fixtures and builders they use, how they fake time, network and storage.
3. Use what is there. Do not add a test framework, an assertion library or a mocking library.

## 2. Decide what to test

1. Read the code under test and list its behaviors from the caller's side: for these inputs and this state, this result or this effect.
2. Cover, in this order: the main path; each branch that changes the result; boundaries (empty, one, many, the limit and one past it); each documented error; anything a past bug touched.
3. Test at the lowest level that shows the behavior. Use a wider test only for behavior that exists between parts.
4. Skip what cannot break on its own: getters, constants, the framework and third-party code.

## 3. Write

1. One behavior per test. Name it as a sentence about the behavior (`rejects an expired token`), in the project's naming style.
2. Arrange, act, assert, in that order, with the values that matter visible in the test. Hide only setup that is noise.
3. Assert on results a caller can see: return values, emitted events, stored data, rendered text. Not on private fields or which internal function was called.
4. Replace only what is slow, random or outside the process: clock, network, file system, other services. Keep the code under test real.
5. Make each test independent: no shared mutable state, no dependence on order, no real time, no fixed ports, nothing left behind on disk.
6. Assert the exact value. Prefer an explicit expected value over a snapshot nobody will read.

## 4. Prove each test can fail

1. Run the new tests and see them pass.
2. Break the behavior on purpose (invert the condition, return early, remove the fix), see the test fail with a message that names the problem, then restore the code. A test you have never seen fail proves nothing.
3. Run the file several times and alongside its neighbours to catch order dependence and flakiness.
4. Run the project's formatter and linter on the test files.

## Do not

- Do not change the code under test to make a test pass, unless you found a real bug; then say so.
- Do not weaken, skip or delete an existing test to get a green run.
- Do not copy the implementation into the assertion. Compute the expected value by hand.
- Do not write tests whose only purpose is a coverage number.
- Do not use sleeps to wait for something. Wait for the condition or control the clock.
- Do not put strings that look like real keys, tokens or personal data in fixtures.

## Report

List the behaviors now covered, the command that runs the tests and its result, how you saw each test fail, and behavior you left untested with the reason.
