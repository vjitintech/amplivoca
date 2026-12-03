"use client";
import { GrowthLoop } from "@/components/features/growth-loop";
import { PageHeader } from "@/components/ui";

export default function Growth() {
  return (
    <div className="max-w-4xl">
      <PageHeader title="Growth loop" subtitle="Learn what real customers value, brief creators with it, launch, measure the lift, then scale what worked — and repeat." />
      <GrowthLoop />
    </div>
  );
}
