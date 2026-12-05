import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import dockHtml from "../../../src-tauri/crates/ccs-overlay-server/src/obs_dock.html?raw";
import dockScript from "../../../src-tauri/crates/ccs-overlay-server/src/obs_dock.js?raw";

it("shows the current program scene and refreshes the target after a scene change", async () => {
    const canvases = [
        { id: "start", name: "Start" },
        { id: "pause", name: "Pause" },
    ];
    const response = (body: unknown, status = 200) => ({
        ok: status === 200,
        status,
        json: async () => body,
    });
    const fetch = vi
        .fn()
        .mockResolvedValueOnce(response({ canvases, scene: "Live" }))
        .mockResolvedValueOnce(
            response({ error: "Die Szene hat gewechselt." }, 409),
        )
        .mockResolvedValueOnce(response({ canvases, scene: "BRB" }))
        .mockResolvedValueOnce(
            response({
                attached: true,
                inputName: "CastingCouch · Pause",
                sceneName: "BRB",
            }),
        );
    const html = new DOMParser().parseFromString(dockHtml, "text/html");
    const { container } = render(
        <div dangerouslySetInnerHTML={{ __html: html.body.innerHTML }} />,
    );
    new Function("document", "Option", "fetch", dockScript)(
        container,
        Option,
        fetch,
    );

    const submit = screen.getByRole("button", { name: "Zur Szene hinzufügen" });
    expect(submit).toBeDisabled();
    await screen.findByText("Aktive OBS-Programmszene: Live");
    fireEvent.change(screen.getByRole("combobox", { name: "Overlay-Canvas" }), {
        target: { value: "pause" },
    });
    fireEvent.click(submit);
    expect(await screen.findByRole("alert")).toHaveTextContent(
        "Die Szene hat gewechselt.",
    );
    expect(
        screen.getByText("Aktive OBS-Programmszene: BRB"),
    ).toBeInTheDocument();
    expect(fetch.mock.calls[1][0]).toBe("/obs-dock/sources");
    expect(JSON.parse(fetch.mock.calls[1][1].body)).toEqual({
        canvasId: "pause",
        scene: "Live",
    });

    fireEvent.click(submit);
    expect(
        await screen.findByText("„CastingCouch · Pause“ in „BRB“ hinzugefügt."),
    ).toBeInTheDocument();
    expect(JSON.parse(fetch.mock.calls[3][1].body)).toEqual({
        canvasId: "pause",
        scene: "BRB",
    });
    await waitFor(() => expect(submit).toBeEnabled());
});
