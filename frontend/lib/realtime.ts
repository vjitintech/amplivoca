"use client";
import { useEffect, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { API_BASE, getSession } from "@/lib/api";

/** Subscribes to live Deal Room events and merges them into the query cache. Reconnects with backoff. */
export function useDealSocket(dealId: string) {
  const qc = useQueryClient();
  const [live, setLive] = useState(false);
  const retry = useRef(0);
  useEffect(() => {
    let ws: WebSocket | null = null;
    let stop = false;
    let timer: ReturnType<typeof setTimeout>;
    const connect = () => {
      const s = getSession();
      if (!s || stop) return;
      const url = `${API_BASE.replace(/^http/, "ws")}/ws?token=${encodeURIComponent(s.access_token)}&deal=${dealId}`;
      ws = new WebSocket(url);
      ws.onmessage = (e) => {
        const ev = JSON.parse(e.data);
        if (ev.type === "ready") { setLive(true); retry.current = 0; return; }
        if (ev.type === "message.created") {
          qc.setQueryData(["messages", dealId], (old: any) => (old && !old.items.some((m: any) => m.id === ev.data.id) ? { items: [...old.items, ev.data] } : old));
        } else {
          qc.invalidateQueries({ queryKey: ["deal", dealId] });
        }
      };
      ws.onclose = () => {
        setLive(false);
        if (!stop) timer = setTimeout(connect, Math.min(8000, 500 * 2 ** retry.current++));
      };
    };
    connect();
    return () => { stop = true; clearTimeout(timer); ws?.close(); };
  }, [dealId, qc]);
  return live;
}
