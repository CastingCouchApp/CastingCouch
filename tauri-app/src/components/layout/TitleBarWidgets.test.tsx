import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { TitleBarWidgets, isTitleBarWidgetVisible } from "./TitleBarWidgets";

const invoke = vi.fn();
vi.mock("../../lib/api", () => ({
    FALLBACK_POLL_MS: 15000,
    queryKeys: { settings: ["settings"], services: ["services"], nowPlaying: ["now-playing"] },
    tauriInvoke: (cmd: string, args: unknown) => invoke(cmd, args),
}));

let settings: any;
beforeEach(() => {
    settings = { General: { TitleBarHiddenWidgets: ["Session"], TitleBarWidgetCardsEnabled: false } };
    invoke.mockReset().mockImplementation(async (cmd: string, args: any) => {
        if (cmd === "get_settings") return settings;
        if (cmd === "save_settings") {
            settings = args.settings;
            return settings;
        }
        if (cmd === "service_statuses")
            return [
                { id: "obs", name: "OBS", state: "connected", detail: "" },
                { id: "twitch", name: "Twitch", state: "disconnected", detail: "" },
            ];
        if (cmd === "obs_output_status")
            return {
                stream: { outputActive: true, outputTimecode: "01:02:03.456", outputSkippedFrames: 3, outputTotalFrames: 300 },
                stats: { activeFps: 59.9 },
            };
        if (cmd === "now_playing") return { title: "Song", artist: "Band", album: "", is_playing: true };
        if (cmd === "twitch_metrics_snapshot")
            return { connected: true, viewerCount: { value: 42 }, followers: { value: 1000 }, subscriptions: { value: 7 }, chatters: { value: 12 } };
        if (cmd === "stream_history_snapshot") return { active: null };
        if (cmd === "countdown_status")
            return { data: { isRunning: "true", remainingSeconds: "125", label: "Pause" } };
        return null;
    });
});

function renderBar() {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    return render(
        <QueryClientProvider client={client}>
            <TitleBarWidgets />
        </QueryClientProvider>,
    );
}

it("matches hidden widget keys case-insensitively", () => {
    expect(isTitleBarWidgetVisible(["session"], "Session")).toBe(false);
    expect(isTitleBarWidgetVisible(undefined, "Stream")).toBe(true);
});

it("shows live status widgets and hides configured ones", async () => {
    renderBar();
    const bar = await screen.findByRole("region", { name: "TitleBar-Widgets" });
    await waitFor(() => expect(within(bar).getByText("LIVE")).toBeTruthy());
    expect(within(bar).getByText("01:02:03")).toBeTruthy();
    expect(within(bar).getByText(/60 FPS · Drops 3 \(1 %\)/)).toBeTruthy();
    expect(within(bar).getByText("Song – Band")).toBeTruthy();
    expect(within(bar).getByText(/42 Zuschauer/)).toBeTruthy();
    expect(within(bar).getByText("Pause 02:05")).toBeTruthy();
    expect(within(bar).getByText("1/2 verbunden")).toBeTruthy();
    expect(within(bar).queryByText("Session")).toBeNull();
});

it("toggles widgets, cards and show-all from the context menu", async () => {
    renderBar();
    const bar = await screen.findByRole("region", { name: "TitleBar-Widgets" });
    fireEvent.contextMenu(bar);
    fireEvent.click(await screen.findByRole("menuitemcheckbox", { name: "Countdown" }));
    await waitFor(() =>
        expect(settings.General.TitleBarHiddenWidgets).toEqual(["Session", "Countdown"]),
    );
    fireEvent.contextMenu(bar);
    fireEvent.click(await screen.findByRole("menuitemcheckbox", { name: "Als Cards darstellen" }));
    await waitFor(() => expect(settings.General.TitleBarWidgetCardsEnabled).toBe(true));
    fireEvent.contextMenu(bar);
    fireEvent.click(await screen.findByRole("menuitem", { name: "Alle Widgets einblenden" }));
    await waitFor(() => expect(settings.General.TitleBarHiddenWidgets).toEqual([]));
    const saves = invoke.mock.calls.filter(([cmd]) => cmd === "save_settings");
    expect(saves[0][1].original.General.TitleBarHiddenWidgets).toEqual(["Session"]);
});
