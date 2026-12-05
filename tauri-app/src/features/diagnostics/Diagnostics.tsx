import { useMemo, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { save } from "@tauri-apps/plugin-dialog";
import { tauriInvoke } from "../../lib/api";
import { Button } from "../../components/ui/button";
import { Card } from "../../components/ui/card";
import { Input } from "../../components/ui/input";

type Check = { area: string; status: string; detail: string; blocking: boolean };
type Snapshot = {
    modules: { id: string; name: string; state: string; detail: string }[];
    readiness: { checks: Check[]; score: number; ready: boolean; summary: string };
    runtime: {
        version: string;
        os: string;
        arch: string;
        memoryMb: number | null;
        dataRoot: string;
        logs: string;
        crashReports: string;
        overlayPort: number | null;
    };
};
export type LogEntry = {
    timestamp: string;
    level: string;
    category: string;
    message: string;
    exception: string | null;
    properties: Record<string, unknown>;
};
type ApiCall = {
    at: string;
    api: string;
    trigger: string;
    method: string;
    endpoint: string;
    status: number | null;
    durationMs: number;
    retryAfterSeconds: number | null;
    error: string | null;
};
type Inspector = {
    calls: ApiCall[];
    callsLastMinute: number;
    lastStatus: number | null;
    lastRetryAfterSeconds: number | null;
    methods: [string, number][];
};

const selectClass = "rounded border border-border bg-panel px-2 py-1 text-sm";
const stamp = () => new Date().toISOString().slice(0, 19).replace(/[-:]/g, "").replace("T", "-");
const pad = (n: number, width = 2) => String(n).padStart(width, "0");

/** C# copy/export format: `yyyy-MM-dd HH:mm:ss.fff [Level] Category: Message`. */
export function logText(entry: LogEntry) {
    const d = new Date(entry.timestamp);
    const time = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`;
    return `${time} [${entry.level}] ${entry.category}: ${entry.message}${entry.exception ? `\n${entry.exception}` : ""}`;
}

const tabs = ["Übersicht", "Logs", "Spotify API"] as const;

export function Diagnostics() {
    const [tab, setTab] = useState<(typeof tabs)[number]>("Übersicht");
    return (
        <div className="space-y-4">
            <div>
                <h1 className="text-2xl font-semibold">Systemdiagnose</h1>
                <p className="text-text-secondary">Verbindungen, Konfiguration, Laufzeit und Logs prüfen</p>
            </div>
            <div role="tablist" className="flex gap-2">
                {tabs.map((t) => (
                    <button
                        key={t}
                        role="tab"
                        aria-selected={tab === t}
                        className={tab === t ? "font-semibold underline" : ""}
                        onClick={() => setTab(t)}
                    >
                        {t}
                    </button>
                ))}
            </div>
            {tab === "Übersicht" && <Overview />}
            {tab === "Logs" && <Logs />}
            {tab === "Spotify API" && <SpotifyInspector />}
        </div>
    );
}

function Overview() {
    const snapshot = useQuery({
        queryKey: ["diagnostics"],
        queryFn: () => tauriInvoke<Snapshot>("diagnostics_snapshot"),
    });
    const support = useMutation({
        mutationFn: async () => {
            const path = await save({
                defaultPath: `CreatorControlSuite-Support-${stamp()}.ccssupport`,
                filters: [{ name: "Supportpaket", extensions: ["ccssupport"] }],
            });
            if (!path) return null;
            return { path, warnings: await tauriInvoke<string[]>("create_support_package", { path }) };
        },
    });
    const open = (folder: string) => void tauriInvoke("open_diagnostics_folder", { folder });
    const data = snapshot.data;
    return (
        <>
            <div className="flex flex-wrap gap-2">
                <Button variant="ghost" onClick={() => void snapshot.refetch()}>
                    Diagnose ausführen
                </Button>
                <Button variant="ghost" disabled={support.isPending} onClick={() => support.mutate()}>
                    Supportpaket erstellen
                </Button>
                <Button variant="ghost" onClick={() => open("crash")}>
                    Crashberichte öffnen
                </Button>
                <Button variant="ghost" onClick={() => open("logs")}>
                    Log-Ordner öffnen
                </Button>
            </div>
            {support.data && (
                <div role="status">
                    <p>Supportpaket gespeichert: {support.data.path}</p>
                    {support.data.warnings.map((w) => (
                        <p key={w} className="text-sm text-text-secondary">
                            {w}
                        </p>
                    ))}
                    <p className="text-sm text-text-secondary">
                        OAuth-Tokens und Schlüsselbund-Secrets werden nicht exportiert.
                    </p>
                </div>
            )}
            {support.error && <p role="alert">{String(support.error)}</p>}
            {snapshot.error && <p role="alert">{String(snapshot.error)}</p>}
            {data && (
                <>
                    <Card className="space-y-2">
                        <h2 className="text-lg font-medium">
                            {data.readiness.ready ? "Bereit" : "Noch nicht bereit"}
                        </h2>
                        <p>{data.readiness.summary}</p>
                        <table aria-label="Readiness" className="w-full text-left text-sm">
                            <thead>
                                <tr>
                                    <th>Bereich</th>
                                    <th>Status</th>
                                    <th>Detail</th>
                                    <th></th>
                                </tr>
                            </thead>
                            <tbody>
                                {data.readiness.checks.map((c) => (
                                    <tr key={c.area}>
                                        <td>{c.area}</td>
                                        <td>{c.status}</td>
                                        <td>{c.detail}</td>
                                        <td>{c.blocking ? "Blocker" : ""}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </Card>
                    <Card className="space-y-1">
                        <h2 className="text-lg font-medium">Module</h2>
                        {data.modules.map((m) => (
                            <p key={m.id}>
                                {m.name}: {m.state}
                                {m.detail ? ` – ${m.detail}` : ""}
                            </p>
                        ))}
                    </Card>
                    <Card className="space-y-1 text-sm">
                        <h2 className="text-lg font-medium">Laufzeit</h2>
                        <p>
                            Version {data.runtime.version} · {data.runtime.os}/{data.runtime.arch}
                        </p>
                        <p>Arbeitsspeicher der App: {data.runtime.memoryMb ?? "unbekannt"} MB</p>
                        <p className="break-all">Datenordner: {data.runtime.dataRoot}</p>
                        <p>Overlay-Port: {data.runtime.overlayPort ?? "nicht gestartet"}</p>
                    </Card>
                </>
            )}
        </>
    );
}

function Logs() {
    const [paused, setPaused] = useState(false);
    const [level, setLevel] = useState("all");
    const [search, setSearch] = useState("");
    const [selected, setSelected] = useState<number | null>(null);
    const [notice, setNotice] = useState("");
    const logs = useQuery({
        queryKey: ["diagnostics-logs"],
        queryFn: () => tauriInvoke<LogEntry[]>("diagnostics_logs", { max: 1000 }),
        refetchInterval: paused ? false : 3000,
    });
    const visible = useMemo(() => {
        const term = search.trim().toLowerCase();
        return (logs.data ?? []).filter(
            (e) =>
                (level === "all" || e.level === level) &&
                (!term ||
                    [e.message, e.category, e.exception ?? ""].some((v) => v.toLowerCase().includes(term))),
        );
    }, [logs.data, level, search]);
    const exportLogs = useMutation({
        mutationFn: async () => {
            const path = await save({
                defaultPath: `CreatorControlSuite-Logs-${stamp()}.txt`,
                filters: [{ name: "Text", extensions: ["txt"] }],
            });
            return path ? tauriInvoke<number>("export_logs", { path }) : null;
        },
        onSuccess: (count) => count !== null && setNotice(`Logs wurden exportiert (${count} Einträge).`),
    });
    const entry = selected !== null ? visible[selected] : undefined;
    return (
        <Card className="space-y-3">
            <div className="flex flex-wrap items-end gap-2">
                <Button variant="ghost" onClick={() => void logs.refetch()}>
                    Logs aktualisieren
                </Button>
                <Button variant="ghost" onClick={() => setPaused(!paused)}>
                    {paused ? "Log-Aktualisierung fortsetzen" : "Log-Aktualisierung pausieren"}
                </Button>
                <Button
                    variant="ghost"
                    disabled={!entry}
                    onClick={() =>
                        entry &&
                        navigator.clipboard
                            .writeText(logText(entry))
                            .then(() => setNotice("Log kopiert."), (e) => setNotice(String(e)))
                    }
                >
                    Ausgewählten Log kopieren
                </Button>
                <Button variant="ghost" disabled={exportLogs.isPending} onClick={() => exportLogs.mutate()}>
                    Logs exportieren
                </Button>
                <label className="text-sm">
                    Level{" "}
                    <select className={selectClass} value={level} onChange={(e) => setLevel(e.target.value)}>
                        <option value="all">Alle</option>
                        <option value="Information">Information</option>
                        <option value="Warning">Warning</option>
                        <option value="Error">Error</option>
                        <option value="Critical">Critical</option>
                    </select>
                </label>
                <label className="text-sm">
                    Suche
                    <Input value={search} onChange={(e) => setSearch(e.target.value)} />
                </label>
            </div>
            {notice && <p role="status">{notice}</p>}
            {(logs.error || exportLogs.error) && <p role="alert">{String(logs.error ?? exportLogs.error)}</p>}
            {logs.isSuccess && !visible.length && <p>Keine passenden Logeinträge.</p>}
            <ul className="max-h-[60vh] overflow-auto font-mono text-xs">
                {visible.map((e, index) => (
                    <li
                        key={`${e.timestamp}-${index}`}
                        aria-selected={index === selected}
                        className={index === selected ? "bg-nav-active" : "cursor-pointer"}
                        onClick={() => setSelected(index)}
                    >
                        {logText(e)}
                    </li>
                ))}
            </ul>
        </Card>
    );
}

function SpotifyInspector() {
    const [filter, setFilter] = useState("all");
    const inspector = useQuery({
        queryKey: ["spotify-api-inspector", filter],
        queryFn: () => tauriInvoke<Inspector>("spotify_api_inspector", { filter }),
        refetchInterval: 5000,
    });
    const data = inspector.data;
    return (
        <Card className="space-y-3">
            <div className="flex flex-wrap items-end gap-2">
                <Button variant="ghost" onClick={() => void inspector.refetch()}>
                    Inspector aktualisieren
                </Button>
                <label className="text-sm">
                    Filter{" "}
                    <select className={selectClass} value={filter} onChange={(e) => setFilter(e.target.value)}>
                        <option value="all">Alle Aufrufe</option>
                        <option value="get">Nur GET</option>
                        <option value="write">Nur Schreibzugriffe</option>
                        <option value="errors">Nur Fehler</option>
                        <option value="oauth">Nur OAuth</option>
                    </select>
                </label>
            </div>
            {inspector.error && <p role="alert">{String(inspector.error)}</p>}
            {data && (
                <>
                    <div className="flex flex-wrap gap-4 text-sm">
                        <span>Aufrufe letzte Minute: {data.callsLastMinute}</span>
                        <span>Letzter Status: {data.lastStatus ?? "–"}</span>
                        <span>Retry-After: {data.lastRetryAfterSeconds ? `${data.lastRetryAfterSeconds} s` : "–"}</span>
                    </div>
                    <p className="text-xs text-text-secondary">
                        {data.methods.map(([method, count]) => `${method}: ${count}`).join(" · ")}
                    </p>
                    <table aria-label="Spotify-Aufrufe" className="w-full text-left text-xs">
                        <thead>
                            <tr>
                                <th>Zeit</th>
                                <th>API</th>
                                <th>Auslöser</th>
                                <th>Methode</th>
                                <th>Endpunkt</th>
                                <th>Status</th>
                                <th>Dauer</th>
                                <th>Details</th>
                            </tr>
                        </thead>
                        <tbody>
                            {data.calls.map((c, index) => (
                                <tr key={`${c.at}-${index}`}>
                                    <td>{new Date(c.at).toLocaleTimeString("de-DE")}</td>
                                    <td>{c.api}</td>
                                    <td>{c.trigger}</td>
                                    <td>{c.method}</td>
                                    <td className="break-all">{c.endpoint}</td>
                                    <td>{c.status ?? "Fehler"}</td>
                                    <td>{c.durationMs} ms</td>
                                    <td>{c.error ?? (c.retryAfterSeconds ? `Retry-After ${c.retryAfterSeconds} s` : "")}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </>
            )}
        </Card>
    );
}
