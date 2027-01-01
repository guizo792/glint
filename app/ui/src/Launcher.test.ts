import { beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach } from "vitest";

const handlers: Record<string, (e: { payload: unknown }) => void> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers[name] = cb;
    return () => {};
  }),
}));

const api = vi.hoisted(() => ({
  search: vi.fn(),
  runItem: vi.fn(),
  icon: vi.fn(),
  hideLauncher: vi.fn(),
  setHeight: vi.fn(),
  setGlassTint: vi.fn(),
  getSettings: vi.fn(),
  openSettings: vi.fn(),
  applyAppearance: vi.fn(),
  trace: vi.fn(),
}));
vi.mock("./api", () => api);

import Launcher from "./Launcher.svelte";
import type { Item } from "./api";

function item(title: string, extra: Partial<Item> = {}): Item {
  return {
    key: `file:${title}`,
    title,
    subtitle: "C:\\Docs",
    kind: "file",
    score: 1,
    confirm: false,
    pinned: false,
    actions: ["open", "reveal", "copy_path", "pin", "hide"],
    ...extra,
  };
}

const three = [item("alpha.txt"), item("beta.txt"), item("gamma.txt")];

async function setup(items: Item[] = three) {
  api.search.mockImplementation(async (_q: string, generation: number) => ({ generation, items }));
  render(Launcher);
  await waitFor(() => expect(api.getSettings).toHaveBeenCalled());
  const input = screen.getByRole("combobox") as HTMLInputElement;
  return input;
}

async function type(input: HTMLInputElement, text: string) {
  await fireEvent.input(input, { target: { value: text } });
  await waitFor(() => expect(api.search).toHaveBeenCalled());
}

const results = (n: number) =>
  waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(n));

const selectedTitle = () =>
  document.querySelector('li[aria-selected="true"] .title')?.textContent;

let themeChanged: () => void;

beforeEach(() => {
  window.matchMedia = vi.fn().mockReturnValue({
    addEventListener: (_: string, listener: () => void) => (themeChanged = listener),
    removeEventListener: () => {},
  });
  Element.prototype.scrollIntoView = () => {};
  Object.values(api).forEach((f) => f.mockReset());
  api.icon.mockResolvedValue(null);
  api.runItem.mockResolvedValue({ stay_open: false });
  api.setHeight.mockResolvedValue(undefined);
  api.getSettings.mockResolvedValue({
    config: { language: "en", remember_query_secs: 0 },
    trace: false,
    user_css: "",
  });
});
afterEach(cleanup);

