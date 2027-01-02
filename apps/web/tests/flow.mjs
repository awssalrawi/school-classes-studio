import { chromium } from "playwright";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdir, cp, mkdtemp, chmod, rm } from "node:fs/promises";
import { resolve, join } from "node:path";
import { createServer } from "node:net";

const root = resolve(import.meta.dirname, "../../..");
const work = join(root, "data/work");
await mkdir(work, { recursive: true });
const site = await mkdtemp(join(work, "dashboard-"));
const listener = createServer();
listener.listen(0, "127.0.0.1");
await once(listener, "listening");
const { port } = listener.address();
listener.close();
let browser, server;
try {
  for (const name of ["apps/web/dist", "docs/VIDEO_CRITERIA.md", "pipeline"])
    await cp(join(root, name), join(site, name), { recursive: true });
  await cp(join(import.meta.dirname, "planner.mjs"), join(site, "claude"));
  await chmod(join(site, "claude"), 0o700);
  server = spawn(join(root, "target/debug/school-server"), [], {
    cwd: site,
    env: {
      ...process.env,
      PATH: site + ":" + process.env.PATH,
      PIPELINE_MODE: "stub",
      MINIMAX_API_KEY: "fixture",
      SERVER_PORT: String(port),
      STORAGE_ROOT: "data",
    },
    stdio: ["ignore", "pipe", "inherit"],
  });
  await Promise.race([
    once(server.stdout, "data"),
    once(server, "exit").then(() => {
      throw Error("Server exited");
    }),
  ]);
  browser = await chromium.launch({ channel: "chrome" });
  const page = await browser.newPage();
  const faults = [];
  page.on("pageerror", (e) => faults.push(e));
  let loads = 0;
  page.on("load", () => loads++);
  const button = (name) => page.getByRole("button", { name, exact: true }).first();
  const click = (name) => button(name).click();
  const link = (name) => page.getByRole("link", { name, exact: true }).first().click();
  // Many background tabs must not use up the browser's connections and leave a new tab on "Loading…".
  const tabs = await browser.newContext();
  for (let i = 0; i < 7; i++) {
    const tab = await tabs.newPage();
    await tab.goto("http://127.0.0.1:" + port, { timeout: 10000 });
    await tab.getByRole("button", { name: "New class" }).first().waitFor({ timeout: 10000 });
    // Headless tabs always report themselves as visible.
    await tab.evaluate(() => {
      Object.defineProperty(document, "hidden", { value: true });
      document.dispatchEvent(new Event("visibilitychange"));
    });
  }
  const last = await tabs.newPage();
  await last.goto("http://127.0.0.1:" + port, { timeout: 10000 });
  await last.getByText("Live updates").first().waitFor({ timeout: 10000 });
  await tabs.close();
  await page.goto("http://127.0.0.1:" + port);
  await click("New class");
  await page.getByLabel("English subject name").fill("Reading");
  await page.getByLabel("Arabic subject name").fill("القراءة");
  await click("Create class");
  await page
    .locator("input[type=file]")
    .setInputFiles(join(root, "crates/school-core/tests/fixtures/arabic.pdf"));
  await link("Open draft plan");
  assert.equal(
    await page
      .getByLabel("Chapter title")
      .first()
      .evaluate((el) => getComputedStyle(el).direction),
    "rtl",
  );
  await click("Approve plan");
  await click("Start class");
  await click("Run next now");
  await page.locator(".progress").first().waitFor();
  await page.getByRole("link", { name: "Review", exact: true }).first().click({ timeout: 80000 });
  await page.getByRole("slider").focus();
  for (let i = 0; i < 80; i++) await page.keyboard.press("ArrowRight");
  await click("Request changes");
  await click("Add note at 1:20");
  await page.getByLabel("Note 1").fill("Allow a longer pause.");
  await page.getByRole("switch").click();
  await page.frameLocator("iframe").locator("p").click();
  await page.getByLabel("Note 2").fill("Check the page layout.");
  await click("Send feedback");
  await click("Regenerate now");
  await page.getByText("Stub preview · v2").waitFor({ timeout: 60000 });
  await click("Versions");
  await page.getByText("v2 · Revision").waitFor();
  const versions = await page.locator(".versions").innerText();
  assert.match(versions, /1:20/);
  assert.match(versions, /Check the page layout/);
  await click("Approve");
  await page.waitForURL("**/review");
  await link("Video criteria");
  await click("Edit");
  await page.getByLabel("Edit proposal").fill("Allow a longer pause after examples.");
  await click("Accept");
  await page.getByText("User-approved rules").click();
  await page.getByText(/U\d+ Allow a longer pause after examples/).waitFor();
  await link("Settings");
  const ai = page.getByRole("switch", { name: "AI video via MiniMax" });
  assert.equal(await ai.isChecked(), false);
  for (const checked of [true, false]) {
    await ai.click();
    await page.getByRole("switch", { name: "AI video via MiniMax", checked }).waitFor();
  }
  await page.getByLabel("Review backlog limit").fill("3");
  await click("Save settings");
  await page.getByText("Schedule saved").waitFor();
  await link("School");
  await page.getByRole("link", { name: /Reading/ }).click();
  await page.getByText("1 of 2 done").waitFor();
  assert.equal(loads, 1);
  assert.deepEqual(faults, []);
  console.log("Dashboard flow passed without reloading.");
} finally {
  await browser?.close();
  if (server?.pid && server.exitCode === null) {
    server.kill();
    await once(server, "exit");
  }
  await rm(site, { recursive: true, force: true });
}
