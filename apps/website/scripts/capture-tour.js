async function _captureTour(page) {
  const light = await page.evaluate(() => document.documentElement.style.colorScheme === 'light');
  const imagePath = (name) => `apps/website/public/media/${name}${light ? '-light' : ''}.png`;
  // Prompts to connect an account and notification previews are transient; keep them out
  // of the stills.
  const quiet = async () => {
    // Development servers label the title bar; published stills show the product name.
    await page.evaluate(() => {
      for (const label of document.querySelectorAll('.app-titlebar-label span'))
        label.textContent = 'Jackalope';
    });
    for (const name of ['Not now', 'Dismiss notification preview']) {
      const button = page.getByRole('button', { name, exact: true }).first();
      if (await button.isVisible()) await button.click();
    }
    await page.waitForTimeout(600);
  };
  await page
    .getByRole('button', { name: /^Inbox/ })
    .first()
    .click();
  await page.waitForTimeout(1500);
  await quiet();
  await page.screenshot({ path: imagePath('inbox') });
  await page.getByRole('button', { name: 'Projects', exact: true }).click();
  await page
    .getByRole('button', { name: /^All work/ })
    .first()
    .click();
  await page.getByRole('button', { name: 'Board', exact: true }).click();
  await page.waitForTimeout(1500);
  await quiet();
  await page.screenshot({ path: imagePath('tasks') });
  await page.getByText('Improve the search experience').first().click();
  await page.getByRole('tab', { name: 'Review', exact: true }).click();
  await page.waitForTimeout(2500);
  await quiet();
  await page.screenshot({ path: imagePath('review') });
}
