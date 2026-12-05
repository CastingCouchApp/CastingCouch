import { useEffect, useState, type ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
    FALLBACK_POLL_MS,
    queryKeys,
    tauriInvoke,
    type NowPlaying,
    type ServiceStatus,
    type TwitchMetricsSnapshot,
} from "../../lib/api";
import type { AppSettings } from "../../lib/app-settings";
import { cn } from "../../lib/cn";

/** C# TitleBarWidgetVisibility keys (persisted in General.TitleBarHiddenWidgets). */
export const TITLE_BAR_WIDGETS = [
    { key: "Stream", label: "Stream" },
    { key: "Quality", label: "Qualität" },
    { key: "Music", label: "Musik" },
    { key: "Community", label: "Community" },
    { key: "Session", label: "Session" },
    { key: "Countdown", label: "Countdown" },
    { key: "Connections", label: "Verbindungen" },
] as const;

export function isTitleBarWidgetVisible(
    hidden: string[] | undefined,
    key: string,
) {
    return !(hidden ?? []).some(
        (item) => item.toLowerCase() === key.toLowerCase(),
    );
}

type Outputs = {
    stream?: {
        outputActive?: boolean;
        outputTimecode?: string;
        outputSkippedFrames?: number;
        outputTotalFrames?: number;
    } | null;
    stats?: { activeFps?: number } | null;
} | null;

type History = {
    active: {
        FollowersGained?: number;
        ViewerSamples?: { ViewerCount: number }[];
    } | null;
} | null;

function useStatus<T>(
    key: readonly unknown[],
    fetch: () => Promise<T>,
    interval = FALLBACK_POLL_MS,
    enabled = true,
) {
    return useQuery({
        queryKey: key,
        queryFn: fetch,
        refetchInterval: interval,
        enabled,
    }).data;
}

