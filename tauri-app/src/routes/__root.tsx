import { createRootRoute, useNavigate } from "@tanstack/react-router";
import { TanStackRouterDevtools } from "@tanstack/react-router-devtools";
import { StartupGate } from "../components/layout/StartupGate";
import { SetupGate } from "../components/layout/SetupGate";
import { AppShell } from "../components/layout/AppShell";

export const Route = createRootRoute({
    component: Root,
});

function Root() {
    const navigate = useNavigate();
    return (
        <>
            <StartupGate>
                <SetupGate
                    onCompleted={(openSettings) => {
                        if (openSettings) void navigate({ to: "/settings" });
                    }}
                >
                    <AppShell />
                </SetupGate>
            </StartupGate>
            {import.meta.env.DEV ? (
                <TanStackRouterDevtools position="bottom-right" />
            ) : null}
        </>
    );
}
