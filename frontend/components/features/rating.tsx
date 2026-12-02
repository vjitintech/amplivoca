"use client";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Star } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, cx } from "@/components/ui";

export function RateDeal({ d }: { d: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const me = d.you === "owner" ? d.owner.profile_id : d.provider.profile_id;
  const other = d.you === "owner" ? d.provider : d.owner;
  const mine = d.ratings.find((r: any) => r.rater === me);
  const theirs = d.ratings.find((r: any) => r.rater !== me);
  const [score, setScore] = useState(0);
  const [hover, setHover] = useState(0);
  const [comment, setComment] = useState("");
  const m = useMutation({
    mutationFn: () => api(`/deals/${d.id}/ratings`, { body: { score, comment } }),
    onSuccess: (v) => { qc.setQueryData(["deal", d.id], v); toast("ok", "Thanks — your rating is recorded"); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (d.status !== "completed") return null;
  return (
    <Card className="p-5" data-testid="rating">
      <h2 className="font-display text-[17px] font-semibold">Rate {other.name}</h2>
      {mine ? (
        <div className="mt-2 text-[14px]">
          <Stars value={mine.score} />
          <p className="mt-1 text-muted">You rated this engagement.{theirs ? " Both sides have rated." : ""}</p>
        </div>
      ) : (
        <div className="mt-3 space-y-3">
          <div className="flex gap-1" onMouseLeave={() => setHover(0)}>
            {[1, 2, 3, 4, 5].map((n) => (
              <button key={n} aria-label={`${n} star${n > 1 ? "s" : ""}`} onMouseEnter={() => setHover(n)} onClick={() => setScore(n)} className="transition-transform hover:scale-110">
                <Star className={cx("h-8 w-8", n <= (hover || score) ? "fill-amber-400 text-amber-400" : "text-slate-300")} />
              </button>
            ))}
          </div>
          <textarea aria-label="Comment" rows={2} value={comment} onChange={(e) => setComment(e.target.value)} placeholder="What went well? What could be better?" className="w-full rounded-xl border border-line p-3 text-[14px] outline-none focus:border-brand-400 focus:ring-4 focus:ring-brand-100" />
          <div className="flex justify-end"><Button size="sm" disabled={!score} onClick={() => m.mutate()} loading={m.isPending}>Submit rating</Button></div>
          <p className="text-[12px] text-muted">Ratings are only possible after verified completion, so reputation reflects real work.</p>
        </div>
      )}
    </Card>
  );
}

export function Stars({ value }: { value: number }) {
  return <div className="flex gap-0.5">{[1, 2, 3, 4, 5].map((n) => <Star key={n} className={cx("h-5 w-5", n <= Math.round(value) ? "fill-amber-400 text-amber-400" : "text-slate-300")} />)}</div>;
}
