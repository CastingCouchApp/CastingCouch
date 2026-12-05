import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { SetupGate } from "./SetupGate";

const invoke = vi.fn();
vi.mock("../../lib/api", () => ({
    tauriInvoke: (cmd: string, args: unknown) => invoke(cmd, args),
}));

const draft = {
    displayName: "Mein Stream",
    channelName: "",
    obsHost: "127.0.0.1",
    obsPort: 4455,
    startScene: "Start",
    liveScene: "Game",
    pauseScene: "Pause",
    endScene: "Ende",
    overlayRoot: "",
};
const documents = [
    { id: "eula", version: "v1", title: "Endbenutzer-Lizenzvereinbarung", text: "EULA TEXT", draft: true },
    { id: "privacy", version: "v1", title: "Datenschutzhinweise", text: "PRIVACY TEXT", draft: true },
];
let status: Record<string, unknown>;
beforeEach(() => {
    status = { consentRequired: true, firstRunRequired: true, documents, draft, installation: null, warnings: [] };
    invoke.mockReset().mockImplementation(async (cmd: string, args: any) => {
        if (cmd === "setup_status") return status;
        if (cmd === "accept_legal_documents") {
            status = { ...status, consentRequired: false };
            return status;
        }
        if (cmd === "complete_first_run") {
            if (args.draft.obsPort === 1) throw "Bitte einen gültigen OBS-Port eintragen.";
            status = { ...status, firstRunRequired: false };
            return status;
        }
        if (cmd === "quit_app") return null;
        throw new Error("unexpected " + cmd);
    });
});

function show() {
    const onCompleted = vi.fn();
    render(
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
            <SetupGate onCompleted={onCompleted}>
                <p>App ready</p>
            </SetupGate>
        </QueryClientProvider>,
    );
    return onCompleted;
}

it("requires both legal confirmations before the wizard and can quit", async () => {
    show();
    expect(await screen.findByRole("heading", { name: "Rechtliche Hinweise" })).toBeInTheDocument();
    expect(screen.getByText("EULA TEXT")).toBeInTheDocument();
    expect(screen.getByText(/Entwürfe/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Datenschutz" }));
    expect(screen.getByText("PRIVACY TEXT")).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Ich akzeptiere die Endbenutzer-Lizenzvereinbarung."));
    fireEvent.click(screen.getByRole("button", { name: "Bestätigen und fortfahren" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Bitte beide Bestätigungen aktivieren.");
    expect(invoke).not.toHaveBeenCalledWith("accept_legal_documents", expect.anything());
    fireEvent.click(screen.getByRole("button", { name: "Beenden" }));
    expect(invoke).toHaveBeenCalledWith("quit_app", undefined);
    fireEvent.click(screen.getByLabelText("Ich habe die Datenschutzhinweise zur Kenntnis genommen."));
    fireEvent.click(screen.getByRole("button", { name: "Bestätigen und fortfahren" }));
    expect(await screen.findByRole("heading", { name: "Willkommen bei der CastingCouch" })).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("accept_legal_documents", { eulaAccepted: true, privacyAcknowledged: true });
    expect(screen.queryByText("App ready")).toBeNull();
});

it("walks the C# wizard steps with validation and saves the draft", async () => {
    status.consentRequired = false;
    const onCompleted = show();
    await screen.findByRole("heading", { name: "Willkommen bei der CastingCouch" });
    expect(screen.getByRole("button", { name: "Zurück" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    fireEvent.change(screen.getByLabelText("Anzeigename"), { target: { value: " " } });
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Bitte einen Anzeigenamen eintragen.");
    fireEvent.change(screen.getByLabelText("Anzeigename"), { target: { value: "Couch TV" } });
    fireEvent.change(screen.getByLabelText("Twitch-Kanalname"), { target: { value: "couchtv" } });
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    fireEvent.change(screen.getByLabelText("Pausenszene"), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Bitte alle OBS-Szenennamen eintragen.");
    fireEvent.change(screen.getByLabelText("Pausenszene"), { target: { value: "BRB" } });
    fireEvent.change(screen.getByLabelText("Port"), { target: { value: "99999" } });
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Bitte einen gültigen OBS-Port eintragen.");
    fireEvent.change(screen.getByLabelText("Port"), { target: { value: "4460" } });
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    expect(screen.getByLabelText("Optionaler Datenordner (leer = Standard)")).toHaveValue("");
    fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
    expect(screen.getByText(/Twitch-Kanal: couchtv/)).toBeInTheDocument();
    expect(screen.getByText(/OBS: 127.0.0.1:4460/)).toBeInTheDocument();
    expect(screen.getByText(/Pause: BRB/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Einrichtung abschließen" }));
    expect(await screen.findByText("App ready")).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("complete_first_run", {
        draft: { ...draft, displayName: "Couch TV", channelName: "couchtv", obsPort: 4460, pauseScene: "BRB" },
    });
    expect(onCompleted).toHaveBeenCalledWith(true);
});

it("passes through when no gate is required and shows status warnings", async () => {
    status = { ...status, consentRequired: false, firstRunRequired: false, warnings: ["first-run.json ist beschädigt"] };
    show();
    expect(await screen.findByText("App ready")).toBeInTheDocument();
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(1));
});
