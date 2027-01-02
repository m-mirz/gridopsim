import { expect, test, type Page } from '@playwright/test';

/** Where a substation's mark is, on the page. */
async function at(page: Page, name: string): Promise<[number, number]> {
  const box = await page.getByRole('button', { name }).locator('svg').boundingBox();
  if (!box) throw new Error(`${name} is not on the map`);
  return [box.x + box.width / 2, box.y + box.height / 2];
}

async function drag(page: Page, from: [number, number], to: [number, number]) {
  await page.mouse.move(...from);
  await page.mouse.down();
  await page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 });
  await page.mouse.move(...to, { steps: 4 });
  await page.mouse.up();
}

const connect = async (page: Page, from: string, to: string) => drag(page, await at(page, from), await at(page, to));

test.beforeEach(async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.goto('./');
  await expect(page.getByRole('button', { name: 'Port Meridian' }).locator('svg')).toBeVisible();
  expect(errors).toEqual([]);
});

test('the substations appear where they stay', async ({ page }) => {
  await page.addInitScript(() => {
    const places = new Set<string>();
    Object.assign(window, { places });
    new MutationObserver(() => {
      const site = document.querySelector<HTMLElement>('.site');
      if (site) places.add(site.style.transform);
    }).observe(document, { childList: true, subtree: true, attributes: true });
  });
  await page.reload();
  await at(page, 'Port Meridian');
  await page.waitForTimeout(300);
  const places = await page.evaluate(() => [...(window as unknown as { places: Set<string> }).places]);
  expect(places).toHaveLength(1);
});

test('connecting everyone starts the plant, and the clock burns the gas', async ({ page }) => {
  await expect(page.getByText('wants up to 61 MW')).toBeVisible();
  await connect(page, 'Port Meridian', 'Eastvale');
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  await expect(page.getByText('Eastvale is connected')).toBeVisible();
  await connect(page, 'Port Meridian', 'Norrholm');
  await expect(page.getByText('38 of 38 MW')).toBeVisible();
  await expect(page.getByTestId('balance')).toContainText('63.1 MW');

  await expect(page.getByTestId('gas')).toContainText('95.0 GWh');
  await expect(page.getByTestId('gas')).toContainText('GWh left on 1 Oct');
  await page.getByRole('button', { name: '16×' }).click();
  await expect(page.getByTestId('gas')).toContainText('94.');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Pause' }).click();
  // A tick on its way when the pause was asked for still counts.
  await page.waitForTimeout(200);
  const date = await page.getByTestId('date').textContent();
  await page.waitForTimeout(300);
  expect(await page.getByTestId('date').textContent()).toBe(date);
});

test('load that the grid cannot carry is shed, and the game says why', async ({ page }) => {
  test.setTimeout(120_000);
  await connect(page, 'Port Meridian', 'Eastvale');
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  await connect(page, 'Eastvale', 'Norrholm');
  await expect(page.getByText('38 of 38 MW')).toBeVisible();
  // It can on an October night, but not on the first evening of December.
  await page.getByRole('button', { name: '16×' }).click();
  const shed = page.getByText('Norrholm Smelter is partly cut off: undervoltage').first();
  await expect(shed).toBeVisible({ timeout: 90_000 });
  // A second circuit holds the voltage up, also on the evenings after.
  await connect(page, 'Port Meridian', 'Eastvale');
  await expect(page.getByText('Norrholm Smelter has full supply again').first()).toBeVisible();
});

test('a line can bend, take back a bend, and be given up', async ({ page }) => {
  const [plant, town] = [await at(page, 'Port Meridian'), await at(page, 'Eastvale')];
  const bend: [number, number] = [(plant[0] + town[0]) / 2 + 60, (plant[1] + town[1]) / 2];
  await page.getByRole('button', { name: '110 kV line' }).click();
  await page.mouse.click(...plant);
  await page.mouse.move(...town);
  const quote = page.getByTestId('quote');
  await expect(quote).toContainText('to Eastvale');
  const straight = parseFloat((await quote.textContent()) ?? '');
  await page.mouse.click(...bend);
  await page.mouse.move(...town);
  await expect.poll(async () => parseFloat((await quote.textContent()) ?? '')).toBeGreaterThan(straight + 1);
  await page.keyboard.press('Backspace');
  await expect.poll(async () => parseFloat((await quote.textContent()) ?? '')).toBe(straight);
  await page.keyboard.press('Escape');
  await expect(quote).toBeHidden();

  await page.mouse.click(...plant);
  await page.mouse.click(...bend);
  await page.mouse.click(...town);
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
});

