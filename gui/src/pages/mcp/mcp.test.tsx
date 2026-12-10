import { expect, open, test } from "nsh/test";
import { WINDOW_H, WINDOW_W } from "../../layout";

const HOST = "./mcp.test.host.tsx";

test("row inline agent toggle, found adopt, overflow menu, and detail tool toggle work", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));

  // Detail column lands on the first server with Synced Agents at the top.
  expect(app.shows("id:mcp-detail-drawer")).toBe(true);
  expect(app.texts()).toContain("STDIO · 已同步 1 个智能体");

  // Toggle Codex directly on the server row without opening edit or scrolling detail.
  await app.press("mcp-row-agent-filesystem-codex");
  await app.waitUntil(() => app.texts().includes("STDIO · 已同步 2 个智能体"));
  await app.press("mcp-row-agent-filesystem-codex");
  await app.waitUntil(() => app.texts().includes("STDIO · 已同步 1 个智能体"));

  // Discovered entries expand/collapse and adopt individually.
  expect(app.shows("id:mcp-found-codex-legacy-git")).toBe(true);
  await app.press("mcp-found-toggle");
  expect(app.shows("id:mcp-adopt-codex-legacy-git")).toBe(false);
  await app.press("mcp-found-toggle");
  await app.waitUntil(() => app.shows("id:mcp-adopt-codex-legacy-git"));

  await app.press("mcp-adopt-codex-legacy-git");
  await app.waitUntil(() => app.shows("id:mcp-card-legacy-git"));

  // Per-agent switches in detail drawer.
  await app.press("mcp-card-legacy-git");
  await app.waitUntil(() => app.shows("id:mcp-drawer-agent-claude"));
  await app.press("mcp-drawer-agent-claude");

  // Sort toggle and floating batch pill live inside the More overflow menu.
  await app.press("mcp-btn-more");
  await app.waitUntil(() => app.shows("id:mcp-sort-toggle"));
  await app.press("mcp-sort-toggle");
  await app.press("mcp-btn-more");
  await app.waitUntil(() => app.texts().includes("Z→A"));
  await app.press("mcp-sort-toggle");

  await app.press("mcp-btn-more");
  await app.waitUntil(() => app.shows("id:mcp-select-toggle"));
  await app.press("mcp-select-toggle");
  await app.waitUntil(() => app.shows("id:mcp-batch-bar"));
  await app.press("mcp-batch-done");
  await app.waitUntil(() => !app.shows("id:mcp-batch-bar"));

  // Probe from the detail drawer and disable `write_file`.
  await app.press("mcp-card-filesystem");
  await app.waitUntil(() => app.shows("id:mcp-detail-drawer"));
  await app.press("mcp-btn-probe");
  await app.waitUntil(() => app.shows("id:mcp-tool-row-write_file"));
  await app.press("mcp-tool-row-write_file");
  expect(app.shows("id:mcp-tool-row-read_file")).toBe(true);
});

test("adopt all imports clean entries and pauses on config conflict", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-adopt-all"));

  // `legacy-git` imports automatically, then `filesystem` pauses and opens the conflict modal.
  await app.press("mcp-adopt-all");
  await app.waitUntil(() => app.shows("id:mcp-card-legacy-git"));
  await app.waitUntil(() => app.shows("id:mcp-import-conflict-modal"));

  await app.press("mcp-conflict-replace");
  await app.waitUntil(() => !app.shows("id:mcp-import-conflict-modal"));
  expect(app.shows("id:mcp-adopt-codex-filesystem")).toBe(false);
});

