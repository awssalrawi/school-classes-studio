import type { CSSProperties, ReactNode } from "react";
import { useReducedMotion } from "motion/react";
import * as m from "motion/react-m";
import {
  AlertCircle,
  BookOpenCheck,
  CirclePlay,
  ClipboardList,
  LoaderCircle,
  type LucideIcon,
} from "lucide-react";
import { label, type Active } from "./api";
import type { Class, ItemKind } from "./types/generated";

export function Fade({
  children,
  className,
  index = 0,
}: {
  children: ReactNode;
  className?: string;
  index?: number;
}) {
  const reduce = useReducedMotion();
  return (
    <m.div
      className={className}
      initial={reduce ? false : { opacity: 0, y: 5 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.24, ease: "easeOut", delay: Math.min(12, index) * 0.03 }}
    >
      {children}
    </m.div>
  );
}
export function Header({
  title,
  subtitle,
  children,
}: {
  title: ReactNode;
  subtitle: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="heading">
      <div>
        <h1 dir="auto">{title}</h1>
        <p>{subtitle}</p>
      </div>
      <div className="actions">{children}</div>
    </div>
  );
}
export function State({
  error,
  children,
  icon: Icon,
}: {
  error?: Error | null;
  children?: ReactNode;
  icon?: LucideIcon;
}) {
  return (
    <div className="empty" role={error ? "alert" : "status"}>
      {error ? (
        <AlertCircle />
      ) : Icon ? (
        <Icon />
      ) : !children ? (
        <LoaderCircle className="animate-spin" />
      ) : null}
      {error?.message ?? children ?? "Loading…"}
    </div>
  );
}
export function Check() {
  const reduce = useReducedMotion();
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      aria-hidden
    >
      <m.path
        d="M4 10l4 4 8-9"
        initial={reduce ? false : { pathLength: 0 }}
        animate={{ pathLength: 1 }}
        transition={{ duration: 0.28 }}
      />
    </svg>
  );
}
export function Status({ value, children }: { value: string; children?: ReactNode }) {
  return (
    <span key={value} className={"badge " + value}>
      {["done", "complete", "approved"].includes(value) ? <Check /> : <i />}
      {children ?? label(value)}
    </span>
  );
}
export function Kind({ kind }: { kind: ItemKind }) {
  const Icon = { video: CirclePlay, practice: ClipboardList, chapter_review: BookOpenCheck }[kind];
  return (
    <span className="kind" title={label(kind)}>
      <Icon size={18} />
      <span className="sr-only">{label(kind)}</span>
    </span>
  );
}
export const accent = (color: string) => ({ "--subject": color }) as CSSProperties;
export function Subject({ value }: { value: Class }) {
  return (
    <span className="subject" style={accent(value.color)}>
      <i />
      <bdi dir="auto">{value.subjectNameEn}</bdi>
    </span>
  );
}
export function Bar({ value }: { value: number }) {
  return (
    <div className="bar">
      <div style={{ width: value + "%" }} />
    </div>
  );
}
export function Progress({ job }: { job?: Active }) {
  return (
    <div className="progress">
      <div className="between">
        <span>{label(job?.stage ?? "Preparing")}</span>
        <b>{job?.percent ?? 0}%</b>
      </div>
      <Bar value={job?.percent ?? 0} />
    </div>
  );
}
export function Tabs({
  values,
  value,
  onChange,
}: {
  values: string[];
  value: string;
  onChange: (t: string) => void;
}) {
  return (
    <nav className="tabs" aria-label="Sections">
      {values.map((t) => (
        <button key={t} aria-current={t === value ? "page" : undefined} onClick={() => onChange(t)}>
          {t}
        </button>
      ))}
    </nav>
  );
}