describe("Launcher", () => {
  it("turns off spellcheck and autocorrect on the search box", async () => {
    const input = await setup();
    expect(input.getAttribute("spellcheck")).toBe("false");
    expect(input.getAttribute("autocomplete")).toBe("off");
  });

  it("shows results for typed text and selects the first", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    expect(selectedTitle()).toBe("alpha.txt");
  });

  it("ignores results from an older keystroke that arrive late", async () => {
    let releaseSlow!: () => void;
    api.search.mockImplementation((q: string, generation: number) => {
      if (q === "a") {
        return new Promise((resolve) => {
          releaseSlow = () => resolve({ generation, items: [item("stale.txt")] });
        });
      }
      return Promise.resolve({ generation, items: [item("fresh.txt")] });
    });
    render(Launcher);
    const input = screen.getByRole("combobox");
    await fireEvent.input(input, { target: { value: "a" } });
    await fireEvent.input(input, { target: { value: "ab" } });
    await screen.findByText("fresh.txt");
    releaseSlow();
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.queryByText("stale.txt")).toBeNull();
    expect(screen.getByText("fresh.txt")).toBeTruthy();
  });

  it("moves the selection with arrows and Ctrl shortcuts, wrapping at the ends", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(selectedTitle()).toBe("beta.txt");
    await fireEvent.keyDown(input, { key: "j", ctrlKey: true });
    expect(selectedTitle()).toBe("gamma.txt");
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(selectedTitle()).toBe("alpha.txt");
    await fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(selectedTitle()).toBe("gamma.txt");
  });

  it("opens the selected result on Enter, passing the query for learning", async () => {
    const input = await setup();
    await type(input, "bet");
    await results(3);
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(api.runItem).toHaveBeenCalledWith("file:beta.txt", "open", "bet");
  });

  it("uses Ctrl+Enter for the folder and Alt+number for a specific result", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "Enter", ctrlKey: true });
    expect(api.runItem).toHaveBeenCalledWith("file:alpha.txt", "reveal", "a");
    await waitFor(() => expect(input.value).toBe(""));
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "3", altKey: true });
    expect(api.runItem).toHaveBeenLastCalledWith("file:gamma.txt", "open", "a");
  });

  it("opens the action menu with Tab and runs the chosen action", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "Tab" });
    await screen.findByText("Copy path");
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(api.runItem).toHaveBeenCalledWith("file:alpha.txt", "copy_path", "a");
  });

  it("closes the menu on Esc without closing the launcher", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "Tab" });
    await screen.findByText("Copy path");
    await fireEvent.keyDown(input, { key: "Escape" });
    await results(3);
    expect(api.hideLauncher).not.toHaveBeenCalled();
    await fireEvent.keyDown(input, { key: "Escape" });
    expect(api.hideLauncher).toHaveBeenCalled();
  });

  it("requires a second Enter for destructive commands, and Esc cancels", async () => {
    const shutdown = item("Shut down", { key: "cmd:Shutdown", kind: "command", confirm: true });
    const input = await setup([shutdown]);
    await type(input, "shut");
    await results(1);
    await fireEvent.keyDown(input, { key: "Enter" });
    await screen.findByText(/Press Enter again/);
    expect(api.runItem).not.toHaveBeenCalled();
    await fireEvent.keyDown(input, { key: "Escape" });
    expect(screen.queryByText(/Press Enter again/)).toBeNull();
    expect(api.runItem).not.toHaveBeenCalled();
    await fireEvent.keyDown(input, { key: "Enter" });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(api.runItem).toHaveBeenCalledWith("cmd:Shutdown", "open", "shut");
  });

  it("shows a failed open inline and stays open", async () => {
    api.runItem.mockRejectedValue("The file could not be opened");
    const input = await setup();
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "Enter" });
    expect((await screen.findByRole("alert")).textContent).toContain("could not be opened");
    expect(input.value).toBe("a");
  });

  it("clears the query each time it is shown", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    await handlers.shown({ payload: 0 });
    expect(input.value).toBe("");
  });

  it("keeps the query when reopened within the remember window", async () => {
    api.getSettings.mockResolvedValue({
      config: { language: "en", remember_query_secs: 60 },
      trace: false,
      user_css: "",
    });
    const input = await setup();
    await waitFor(() => expect(api.applyAppearance).toHaveBeenCalled());
    await type(input, "a");
    await results(3);
    await fireEvent.keyDown(input, { key: "Escape" });
    await handlers.shown({ payload: 0 });
    expect(input.value).toBe("a");
  });

  it("makes every footer hint clickable, without taking focus from the search box", async () => {
    const input = await setup();
    await type(input, "bet");
    await results(3);
    const footer = () => document.querySelector(".footer") as HTMLElement;
    const press = (name: RegExp) => fireEvent.click(within(footer()).getByRole("button", { name }));

    await press(/Open/);
    expect(api.runItem).toHaveBeenCalledWith("file:alpha.txt", "open", "bet");

    await type(input, "bet");
    await results(3);
    await press(/Actions/);
    await screen.findByText("Copy path");
    await press(/Back/);
    await results(3);

    await press(/Settings/);
    expect(api.openSettings).toHaveBeenCalled();

    await press(/Close/);
    expect(api.hideLauncher).toHaveBeenCalled();

    // A mouse press on a hint is cancelled before it can move focus off the input.
    const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    within(footer()).getByRole("button", { name: /Open/ }).dispatchEvent(down);
    expect(down.defaultPrevented).toBe(true);
  });

  it("has a visible Settings button and lists the shortcut in the footer", async () => {
    const input = await setup();
    await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(api.openSettings).toHaveBeenCalledTimes(1);
    await type(input, "a");
    await results(3);
    expect(document.querySelector(".footer")?.textContent).toContain("Ctrl+,");
  });

  it("tells screen readers how many results there are", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    expect(document.querySelector('[aria-live="polite"]')?.textContent).toBe("3 results");
    expect(input.getAttribute("aria-activedescendant")).toBe("result-0");
  });

  it("re-runs the search after pin or hide, keeping the window open", async () => {
    api.runItem.mockResolvedValue({ stay_open: true });
    const input = await setup();
    await type(input, "a");
    await results(3);
    const before = api.search.mock.calls.length;
    await fireEvent.keyDown(input, { key: "k", ctrlKey: true });
    await screen.findByText("Pin");
    await fireEvent.click(screen.getByText("Pin"));
    await waitFor(() => expect(api.search.mock.calls.length).toBeGreaterThan(before));
    expect(input.value).toBe("a");
  });

  it("shows the Alt+number hints only while Alt is held, and drops them when focus leaves", async () => {
    const input = await setup();
    await type(input, "a");
    await results(3);
    expect(screen.queryByText("Alt+1")).toBeNull();
    await fireEvent.keyDown(input, { key: "Alt", altKey: true });
    expect(screen.getByText("Alt+1")).toBeTruthy();
    await fireEvent.keyUp(input, { key: "Alt", altKey: false });
    expect(screen.queryByText("Alt+1")).toBeNull();
    // Alt+Tab away: the key is released in another window, so no keyup arrives here.
    await fireEvent.keyDown(input, { key: "Alt", altKey: true });
    await fireEvent.blur(window);
    expect(screen.queryByText("Alt+1")).toBeNull();
  });

  it("draws an icon, not an emoji, for every kind without a real Windows icon", async () => {
    const kinds = ["command", "setting", "window", "clipboard", "calc", "web", "extension", "content"];
    const input = await setup(kinds.map((kind) => item(kind, { kind, pinned: true })));
    await type(input, "x");
    await results(kinds.length);
    const shapes = [...document.querySelectorAll("li .icon svg")].map((svg) => svg.innerHTML);
    expect(new Set(shapes).size).toBe(kinds.length);
    expect(document.body.textContent).not.toMatch(/\p{Extended_Pictographic}/u);
    expect(screen.getAllByRole("img", { name: "Pin" })).toHaveLength(kinds.length);
  });

  it("follows the kind of glass Windows draws, including changes while running", async () => {
    for (const glass of ["vivid", "frosted", "clear", "none"]) {
      api.getSettings.mockResolvedValue({
        config: { language: "en", remember_query_secs: 0 },
        trace: false,
        user_css: "",
        glass,
      });
      if (glass === "vivid") await setup();
      else handlers["config-changed"]({ payload: null });
      await waitFor(() => expect(document.documentElement.dataset.glass).toBe(glass));
    }
  });

  it("sends Windows the tint for vivid glass, again when the theme's colors change", async () => {
    const root = document.documentElement;
    api.getSettings.mockResolvedValue({
      config: { language: "en", remember_query_secs: 0 },
      trace: false,
      user_css: "",
      glass: "vivid",
    });
    root.style.setProperty("--glass-fill", "color(srgb 0.03 0.031 0.04 / 0.67)");
    await setup();
    await waitFor(() => expect(api.setGlassTint).toHaveBeenLastCalledWith([0.03, 0.031, 0.04, 0.67]));

    root.style.setProperty("--glass-fill", "color(srgb 0.984 0.984 0.992 / 0.8)");
    themeChanged();
    await waitFor(() => expect(api.setGlassTint).toHaveBeenLastCalledWith([0.984, 0.984, 0.992, 0.8]));
    root.style.removeProperty("--glass-fill");
  });

  it("leaves the tint alone when the page paints its own background", async () => {
    await setup();
    themeChanged();
    expect(api.setGlassTint).not.toHaveBeenCalled();
  });
});