test("agent grid expands the supported clients, closing detail sticks, and status filter activates when paused", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));

  await app.press("mcp-card-filesystem");
  expect(app.shows("id:mcp-drawer-agent-antigravity")).toBe(false);
  expect(app.texts()).toContain("查看全部 3 个智能体");

  await app.press("mcp-agent-scope-all");
  await app.waitUntil(() => app.shows("id:mcp-drawer-agent-antigravity"));
  await app.press("mcp-agent-all-on");
  await app.press("mcp-agent-scope-installed");
  expect(app.shows("id:mcp-drawer-agent-antigravity")).toBe(true);

  // Closing the detail column sticks across pause refresh.
  await app.press("mcp-detail-close");
  expect(app.shows("id:mcp-detail-drawer")).toBe(false);
  await app.press("mcp-pause-filesystem");
  await app.waitUntil(() => app.shows("id:mcp-status-filter-paused"));
  expect(app.shows("id:mcp-detail-drawer")).toBe(false);

  // Filter Active hides the paused server; All restores it.
  await app.press("mcp-status-filter-active");
  await app.waitUntil(() => !app.shows("id:mcp-card-filesystem"));
  await app.press("mcp-status-filter-all");
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));
});

test("builtin store searches, installs required input, and offers online search on empty results", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-tab-store"));

  await app.press("mcp-tab-store");
  await app.waitUntil(() => app.shows("id:mcp-store-card-playwright"));
  expect(app.shows("id:mcp-store-card-brave-search")).toBe(true);

  await app.press("mcp-store-install-brave-search");
  await app.waitUntil(() => app.shows("id:mcp-store-input-BRAVE_API_KEY"));
  await app.type("id:mcp-store-input-BRAVE_API_KEY", "BSA_secret_key");
  await app.press("mcp-store-install-confirm");

  await app.press("mcp-tab-managed");
  await app.waitUntil(() => app.shows("id:mcp-card-brave-search"));

  // Searching an online-only item while offline shows the one-click "Try Online Search" CTA.
  await app.press("mcp-tab-store");
  await app.waitUntil(() => app.shows("id:mcp-store-search-input"));
  await app.type("id:mcp-store-search-input", "datadog");
  await app.waitUntil(() => app.shows("id:mcp-store-try-online"));
  await app.press("mcp-store-try-online");
  await app.waitUntil(() => app.shows("id:mcp-store-card-datadog-online"));
});

test("unified add modal parses CLI paste into manual mode and round-trips advanced options", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-btn-new"));

  // Add modal opens in Paste mode by default and fills Manual mode on parse.
  await app.press("mcp-btn-new");
  await app.waitUntil(() => app.shows("id:mcp-paste-input"));
  await app.type("id:mcp-paste-input", "claude mcp add -t http linear https://mcp.linear.app/mcp");
  await app.press("mcp-paste-submit");
  await app.waitUntil(() => app.shows("id:mcp-editor-save"));
  expect(app.value("id:mcp-editor-name")).toBe("linear");
  await app.press("id:mcp-editor-save");
  await app.waitUntil(() => app.shows("id:mcp-card-linear"));

  // Detail copy writes endpoint to clipboard.
  await app.press("mcp-card-filesystem");
  await app.waitUntil(() => app.shows("id:mcp-detail-copy"));
  await app.press("mcp-detail-copy");
  await app.waitUntil(
    () => app.clipboard() === "npx -y @modelcontextprotocol/server-filesystem /tmp",
  );
  await app.waitUntil(() => app.texts().includes("已复制"));

  // Modal closes on X and Escape.
  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-save"));
  await app.press("mcp-editor-close");
  await app.waitUntil(() => !app.shows("id:mcp-editor-save"));

  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-save"));
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:mcp-editor-save"));

  // Advanced options collapse by default when unset, expand on demand, and auto-expand once set.
  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-advanced-toggle"));
  expect(app.shows("id:mcp-editor-timeout")).toBe(false);
  await app.press("mcp-editor-advanced-toggle");
  await app.waitUntil(() => app.shows("id:mcp-editor-timeout"));
  await app.type("id:mcp-editor-timeout", "45");
  await app.press("mcp-editor-save");
  await app.waitUntil(() => !app.shows("id:mcp-editor-save"));
  await app.waitUntil(() => app.texts().includes("timeout 45s"));

  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-timeout"));
  expect(app.value("id:mcp-editor-timeout")).toBe("45");
});

