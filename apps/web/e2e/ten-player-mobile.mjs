// 10-player browser check: five of the ten contexts are 360x780 phones.
// Verifies the mobile round table keeps all 10 seats, the trick and the hand on the first screen,
// then saves a screenshot.
// Run: NODE_PATH=/opt/npm-tools/node_modules node apps/web/e2e/ten-player-mobile.mjs
// Expects server on :8080 and web dev server on :5173.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const BASE = process.env.BASE_URL ?? 'http://127.0.0.1:5173';
const SHOTS = process.env.SHOTS_DIR ?? '/tmp/shots';
const SHOT_PATH = `${SHOTS}/table-10p-mobile.png`;
const MOBILE = { width: 360, height: 780 };
const DESKTOP = { width: 1280, height: 800 };
const MAX_ITER = 1500;
mkdirSync(SHOTS, { recursive: true });

const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const consoleErrors = [];

async function newPlayer(browser, label, viewport) {
  const context = await browser.newContext({ viewport });
  const page = await context.newPage();
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(`[${label}] ${m.text()}`);
  });
  page.on('pageerror', (e) => consoleErrors.push(`[${label}] pageerror: ${e.message}`));
  return { label, page, context, viewport };
}

async function joinWithName(p, name) {
  await p.page.locator('#player-name').fill(name);
  await p.page.getByRole('button', { name: 'Join table' }).click();
}

async function isMyTurn(p) {
  const txt = await p.page.getByTestId('turn-label').textContent().catch(() => null);
  return !!txt && txt.startsWith('Your turn');
}

async function playOne(p) {
  const page = p.page;
  // The sound bar is collapsed by default: open it with Change/Pick if FAHHH is not showing.
  const bar = page.getByTestId('sound-bar');
  if (await bar.isVisible().catch(() => false)) {
    const fahhh = bar.getByRole('button', { name: 'FAHHH' });
    if (!(await fahhh.isVisible().catch(() => false))) {
      await bar.getByRole('button', { name: /Change|Pick/ }).click();
    }
    await fahhh.click();
  }
  const playable = page.locator('[data-testid="hand-card"]:not([disabled])').first();
  await playable.click({ timeout: 5000 });
  await page.getByTestId('play-button').click({ timeout: 5000 });
}

async function firstScreenCheck(p) {
  // Scroll to the top, then measure what a phone user sees without scrolling.
  await p.page.evaluate(() => window.scrollTo(0, 0));
  const trick = await p.page.getByTestId('trick-area').boundingBox();
  const hand = await p.page.getByTestId('hand-card').first().boundingBox();
  const seats = await p.page.getByTestId('seat').evaluateAll((els) =>
    els.map((el) => {
      const r = el.getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height };
    }),
  );
  return { trick, hand, seats, viewportW: p.viewport.width, viewportH: p.viewport.height };
}

async function main() {
  const browser = await chromium.launch();
  const players = [];
  try {
    const host = await newPlayer(browser, 'Host', DESKTOP);
    players.push(host);
    await host.page.goto(BASE);
    await host.page.getByTestId('create-room').click();
    await host.page.waitForURL(/\/r\/[A-Z0-9]{6}$/, { timeout: 10000 });
    const code = new URL(host.page.url()).pathname.split('/').pop();
    log('room code', code);
    await joinWithName(host, 'Host');
    await host.page.getByTestId('room-code').waitFor({ timeout: 10000 });

    for (let i = 1; i <= 9; i++) {
      // Guests 1,3,5,7,9 are phones; the rest are desktops. 5 of the 10 contexts are 360x780.
      const viewport = i % 2 === 1 ? MOBILE : DESKTOP;
      const p = await newPlayer(browser, `P${i}`, viewport);
      players.push(p);
      await p.page.goto(`${BASE}/r/${code}`);
      await joinWithName(p, `Player${i}`);
    }
    const mobiles = players.filter((p) => p.viewport === MOBILE);
    log(`mobile contexts: ${mobiles.length}, total: ${players.length}`);

    await host.page.getByText('10 / 10').waitFor({ timeout: 20000 });
    log('all 10 joined');

    await host.page.getByTestId('start-game').click();
    for (const p of players) {
      await p.page.getByTestId('hand-card').first().waitFor({ timeout: 15000 });
    }
    log('game started; all 10 hands visible');

    // Play until a phone still holding cards sees a trick on the table, then check its first screen.
    let shot = null;
    let phone = null;
    let iter = 0;
    for (; iter < MAX_ITER && !shot; iter++) {
      let acted = false;
      for (const p of players) {
        if (await isMyTurn(p)) {
          await playOne(p);
          acted = true;
          await p.page.waitForTimeout(120);
        }
      }
      if (!acted) await host.page.waitForTimeout(150);
      if (iter < 4) continue;
      for (const m of mobiles) {
        const inGame = (await m.page.getByTestId('hand-card').count()) > 0;
        const trickCards = await m.page.getByTestId('trick-area').getByTestId('trick-card').count();
        // Skip frames covered by the THULLA! banner so the trick is readable in the shot.
        const banner = await m.page.getByText('THULLA!').isVisible().catch(() => false);
        if (inGame && trickCards >= 2 && !banner) {
          phone = m;
          shot = await firstScreenCheck(m);
          await m.page.screenshot({ path: SHOT_PATH, fullPage: false });
          log('screenshot saved', SHOT_PATH, phone.label, JSON.stringify(shot));
          break;
        }
      }
    }
    if (!shot) throw new Error(`no mid-trick state reached on phone after ${iter} iterations`);

    const problems = [];
    if (shot.seats.length !== 10) problems.push(`expected 10 seats, saw ${shot.seats.length}`);
    const clipped = shot.seats.filter((s) => s.x < 0 || s.x + s.w > shot.viewportW || s.y < 0 || s.y + s.h > shot.viewportH);
    if (clipped.length) problems.push(`seats off screen: ${JSON.stringify(clipped)}`);
    if (!shot.trick || shot.trick.y < 0 || shot.trick.y + shot.trick.height > shot.viewportH) {
      problems.push(`trick not fully on first screen: ${JSON.stringify(shot.trick)}`);
    }
    if (!shot.hand || shot.hand.y < 0 || shot.hand.y >= shot.viewportH) {
      problems.push(`hand not visible on first screen: ${JSON.stringify(shot.hand)}`);
    }
    writeFileSync(
      `${SHOTS}/table-10p-summary.json`,
      JSON.stringify({ code, iterations: iter, shot, problems, consoleErrors }, null, 2),
    );
    if (problems.length) throw new Error(problems.join('; '));
    log('console errors:', consoleErrors.length);
    for (const e of consoleErrors.slice(0, 20)) log('  ', e);
    log('10P MOBILE PASS');
  } catch (e) {
    log('10P MOBILE FAIL:', e.message);
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
  process.exit(process.exitCode ?? 0);
}

main();
