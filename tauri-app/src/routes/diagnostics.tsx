import { createFileRoute } from "@tanstack/react-router";
import { Diagnostics } from "../features/diagnostics/Diagnostics";

export const Route = createFileRoute("/diagnostics")({
    component: Diagnostics,
});
