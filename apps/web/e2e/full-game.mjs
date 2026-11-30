// Full-game browser e2e for Thulla. Plain Node script (no @playwright/test in the repo).
// Run: NODE_PATH=/opt/npm-tools/node_modules node apps/web/e2e/full-game.mjs
// Expects server on :8080 and web dev server on :5173 (see README / justfile).
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const BASE = process.env.BASE_URL ?? 'http://127.0.0.1:5173';
const SHOTS = process.env.SHOTS_DIR ?? '/tmp/shots';
const MAX_ITER = 600;
const REFRESH_AT_ITER = Number(process.env.REFRESH_AT_ITER ?? 6);
mkdirSync(SHOTS, { recursive: true });

const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const fail = (msg) => {
  throw new Error(msg);
};

const consoleErrors = [];

async function newPlayer(browser, label, viewport) {
  const context = await browser.newContext({ viewport });
  const page = await context.newPage();
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(`[${label}] ${m.text()}`);
  });
  page.on('pageerror', (e) => consoleErrors.push(`[${label}] pageerror: ${e.message}`));
  return { label, page, context };
}

async function joinWithName(p, name) {
  await p.page.locator('#player-name').fill(name);
  await p.page.getByRole('button', { name: 'Join table' }).click();
}

async function isResults(p) {
  return p.page.getByTestId('results').isVisible().catch(() => false);
}

async function isMyTurn(p) {
  const txt = await p.page.getByTestId('turn-label').textContent().catch(() => null);
  return !!txt && txt.startsWith('Your turn');
}

async function handCards(p) {
  const cards = p.page.getByTestId('hand-card');
  const n = await cards.count();
  const out = [];
  for (let i = 0; i < n; i++) {
    const c = cards.nth(i);
    out.push({
      label: await c.getAttribute('aria-label'),
      enabled: await c.isEnabled(),
    });
  }
  return out;
}

async function playOne(p) {
  const page = p.page;
  // Off-suit play: the sound bar appears. Pick FAHHH before playing.
  // The sound bar is collapsed by default: open it with Change/Pick if FAHHH is not showing.
  const bar = page.getByTestId('sound-bar');
  if (await bar.isVisible().catch(() => false)) {
    const fahhh = bar.getByRole('button', { name: 'FAHHH' });
    if (!(await fahhh.isVisible().catch(() => false))) {
      await bar.getByRole('button', { name: /Change|Pick/ }).click();
    }
    await fahhh.click();
    log(`  ${p.label} picked FAHHH (thulla)`);
  }
  const playable = page.locator('[data-testid="hand-card"]:not([disabled])').first();
  await playable.click({ timeout: 5000 });
  await page.getByTestId('play-button').click({ timeout: 5000 });
}

