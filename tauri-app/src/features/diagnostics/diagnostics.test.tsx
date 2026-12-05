import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { Diagnostics } from "./Diagnostics";

const invoke = vi.fn();
const save = vi.fn();
vi.mock("../../lib/api", () => ({
    tauriInvoke: (cmd: string, args: unknown) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ save: (...args: unknown[]) => save(...args) }));

const logs = [
    { timestamp: "2026-12-05T12:00:02+01:00", level: "Error", category: "ccs_modules::obs", message: "OBS getrennt", exception: "io error", properties: {} },
    { timestamp: "2026-12-05T12:00:01+01:00", level: "Information", category: "castingcouch_lib", message: "Start", exception: null, properties: {} },
];
beforeEach(() => {
    save.mockReset();
    Object.assign(navigator, { clipboard: { writeText: vi.fn().mockResolvedValue(undefined) } });
    invoke.mockReset().mockImplementation(async (cmd: string, args: any) => {
        switch (cmd) {
            case "diagnostics_snapshot":
                return {
                    modules: [{ id: "obs", name: "OBS", state: "error", detail: "Verbindung abgelehnt" }],
                    readiness: {
                        checks: [
                            { area: "Konfiguration", status: "OK", detail: "settings.json ist gültig.", blocking: false },
                            { area: "Ersteinrichtung", status: "Warnung", detail: "Offen", blocking: true },
                        ],
                        score: 80,
                        ready: false,
                        summary: "1 Blocker · Gesamtscore: 80",
                    },
                    runtime: { version: "8.0.0", os: "macos", arch: "aarch64", memoryMb: 120, dataRoot: "/data", logs: "/data/Logs", crashReports: "/data/CrashReports", overlayPort: 8765 },
                };
            case "diagnostics_logs":
                return logs;
            case "spotify_api_inspector":
                return {
                    calls: [{ at: "2026-12-05T11:00:00Z", api: "Web API", trigger: "Statusabfrage", method: "GET", endpoint: "/me/player", status: 429, durationMs: 40, retryAfterSeconds: 3, error: null }],
                    callsLastMinute: 12,
                    lastStatus: 429,
                    lastRetryAfterSeconds: 3,
                    methods: [["GET /me/player", 12]],
                };
            case "export_logs":
                return 2;
            case "create_support_package":
                return ["Profiles/logo.png übersprungen (kein Textformat)."];
            case "open_diagnostics_folder":
                return null;
        }
        throw new Error("unexpected " + cmd + JSON.stringify(args));
    });
});

function show() {
    render(
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
            <Diagnostics />
        </QueryClientProvider>,
    );
}

it("shows readiness, modules and runtime and creates a support package", async () => {
    show();
    expect(await screen.findByText("1 Blocker · Gesamtscore: 80")).toBeInTheDocument();
    const table = screen.getByRole("table", { name: "Readiness" });
    expect(within(table).getByText("Ersteinrichtung")).toBeInTheDocument();
    expect(within(table).getByText("Blocker")).toBeInTheDocument();
    expect(screen.getByText(/Verbindung abgelehnt/)).toBeInTheDocument();
    expect(screen.getByText(/120 MB/)).toBeInTheDocument();
    save.mockResolvedValueOnce("/tmp/support.ccssupport");
    fireEvent.click(screen.getByRole("button", { name: "Supportpaket erstellen" }));
    expect(await screen.findByText(/Supportpaket gespeichert/)).toBeInTheDocument();
    expect(screen.getByText(/logo.png übersprungen/)).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("create_support_package", { path: "/tmp/support.ccssupport" });
    save.mockResolvedValueOnce(null);
    fireEvent.click(screen.getByRole("button", { name: "Supportpaket erstellen" }));
    await waitFor(() => expect(save).toHaveBeenCalledTimes(2));
    expect(invoke.mock.calls.filter(([c]) => c === "create_support_package")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Crashberichte öffnen" }));
    expect(invoke).toHaveBeenCalledWith("open_diagnostics_folder", { folder: "crash" });
});

it("filters logs by level and search, copies the selection and exports", async () => {
    show();
    fireEvent.click(screen.getByRole("tab", { name: "Logs" }));
    expect(await screen.findByText(/OBS getrennt/)).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Level"), { target: { value: "Error" } });
    expect(screen.queryByText(/Start$/)).toBeNull();
    fireEvent.change(screen.getByLabelText("Level"), { target: { value: "all" } });
    fireEvent.change(screen.getByLabelText("Suche"), { target: { value: "io ERROR" } });
    expect(screen.getByText(/OBS getrennt/)).toBeInTheDocument();
    expect(screen.queryByText(/castingcouch_lib/)).toBeNull();
    fireEvent.click(screen.getByText(/OBS getrennt/));
    fireEvent.click(screen.getByRole("button", { name: "Ausgewählten Log kopieren" }));
    await waitFor(() =>
        expect(navigator.clipboard.writeText).toHaveBeenCalledWith(expect.stringContaining("[Error] ccs_modules::obs: OBS getrennt\nio error")),
    );
    fireEvent.click(screen.getByRole("button", { name: "Log-Aktualisierung pausieren" }));
    expect(screen.getByRole("button", { name: "Log-Aktualisierung fortsetzen" })).toBeInTheDocument();
    save.mockResolvedValueOnce("/tmp/logs.txt");
    fireEvent.click(screen.getByRole("button", { name: "Logs exportieren" }));
    expect(await screen.findByText("Logs wurden exportiert (2 Einträge).")).toBeInTheDocument();
});

it("shows the Spotify API inspector with filters and summary", async () => {
    show();
    fireEvent.click(screen.getByRole("tab", { name: "Spotify API" }));
    expect(await screen.findByText("Aufrufe letzte Minute: 12")).toBeInTheDocument();
    expect(screen.getByText("Retry-After: 3 s")).toBeInTheDocument();
    expect(screen.getByText("Statusabfrage")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Filter"), { target: { value: "errors" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("spotify_api_inspector", { filter: "errors" }));
});
