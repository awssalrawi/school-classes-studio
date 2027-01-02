import { useEffect, useState } from "react";
import { QueryClient, useMutation, useQuery } from "@tanstack/react-query";
import { toast } from "sonner";
import type {
  Branch,
  Class,
  CurriculumPlan,
  Grade,
  Item,
  ItemVersion,
  Job,
  Review,
} from "./types/generated";

export type Summary = Class & {
  counts: Record<"done" | "active" | "queued" | "inReview" | "changesRequested" | "failed", number>;
};
export type School = { grades: (Grade & { branches: (Branch & { classes: Summary[] })[] })[] };
export type Version = ItemVersion & { outputUrls: string[] };
export type HistoryEntry = Version & { reviews: Review[] };
export type Inbox = { item: Item; class: Class; version: Version; qaWarnings: string[] }[];
export type Details = Item & {
  classId: number;
  stages: Job[];
  outputUrls: string[];
  currentVersion: Version | null;
  script: unknown;
  criteriaCheck: unknown;
};
export type Settings = {
  aiVideoEnabled: boolean;
  nightlyAt: string;
  reviewBacklogLimit: number;
  storageBackend: string;
  providers: Record<"elevenLabs" | "minimax" | "higgsfield", boolean>;
};
export type Active = {
  classId: number;
  itemId: number;
  stage: string | null;
  percent: number | null;
};
type Activity = { active: Active[] };
export const client = new QueryClient({
  defaultOptions: { queries: { staleTime: 30000, retry: false } },
});
export async function api<T>(path: string, method = "GET", data?: unknown): Promise<T> {
  const form = data instanceof FormData;
  const res = await fetch("/api" + path, {
    method,
    headers: form || data === undefined ? {} : { "Content-Type": "application/json" },
    body: form ? data : JSON.stringify(data),
  });
  if (!res.ok) {
    if (res.status === 404 && method === "GET" && path.endsWith("/plan")) return null as T;
    const body = await res.text();
    let message = body;
    try {
      message = JSON.parse(body).error;
    } catch {
      /* Plain-text validation failure. */
    }
    throw new Error(message || res.statusText);
  }
  return res.status === 204 ? (null as T) : res.json();
}
export const query = <T>(path: string) => ({ queryKey: [path], queryFn: () => api<T>(path) });
export function useData<T>(path: string, enabled = true) {
  return useQuery({ ...query<T>(path), enabled });
}
export function useAction() {
  return useMutation({
    mutationFn: ({
      path,
      method = "POST",
      data,
    }: {
      path: string;
      method?: string;
      data?: unknown;
    }) => api<unknown>(path, method, data),
    onSuccess: () => client.invalidateQueries(),
    onError: (e) => {
      toast.error(e.message);
      void client.invalidateQueries();
    },
  });
}
export function useSchool() {
  const result = useData<School>("/school");
  const grades = result.data?.grades ?? [];
  const branches = grades.flatMap((g) =>
    g.branches.map((b) => ({
      ...b,
      label: g.nameEn + (b.kind === "general" ? "" : " · " + label(b.kind)),
    })),
  );
  return { ...result, grades, branches, classes: branches.flatMap((b) => b.classes) };
}
export function useActivity() {
  return useData<Activity>("/activity").data?.active ?? [];
}
export function useLive() {
  const [online, setOnline] = useState(false);
  useEffect(() => {
    // A browser allows six connections to one site, shared by all its tabs. Six open tabs that each
    // keep one for live updates leave none for pages, so a hidden tab lets go of its own.
    let source: EventSource | undefined;
    const connect = () => {
      if (source || document.hidden) return;
      source = new EventSource("/api/events");
      source.onopen = () => {
        setOnline(true);
        void client.invalidateQueries();
      };
      source.onerror = () => setOnline(false);
      source.onmessage = receive;
    };
    const release = () => {
      source?.close();
      source = undefined;
    };
    const sync = () => (document.hidden ? release() : connect());
    const receive = ({ data }: MessageEvent) => {
      const event = JSON.parse(data);
      if (event.type === "ingest_failed")
        toast.error("Book processing failed. Check the Books tab and the server log.");
      if (event.type === "plan_ready") toast.success("Your draft plan is ready.");
      if (event.type === "review_ready") toast.success("A new version is ready to review.");
      if (event.type === "resync") {
        void client.invalidateQueries();
        return;
      }
      const paths = [
        "/activity",
        "/school",
        "/classes/" + event.classId + "/plan",
        "/items/" + event.itemId,
      ];
      if (!event.itemId) paths.push("/classes/" + event.classId + "/books");
      if (event.type !== "progress")
        paths.push(
          "/reviews/inbox",
          "/classes/" + event.classId,
          "/classes/" + event.classId + "/books",
          "/classes/" + event.classId + "/coverage",
          "/items/" + event.itemId + "/versions",
          "/criteria/proposals",
        );
      void client.invalidateQueries({ predicate: (q) => paths.includes(String(q.queryKey[0])) });
    };
    connect();
    document.addEventListener("visibilitychange", sync);
    window.addEventListener("pagehide", release);
    window.addEventListener("pageshow", connect);
    return () => {
      document.removeEventListener("visibilitychange", sync);
      window.removeEventListener("pagehide", release);
      window.removeEventListener("pageshow", connect);
      release();
    };
  }, []);
  return online;
}
export const classPath = (id: number) => "/classes/" + id;
export const itemPath = (id: number) => "/items/" + id;
export const itemsOf = (plan?: CurriculumPlan | null) =>
  plan?.chapters.flatMap((c) => c.parts.flatMap((p) => p.items)) ?? [];
export const editable = (item: Item) =>
  item.status === "queued" && !item.startedAt && !item.currentVersionId;
export const label = (s: string) =>
  s.replaceAll(/[_-]/g, " ").replace(/^./, (x) => x.toUpperCase());
export const date = (s: string) =>
  new Date(s.replace(" ", "T") + "Z").toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
  });
export const clock = (sec: number) =>
  Math.floor(sec / 60) + ":" + String(Math.floor(sec % 60)).padStart(2, "0");
export function nextSlot(time: string, now = new Date()) {
  const [h, m] = time.split(":").map(Number);
  const d = new Date(now);
  d.setHours(h, m, 0, 0);
  if (d <= now) d.setDate(d.getDate() + 1);
  return d;
}
export function upcoming(items: Item[]) {
  const revisions = items.filter((i) => i.status === "changes_requested");
  revisions.sort((a, b) => (a.finishedAt ?? "").localeCompare(b.finishedAt ?? "") || a.id - b.id);
  return [
    ...revisions,
    ...items.filter((i) => i.status === "failed"),
    ...items.filter((i) => i.status === "queued"),
  ];
}
export function nextItem(c: Summary, items: Item[], limit: number) {
  if (c.status !== "running") return;
  const first = upcoming(items)[0];
  if (first?.status === "changes_requested" || c.counts.inReview < limit) return first;
}