test("editor validates bad env/timeout/quotes and preserves quoted args with spaces", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));

  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-args"));

  // Unterminated quote blocks save.
  await app.clear("id:mcp-editor-args");
  await app.type("id:mcp-editor-args", '"/tmp/my dir');
  await app.press("mcp-editor-save");
  await app.waitUntil(() => app.shows("id:mcp-editor-error"));
  expect(app.shows("id:mcp-editor-save")).toBe(true);

  // Valid quoted arg + bad env line blocks save.
  await app.clear("id:mcp-editor-args");
  await app.type("id:mcp-editor-args", '"/tmp/my dir" --flag');
  await app.clear("id:mcp-editor-env");
  await app.type("id:mcp-editor-env", "BAD_ENV_LINE");
  await app.press("mcp-editor-save");
  await app.waitUntil(() => app.shows("id:mcp-editor-error"));

  // Valid env + invalid timeout (-5) auto-expands advanced options and blocks save.
  await app.clear("id:mcp-editor-env");
  await app.type("id:mcp-editor-env", "FOO=bar");
  await app.press("mcp-editor-advanced-toggle");
  await app.waitUntil(() => app.shows("id:mcp-editor-timeout"));
  await app.clear("id:mcp-editor-timeout");
  await app.type("id:mcp-editor-timeout", "-5");
  await app.press("mcp-editor-save");
  await app.waitUntil(() => app.shows("id:mcp-editor-error"));

  // Valid timeout saves cleanly and keeps quoted arg intact on reopen.
  await app.clear("id:mcp-editor-timeout");
  await app.type("id:mcp-editor-timeout", "30");
  await app.press("mcp-editor-save");
  await app.waitUntil(() => !app.shows("id:mcp-editor-save"));

  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-args"));
  expect(app.value("id:mcp-editor-args")).toBe('"/tmp/my dir" --flag');
});

test("project tab prioritizes installed agents, hides PageBar search, and refreshes on add", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-search-input"));
  expect(app.shows("id:mcp-search-input")).toBe(true);

  await app.press("mcp-tab-project");
  await app.waitUntil(() => app.shows("id:mcp-project-view"));
  expect(app.shows("id:mcp-search-input")).toBe(false);
  expect(app.shows("id:mcp-store-search-input")).toBe(false);
  expect(app.shows("id:mcp-btn-new")).toBe(false);

  // Even though `antigravity` is first in the raw array, installed `claude` is auto-selected first.
  expect(app.texts()).toContain(".mcp.json");
  await app.press("mcp-project-copy");
  await app.waitUntil(
    () =>
      app.clipboard() ===
      JSON.stringify({ mcpServers: { filesystem: { command: "npx" } } }, null, 2),
  );
  await app.waitUntil(() => app.texts().includes("已复制"));

  await app.press("mcp-project-agent-codex");
  await app.waitUntil(() => app.texts().includes(".codex/config.toml"));
  await app.press("mcp-project-copy");
  await app.waitUntil(() => app.clipboard() === '[mcp_servers.filesystem]\ncommand = "npx"\n');

  // Adding a server on Servers tab refreshes project snippets when returning to Project.
  await app.press("mcp-tab-managed");
  await app.waitUntil(() => app.shows("id:mcp-btn-new"));
  await app.press("mcp-btn-new");
  await app.waitUntil(() => app.shows("id:mcp-add-mode-manual"));
  await app.press("mcp-add-mode-manual");
  await app.waitUntil(() => app.shows("id:mcp-editor-name"));
  await app.type("id:mcp-editor-name", "proj-extra");
  await app.type("id:mcp-editor-command", "uvx");
  await app.press("mcp-editor-save");
  await app.waitUntil(() => !app.shows("id:mcp-editor-save"));
  await app.press("mcp-tab-project");
  await app.waitUntil(() => app.shows("id:mcp-project-view"));
  await app.press("mcp-project-copy");
  await app.waitUntil(() => (app.clipboard() ?? "").includes("proj-extra"));
});

