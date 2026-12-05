const sceneLabel = document.querySelector("#scene");
const form = document.querySelector("#overlay-form");
const canvas = document.querySelector("#canvas");
const add = document.querySelector("#add");
const refresh = document.querySelector("#refresh");
const result = document.querySelector("#result");
const error = document.querySelector("#error");
let scene = null;
let busy = false;

function message(element, text) {
    element.textContent = text;
    element.hidden = !text;
}

function updateControls() {
    canvas.disabled = busy || !canvas.options.length;
    add.disabled = busy || !scene || !canvas.value;
    refresh.disabled = busy;
}

async function request(path, options) {
    const response = await fetch(`/obs-dock/${path}`, options);
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(
            body?.error ??
                `CastingCouch antwortet mit HTTP ${response.status}.`,
        );
    }
    return response.json();
}

async function loadState() {
    const data = await request("state");
    scene = data.scene;
    const selected = canvas.value;
    canvas.replaceChildren(
        ...data.canvases.map(({ id, name }) => new Option(name, id)),
    );
    if (data.canvases.some(({ id }) => id === selected))
        canvas.value = selected;
    sceneLabel.textContent = scene
        ? `Aktive OBS-Programmszene: ${scene}`
        : "Keine aktive OBS-Programmszene verfügbar.";
    message(
        error,
        data.obsError ??
            (canvas.options.length ? "" : "Keine Overlay-Canvases vorhanden."),
    );
}

async function run(action) {
    if (busy) return;
    busy = true;
    updateControls();
    message(error, "");
    try {
        await action();
    } catch (failure) {
        message(error, failure.message);
    } finally {
        busy = false;
        updateControls();
    }
}

function refreshState() {
    scene = null;
    sceneLabel.textContent = "OBS-Programmszene wird geladen …";
    return loadState().catch((failure) => {
        sceneLabel.textContent =
            "OBS-Programmszene konnte nicht geladen werden.";
        throw failure;
    });
}

refresh.addEventListener("click", () => run(refreshState));
canvas.addEventListener("change", updateControls);
form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!scene || !canvas.value) return;
    void run(async () => {
        message(result, "");
        let source;
        try {
            source = await request("sources", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ canvasId: canvas.value, scene }),
            });
        } catch (failure) {
            await refreshState().catch(() => {});
            throw failure;
        }
        const caption = `„${source.inputName}“ in „${source.sceneName}“`;
        if (source.attached) message(result, `${caption} hinzugefügt.`);
        else if (source.updated) message(result, `${caption} aktualisiert.`);
        else message(result, `${caption} bereits vorhanden.`);
    });
});
void run(refreshState);
