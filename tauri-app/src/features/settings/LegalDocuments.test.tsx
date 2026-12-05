import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { LegalDocuments } from "./LegalDocuments";

vi.mock("../../lib/api", () => ({
    tauriInvoke: async (cmd: string) => {
        if (cmd !== "legal_documents") throw new Error(cmd);
        return [
            { id: "eula", version: "draft-2026-07-13", title: "Endbenutzer-Lizenzvereinbarung", text: "EULA TEXT", draft: true },
            { id: "privacy", version: "draft-2026-07-13", title: "Datenschutzhinweise", text: "PRIVACY TEXT", draft: true },
        ];
    },
}));

it("shows versioned legal documents with the draft hint", async () => {
    render(
        <QueryClientProvider client={new QueryClient()}>
            <LegalDocuments />
        </QueryClientProvider>,
    );
    expect(await screen.findByText("EULA TEXT")).toBeInTheDocument();
    expect(screen.getAllByText("(draft-2026-07-13)")).toHaveLength(1);
    fireEvent.click(screen.getByRole("tab", { name: "Datenschutz" }));
    expect(screen.getByText("PRIVACY TEXT")).toBeInTheDocument();
    expect(screen.getByText(/juristisch zu prüfen/)).toBeInTheDocument();
});
