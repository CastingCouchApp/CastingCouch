import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { tauriInvoke } from "../../lib/api";
import type { AudioBatchResult, ObsAudioAction } from "../../lib/command-contract";
import { Button } from "../../components/ui/button";
import { Input } from "../../components/ui/input";

const selectClass = "rounded border border-border bg-panel px-2 py-1";
type Profile = { Name: string; Inputs?: unknown[] };
const groups = [
    ["microphone", "Mikrofone"],
    ["game", "Spiel/Desktop"],
    ["music", "Musik"],
    ["browser", "Browser/Alerts"],
] as const;

/** C# Services → OBS mixer: group mute/solo/volume and saved audio profiles. */
export function ObsAudioGroups({ onChanged }: { onChanged?: () => void }) {
    const client = useQueryClient();
    const [group, setGroup] = useState("game");
    const [volume, setVolume] = useState("0");
    const [profile, setProfile] = useState("");
    const [profileName, setProfileName] = useState("");
    const [notice, setNotice] = useState<{ text: string; error: boolean } | null>(null);
    const profiles = useQuery({
        queryKey: ["obs-audio-profiles"],
        queryFn: () => tauriInvoke<Profile[]>("obs_audio_profiles"),
        retry: false,
    });
    const sorted = [...(Array.isArray(profiles.data) ? profiles.data : [])].sort((a, b) =>
        a.Name.localeCompare(b.Name, "de", { sensitivity: "base" }),
    );
    const selected =
        sorted.find((p) => p.Name === profile)?.Name ?? sorted[0]?.Name ?? "";
    const report = (result: AudioBatchResult) =>
        setNotice({
            text: result.failed.length
                ? `${result.message} (${result.failed.join(", ")})`
                : result.message,
            error: false,
        });
    const fail = (error: unknown) => setNotice({ text: String(error), error: true });
    const action = useMutation({
        mutationFn: (value: ObsAudioAction) =>
            tauriInvoke<AudioBatchResult>("obs_audio", { action: value }),
        onSuccess: (result) => {
            report(result);
            onChanged?.();
        },
        onError: fail,
    });
    const setProfiles = (list: Profile[]) =>
        client.setQueryData(["obs-audio-profiles"], list);
    const save = useMutation({
        mutationFn: (name: string) =>
            tauriInvoke<Profile[]>("save_obs_audio_profile", { name }),
        onSuccess: (list, name) => {
            setProfiles(list);
            setProfile(name);
            setNotice({ text: `Profil „${name}“ gespeichert.`, error: false });
        },
        onError: fail,
    });
    const apply = useMutation({
        mutationFn: (name: string) =>
            tauriInvoke<AudioBatchResult>("apply_obs_audio_profile", { name }),
        onSuccess: (result) => {
            report(result);
            onChanged?.();
        },
        onError: fail,
    });
    const remove = useMutation({
        mutationFn: (name: string) =>
            tauriInvoke<Profile[]>("delete_obs_audio_profile", { name }),
        onSuccess: (list, name) => {
            setProfiles(list);
            setProfile("");
            setNotice({ text: `Profil „${name}“ gelöscht.`, error: false });
        },
        onError: fail,
    });
    const busy = action.isPending || save.isPending || apply.isPending || remove.isPending;
    const run = (value: ObsAudioAction) => {
        setNotice(null);
        action.mutate(value);
    };
    return (
        <fieldset className="space-y-3" disabled={busy}>
            <legend className="font-semibold">Audiomixer</legend>
            <div className="flex flex-wrap gap-2">
                <Button variant="ghost" onClick={() => run({ action: "mute_all", muted: true })}>
                    Alle muten
                </Button>
                <Button variant="ghost" onClick={() => run({ action: "mute_all", muted: false })}>
                    Alle entmuten
                </Button>
                <Button
                    variant="ghost"
                    onClick={() => run({ action: "solo_category", category: "microphone" })}
                >
                    Nur Mikrofone
                </Button>
                <Button
                    variant="ghost"
                    onClick={() => run({ action: "solo_category", category: "game" })}
                >
                    Nur Spiel/Desktop
                </Button>
            </div>
            <div className="flex flex-wrap items-end gap-2">
                <label>
                    Audiogruppe{" "}
                    <select
                        className={selectClass}
                        value={group}
                        onChange={(e) => setGroup(e.target.value)}
                    >
                        {groups.map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                </label>
                <Button
                    variant="ghost"
                    onClick={() => run({ action: "mute_category", category: group, muted: true })}
                >
                    Gruppe muten
                </Button>
                <Button
                    variant="ghost"
                    onClick={() => run({ action: "mute_category", category: group, muted: false })}
                >
                    Gruppe entmuten
                </Button>
                <label>
                    Gruppenpegel (dB)
                    <Input
                        inputMode="decimal"
                        value={volume}
                        onChange={(e) => setVolume(e.target.value)}
                    />
                </label>
                <Button
                    variant="ghost"
                    onClick={() => {
                        const db = Number(volume.trim().replace(",", "."));
                        if (!volume.trim() || !Number.isFinite(db)) {
                            setNotice({ text: "Ungültiger Gruppenpegel.", error: true });
                            return;
                        }
                        run({ action: "set_category_volume", category: group, volumeDb: db });
                    }}
                >
                    Gruppenpegel setzen
                </Button>
            </div>
            <div className="flex flex-wrap items-end gap-2">
                <label>
                    Audio-Profil{" "}
                    <select
                        className={selectClass}
                        value={selected}
                        disabled={!sorted.length}
                        onChange={(e) => setProfile(e.target.value)}
                    >
                        {sorted.map((p) => (
                            <option key={p.Name} value={p.Name}>
                                {p.Name} ({p.Inputs?.length ?? 0} Quellen)
                            </option>
                        ))}
                    </select>
                </label>
                <Button
                    variant="ghost"
                    disabled={!selected}
                    onClick={() => {
                        setNotice(null);
                        apply.mutate(selected);
                    }}
                >
                    Profil anwenden
                </Button>
                <Button
                    variant="ghost"
                    disabled={!selected}
                    onClick={() => {
                        setNotice(null);
                        remove.mutate(selected);
                    }}
                >
                    Profil löschen
                </Button>
                <label>
                    Profilname
                    <Input
                        value={profileName}
                        onChange={(e) => setProfileName(e.target.value)}
                    />
                </label>
                <Button
                    variant="ghost"
                    onClick={() => {
                        const name = profileName.trim();
                        if (!name) {
                            setNotice({
                                text: "Bitte einen Namen für das Audio-Profil eingeben.",
                                error: true,
                            });
                            return;
                        }
                        setNotice(null);
                        save.mutate(name);
                    }}
                >
                    Aktuellen Mix speichern
                </Button>
            </div>
            {profiles.isError && <p role="alert">{String(profiles.error)}</p>}
            {notice && <p role={notice.error ? "alert" : "status"}>{notice.text}</p>}
        </fieldset>
    );
}