test("store filter chips and online registry toggle filter catalog", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-tab-store"));

  await app.press("mcp-tab-store");
  await app.waitUntil(() => app.shows("id:mcp-store-card-playwright"));
  expect(app.shows("id:mcp-store-card-brave-search")).toBe(true);
  expect(app.shows("id:mcp-store-card-sentry")).toBe(true);
  expect(app.shows("id:mcp-store-card-datadog-online")).toBe(false);

  await app.press("mcp-store-filter-featured");
  await app.waitUntil(() => !app.shows("id:mcp-store-card-sentry"));
  expect(app.shows("id:mcp-store-card-playwright")).toBe(true);
  expect(app.shows("id:mcp-store-card-brave-search")).toBe(true);

  await app.press("mcp-store-filter-stdio");
  expect(app.shows("id:mcp-store-card-playwright")).toBe(true);
  expect(app.shows("id:mcp-store-card-sentry")).toBe(false);

  await app.press("mcp-store-filter-remote");
  await app.waitUntil(() => app.shows("id:mcp-store-card-sentry"));
  expect(app.shows("id:mcp-store-card-playwright")).toBe(false);
  expect(app.shows("id:mcp-store-card-brave-search")).toBe(false);

  await app.press("mcp-store-filter-all");
  await app.waitUntil(() => app.shows("id:mcp-store-card-playwright"));
  expect(app.shows("id:mcp-store-card-sentry")).toBe(true);

  await app.press("mcp-store-online-toggle");
  await app.waitUntil(() => app.shows("id:mcp-store-card-datadog-online"));

  await app.press("mcp-store-filter-remote");
  await app.waitUntil(() => app.shows("id:mcp-store-card-datadog-online"));
  expect(app.shows("id:mcp-store-card-sentry")).toBe(true);
  expect(app.shows("id:mcp-store-card-playwright")).toBe(false);

  await app.press("mcp-store-online-toggle");
  await app.waitUntil(() => !app.shows("id:mcp-store-card-datadog-online"));
  expect(app.shows("id:mcp-store-card-sentry")).toBe(true);
});

test("store blocks empty required input and avoids cloning already-installed 0-input item", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-tab-store"));

  await app.press("mcp-tab-store");
  await app.waitUntil(() => app.shows("id:mcp-store-install-brave-search"));

  await app.press("mcp-store-install-brave-search");
  await app.waitUntil(() => app.shows("id:mcp-store-input-BRAVE_API_KEY"));
  await app.press("mcp-store-install-confirm");
  await app.waitUntil(() => app.shows("id:mcp-store-install-error"));
  await app.press("mcp-store-install-close");
  await app.waitUntil(() => !app.shows("id:mcp-store-install-confirm"));

  await app.press("mcp-store-install-playwright");
  await app.waitUntil(() => app.shows("id:mcp-store-clone-playwright"));
  await app.press("mcp-store-install-playwright");
  await app.waitUntil(() => app.shows("id:mcp-editor-save"));
  expect(app.value("id:mcp-editor-name")).toBe("playwright");
  await app.press("mcp-editor-close");
  await app.waitUntil(() => !app.shows("id:mcp-editor-save"));
});

