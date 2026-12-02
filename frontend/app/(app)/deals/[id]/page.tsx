"use client";
import { use } from "react";
import { Handshake } from "lucide-react";
import { EmptyState } from "@/components/ui";

export default function DealPlaceholder({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  return <div data-testid="deal-placeholder"><EmptyState icon={<Handshake />} title="Deal created" body={`Deal ${id.slice(0, 8)} is ready. Chat and offers arrive in the next release.`} /></div>;
}
