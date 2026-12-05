import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
    render,
    screen,
    fireEvent,
    waitFor,
    within,
} from "@testing-library/react";
import {
    RouterProvider,
    createMemoryHistory,
    createRouter,
} from "@tanstack/react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { routeTree } from "../../routeTree.gen";
import type { NowPlaying, ServiceStatus } from "../../lib/api";
import dashboardDraft from "./dashboard-default.json";
import { defaultAppSettings } from "../../lib/app-settings";

const invokeMock = vi.fn();
const statusListeners: Array<(status: ServiceStatus) => void> = [];
const sceneListeners: Array<(scene: string) => void> = [];
const nowPlayingListeners: Array<(playing: NowPlaying) => void> = [];

vi.mock("../../lib/api", async (importOriginal) => {
    const actual = await importOriginal<typeof import("../../lib/api")>();
    return {
        ...actual,
        tauriInvoke: async <T,>(
            cmd: string,
            args?: Record<string, unknown>,
        ) => {
            if (cmd === "startup_error") return null as T;
            if (cmd === "setup_status") return { consentRequired: false, firstRunRequired: false, documents: [], draft: null, warnings: [] } as T;
            if (cmd === "overlay_runtime_status")
                return { running: true, error: null } as T;
            if (cmd === "dashboard_snapshot")
                return {
                    original: defaultAppSettings(),
                    draft: structuredClone(dashboardDraft),
                    sceneChoices: [],
                    warnings: [],
                } as T;
            if (cmd === "get_settings") return defaultAppSettings() as T;
            const result = await invokeMock(cmd, args);
            return (result ?? null) as T;
        },
        listenServiceStatus: async (
            onStatus: (status: ServiceStatus) => void,
        ) => {
            statusListeners.push(onStatus);
            return () => {
                const index = statusListeners.indexOf(onStatus);
                if (index >= 0) statusListeners.splice(index, 1);
            };
        },
        listenObsScene: async (onScene: (scene: string) => void) => {
            sceneListeners.push(onScene);
            return () => {
                const index = sceneListeners.indexOf(onScene);
                if (index >= 0) sceneListeners.splice(index, 1);
            };
        },
        listenNowPlaying: async (onPlaying: (playing: NowPlaying) => void) => {
            nowPlayingListeners.push(onPlaying);
            return () => {
                const index = nowPlayingListeners.indexOf(onPlaying);
                if (index >= 0) nowPlayingListeners.splice(index, 1);
            };
        },
    };
});

function renderDashboard() {
    const client = new QueryClient({
        defaultOptions: { queries: { retry: false } },
    });
    const router = createRouter({
        routeTree,
        history: createMemoryHistory({ initialEntries: ["/"] }),
    });
    return render(
        <QueryClientProvider client={client}>
            <RouterProvider router={router} />
        </QueryClientProvider>,
    );
}

function disconnectedStatuses(): ServiceStatus[] {
    return [
        { id: "obs", name: "OBS", state: "disconnected", detail: "" },
        { id: "twitch", name: "Twitch", state: "disconnected", detail: "" },
        { id: "spotify", name: "Spotify", state: "disconnected", detail: "" },
    ];
}

function serviceCard(name: string): HTMLElement {
    const heading = screen.getByText(name);
    const card = heading.closest(".rounded-xl");
    if (!card) {
        throw new Error(`Card for ${name} not found`);
    }
    return card as HTMLElement;
}