test("store install can select or clear every listed agent", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-tab-store"));

  await app.press("mcp-tab-store");
  await app.waitUntil(() => app.shows("id:mcp-store-install-brave-search"));
  await app.press("mcp-store-install-brave-search");
  await app.waitUntil(() => app.shows("id:mcp-store-agents-select-all"));
  expect(app.shows("id:mcp-store-agents-deselect-all")).toBe(true);
  expect(app.texts()).toContain("全选");
  expect(app.texts()).toContain("取消全选");

  // Clearing the installed agents blocks install; selecting them again syncs both.
  await app.press("mcp-store-agents-deselect-all");
  await app.type("id:mcp-store-input-BRAVE_API_KEY", "BSA_secret_key");
  await app.press("mcp-store-install-confirm");
  await app.waitUntil(() => app.shows("id:mcp-store-install-error"));

  await app.press("mcp-store-agents-select-all");
  await app.press("mcp-store-install-confirm");
  // The dialog sits over the toast, so its close button can only be pressed
  // once the install closed the dialog; left there, the toast sits over the
  // header and would swallow the tab press.
  await app.waitUntil(() => !app.shows("id:mcp-store-agents-select-all"));
  await app.press("notice-close");
  await app.waitUntil(() => !app.shows("id:notice-close"));

  await app.press("mcp-tab-managed");
  await app.waitUntil(() => app.shows("id:mcp-card-brave-search"));
  await app.press("mcp-card-brave-search");
  await app.waitUntil(() => app.texts().includes("STDIO · 已同步 2 个智能体"));
});

test("backups modal, batch delete confirmation, and unsupported tools notice work cleanly", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));

  // Enable antigravity (supportsToolsOff: false) and probe -> shows unsupported tools notice.
  await app.press("mcp-agent-scope-all");
  await app.waitUntil(() => app.shows("id:mcp-drawer-agent-antigravity"));
  await app.press("mcp-drawer-agent-antigravity");
  await app.press("mcp-btn-probe");
  await app.waitUntil(() => app.shows("id:mcp-detail-tools-unsupported"));

  // Backups modal opens from More menu and restore prompts confirmation.
  await app.press("mcp-btn-more");
  await app.waitUntil(() => app.shows("id:mcp-btn-backups"));
  await app.press("mcp-btn-backups");
  await app.waitUntil(() => app.shows("id:mcp-backups-modal"));
  await app.press("mcp-backup-restore-20261120-0001-.claude.json.bak");
  await app.waitUntil(() => app.shows("id:dialog-confirm-ok"));
  await app.press("dialog-confirm-ok");
  await app.press("mcp-backups-close");
  await app.waitUntil(() => !app.shows("id:mcp-backups-modal"));

  // Batch delete in floating pill requires confirmation before removing.
  await app.press("mcp-btn-more");
  await app.waitUntil(() => app.shows("id:mcp-select-toggle"));
  await app.press("mcp-select-toggle");
  await app.waitUntil(() => app.shows("id:mcp-batch-bar"));
  await app.press("mcp-batch-select-all");
  await app.press("mcp-batch-delete");
  await app.waitUntil(() => app.shows("id:dialog-confirm-cancel"));
  await app.press("dialog-confirm-cancel");
  expect(app.shows("id:mcp-card-filesystem")).toBe(true);
});

test("removing a found entry reports failure while it is still listed, success once it is gone", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));
  await app.waitUntil(() => app.shows("id:mcp-drop-found-codex-stuck-flow"));

  await app.press("mcp-drop-found-codex-stuck-flow");
  await app.waitUntil(() => app.shows("id:mcp-warnings-banner"));
  expect(app.shows("id:mcp-drop-found-codex-stuck-flow")).toBe(true);
  await app.waitUntil(() => app.texts().some((text) => text.includes("未能移出原配置")));
  expect(app.texts().some((text) => text.includes("已从原配置移除"))).toBe(false);

  await app.press("mcp-drop-found-codex-filesystem");
  await app.waitUntil(() => !app.shows("id:mcp-drop-found-codex-filesystem"));
  await app.waitUntil(() => app.texts().some((text) => text.includes("已从原配置移除")));
});

