"use client";
// T12 stub: participant operations and reports arrive in T13–T14.
import { EmptyState } from "@/components/ui";
export function CampaignOps({ view }: { c: any; view: string }) {
  return <EmptyState title={view === "report" ? "Report" : "Participants"} body="Available once the campaign is funded and recruiting." />;
}
