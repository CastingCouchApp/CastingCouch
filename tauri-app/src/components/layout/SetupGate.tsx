import { useState, type ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { tauriInvoke } from "../../lib/api";
import type { FirstRunDraft, LegalDocument } from "../../lib/command-contract";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Card } from "../ui/card";

export type SetupStatus = {
    consentRequired: boolean;
    firstRunRequired: boolean;
    documents: LegalDocument[];
    draft: FirstRunDraft | null;
    warnings: string[];
};
const key = ["setup-status"];

/** Startup order of the WPF app: legal consent, then first-run wizard, then the app. */
export function SetupGate({
    children,
    onCompleted,
}: {
    children: ReactNode;
    onCompleted?: (openSettings: boolean) => void;
}) {
    const status = useQuery({
        queryKey: key,
        queryFn: () => tauriInvoke<SetupStatus>("setup_status"),
        retry: false,
        staleTime: Infinity,
    });
    if (status.isPending) return <p className="p-8">Einrichtung wird geprüft…</p>;
    if (status.isError)
        return (
            <main className="p-8">
                <h1>Einrichtung konnte nicht geprüft werden</h1>
                <p role="alert">{String(status.error)}</p>
            </main>
        );
    const data = status.data;
    if (!data?.consentRequired && !data?.firstRunRequired) return <>{children}</>;
    return (
        <main className="flex min-h-screen items-start justify-center bg-window p-6 font-app text-text">
            <Card className="w-full max-w-2xl space-y-4">
                {data.warnings?.map((warning) => (
                    <p key={warning} role="status" className="text-sm text-text-secondary">
                        {warning}
                    </p>
                ))}
                {data.consentRequired ? (
                    <LegalConsent documents={data.documents} />
                ) : (
                    data.draft && <FirstRunWizard initial={data.draft} onCompleted={onCompleted} />
                )}
            </Card>
        </main>
    );
}

function useSetupMutation<T>(fn: (value: T) => Promise<SetupStatus>) {
    const client = useQueryClient();
    return useMutation({
        mutationFn: fn,
        onSuccess: (next) => {
            client.setQueryData(key, next);
            void client.invalidateQueries({ queryKey: ["settings"] });
        },
    });
}

const quit = () => void tauriInvoke("quit_app");

export function LegalDocumentView({ documents }: { documents: LegalDocument[] }) {
    const [tab, setTab] = useState(0);
    const doc = documents[tab];
    return (
        <div className="space-y-2">
            <div role="tablist" className="flex gap-2">
                {documents.map((d, index) => (
                    <button
                        key={d.id}
                        role="tab"
                        aria-selected={index === tab}
                        className={index === tab ? "font-semibold underline" : ""}
                        onClick={() => setTab(index)}
                    >
                        {d.id === "eula" ? "EULA" : "Datenschutz"}
                    </button>
                ))}
            </div>
            {doc && (
                <section role="tabpanel" aria-label={doc.title}>
                    <h3 className="font-semibold">
                        {doc.title} <span className="text-xs text-text-secondary">({doc.version})</span>
                    </h3>
                    <pre className="max-h-72 overflow-auto whitespace-pre-wrap rounded border border-border p-3 text-sm">
                        {doc.text}
                    </pre>
                </section>
            )}
            {documents.some((d) => d.draft) && (
                <p className="text-sm text-text-secondary">
                    Hinweis: Die mitgelieferten Rechtstexte sind technische Entwürfe und vor einer
                    Veröffentlichung juristisch zu prüfen.
                </p>
            )}
        </div>
    );
}

function LegalConsent({ documents }: { documents: LegalDocument[] }) {
    const [eula, setEula] = useState(false);
    const [privacy, setPrivacy] = useState(false);
    const [error, setError] = useState("");
    const accept = useSetupMutation(() =>
        tauriInvoke<SetupStatus>("accept_legal_documents", {
            eulaAccepted: eula,
            privacyAcknowledged: privacy,
        }),
    );
    return (
        <>
            <h1 className="text-xl font-semibold">Rechtliche Hinweise</h1>
            <p className="text-text-secondary">Vor der Nutzung müssen die aktuellen Dokumente bestätigt werden.</p>
            <LegalDocumentView documents={documents} />
            <label className="block">
                <input type="checkbox" checked={eula} onChange={(e) => setEula(e.target.checked)} /> Ich
                akzeptiere die Endbenutzer-Lizenzvereinbarung.
            </label>
            <label className="block">
                <input type="checkbox" checked={privacy} onChange={(e) => setPrivacy(e.target.checked)} /> Ich
                habe die Datenschutzhinweise zur Kenntnis genommen.
            </label>
            {(error || accept.error) && <p role="alert">{error || String(accept.error)}</p>}
            <div className="flex justify-end gap-2">
                <Button variant="ghost" onClick={quit}>
                    Beenden
                </Button>
                <Button
                    disabled={accept.isPending}
                    onClick={() => {
                        if (!eula || !privacy) {
                            setError("Bitte beide Bestätigungen aktivieren.");
                            return;
                        }
                        setError("");
                        accept.mutate(undefined);
                    }}
                >
                    Bestätigen und fortfahren
                </Button>
            </div>
        </>
    );
}

