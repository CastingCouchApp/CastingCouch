import { useQuery } from "@tanstack/react-query";
import { tauriInvoke } from "../../lib/api";
import type { LegalDocument } from "../../lib/command-contract";
import { Card } from "../../components/ui/card";
import { LegalDocumentView } from "../../components/layout/SetupGate";

/** C# Settings tab "Rechtliche Dokumente". */
export function LegalDocuments() {
    const documents = useQuery({
        queryKey: ["legal-documents"],
        queryFn: () => tauriInvoke<LegalDocument[]>("legal_documents"),
        staleTime: Infinity,
    });
    return (
        <Card className="space-y-3">
            <h2 className="text-lg font-medium">Rechtliche Dokumente</h2>
            {documents.error && <p role="alert">{String(documents.error)}</p>}
            {documents.data && <LegalDocumentView documents={documents.data} />}
        </Card>
    );
}
