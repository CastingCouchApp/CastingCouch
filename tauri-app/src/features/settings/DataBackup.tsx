import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { tauriInvoke } from "../../lib/api";
import { Button } from "../../components/ui/button";
import { Card } from "../../components/ui/card";

type BackupInfo = {
    id: string;
    path: string;
    createdAt: string | null;
    version: string;
    reason: string;
    sizeBytes: number;
    fileCount: number;
    hasManifest: boolean;
};
type BackupPreview = {
    backup: BackupInfo;
    entries: { path: string; sizeBytes: number; action: string }[];
    kept: string[];
    warnings: string[];
};
type RestoreResult = { restored: number; safetyBackup: BackupInfo; warnings: string[] };
type LegacyCandidate = { sourcePath: string; displayName: string; detectedItems: string[] };
type LegacyPlan = {
    sourcePath: string;
    importedItems: string[];
    changes: { field: string; current: unknown; imported: unknown }[];
    warnings: string[];
};

const selectClass = "mt-1 w-full rounded-md border border-border bg-panel px-3 py-1.5 text-sm";
const size = (bytes: number) =>
    bytes >= 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
const date = (value: string | null) => (value ? new Date(value).toLocaleString("de-DE") : "Datum unbekannt");

/** SYS4: data backup, restore preview with safety copy, and import from the former suite. */
export function DataBackup() {
    return (
        <Card className="space-y-4">
            <h2 className="text-lg font-medium">Datensicherung & Migration</h2>
            <Backups />
            <LegacyImport />
        </Card>
    );
}