test("calls tab provides 3-state onboarding, collapsible port editor, and activity analytics", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-calls-tab"));

  await app.press("mcp-calls-tab");
  await app.waitUntil(() => app.shows("id:mcp-calls-status"));
  await app.waitUntil(() => app.texts().some((text) => text.includes("http://127.0.0.1:27316")));

  // State 1: Router is off -> shows one-click "Enable Router".
  await app.waitUntil(() => app.shows("id:mcp-calls-enable-router"));
  await app.press("mcp-calls-enable-router");
  await app.waitUntil(() => app.texts().includes("运行中"));

  // State 2: Router on, 0 routed servers -> shows "Route All Compatible".
  await app.waitUntil(() => app.shows("id:mcp-calls-route-all"));
  await app.press("mcp-calls-route-all");

  // State 3: Ready and awaiting calls.
  await app.waitUntil(() => app.texts().includes("当前周期内暂无调用记录"));

  // Port editor expands cleanly on click and saves new port.
  await app.press("mcp-calls-port-toggle");
  await app.waitUntil(() => app.shows("id:mcp-calls-port"));
  await app.clear("id:mcp-calls-port");
  await app.type("id:mcp-calls-port", "27400");
  await app.press("mcp-calls-port-apply");
  await app.waitUntil(() => app.texts().some((text) => text.includes("http://127.0.0.1:27400")));

  // Seven days of activity: servers, tools, and failure groups.
  await app.press("mcp-calls-period-7d");
  await app.waitUntil(() => app.shows("id:mcp-calls-server-filesystem"));
  expect(app.shows("id:mcp-calls-server-legacy-git")).toBe(true);
  expect(app.shows("id:mcp-calls-failures")).toBe(true);
  expect(app.texts()).toContain("tool timeout");
  await app.press("mcp-calls-server-filesystem");
  await app.waitUntil(() => app.shows("id:mcp-calls-tool-filesystem-write_file"));
  expect(app.texts()).toContain("permission denied");
  await app.press("mcp-calls-failure-0");
  await app.waitUntil(() => app.texts().includes("最近调用"));

  // Thirty days has 0 failures -> failure card is hidden.
  await app.press("mcp-calls-period-30d");
  await app.waitUntil(() => app.shows("id:mcp-calls-server-filesystem"));
  expect(app.shows("id:mcp-calls-failures")).toBe(false);

  // Back to 24h -> empty state.
  await app.press("mcp-calls-period-24h");
  await app.waitUntil(() => app.shows("id:mcp-calls-empty"));
});

test("clearing the call log from top PageBar asks first and leaves an empty monitor", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-calls-tab"));
  await app.press("mcp-calls-tab");
  await app.press("mcp-calls-period-7d");
  await app.waitUntil(() => app.shows("id:mcp-calls-server-filesystem"));

  await app.press("mcp-calls-clear");
  await app.waitUntil(() => app.shows("id:dialog-confirm-cancel"));
  await app.press("dialog-confirm-cancel");
  expect(app.shows("id:mcp-calls-server-filesystem")).toBe(true);

  await app.press("mcp-calls-clear");
  await app.waitUntil(() => app.shows("id:dialog-confirm-ok"));
  await app.press("dialog-confirm-ok");
  await app.waitUntil(() => app.shows("id:mcp-calls-empty"));
});

test("server routing switch enables router from detail quick button and round-trips in editor", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });
  await app.waitUntil(() => app.shows("id:mcp-card-filesystem"));
  expect(app.shows("id:mcp-route-badge-filesystem")).toBe(false);

  await app.press("mcp-detail-route");
  await app.waitUntil(() => app.shows("id:mcp-route-badge-filesystem"));

  // Router is off, so detail offers a quick "Enable Router" action right in the warning.
  await app.waitUntil(() => app.shows("id:mcp-detail-route-enable-router"));
  await app.press("mcp-detail-route-enable-router");
  await app.waitUntil(() => !app.shows("id:mcp-detail-route-enable-router"));

  // Editor opens with Advanced auto-expanded since `route` is true, and writes it back off.
  await app.press("mcp-detail-edit");
  await app.waitUntil(() => app.shows("id:mcp-editor-route"));
  await app.press("mcp-editor-route");
  await app.press("mcp-editor-save");
  await app.waitUntil(() => !app.shows("id:mcp-route-badge-filesystem"));
});
