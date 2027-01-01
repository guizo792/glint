import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";

const api = vi.hoisted(() => ({
  getSettings: vi.fn(),
  saveSettings: vi.fn(),
  listExtensions: vi.fn(),
  applyAppearance: vi.fn(),
}));
vi.mock("./api", () => api);

import Settings from "./Settings.svelte";

beforeEach(() => {
  const config = {
    hotkey: "Alt+Space", autostart: false, theme: "system", language: "en", max_results: 20,
    remember_query_secs: 3, extra_roots: [], extra_excludes: [], rebuild_hours: 6,
    clipboard_history: false, enabled_extensions: [], bangs: [], quicklinks: [],
  };
  api.getSettings.mockImplementation(async () => ({
    config: { ...config }, config_path: "", config_error: null, hotkey_error: null,
    index_status: "", entries: 0, version: "1.0.1", user_css: "", trace: false, glass: "none",
  }));
  api.listExtensions.mockResolvedValue([]);
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

async function finishWelcome(tick: boolean) {
  render(Settings, { props: { welcome: true } });
  const box = (await screen.findByLabelText("Start with Windows")) as HTMLInputElement;
  await waitFor(() => expect(api.listExtensions).toHaveBeenCalled());
  if (tick) await fireEvent.click(box);
  await fireEvent.click(screen.getByText("Start using Glint"));
  await waitFor(() => expect(api.saveSettings).toHaveBeenCalled());
  return api.saveSettings.mock.calls[0][0].autostart;
}

it("leaves Start with Windows off unless the user ticks it on the welcome screen", async () => {
  expect(await finishWelcome(false)).toBe(false);
});

it("turns Start with Windows on when the user ticks it on the welcome screen", async () => {
  expect(await finishWelcome(true)).toBe(true);
});