const steps = ["Willkommen", "Branding", "OBS", "Overlay", "Abschluss"];

function validate(step: number, d: FirstRunDraft): string {
    if (step === 1 && !d.displayName.trim()) return "Bitte einen Anzeigenamen eintragen.";
    if (step === 2) {
        if (!d.obsHost.trim() || !Number.isInteger(d.obsPort) || d.obsPort < 1 || d.obsPort > 65535)
            return "Bitte einen gültigen OBS-Port eintragen.";
        if ([d.startScene, d.liveScene, d.pauseScene, d.endScene].some((s) => !s.trim()))
            return "Bitte alle OBS-Szenennamen eintragen.";
    }
    return "";
}

function FirstRunWizard({
    initial,
    onCompleted,
}: {
    initial: FirstRunDraft;
    onCompleted?: (openSettings: boolean) => void;
}) {
    const [step, setStep] = useState(0);
    const [draft, setDraft] = useState(initial);
    const [error, setError] = useState("");
    const [openSettings, setOpenSettings] = useState(true);
    const complete = useSetupMutation((value: FirstRunDraft) =>
        tauriInvoke<SetupStatus>("complete_first_run", { draft: value }),
    );
    const field = (label: string, name: keyof FirstRunDraft) => (
        <label className="block">
            {label}
            <Input
                value={String(draft[name])}
                inputMode={name === "obsPort" ? "numeric" : undefined}
                onChange={(e) =>
                    setDraft({
                        ...draft,
                        [name]: name === "obsPort" ? Number(e.target.value) : e.target.value,
                    })
                }
            />
        </label>
    );
    const last = step === steps.length - 1;
    return (
        <>
            <div>
                <p className="text-sm text-text-secondary">CastingCouch – Ersteinrichtung</p>
                <p className="text-sm">
                    Schritt {step + 1} von {steps.length}: {steps[step]}
                </p>
            </div>
            {step === 0 && (
                <>
                    <h1 className="text-xl font-semibold">Willkommen bei der CastingCouch</h1>
                    <p>
                        Dieser Assistent richtet die Grundwerte ein. Twitch und Spotify werden anschließend
                        unter Dienste autorisiert.
                    </p>
                </>
            )}
            {step === 1 && (
                <>
                    <h2 className="text-lg font-semibold">Name und Kanal</h2>
                    {field("Anzeigename", "displayName")}
                    {field("Twitch-Kanalname", "channelName")}
                </>
            )}
            {step === 2 && (
                <>
                    <h2 className="text-lg font-semibold">OBS</h2>
                    {field("Host", "obsHost")}
                    {field("Port", "obsPort")}
                    {field("Startszene", "startScene")}
                    {field("Live-Szene", "liveScene")}
                    {field("Pausenszene", "pauseScene")}
                    {field("Endszene", "endScene")}
                </>
            )}
            {step === 3 && (
                <>
                    <h2 className="text-lg font-semibold">Overlay</h2>
                    <p>Canvas und Widgets laufen über den lokalen Overlay-Webserver (kein Ordner nötig).</p>
                    {field("Optionaler Datenordner (leer = Standard)", "overlayRoot")}
                    <p className="text-sm text-text-secondary">
                        OBS nutzt /view/default (Canvas) oder /w/… (Einzel-Widgets).
                    </p>
                </>
            )}
            {last && (
                <>
                    <h2 className="text-lg font-semibold">Zusammenfassung</h2>
                    <pre className="whitespace-pre-wrap text-sm">
                        {[
                            `Anzeigename: ${draft.displayName.trim()}`,
                            `Twitch-Kanal: ${draft.channelName.trim() || "–"}`,
                            `OBS: ${draft.obsHost.trim()}:${draft.obsPort}`,
                            `Start: ${draft.startScene} · Live: ${draft.liveScene} · Pause: ${draft.pauseScene} · Ende: ${draft.endScene}`,
                            `Overlay-Daten: ${draft.overlayRoot.trim() || "Standardpfad"}`,
                        ].join("\n")}
                    </pre>
                    <label className="block">
                        <input
                            type="checkbox"
                            checked={openSettings}
                            onChange={(e) => setOpenSettings(e.target.checked)}
                        />{" "}
                        Nach Abschluss die Einstellungen öffnen
                    </label>
                </>
            )}
            {(error || complete.error) && <p role="alert">{error || String(complete.error)}</p>}
            <div className="flex justify-between gap-2">
                <Button variant="ghost" onClick={quit}>
                    Abbrechen
                </Button>
                <div className="flex gap-2">
                    <Button
                        variant="ghost"
                        disabled={step === 0 || complete.isPending}
                        onClick={() => {
                            setError("");
                            setStep(step - 1);
                        }}
                    >
                        Zurück
                    </Button>
                    <Button
                        disabled={complete.isPending}
                        onClick={() => {
                            const message = validate(step, draft);
                            setError(message);
                            if (message) return;
                            if (!last) {
                                setStep(step + 1);
                                return;
                            }
                            complete.mutate(draft, {
                                onSuccess: () => onCompleted?.(openSettings),
                            });
                        }}
                    >
                        {last ? "Einrichtung abschließen" : "Weiter"}
                    </Button>
                </div>
            </div>
        </>
    );
}
