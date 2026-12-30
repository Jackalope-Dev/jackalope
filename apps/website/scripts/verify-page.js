async function _verifyPage(page) {
  const assert = (condition, message) => {
    if (!condition) throw new Error(message);
  };
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(await page.evaluate(() => location.origin));
  await page.evaluate(() => document.fonts.ready);
  assert(
    await page.evaluate(
      () => document.documentElement.style.getPropertyValue('--accent-h') === '258',
    ),
    'Default Jackalope Violet theme',
  );
  assert(
    (await page.locator('.landing-kicker, .hero-edition, .echo-caption').count()) === 0,
    'No redundant eyebrow labels',
  );
  assert(
    (await page.locator('.lp-final').getByRole('textbox', { name: 'Email address' }).count()) === 1,
    'Signup form beside the final download link',
  );
  const actions = page.locator('.lp-actions');
  assert(
    (await actions.getByRole('link', { name: 'Download Jackalope' }).getAttribute('href')) ===
      '/download/',
    'Download is the main hero action',
  );
  assert(
    (await actions.getByRole('link', { name: 'View source' }).getAttribute('href'))?.startsWith(
      'https://github.com/',
    ),
    'Source link beside download',
  );
  const xLink = page.getByRole('link', { name: 'Follow on X', exact: true });
  assert(
    (await xLink.getAttribute('href')) === 'https://x.com/JackalopeDotDev',
    'Official X profile link',
  );
  assert((await xLink.getAttribute('rel')) === 'me', 'X profile relationship');
  await xLink.focus();
  assert(await xLink.evaluate((link) => link === document.activeElement), 'X link keyboard focus');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  for (const [width, height] of [
    [1440, 1000],
    [1280, 840],
    [960, 640],
    [390, 844],
    [320, 720],
  ]) {
    await page.setViewportSize({ width, height });
    await page.evaluate(() => scrollTo(0, 0));
    assert(
      await page
        .locator('.lp-backdrop')
        .evaluate((element) => element.getAttribute('aria-hidden') === 'true'),
      `Decorative lanes are hidden from assistive technology at ${width}`,
    );
    // The page restarts its choreography when the motion preference changes.
    await page.waitForFunction(() => !('motion' in document.querySelector('.lp').dataset));
    for (const item of await page.locator('.lp-commit, .lp-row').all()) {
      await item.evaluate((el) => el.scrollIntoView({ behavior: 'instant', block: 'center' }));
      const box = await item.boundingBox();
      assert(box.x >= 0 && box.x + box.width <= width, `Complete commit or row at ${width}`);
      assert(
        await item.evaluate((el) => el.scrollWidth <= el.clientWidth),
        `Commit or row text fits at ${width}`,
      );
    }
    for (const id of ['how-it-works', 'features', 'questions', 'review', 'download']) {
      await page.locator(`#${id}`).evaluate((el) => el.scrollIntoView({ behavior: 'instant' }));
      assert(
        await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
        `Overflow at ${width}, ${id}`,
      );
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  const appearance = page.locator('.landing-header .appearance-toggle');
  await appearance.click();
  assert(
    await page.evaluate(() => document.documentElement.style.colorScheme === 'dark'),
    'Dark appearance',
  );
  await appearance.click();
  await page.waitForFunction(() => document.documentElement.style.colorScheme === 'light');
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole('button', { name: 'Open navigation' }).click();
  await page.getByRole('menuitem', { name: 'Product tour' }).waitFor();
  await page.keyboard.press('Escape');
  await page.waitForFunction(
    (button) => document.activeElement === button,
    await page.getByRole('button', { name: 'Open navigation' }).elementHandle(),
  );
  await page.getByText('Do I need an AI subscription?', { exact: true }).focus();
  await page.keyboard.press('Enter');
  assert((await page.locator('#questions details[open]').count()) === 1, 'Keyboard FAQ');
  await page.keyboard.press('Enter');
  const headerWaitlistButton = page
    .locator('.landing-header')
    .getByRole('button', { name: 'Sign up', exact: true });
  // Builds with configured downloads link to the download page instead of offering signup.
  if (await headerWaitlistButton.count()) {
    await headerWaitlistButton.click();
    await page.getByRole('dialog', { name: 'Sign up for Jackalope' }).waitFor();
    await page.keyboard.press('Escape');
    await page.waitForFunction(
      (button) => document.activeElement === button,
      await headerWaitlistButton.elementHandle(),
    );
  } else {
    assert(
      (await page
        .locator('.landing-header')
        .getByRole('link', { name: 'Get Jackalope' })
        .getAttribute('href')) === '/download/',
      'Header download link',
    );
  }
  const terminal = page.getByRole('textbox', { name: 'Message the demo agent' });
  await terminal.fill('!git status');
  await terminal.press('Enter');
  await page.locator('.td-transcript').getByText('On branch main').waitFor();
  await terminal.press('Alt+2');
  await page.waitForFunction(
    () => document.querySelectorAll('.td-tab')[1]?.getAttribute('aria-current') === 'true',
  );
  const merge = page.getByRole('button', { name: 'Merge Fix the flaky cart test' });
  await merge.focus();
  await page.keyboard.press('Enter');
  assert((await merge.getAttribute('aria-pressed')) === 'true', 'Keyboard merge');
  assert(
    (await page.locator('.lp-queue-status').textContent()).startsWith('1 of 7 merged'),
    'Merge status is announced',
  );
  // With reduced motion a merged row's dot lands on main at once, beside main's label.
  await page.waitForFunction(() => {
    const label = document.querySelector('.lp-main-label').getBoundingClientRect();
    const dot = document.querySelector('.lp-row[data-merged] .lp-dot').getBoundingClientRect();
    return Math.abs(dot.left + dot.width / 2 - label.left) < 40;
  });
  await page.keyboard.press('Enter');
  assert((await merge.getAttribute('aria-pressed')) === 'false', 'A merge can be undone');
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.reload();
  await page.setViewportSize({ width: 1280, height: 840 });
  await page.locator('#how-it-works').evaluate((el) => el.scrollIntoView({ behavior: 'instant' }));
  await page.waitForFunction(() => document.querySelector('.lp-commit.is-lit'));
  await page.locator('#download').evaluate((el) => el.scrollIntoView({ behavior: 'instant' }));
  await page.waitForFunction(() =>
    [...document.querySelectorAll('.lp-commit')].every((commit) =>
      commit.classList.contains('is-lit'),
    ),
  );
  assert(errors.length === 0, errors.join('\n'));
  return {
    viewports: 5,
    keyboard: true,
    appearance: true,
    reducedMotion: true,
    scrollStory: true,
    terminalDemo: true,
    errors,
  };
}
