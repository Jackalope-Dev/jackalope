---
name: verify-in-browser
description: Use after changing anything a person sees in a web page, to check it in a real browser and capture the result.
---

# Verify in the browser

A passing build does not show that a page works. Check the change where a person meets it.

These steps use Jackalope's browser tools (`browser_navigate`, `browser_snapshot`, `browser_interact`, `browser_configure`, `browser_inspect`, `browser_screenshot`). With another browser tool, do the same steps with its equivalents. If no browser tool is available, say so instead of reporting the page as verified.

## Steps

1. Start the project's own development server if it is not running, and note its address.
2. Open the page with `browser_navigate`, then read it with `browser_snapshot`. Take a new snapshot after every navigation or page change before using element references.
3. Exercise the change the way a person would: click, type and submit with `browser_interact`. Wait for the text that shows it worked, using a text wait and not a fixed delay.
4. Read `browser_inspect` for console messages and page errors. A new error is a failure even when the page looks right.
5. Check the states people reach: empty, loading, error, a long name, a narrow window. Set the width and the light or dark preference with `browser_configure`.
6. Run `browser_inspect` with `kind: "accessibility"` on the changed area and fix any violation it reports.
7. Capture the result with `browser_screenshot`, and look at the image: alignment, spacing, clipped text and contrast.

## Report

Say which pages and states you opened, what you did, what you saw, and attach the screenshots. List anything you could not reach, such as a page behind a sign-in.
