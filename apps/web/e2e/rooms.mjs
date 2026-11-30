// Room lifecycle browser e2e for Thulla (UI side of docs/EDGE_CASES.md). Plain Node script.
// Run: NODE_PATH=$S/pw/node_modules NODE_OPTIONS="--import $S/chrome-preload.mjs" node apps/web/e2e/rooms.mjs
// Expects server on :8080 and web dev server on :5173 (see README / justfile).
// UI texts come from the rooms contract (section 10). Labels not pinned by the contract
// (lock toggle, kick button) are matched loosely with regexes.
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const BASE = process.env.BASE_URL ?? 'http://127.0.0.1:5173';
const TOAST_WAIT = 4000; // toasts last 2.5 s

const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const fail = (msg) => {
  throw new Error(msg);
};
const consoleErrors = [];

async function newPlayer(browser, label, viewport = { width: 1280, height: 800 }) {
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

async function createRoom(p) {
  await p.page.goto(BASE);
  await p.page.getByTestId('create-room').click();
  await p.page.waitForURL(/\/r\/[A-Z0-9]{6}$/, { timeout: 10000 });
  return new URL(p.page.url()).pathname.split('/').pop();
}

async function openRoom(p, code) {
  await p.page.goto(`${BASE}/r/${code}`);
}

async function expectText(p, text, timeout = TOAST_WAIT) {
  await p.page.getByText(text).first().waitFor({ timeout });
}

async function scenarioLeaveLobby(browser) {
  const host = await newPlayer(browser, 'Host');
  const guest = await newPlayer(browser, 'Guest');
  try {
    const code = await createRoom(host);
    await joinWithName(host, 'Rahul');
    await host.page.getByTestId('room-code').waitFor({ timeout: 10000 });

    await openRoom(guest, code);
    await joinWithName(guest, 'Ali');
    await expectText(host, 'Ali joined');

    // Leave: header button, confirm dialog, then Home.
    await guest.page.getByRole('button', { name: 'Leave', exact: true }).click();
    await guest.page.getByRole('dialog').getByRole('button', { name: 'Leave', exact: true }).click();
    await guest.page.getByTestId('create-room').waitFor({ timeout: 10000 });
    await expectText(host, 'Ali left');
    log('leave in lobby: Home shown, host sees "Ali left"');
  } finally {
    await host.context.close();
    await guest.context.close();
  }
}

async function scenarioLockBlocksNewContext(browser) {
  const host = await newPlayer(browser, 'Host');
  const guest = await newPlayer(browser, 'Guest');
  const outsider = await newPlayer(browser, 'Outsider');
  try {
    const code = await createRoom(host);
    await joinWithName(host, 'Rahul');
    await host.page.getByTestId('room-code').waitFor({ timeout: 10000 });
    await openRoom(guest, code);
    await joinWithName(guest, 'Ali');
    await expectText(host, 'Ali joined');

    await host.page.getByRole('button', { name: /lock/i }).first().click();
    await openRoom(outsider, code);
    await joinWithName(outsider, 'Outsider'); // the lock error arrives after a join attempt
    await outsider.page.getByRole('heading', { name: 'This room is locked' }).waitFor({ timeout: 10000 });
    log('lock: new context sees "This room is locked"');
  } finally {
    await host.context.close();
    await guest.context.close();
    await outsider.context.close();
  }
}

async function scenarioKickedSeesMessage(browser) {
  const host = await newPlayer(browser, 'Host');
  const guest = await newPlayer(browser, 'Guest');
  try {
    const code = await createRoom(host);
    await joinWithName(host, 'Rahul');
    await host.page.getByTestId('room-code').waitFor({ timeout: 10000 });
    await openRoom(guest, code);
    await joinWithName(guest, 'Ali');
    await expectText(host, 'Ali joined');

    await host.page.getByRole('button', { name: /kick|remove/i }).first().click();
    await guest.page.getByText('You were removed from this room').waitFor({ timeout: 10000 });
    log('kick: guest sees "You were removed from this room"');
  } finally {
    await host.context.close();
    await guest.context.close();
  }
}

async function scenarioCreateElsewhereLeavesOldRoom(browser) {
  const a = await newPlayer(browser, 'HostA');
  const b = await newPlayer(browser, 'PlayerA');
  try {
    const codeA = await createRoom(a);
    await joinWithName(a, 'Rahul');
    await a.page.getByTestId('room-code').waitFor({ timeout: 10000 });
    await openRoom(b, codeA);
    await joinWithName(b, 'Ali');
    await expectText(a, 'Ali joined');

    // Ali creates a new room from Home: the old room must see "Ali left".
    await b.page.goto(BASE);
    await b.page.getByTestId('create-room').click();
    await b.page.waitForURL(/\/r\/[A-Z0-9]{6}$/, { timeout: 10000 });
    await expectText(a, 'Ali left');
    log('moving rooms: old room sees "Ali left"');
  } finally {
    await a.context.close();
    await b.context.close();
  }
}

async function scenarioMidGameLeaveLabel(browser) {
  const players = [];
  try {
    const host = await newPlayer(browser, 'Host');
    players.push(host);
    const code = await createRoom(host);
    await joinWithName(host, 'Rahul');
    await host.page.getByTestId('room-code').waitFor({ timeout: 10000 });
    for (const name of ['Ali', 'Sara']) {
      const p = await newPlayer(browser, name);
      players.push(p);
      await openRoom(p, code);
      await joinWithName(p, name);
    }
    await host.page.getByText('3 / 10').waitFor({ timeout: 15000 });
    await host.page.getByRole('button', { name: /start/i }).first().click();
    await host.page.getByTestId('turn-label').waitFor({ timeout: 10000 });

    const sara = players[2];
    await sara.page.getByRole('button', { name: 'Leave', exact: true }).click();
    await sara.page.getByRole('dialog').getByRole('button', { name: 'Leave', exact: true }).click();
    await host.page.getByText('Left', { exact: true }).first().waitFor({ timeout: 10000 });
    log('mid-game leave: "Left" label shown on Sara\'s seat for others');
  } finally {
    for (const p of players) await p.context.close();
  }
}

const scenarios = [
  ['leave in lobby shows toast and Home', scenarioLeaveLobby],
  ['locked room shows friendly error to new visitors', scenarioLockBlocksNewContext],
  ['kicked player sees removal message', scenarioKickedSeesMessage],
  ['creating a new room removes you from the old one', scenarioCreateElsewhereLeavesOldRoom],
  ['mid-game leave shows Left label on the seat', scenarioMidGameLeaveLabel],
];

async function main() {
  const browser = await chromium.launch();
  let failures = 0;
  try {
    for (const [name, fn] of scenarios.filter(([n]) => !process.env.ONLY || n.includes(process.env.ONLY))) {
      try {
        // The server allows 5 room creations per IP per minute; each scenario waits out the window.
        await new Promise((r) => setTimeout(r, 61000));
        await fn(browser);
        log(`PASS ${name}`);
      } catch (e) {
        failures++;
        log(`FAIL ${name}: ${e.message}`);
      }
    }
  } finally {
    await browser.close();
  }
  log('console errors:', consoleErrors.length);
  for (const e of consoleErrors.slice(0, 20)) log('  ', e);
  if (failures) {
    log(`ROOMS E2E FAIL (${failures} scenario(s))`);
    process.exitCode = 1;
  } else {
    log('ROOMS E2E PASS');
  }
  process.exit(process.exitCode ?? 0);
}

main();