async function main() {
  const browser = await chromium.launch();
  const players = [];
  try {
    // --- Host (desktop) ---
    const host = await newPlayer(browser, 'Host', { width: 1280, height: 800 });
    players.push(host);
    await host.page.goto(BASE);
    await host.page.waitForSelector('[data-testid="create-room"]');
    await host.page.screenshot({ path: `${SHOTS}/home.png`, fullPage: true });
    await host.page.getByTestId('create-room').click();
    await host.page.waitForURL(/\/r\/[A-Z0-9]{6}$/, { timeout: 10000 });
    const code = new URL(host.page.url()).pathname.split('/').pop();
    log('room code', code);
    await joinWithName(host, 'Rahul');
    await host.page.getByTestId('room-code').waitFor({ timeout: 10000 });

    // --- Guests ---
    const guests = [
      { name: 'Ali', viewport: { width: 1280, height: 800 } },
      { name: 'Sara', viewport: { width: 1024, height: 768 } },
      { name: 'Bilal', viewport: { width: 390, height: 844 } }, // mobile
    ];
    for (const g of guests) {
      const p = await newPlayer(browser, g.name, g.viewport);
      players.push(p);
      await p.page.goto(`${BASE}/r/${code}`);
      await joinWithName(p, g.name);
    }

    // Wait for everyone to appear in the host lobby.
    await host.page.getByText('4 / 10').waitFor({ timeout: 15000 });
    for (const p of players.slice(1)) {
      await p.page.getByText('Waiting for the host to start the game').waitFor({ timeout: 10000 });
    }
    await host.page.screenshot({ path: `${SHOTS}/lobby-host.png`, fullPage: true });
    log('all 4 joined; lobby ok');

    // --- Start ---
    await host.page.getByTestId('start-game').click();
    for (const p of players) {
      await p.page.getByTestId('hand-card').first().waitFor({ timeout: 10000 });
    }
    log('game started; all hands visible');

    // --- Game loop ---
    let thullaShot = false;
    let midShot = false;
    let refreshed = false;
    let iter = 0;
    let finished = false;
    for (; iter < MAX_ITER && !finished; iter++) {
      // Refresh test: reload one non-host player mid-game, verify same seat and hand.
      if (!refreshed && iter >= REFRESH_AT_ITER) {
        const ali = players.find((p) => p.label === 'Ali');
        if ((await handCards(ali)).length > 0 && !(await isResults(ali))) {
          const before = await handCards(ali);
          const turnBefore = await ali.page.getByTestId('turn-label').textContent();
          await ali.page.reload();
          await ali.page.getByTestId('hand-card').first().waitFor({ timeout: 15000 });
          await ali.page.waitForTimeout(500);
          const after = await handCards(ali);
          const nameForm = await ali.page.locator('#player-name').count();
          const same = JSON.stringify(before.map((c) => c.label)) === JSON.stringify(after.map((c) => c.label));
          refreshed = { same, before: before.length, after: after.length, nameFormShown: nameForm > 0, turnBefore, turnAfter: await ali.page.getByTestId('turn-label').textContent() };
          log('REFRESH TEST', JSON.stringify(refreshed));
          if (!same || nameForm > 0) fail(`refresh test failed: ${JSON.stringify(refreshed)}`);
        }
      }

      // Mid-game table screenshot on the mobile player.
      const bilal = players.find((p) => p.label === 'Bilal');
      if (!midShot && iter >= 10 && !(await isResults(bilal))) {
        await bilal.page.screenshot({ path: `${SHOTS}/table-mid-game-mobile.png`, fullPage: true });
        midShot = true;
        log('mid-game mobile screenshot taken');
      }

      let acted = false;
      for (const p of players) {
        if (await isResults(p)) continue;
        if (!thullaShot && (await p.page.getByText('THULLA!').isVisible().catch(() => false))) {
          await p.page.screenshot({ path: `${SHOTS}/thulla-banner.png` });
          thullaShot = true;
          log(`  thulla banner captured on ${p.label}`);
        }
        if (await isMyTurn(p)) {
          await playOne(p);
          acted = true;
          log(`iter ${iter}: ${p.label} played`);
          await p.page.waitForTimeout(150);
        }
      }
      if (!acted) await host.page.waitForTimeout(200);

      // Done when every page shows results.
      let all = true;
      for (const p of players) {
        if (!(await isResults(p))) all = false;
      }
      if (all) finished = true;
    }

    if (!finished) fail(`results not shown on all pages after ${iter} iterations`);
    log(`results on all pages after ${iter} iterations`);

    // Bhabhi assertion on the host page (and all others).
    for (const p of players) {
      const r = p.page.getByTestId('results');
      const bhabhi = await r.getByText('Bhabhi', { exact: true }).count();
      if (bhabhi < 1) fail(`${p.label}: no Bhabhi badge in results`);
    }
    log('Bhabhi badge present on all pages');

    const resultsPlayer = players.find((p) => p.label === 'Bilal');
    await resultsPlayer.page.screenshot({ path: `${SHOTS}/results-mobile.png`, fullPage: true });
    await host.page.screenshot({ path: `${SHOTS}/results.png`, fullPage: true });
    log('screenshots written to', SHOTS);

    if (!thullaShot) log('NOTE: no thulla happened during this game, banner not captured');
    writeFileSync(`${SHOTS}/e2e-summary.json`, JSON.stringify({ code, iterations: iter, refreshed, thullaCaptured: thullaShot, consoleErrors }, null, 2));
    log('console errors:', consoleErrors.length);
    for (const e of consoleErrors.slice(0, 20)) log('  ', e);
    log('E2E PASS');
  } catch (e) {
    log('E2E FAIL:', e.message);
    for (const p of players) await p.page.screenshot({ path: `${SHOTS}/fail-${p.label}.png`, fullPage: true }).catch(() => {});
    writeFileSync(`${SHOTS}/e2e-summary.json`, JSON.stringify({ error: e.message, consoleErrors }, null, 2));
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
  process.exit(process.exitCode ?? 0);
}

main();
