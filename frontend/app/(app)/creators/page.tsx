"use client";
import { useState } from "react";
import { useQuery, keepPreviousData } from "@tanstack/react-query";
import { Search, Users } from "lucide-react";
import { api } from "@/lib/api";
import { EmptyState, Input, PageHeader, Select, Skeleton } from "@/components/ui";
import { CreatorCard } from "@/components/features/creator-card";

export default function Creators() {
  const meta = useQuery({ queryKey: ["meta"], queryFn: () => api<any>("/meta/categories") });
  const [f, setF] = useState({ q: "", category: "", city: "", platform: "", band: "" });
  const [debounced, setDebounced] = useState(f);
  const qs = new URLSearchParams(Object.entries(debounced).filter(([, v]) => v) as [string, string][]).toString();
  const res = useQuery({ queryKey: ["creators", qs], queryFn: () => api<any>(`/creators?${qs}`), placeholderData: keepPreviousData });
  const set = (k: string, v: string) => {
    const n = { ...f, [k]: v };
    setF(n);
    clearTimeout((window as any).__cs);
    (window as any).__cs = setTimeout(() => setDebounced(n), k === "q" ? 250 : 0);
  };
  return (
    <div>
      <PageHeader title="Find creators" subtitle="Filter by what matters. Every metric shows where it came from." />
      <div className="mb-6 grid gap-3 rounded-2xl border border-line bg-white p-4 shadow-[var(--shadow-soft)] md:grid-cols-[2fr_1fr_1fr_1fr_1fr]">
        <div className="relative">
          <Search className="pointer-events-none absolute left-3.5 top-[38px] h-4 w-4 text-muted" />
          <Input label="Search" name="q" placeholder="Name, topic or keyword" className="pl-10" value={f.q} onChange={(e) => set("q", e.target.value)} />
        </div>
        <Select label="Category" name="category" value={f.category} onChange={(e) => set("category", e.target.value)} options={[{ value: "", label: "All" }, ...(meta.data?.categories ?? []).map((c: string) => ({ value: c, label: c[0].toUpperCase() + c.slice(1) }))]} />
        <Input label="City" name="city" placeholder="Any" value={f.city} onChange={(e) => set("city", e.target.value)} />
        <Select label="Platform" name="platform" value={f.platform} onChange={(e) => set("platform", e.target.value)} options={[{ value: "", label: "Any" }, { value: "instagram", label: "Instagram" }, { value: "youtube", label: "YouTube" }, { value: "linkedin", label: "LinkedIn" }, { value: "x", label: "X" }]} />
        <Select label="Audience size" name="band" value={f.band} onChange={(e) => set("band", e.target.value)} options={[{ value: "", label: "Any" }, { value: "nano", label: "Nano (<10K)" }, { value: "micro", label: "Micro (10K–100K)" }, { value: "mid", label: "Mid (100K–500K)" }, { value: "macro", label: "Macro (500K–1M)" }, { value: "mega", label: "Mega (1M+)" }]} />
      </div>
      {res.isLoading ? (
        <div className="grid gap-5 sm:grid-cols-2 xl:grid-cols-3">{Array.from({ length: 6 }).map((_, i) => <Skeleton key={i} className="h-72" />)}</div>
      ) : res.data.items.length === 0 ? (
        <EmptyState icon={<Users />} title="No creators match these filters" body="Try a wider city or audience size." />
      ) : (
        <>
          <div className="mb-3 text-[13px] text-muted" data-testid="result-count">{res.data.items.length} creator{res.data.items.length === 1 ? "" : "s"}</div>
          <div className="grid gap-5 sm:grid-cols-2 xl:grid-cols-3">{res.data.items.map((c: any) => <CreatorCard key={c.profile_id} c={c} />)}</div>
        </>
      )}
    </div>
  );
}
