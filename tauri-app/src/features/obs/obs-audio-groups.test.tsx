import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { ObsAudioGroups } from "./ObsAudioGroups";

const invoke = vi.fn();
vi.mock("../../lib/api", () => ({
    tauriInvoke: (cmd: string, args: unknown) => invoke(cmd, args),
}));

let profiles: unknown[];
beforeEach(() => {
    profiles = [{ Name: "Talk", Inputs: [{ InputName: "Mic" }, { InputName: "Desktop" }] }];
    invoke.mockReset().mockImplementation(async (cmd: string, args: any) => {
        switch (cmd) {
            case "obs_audio_profiles":
                return profiles;
            case "obs_audio":
                return { applied: 2, failed: [], message: `ok ${args.action.action}` };
            case "save_obs_audio_profile":
                profiles = [...profiles, { Name: args.name, Inputs: [{ InputName: "Mic" }] }];
                return profiles;
            case "apply_obs_audio_profile":
                return {
                    applied: 1,
                    failed: ["Desktop"],
                    message: "Profil angewendet: 1 erfolgreich, 1 nicht verfügbar.",
                };
            case "delete_obs_audio_profile":
                profiles = profiles.filter((p: any) => p.Name !== args.name);
                return profiles;
        }
        throw new Error("unexpected " + cmd);
    });
});

function show() {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const onChanged = vi.fn();
    render(
        <QueryClientProvider client={client}>
            <ObsAudioGroups onChanged={onChanged} />
        </QueryClientProvider>,
    );
    return onChanged;
}

it("runs C# mixer group actions with the selected category and reports results", async () => {
    const onChanged = show();
    fireEvent.click(screen.getByRole("button", { name: "Alle muten" }));
    expect(await screen.findByRole("status")).toHaveTextContent("ok mute_all");
    expect(invoke).toHaveBeenCalledWith("obs_audio", { action: { action: "mute_all", muted: true } });
    fireEvent.click(screen.getByRole("button", { name: "Nur Mikrofone" }));
    await waitFor(() =>
        expect(invoke).toHaveBeenCalledWith("obs_audio", {
            action: { action: "solo_category", category: "microphone" },
        }),
    );
    fireEvent.change(screen.getByLabelText("Audiogruppe"), { target: { value: "music" } });
    fireEvent.click(screen.getByRole("button", { name: "Gruppe muten" }));
    await waitFor(() =>
        expect(invoke).toHaveBeenCalledWith("obs_audio", {
            action: { action: "mute_category", category: "music", muted: true },
        }),
    );
    fireEvent.change(screen.getByLabelText("Gruppenpegel (dB)"), { target: { value: "-12,5" } });
    fireEvent.click(screen.getByRole("button", { name: "Gruppenpegel setzen" }));
    await waitFor(() =>
        expect(invoke).toHaveBeenCalledWith("obs_audio", {
            action: { action: "set_category_volume", category: "music", volumeDb: -12.5 },
        }),
    );
    fireEvent.change(screen.getByLabelText("Gruppenpegel (dB)"), { target: { value: "laut" } });
    fireEvent.click(screen.getByRole("button", { name: "Gruppenpegel setzen" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Ungültiger Gruppenpegel.");
    expect(onChanged).toHaveBeenCalled();
});

it("saves, applies and deletes audio profiles with partial failures visible", async () => {
    show();
    expect(await screen.findByRole("option", { name: "Talk (2 Quellen)" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Profil anwenden" }));
    expect(await screen.findByRole("status")).toHaveTextContent("1 nicht verfügbar");
    expect(screen.getByRole("status")).toHaveTextContent("(Desktop)");
    expect(invoke).toHaveBeenCalledWith("apply_obs_audio_profile", { name: "Talk" });

    fireEvent.click(screen.getByRole("button", { name: "Aktuellen Mix speichern" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Bitte einen Namen");
    fireEvent.change(screen.getByLabelText("Profilname"), { target: { value: "Game" } });
    fireEvent.click(screen.getByRole("button", { name: "Aktuellen Mix speichern" }));
    expect(await screen.findByRole("option", { name: "Game (1 Quellen)" })).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("save_obs_audio_profile", { name: "Game" });

    fireEvent.change(screen.getByLabelText("Audio-Profil"), { target: { value: "Game" } });
    fireEvent.click(screen.getByRole("button", { name: "Profil löschen" }));
    await waitFor(() =>
        expect(screen.queryByRole("option", { name: "Game (1 Quellen)" })).not.toBeInTheDocument(),
    );
    expect(invoke).toHaveBeenCalledWith("delete_obs_audio_profile", { name: "Game" });
});