function Backups() {
    const client = useQueryClient();
    const [selected, setSelected] = useState("");
    const [confirm, setConfirm] = useState(false);
    const [notice, setNotice] = useState<string | null>(null);
    const backups = useQuery({
        queryKey: ["backups"],
        queryFn: () => tauriInvoke<BackupInfo[]>("list_backups"),
    });
    const list = backups.data ?? [];
    const current = list.some((b) => b.id === selected) ? selected : (list[0]?.id ?? "");
    const create = useMutation({
        mutationFn: () => tauriInvoke<BackupInfo>("create_backup"),
        onSuccess: (backup) => {
            setNotice(`Backup erstellt: ${backup.id}`);
            void client.invalidateQueries({ queryKey: ["backups"] });
        },
    });
    const preview = useMutation({
        mutationFn: (id: string) => tauriInvoke<BackupPreview>("preview_backup", { id }),
    });
    const restore = useMutation({
        mutationFn: (id: string) => tauriInvoke<RestoreResult>("restore_backup", { id }),
        onSuccess: (result) => {
            setConfirm(false);
            setNotice(
                `${result.restored} Dateien wiederhergestellt. Sicherheitskopie des vorherigen Stands: ${result.safetyBackup.id}. Bitte die App neu starten, damit alle Module die Daten neu laden.`,
            );
            void client.invalidateQueries();
        },
    });
    const busy = create.isPending || preview.isPending || restore.isPending;
    const shown = preview.data?.backup.id === current ? preview.data : null;
    return (
        <section className="space-y-2">
            <h3 className="font-medium">Backups</h3>
            <p className="text-sm text-text-secondary">
                Enthält Einstellungen, Profile, Overlay-Layouts/-Assets und App-Daten aus dem Datenordner. Wiederherstellen legt
                vorher automatisch eine Sicherheitskopie an.
            </p>
            {backups.error && <p role="alert">{String(backups.error)}</p>}
            {backups.isSuccess && !list.length && <p>Noch keine Backups vorhanden.</p>}
            {list.length > 0 && (
                <label className="block text-sm">
                    Backup
                    <select
                        className={selectClass}
                        value={current}
                        onChange={(e) => {
                            setSelected(e.target.value);
                            setConfirm(false);
                            preview.reset();
                        }}
                    >
                        {list.map((b) => (
                            <option key={b.id} value={b.id}>
                                {date(b.createdAt)} · {b.version} · {b.reason} · {b.fileCount} Dateien · {size(b.sizeBytes)}
                            </option>
                        ))}
                    </select>
                </label>
            )}
            <div className="flex flex-wrap gap-2">
                <Button variant="ghost" disabled={busy} onClick={() => create.mutate()}>
                    Backup jetzt erstellen
                </Button>
                <Button variant="ghost" disabled={busy || !current} onClick={() => preview.mutate(current)}>
                    Vorschau anzeigen
                </Button>
                <Button
                    variant="ghost"
                    disabled={busy || !current}
                    onClick={() => {
                        setConfirm(true);
                        if (preview.data?.backup.id !== current) preview.mutate(current);
                    }}
                >
                    Ausgewähltes Backup wiederherstellen
                </Button>
            </div>
            {shown && (
                <div className="space-y-1 text-sm">
                    <table aria-label="Backup-Inhalt" className="w-full text-left">
                        <thead>
                            <tr>
                                <th>Datei</th>
                                <th>Größe</th>
                                <th>Aktion</th>
                            </tr>
                        </thead>
                        <tbody>
                            {shown.entries.map((e) => (
                                <tr key={e.path}>
                                    <td className="break-all">{e.path}</td>
                                    <td>{size(e.sizeBytes)}</td>
                                    <td>{e.action}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                    {shown.kept.length > 0 && (
                        <p>Nicht im Backup, bleibt unverändert: {shown.kept.join(", ")}</p>
                    )}
                    {shown.warnings.map((w) => (
                        <p key={w} className="text-text-secondary">
                            {w}
                        </p>
                    ))}
                </div>
            )}
            {confirm && (
                <div role="alertdialog" aria-label="Backup wiederherstellen" className="space-y-2 rounded border border-border p-3">
                    <p>
                        Backup wirklich wiederherstellen? Die aktuellen Daten werden überschrieben; der jetzige Stand wird vorher
                        gesichert.
                    </p>
                    <div className="flex gap-2">
                        <Button disabled={busy || !shown} onClick={() => restore.mutate(current)}>
                            Wiederherstellung bestätigen
                        </Button>
                        <Button variant="ghost" onClick={() => setConfirm(false)}>
                            Abbrechen
                        </Button>
                    </div>
                </div>
            )}
            {[create.error, preview.error, restore.error]
                .filter(Boolean)
                .map((error) => (
                    <p role="alert" key={String(error)}>
                        {String(error)}
                    </p>
                ))}
            {notice && <p role="status">{notice}</p>}
        </section>
    );
}

function LegacyImport() {
    const client = useQueryClient();
    const [source, setSource] = useState("");
    const detect = useMutation({
        mutationFn: () => tauriInvoke<LegacyCandidate[]>("detect_legacy_installations"),
        onSuccess: (found) => setSource(found[0]?.sourcePath ?? ""),
    });
    const preview = useMutation({
        mutationFn: (sourcePath: string) => tauriInvoke<LegacyPlan>("preview_legacy_import", { sourcePath }),
    });
    const run = useMutation({
        mutationFn: (sourcePath: string) =>
            tauriInvoke<{ plan: LegacyPlan; backup: BackupInfo }>("import_legacy", { sourcePath }),
        onSuccess: () => void client.invalidateQueries(),
    });
    const found = detect.data ?? [];
    const busy = detect.isPending || preview.isPending || run.isPending;
    return (
        <section className="space-y-2">
            <h3 className="font-medium">Migration aus der bisherigen Suite</h3>
            <Button variant="ghost" disabled={busy} onClick={() => detect.mutate()}>
                Alte Suite suchen
            </Button>
            {detect.isSuccess && (
                <p>
                    {found.length
                        ? `${found.length} möglicher Installationsordner gefunden.`
                        : "Keine alte Suite automatisch gefunden."}
                </p>
            )}
            {found.length > 0 && (
                <>
                    <fieldset className="space-y-1">
                        {found.map((c) => (
                            <label key={c.sourcePath} className="block text-sm">
                                <input
                                    type="radio"
                                    name="legacy-source"
                                    checked={source === c.sourcePath}
                                    onChange={() => {
                                        setSource(c.sourcePath);
                                        preview.reset();
                                    }}
                                />{" "}
                                {c.sourcePath} — {c.detectedItems.join(", ") || "keine bekannten Daten"}
                            </label>
                        ))}
                    </fieldset>
                    <div className="flex flex-wrap gap-2">
                        <Button variant="ghost" disabled={busy || !source} onClick={() => preview.mutate(source)}>
                            Import-Vorschau
                        </Button>
                        <Button
                            variant="ghost"
                            disabled={busy || preview.data?.sourcePath !== source}
                            onClick={() => run.mutate(source)}
                        >
                            Ausgewählten Fund importieren
                        </Button>
                    </div>
                </>
            )}
            {preview.data && (
                <div className="text-sm">
                    <p>Importiert: {preview.data.importedItems.join(", ") || "nichts"}</p>
                    <ul>
                        {preview.data.changes.map((c) => (
                            <li key={c.field}>
                                {c.field}: {JSON.stringify(c.current ?? null)} → {JSON.stringify(c.imported)}
                            </li>
                        ))}
                    </ul>
                    {preview.data.warnings.map((w) => (
                        <p key={w}>{w}</p>
                    ))}
                    <p className="text-text-secondary">Vor dem Import wird automatisch ein Backup erstellt.</p>
                </div>
            )}
            {run.data && (
                <p role="status">
                    Migration abgeschlossen. Importiert: {run.data.plan.importedItems.join(", ")}. Backup des vorherigen
                    Stands: {run.data.backup.id}
                </p>
            )}
            {[detect.error, preview.error, run.error]
                .filter(Boolean)
                .map((error) => (
                    <p role="alert" key={String(error)}>
                        {String(error)}
                    </p>
                ))}
        </section>
    );
}