test('a line is selected on the map, switched off and removed', async ({ page }) => {
  await connect(page, 'Port Meridian', 'Eastvale');
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  const [plant, town] = [await at(page, 'Port Meridian'), await at(page, 'Eastvale')];
  await page.mouse.click((plant[0] + town[0]) / 2, (plant[1] + town[1]) / 2);
  const details = page.getByRole('complementary', { name: 'Details' });
  await expect(details).toContainText('Port Meridian – Eastvale');
  await expect(details).toContainText('of 680 A');
  await details.getByRole('button', { name: 'Switch off' }).click();
  await expect(page.getByText('0 of 25 MW')).toBeVisible();
  await details.getByRole('button', { name: 'Switch on' }).click();
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  await details.getByRole('button', { name: 'Remove line' }).click();
  await expect(details).toContainText('Island balance');
});

test('a substation needs land, and carries lines on', async ({ page }) => {
  await page.getByRole('button', { name: 'Substation', exact: true }).click();
  await page.mouse.move(400, 780);
  await expect(page.getByTestId('quote')).toContainText('needs land');
  await page.mouse.click(400, 780);
  await expect(page.getByRole('alert')).toContainText('needs land');

  const [plant, town] = [await at(page, 'Port Meridian'), await at(page, 'Eastvale')];
  await page.mouse.click((plant[0] + town[0]) / 2 - 30, (plant[1] + town[1]) / 2);
  await expect(page.getByRole('button', { name: 'Ashby' }).locator('svg')).toBeVisible();
  await page.keyboard.press('1');
  await connect(page, 'Port Meridian', 'Ashby');
  await connect(page, 'Ashby', 'Eastvale');
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  await page.mouse.click(...(await at(page, 'Ashby')));
  await page.getByRole('button', { name: 'Remove substation and 2 lines' }).click();
  await expect(page.getByText('0 of 25 MW')).toBeVisible();
});

test('the wheel zooms about the pointer, and dragging moves the map', async ({ page }) => {
  const before = await at(page, 'Eastvale');
  await page.mouse.move(...before);
  await page.mouse.wheel(0, -400);
  const [x, y] = await at(page, 'Eastvale');
  expect(Math.hypot(x - before[0], y - before[1])).toBeLessThan(2);
  await drag(page, [before[0] - 120, before[1] + 60], [before[0] - 60, before[1] + 90]);
  const moved = await at(page, 'Eastvale');
  expect(moved[0] - x).toBeCloseTo(60, 0);
  expect(moved[1] - y).toBeCloseTo(30, 0);
});

test('an overload slows the clock, and a second circuit ends it', async ({ page }) => {
  test.setTimeout(150_000);
  await connect(page, 'Port Meridian', 'Norrholm');
  await connect(page, 'Norrholm', 'Eastvale');
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  const fast = page.getByRole('button', { name: '16×' });
  await fast.click();
  await expect(page.getByText('Westhaven wants a connection')).toBeVisible({ timeout: 90_000 });
  await connect(page, 'Norrholm', 'Westhaven');
  // On the first evening with the new town, the line that feeds all three is too small.
  const incident = page.getByRole('region', { name: 'Incident' });
  await expect(incident).toContainText('Port Meridian – Norrholm', { timeout: 30_000 });
  await expect(incident).toContainText('trips in');
  await expect(page.getByRole('button', { name: '1×', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await connect(page, 'Port Meridian', 'Norrholm');
  await expect(incident).toBeHidden();
  await expect(page.getByText('tripped')).toBeHidden();
});

test('a trip stops the clock and says what it did', async ({ page }) => {
  test.setTimeout(200_000);
  await connect(page, 'Port Meridian', 'Norrholm');
  await connect(page, 'Norrholm', 'Eastvale');
  await expect(page.getByText('25 of 25 MW')).toBeVisible();
  const fast = page.getByRole('button', { name: '16×' });
  await fast.click();
  await expect(page.getByText('Westhaven wants a connection')).toBeVisible({ timeout: 90_000 });
  await connect(page, 'Norrholm', 'Westhaven');
  const incident = page.getByRole('region', { name: 'Incident' });
  await expect(incident).toContainText('trips in', { timeout: 30_000 });
  await fast.click();
  await expect(incident).toContainText('tripped at 10', { timeout: 30_000 });
  await expect(incident).toContainText('Without power: ');
  await expect(incident).toContainText('Eastvale');
  await expect(page.getByRole('button', { name: 'Pause' })).toHaveAttribute('aria-pressed', 'true');
  await incident.getByRole('button', { name: 'Switch on' }).click();
  await expect(incident).toContainText('trips in');
  await expect(incident).not.toContainText('Without power');
});