describe("Dashboard live service status", () => {
    beforeEach(() => {
        statusListeners.length = 0;
        sceneListeners.length = 0;
        nowPlayingListeners.length = 0;
        invokeMock.mockReset();
        invokeMock.mockImplementation(async (cmd: string) => {
            if (cmd === "service_statuses") {
                return disconnectedStatuses();
            }
            if (cmd === "obs_current_scene") {
                return null;
            }
            if (cmd === "now_playing") {
                return { title: "", artist: "", album: "", is_playing: false };
            }
            return undefined;
        });
    });

    it("renders OBS, Twitch and Spotify cards when services are empty", async () => {
        invokeMock.mockImplementation(async (cmd: string) => {
            if (cmd === "service_statuses") {
                return [];
            }
            return undefined;
        });

        renderDashboard();
        await screen.findByRole("button", { name: "Dashboard konfigurieren" });
        expect(
            await screen.findByRole("heading", { name: "Dashboard" }),
        ).toBeInTheDocument();
        expect(screen.getByText("OBS")).toBeInTheDocument();
        expect(screen.getByText("Twitch")).toBeInTheDocument();
        expect(screen.getByText("Spotify")).toBeInTheDocument();
        expect(screen.queryByText("Sidecar")).not.toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Streamende und Raid" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Vorprüfung" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Benachrichtigungen" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Szenen-Schnellwahl" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "OBS-Audiomixer" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Raid-Assistent und Profile" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Dienste-Schnellzugriff" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("link", { name: "Twitch öffnen" }),
        ).toHaveAttribute("href", "/services#twitch");
        expect(screen.getAllByText("Getrennt")).toHaveLength(3);
    });

    it("shows disconnected empty states on each card", async () => {
        renderDashboard();
        await screen.findByRole("button", { name: "Dashboard konfigurieren" });
        expect(
            await screen.findByRole("heading", { name: "Dashboard" }),
        ).toBeInTheDocument();

        const obs = serviceCard("OBS");
        expect(within(obs).getByText("Getrennt")).toBeInTheDocument();
        expect(within(obs).getByText("Keine Szene")).toBeInTheDocument();

        const twitch = serviceCard("Twitch");
        expect(within(twitch).getByText("Getrennt")).toBeInTheDocument();
        expect(
            within(twitch).getByText("Nicht angemeldet"),
        ).toBeInTheDocument();

        const spotify = serviceCard("Spotify");
        expect(within(spotify).getByText("Getrennt")).toBeInTheDocument();
        expect(
            within(spotify).getByText("Keine Wiedergabe"),
        ).toBeInTheDocument();
    });

    it("shows error detail on a failing service card", async () => {
        invokeMock.mockImplementation(async (cmd: string) => {
            if (cmd === "service_statuses") {
                return [
                    {
                        id: "obs",
                        name: "OBS",
                        state: "error",
                        detail: "OBS-Verbindung unterbrochen",
                    },
                    {
                        id: "twitch",
                        name: "Twitch",
                        state: "disconnected",
                        detail: "",
                    },
                    {
                        id: "spotify",
                        name: "Spotify",
                        state: "error",
                        detail: "Token abgelaufen",
                    },
                ] satisfies ServiceStatus[];
            }
            return undefined;
        });

        renderDashboard();
        expect(
            await screen.findByText("OBS-Verbindung unterbrochen"),
        ).toBeInTheDocument();
        expect(screen.getByText("Token abgelaufen")).toBeInTheDocument();

        const obs = serviceCard("OBS");
        expect(within(obs).getByText("Fehler")).toBeInTheDocument();
        expect(
            within(obs).getByText("OBS-Verbindung unterbrochen").className,
        ).toContain("text-red-400");

        const spotify = serviceCard("Spotify");
        expect(within(spotify).getByText("Fehler")).toBeInTheDocument();
    });

    it("does not render sidecar on the dashboard", async () => {
        invokeMock.mockImplementation(async (cmd: string) => {
            if (cmd === "service_statuses") {
                return [
                    ...disconnectedStatuses(),
                    {
                        id: "sidecar",
                        name: "Sidecar",
                        state: "connected",
                        detail: "port 18765",
                    },
                ];
            }
            return undefined;
        });

        renderDashboard();
        expect(await screen.findByText("OBS")).toBeInTheDocument();
        expect(screen.queryByText("Sidecar")).not.toBeInTheDocument();
        expect(screen.queryByText("port 18765")).not.toBeInTheDocument();
    });

    it("updates Twitch card from service-status event without waiting for poll", async () => {
        renderDashboard();
        await screen.findByRole("button", { name: "Dashboard konfigurieren" });
        expect(
            await screen.findByRole("heading", { name: "Dashboard" }),
        ).toBeInTheDocument();
        expect(await screen.findAllByText("Getrennt")).toHaveLength(3);
        await waitFor(() => expect(statusListeners.length).toBeGreaterThan(0));

        statusListeners.forEach((listener) =>
            listener({
                id: "twitch",
                name: "Twitch",
                state: "connected",
                detail: "TwitchDev (twitchdev)",
            }),
        );

        const twitch = serviceCard("Twitch");
        expect(
            await within(twitch).findByText("TwitchDev (twitchdev)"),
        ).toBeInTheDocument();
        expect(within(twitch).getByText("Verbunden")).toBeInTheDocument();
    });

    it("shows OBS scene from obs-scene event without polling", async () => {
        renderDashboard();
        expect(await screen.findByText("Keine Szene")).toBeInTheDocument();
        await waitFor(() => expect(statusListeners.length).toBeGreaterThan(0));
        await waitFor(() => expect(sceneListeners.length).toBeGreaterThan(0));

        statusListeners.forEach((listener) =>
            listener({
                id: "obs",
                name: "OBS",
                state: "connected",
                detail: "ws://127.0.0.1:4455",
            }),
        );
        sceneListeners.forEach((listener) => listener("Live"));

        const obs = serviceCard("OBS");
        expect(await within(obs).findByText("Live")).toBeInTheDocument();
        expect(within(obs).getByText("Verbunden")).toBeInTheDocument();
        expect(within(obs).queryByText("Keine Szene")).not.toBeInTheDocument();
    });

    it("shows current OBS scene from obs_current_scene when already connected", async () => {
        invokeMock.mockImplementation(async (cmd: string) => {
            if (cmd === "service_statuses") {
                return [
                    {
                        id: "obs",
                        name: "OBS",
                        state: "connected",
                        detail: "ws://127.0.0.1:4455",
                    },
                    {
                        id: "twitch",
                        name: "Twitch",
                        state: "disconnected",
                        detail: "",
                    },
                    {
                        id: "spotify",
                        name: "Spotify",
                        state: "disconnected",
                        detail: "",
                    },
                ] satisfies ServiceStatus[];
            }
            if (cmd === "obs_current_scene") {
                return "Start";
            }
            if (cmd === "now_playing") {
                return { title: "", artist: "", album: "", is_playing: false };
            }
            return undefined;
        });

        renderDashboard();
        await screen.findByRole("button", { name: "Dashboard konfigurieren" });
        expect(
            await screen.findByRole("heading", { name: "Dashboard" }),
        ).toBeInTheDocument();
        const obs = serviceCard("OBS");
        expect(await within(obs).findByText("Start")).toBeInTheDocument();
        expect(within(obs).getByText("Verbunden")).toBeInTheDocument();
    });

    it("shows Spotify now playing from now-playing event without polling", async () => {
        renderDashboard();
        await screen.findByRole("button", { name: "Dashboard konfigurieren" });
        expect(
            within(serviceCard("Spotify")).getByText("Keine Wiedergabe"),
        ).toBeInTheDocument();
        await waitFor(() => expect(statusListeners.length).toBeGreaterThan(0));
        await waitFor(() =>
            expect(nowPlayingListeners.length).toBeGreaterThan(0),
        );

        statusListeners.forEach((listener) =>
            listener({
                id: "spotify",
                name: "Spotify",
                state: "connected",
                detail: "Contract User",
            }),
        );
        nowPlayingListeners.forEach((listener) =>
            listener({
                title: "Blinding Lights",
                artist: "The Weeknd",
                album: "After Hours",
                is_playing: true,
            }),
        );

        const spotify = serviceCard("Spotify");
        expect(
            await within(spotify).findByText("Blinding Lights"),
        ).toBeInTheDocument();
        expect(within(spotify).getByText("The Weeknd")).toBeInTheDocument();
        expect(within(spotify).getByText("After Hours")).toBeInTheDocument();
        expect(within(spotify).getByText("Spielt")).toBeInTheDocument();
        expect(within(spotify).getByText("Verbunden")).toBeInTheDocument();
    });
    it("mounts the shared chat, music player, event feed and scene controls in the dashboard", async () => {
        renderDashboard();
        expect(
            await screen.findByRole("heading", { name: "Twitch-Chat" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: /Musikplayer/ }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Community" }),
        ).toBeInTheDocument();
        expect(
            screen.getByRole("heading", { name: "Szenen" }),
        ).toBeInTheDocument();
        expect(screen.getByLabelText("Chatnachricht")).toBeInTheDocument();
        await waitFor(() =>
            expect(invokeMock.mock.calls.map((c) => c[0])).toEqual(
                expect.arrayContaining([
                    "twitch_chat_feed",
                    "twitch_event_feed",
                    "music_player_snapshot",
                    "twitch_metrics_snapshot",
                ]),
            ),
        );
    });
    it("uses the mounted common player for actual dashboard shuffle and repeat actions", async () => {
        const base = invokeMock.getMockImplementation()!;
        invokeMock.mockImplementation(async (cmd, args) => {
            if (cmd === "music_player_snapshot")
                return {
                    provider: "spotify",
                    connected: true,
                    title: "Dashboard music",
                    isPlaying: true,
                    error: null,
                };
            if (cmd === "spotify_query")
                return args?.query.query === "playback"
                    ? { shuffle_state: true, repeat_state: "track" }
                    : { items: [] };
            return base(cmd, args);
        });
        renderDashboard();
        await screen.findByText("Dashboard music");
        const shuffle = await screen.findByRole("checkbox", {
            name: "Zufallswiedergabe",
        });
        await waitFor(() => expect(shuffle).not.toBeDisabled());
        expect(shuffle).toBeChecked();
        fireEvent.click(shuffle);
        await waitFor(() =>
            expect(invokeMock).toHaveBeenCalledWith("spotify_action", {
                action: { action: "shuffle", enabled: false },
            }),
        );
        const repeat = screen.getByRole("combobox", { name: "Wiederholung" });
        await waitFor(() => expect(repeat).not.toBeDisabled());
        fireEvent.change(repeat, { target: { value: "context" } });
        await waitFor(() =>
            expect(invokeMock).toHaveBeenCalledWith("spotify_action", {
                action: { action: "repeat", mode: "context" },
            }),
        );
    });
});