function clock(seconds: number) {
    const s = Math.max(0, Math.floor(seconds));
    const h = Math.floor(s / 3600);
    const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
    const ss = String(s % 60).padStart(2, "0");
    return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

export function TitleBarWidgets() {
    const client = useQueryClient();
    const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
    const settings = useQuery({
        queryKey: queryKeys.settings,
        queryFn: () => tauriInvoke<AppSettings>("get_settings"),
    }).data;
    const services = useStatus(queryKeys.services, () =>
        tauriInvoke<ServiceStatus[]>("service_statuses"),
    );
    const list = Array.isArray(services) ? services : [];
    const obsConnected = list.some(
        (s) => s.id === "obs" && s.state === "connected",
    );
    const outputs = useStatus(
        ["obs-outputs"],
        () => tauriInvoke<Outputs>("obs_output_status"),
        3000,
        obsConnected,
    );
    const playing = useStatus(queryKeys.nowPlaying, () =>
        tauriInvoke<NowPlaying | null>("now_playing"),
    );
    const metrics = useStatus(["twitch-metrics"], () =>
        tauriInvoke<TwitchMetricsSnapshot | null>("twitch_metrics_snapshot"),
    );
    const history = useStatus(["stream-history", undefined], () =>
        tauriInvoke<History>("stream_history_snapshot", { sessionId: null }),
    );
    const countdown = useStatus(
        ["countdown"],
        () =>
            tauriInvoke<{
                data?: {
                    isRunning?: string;
                    remainingSeconds?: string;
                    label?: string;
                };
            } | null>("countdown_status"),
        1000,
    );

    useEffect(() => {
        if (!menu) return;
        const close = () => setMenu(null);
        window.addEventListener("click", close);
        window.addEventListener("keydown", close);
        return () => {
            window.removeEventListener("click", close);
            window.removeEventListener("keydown", close);
        };
    }, [menu]);

    const save = useMutation({
        mutationFn: (change: (general: AppSettings["General"]) => void) => {
            const original = settings as AppSettings;
            const edited = structuredClone(original);
            change(edited.General);
            return tauriInvoke<AppSettings>("save_settings", {
                original,
                settings: edited,
            });
        },
        onSuccess: (saved) => client.setQueryData(queryKeys.settings, saved),
    });

    if (!settings?.General) return null;
    const hidden = settings.General.TitleBarHiddenWidgets ?? [];
    const cards = settings.General.TitleBarWidgetCardsEnabled === true;

    const stream = outputs?.stream;
    const live = stream?.outputActive === true;
    const total = stream?.outputTotalFrames ?? 0;
    const skipped = stream?.outputSkippedFrames ?? 0;
    const samples = history?.active?.ViewerSamples ?? [];
    const remaining = Number(countdown?.data?.remainingSeconds ?? 0);
    const connected = list.filter((s) => s.state === "connected").length;

    const content: Record<string, ReactNode> = {
        Stream: (
            <>
                <span
                    className={
                        live ? "font-semibold text-success" : "text-muted"
                    }
                >
                    {live ? "LIVE" : "OFFLINE"}
                </span>{" "}
                <span className="text-muted tabular-nums">
                    {live
                        ? (stream?.outputTimecode ?? "").split(".")[0]
                        : "00:00:00"}
                </span>
            </>
        ),
        Quality: obsConnected ? (
            <span className="tabular-nums">
                {Math.round(outputs?.stats?.activeFps ?? 0)} FPS · Drops{" "}
                {skipped} ({total > 0 ? Math.round((skipped / total) * 100) : 0}{" "}
                %)
            </span>
        ) : (
            <span className="text-muted">OBS nicht verbunden</span>
        ),
        Music: playing?.title ? (
            <span className="truncate">
                {playing.artist
                    ? `${playing.title} – ${playing.artist}`
                    : playing.title}
            </span>
        ) : (
            <span className="text-muted">Kein Titel</span>
        ),
        Community: (
            <span className="tabular-nums">
                {metrics?.viewerCount?.value ?? 0} Zuschauer ·{" "}
                {metrics?.followers?.value ?? 0} Follower ·{" "}
                {metrics?.chatters?.value ?? 0} Chatter
            </span>
        ),
        Session: history?.active ? (
            <span className="tabular-nums">
                Peak {Math.max(0, ...samples.map((s) => s.ViewerCount))} · Ø{" "}
                {samples.length
                    ? Math.round(
                          samples.reduce((sum, s) => sum + s.ViewerCount, 0) /
                              samples.length,
                      )
                    : 0}{" "}
                · Follower +{history.active.FollowersGained ?? 0}
            </span>
        ) : (
            <span className="text-muted">Keine Sitzung</span>
        ),
        Countdown:
            countdown?.data?.isRunning === "true" && remaining > 0 ? (
                <span className="tabular-nums">{`${countdown.data.label || "Countdown"} ${clock(remaining)}`}</span>
            ) : (
                <span className="text-muted">Aus</span>
            ),
        Connections: <span>{`${connected}/${list.length} verbunden`}</span>,
    };

    const visible = TITLE_BAR_WIDGETS.filter((w) =>
        isTitleBarWidgetVisible(hidden, w.key),
    );
    const item =
        "block w-full px-3 py-1.5 text-left text-sm hover:bg-nav-hover";

    return (
        <section
            role="region"
            aria-label="TitleBar-Widgets"
            className={cn(
                "mb-4 flex flex-wrap items-stretch text-xs",
                cards
                    ? "gap-2"
                    : "divide-x divide-border rounded-md border border-border",
            )}
            onContextMenu={(event) => {
                event.preventDefault();
                setMenu({ x: event.clientX, y: event.clientY });
            }}
        >
            {visible.length === 0 && (
                <span className="px-3 py-1.5 text-muted">
                    Alle TitleBar-Widgets ausgeblendet (Rechtsklick zum
                    Einblenden)
                </span>
            )}
            {visible.map((widget) => (
                <div
                    key={widget.key}
                    className={cn(
                        "flex min-w-0 max-w-xs flex-col px-3 py-1.5",
                        cards && "rounded-md border border-border bg-card",
                    )}
                >
                    <span className="text-[10px] font-semibold uppercase tracking-wide text-muted">
                        {widget.label}
                    </span>
                    <span className="truncate">{content[widget.key]}</span>
                </div>
            ))}
            {menu && (
                <div
                    role="menu"
                    aria-label="TitleBar-Widgets"
                    className="fixed z-50 min-w-56 rounded-md border border-border bg-card py-1 shadow-lg"
                    style={{ left: menu.x, top: menu.y }}
                    onClick={(event) => event.stopPropagation()}
                >
                    {TITLE_BAR_WIDGETS.map((widget) => {
                        const shown = isTitleBarWidgetVisible(
                            hidden,
                            widget.key,
                        );
                        return (
                            <button
                                key={widget.key}
                                type="button"
                                role="menuitemcheckbox"
                                aria-checked={shown}
                                className={item}
                                onClick={() => {
                                    setMenu(null);
                                    save.mutate((general) => {
                                        const rest = (
                                            general.TitleBarHiddenWidgets ?? []
                                        ).filter(
                                            (key) =>
                                                key.toLowerCase() !==
                                                widget.key.toLowerCase(),
                                        );
                                        general.TitleBarHiddenWidgets = shown
                                            ? [...rest, widget.key]
                                            : rest;
                                    });
                                }}
                            >
                                <span
                                    aria-hidden="true"
                                    className="inline-block w-4"
                                >
                                    {shown ? "✓" : ""}
                                </span>
                                {widget.label}
                            </button>
                        );
                    })}
                    <div className="my-1 border-t border-border" />
                    <button
                        type="button"
                        role="menuitemcheckbox"
                        aria-checked={cards}
                        className={item}
                        onClick={() => {
                            setMenu(null);
                            save.mutate((general) => {
                                general.TitleBarWidgetCardsEnabled = !cards;
                            });
                        }}
                    >
                        <span aria-hidden="true" className="inline-block w-4">
                            {cards ? "✓" : ""}
                        </span>
                        Als Cards darstellen
                    </button>
                    <button
                        type="button"
                        role="menuitem"
                        className={item}
                        onClick={() => {
                            setMenu(null);
                            save.mutate((general) => {
                                general.TitleBarHiddenWidgets = [];
                            });
                        }}
                    >
                        Alle Widgets einblenden
                    </button>
                </div>
            )}
        </section>
    );
}
