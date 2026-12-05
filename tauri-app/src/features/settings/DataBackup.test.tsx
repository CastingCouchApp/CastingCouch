import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { DataBackup } from "./DataBackup";

const invoke = vi.fn();
vi.mock("../../lib/api", () => ({
    tauriInvoke: (cmd: string, args: unknown) => invoke(cmd, args),
}));

const wpf = {
    id: "backup-20260801-101500-7.9.0.zip",
    path: "/data/Backups/backup-20260801-101500-7.9.0.zip",
    createdAt: "2026-08-01T08:15:00Z",
    version: "7.9.0",
    reason: "WPF-Backup",
    sizeBytes: 2048,
    fileCount: 2,
    hasManifest: false,
};
let backups: unknown[];
beforeEach(() => {
    backups = [wpf];
    invoke.mockReset().mockImplementation(async (cmd: string, args: any) => {
        switch (cmd) {
            case "list_backups":
                return backups;
            case "create_backup": {
                const created = { ...wpf, id: "backup-20261205-120000-8.0.0.zip", version: "8.0.0", reason: "Manuell", hasManifest: true };
                backups = [created, ...backups];
                return created;
            }
            case "preview_backup":
                return {
                    backup: wpf,
                    entries: [
                        { path: "settings.json", sizeBytes: 10, action: "Überschreiben" },
                        { path: "Profiles/a.json", sizeBytes: 3, action: "Neu" },
                    ],
                    kept: ["notifications.json"],
                    warnings: ["Anmeldungen liegen im Schlüsselbund"],
                };
            case "restore_backup":
                return { restored: 2, safetyBackup: { ...wpf, id: "backup-safety.zip" }, warnings: [] };
            case "detect_legacy_installations":
                return [{ sourcePath: "/docs/StreamingSuite", displayName: "Bisherige Streaming Suite", detectedItems: ["Einstellungen", "Alert-Dateien"] }];
            case "preview_legacy_import":
                return {
                    sourcePath: args.sourcePath,
                    importedItems: ["Einstellungen"],
                    changes: [{ field: "Obs.Host", current: "127.0.0.1", imported: "10.0.0.9" }],
                    warnings: ["Alert-Dateien wurden erkannt."],
                };
            case "import_legacy":
                return { plan: { importedItems: ["Einstellungen"], warnings: [] }, backup: { id: "backup-pre-migration.zip" } };
        }
        throw new Error("unexpected " + cmd);
    });
});

function show() {
    render(
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
            <DataBackup />
        </QueryClientProvider>,
    );
}

it("creates backups, previews the restore and requires confirmation", async () => {
    show();
    expect(await screen.findByRole("option", { name: /7\.9\.0 · WPF-Backup/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Backup jetzt erstellen" }));
    expect(await screen.findByText(/Backup erstellt: backup-20261205-120000-8.0.0.zip/)).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Backup"), { target: { value: wpf.id } });
    fireEvent.click(screen.getByRole("button", { name: "Vorschau anzeigen" }));
    const table = await screen.findByRole("table", { name: "Backup-Inhalt" });
    expect(within(table).getByText("Überschreiben")).toBeInTheDocument();
    expect(screen.getByText(/notifications.json/)).toBeInTheDocument();
    expect(screen.getByText(/Schlüsselbund/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Ausgewähltes Backup wiederherstellen" }));
    expect(invoke).not.toHaveBeenCalledWith("restore_backup", expect.anything());
    expect(screen.getByText(/Die aktuellen Daten werden überschrieben/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Wiederherstellung bestätigen" }));
    expect(await screen.findByText(/2 Dateien wiederhergestellt/)).toBeInTheDocument();
    expect(screen.getByText(/backup-safety.zip/)).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("restore_backup", { id: wpf.id });
});

it("finds the former suite, previews field changes and imports after a backup", async () => {
    show();
    fireEvent.click(screen.getByRole("button", { name: "Alte Suite suchen" }));
    expect(await screen.findByText(/1 möglicher Installationsordner gefunden/)).toBeInTheDocument();
    expect(screen.getByText(/Einstellungen, Alert-Dateien/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Import-Vorschau" }));
    expect(await screen.findByText(/Obs.Host: "127.0.0.1" → "10.0.0.9"/)).toBeInTheDocument();
    expect(screen.getByText("Alert-Dateien wurden erkannt.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Ausgewählten Fund importieren" }));
    await waitFor(() =>
        expect(invoke).toHaveBeenCalledWith("import_legacy", { sourcePath: "/docs/StreamingSuite" }),
    );
    expect(await screen.findByText(/Migration abgeschlossen/)).toBeInTheDocument();
    expect(screen.getByText(/backup-pre-migration.zip/)).toBeInTheDocument();
});

it("reports when no former suite exists", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "list_backups" ? [] : []));
    show();
    fireEvent.click(screen.getByRole("button", { name: "Alte Suite suchen" }));
    expect(await screen.findByText("Keine alte Suite automatisch gefunden.")).toBeInTheDocument();
    expect(screen.getByText("Noch keine Backups vorhanden.")).toBeInTheDocument();
});
