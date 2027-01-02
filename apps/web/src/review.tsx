import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import {
  AlertTriangle,
  ArrowUpRight,
  CheckCircle,
  ChevronRight,
  Clock,
  Inbox as InboxIcon,
  MessageSquare,
  Plus,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { Button } from "./components/ui/button";
import { Switch } from "./components/ui/switch";
import { Check, Fade, Header, Kind, Progress, State, Status, Subject, Tabs } from "./ui";
import {
  classPath,
  clock,
  date,
  itemPath,
  label,
  useAction,
  useActivity,
  useData,
  useSchool,
  type Details,
  type HistoryEntry,
  type Inbox,
  type Version,
} from "./api";
import type { ReviewNoteInput } from "./types/generated";
import { Preview } from "./media";

export function InboxPage() {
  const { data, error } = useData<Inbox>("/reviews/inbox");
  const { classes, branches } = useSchool();
  const [filter, setFilter] = useState("");
  const entries = data?.filter((row) => !filter || row.class.id === Number(filter));
  return (
    <>
      <Header title="Review inbox" subtitle="Review the oldest submissions first.">
        <select
          aria-label="Filter by class"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        >
          <option value="">All classes</option>
          {classes.map((c) => (
            <option key={c.id} value={c.id}>
              {c.subjectNameEn} · {branches.find((b) => b.id === c.branchId)?.label}
            </option>
          ))}
        </select>
      </Header>
      <section className="card inbox">
        <h2>
          <InboxIcon />
          Waiting for review <span className="count">{entries?.length ?? 0}</span>
        </h2>
        {!entries ? (
          <State error={error} />
        ) : !entries.length ? (
          <State icon={CheckCircle}>You’re all caught up.</State>
        ) : (
          entries.map(({ item, class: c, version, qaWarnings }, i) => (
            <Fade key={item.id} index={i}>
              <Link to={itemPath(item.id)} className="inbox-row">
                <Kind kind={item.kind} />
                <div className="grow">
                  <h3 dir="auto">{item.title}</h3>
                  <div className="actions">
                    <Subject value={c} />
                    <span>{branches.find((b) => b.id === c.branchId)?.label}</span>
                  </div>
                </div>
                <div className="actions">
                  <span className="meta">{date(version.createdAt)}</span>
                  <span className="badge">v{version.version}</span>
                  {qaWarnings.length > 0 && (
                    <span className="warning" title={qaWarnings.join(" ")}>
                      <AlertTriangle size={15} />
                      {qaWarnings.length} warning{qaWarnings.length > 1 ? "s" : ""}
                    </span>
                  )}
                  <ChevronRight size={17} />
                </div>
              </Link>
            </Fade>
          ))
        )}
      </section>
    </>
  );
}
function pin(note: ReviewNoteInput) {
  return note.section ?? (note.atSec === null ? "General note" : clock(note.atSec));
}
function Notes({
  notes,
  setNotes,
  send,
  busy,
  time,
  video,
  cancel,
}: {
  notes: ReviewNoteInput[];
  setNotes: (notes: ReviewNoteInput[]) => void;
  send: () => void;
  busy: boolean;
  time: number;
  video: boolean;
  cancel: () => void;
}) {
  function edit(i: number, changes: Partial<ReviewNoteInput>) {
    setNotes(notes.map((n, j) => (i === j ? { ...n, ...changes } : n)));
  }
  function add(atSec: number | null) {
    setNotes([...notes, { atSec, section: null, applyToAll: false, text: "" }]);
  }
  return (
    <Fade className="card padded stack">
      <h2>Request changes</h2>
      <p>Click a page section to pin a note to it, or add a note below.</p>
      <div className="actions">
        {video && (
          <Button variant="outline" onClick={() => add(Math.round(time * 10) / 10)}>
            <Clock />
            Add note at {clock(time)}
          </Button>
        )}
        <Button variant="outline" onClick={() => add(null)}>
          <Plus />
          General note
        </Button>
      </div>
      {notes.map((note, i) => (
        <div className="note" key={i}>
          <div className="between">
            <strong dir="auto">{pin(note)}</strong>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Remove note"
              onClick={() => setNotes(notes.filter((_, j) => i !== j))}
            >
              <Trash2 />
            </Button>
          </div>
          <textarea
            aria-label={"Note " + (i + 1)}
            dir="auto"
            value={note.text}
            placeholder="What needs to change?"
            onChange={(e) => edit(i, { text: e.target.value })}
          />
          <label className="actions">
            <Switch
              checked={note.applyToAll}
              onCheckedChange={(applyToAll) => edit(i, { applyToAll })}
            />
            Apply to all future videos
          </label>
        </div>
      ))}
      <div className="actions">
        <Button
          disabled={!notes.length || notes.some((n) => !n.text.trim()) || busy}
          onClick={send}
        >
          Send feedback
        </Button>
        <Button variant="ghost" disabled={busy} onClick={cancel}>
          Cancel
        </Button>
      </div>
    </Fade>
  );
}
function Versions({ id }: { id: number }) {
  const { data, error } = useData<HistoryEntry[]>(itemPath(id) + "/versions");
  if (!data) return <State error={error} />;
  return (
    <div className="versions">
      {data.map((v) => (
        <section className="card padded stack" key={v.id}>
          <div className="between">
            <h3>
              v{v.version} · {label(v.reason)}
            </h3>
            <span>{date(v.createdAt)}</span>
          </div>
          <Preview version={v} />
          {v.reviews.map((r) => (
            <div className="note" key={r.id}>
              <strong>{label(r.decision)}</strong>
              {r.notes.map((n) => (
                <p key={n.id}>
                  <bdi dir="auto">{pin(n)}</bdi> · <bdi dir="auto">{n.text}</bdi>
                  {n.applyToAll && " · All future videos"}
                </p>
              ))}
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}
function Report({ value }: { value: unknown }) {
  if (value == null) return <p>No report available.</p>;
  if (typeof value !== "object") return <p dir="auto">{String(value)}</p>;
  if (Array.isArray(value)) return value.map((v, i) => <Report key={i} value={v} />);
  return (
    <dl>
      {Object.entries(value).map(([key, v]) => (
        <div key={key}>
          <dt>{label(key.replace(/[A-Z]/g, (m) => " " + m.toLowerCase()))}</dt>
          <dd>
            <Report value={typeof v === "boolean" ? (v ? "Yes" : "No") : v} />
          </dd>
        </div>
      ))}
    </dl>
  );
}
const sections = ["Script", "QA & criteria", "Stages log", "Versions"];
function ReviewPanel({ item, version }: { item: Details; version: Version }) {
  const [time, setTime] = useState(0),
    [notes, setNotes] = useState<ReviewNoteInput[] | null>(null);
  const [approved, setApproved] = useState(false);
  // The checker's remarks about the printed book are not faults of this version.
  const bookNotes = version.qa.warnings.filter((w) => w.startsWith("Book: ")),
    warnings = version.qa.warnings.filter((w) => !w.startsWith("Book: "));
  const action = useAction(),
    navigate = useNavigate();
  const base = itemPath(item.id);
  const inbox = useData<Inbox>("/reviews/inbox");
  function approve() {
    const next = inbox.data?.find((row) => row.item.id !== item.id);
    action.mutate(
      { path: base + "/approve", data: { versionId: version.id } },
      {
        onSuccess: () => {
          setApproved(true);
          setTimeout(() => navigate(next ? itemPath(next.item.id) : "/review"), 650);
        },
      },
    );
  }
  return (
    <>
      <section className="card padded stack">
        <div className="between">
          <h2>
            <Kind kind={item.kind} />
            {label(item.kind)} · v{version.version}
          </h2>
          <Status value={item.status} />
        </div>
        <Preview
          version={version}
          script={item.script}
          onTime={setTime}
          onPin={
            notes
              ? (section) =>
                  setNotes([...notes, { section, text: "", atSec: null, applyToAll: false }])
              : undefined
          }
        />
        {warnings.map((w, i) => (
          <p className="warning" key={i}>
            <AlertTriangle size={16} />
            <bdi dir="auto">{w}</bdi>
          </p>
        ))}
        {bookNotes.length > 0 && (
          <details>
            <summary>About the book itself ({bookNotes.length}), nothing to fix here</summary>
            <ul>
              {bookNotes.map((w, i) => (
                <li key={i}>
                  <bdi dir="auto">{w.slice(6)}</bdi>
                </li>
              ))}
            </ul>
          </details>
        )}
        {approved ? (
          <div role="status" className="approved">
            <Check />
            Approved
          </div>
        ) : item.status === "in_review" && !notes ? (
          <div className="actions">
            <Button disabled={action.isPending} onClick={approve}>
              <CheckCircle />
              Approve
            </Button>
            <Button variant="outline" disabled={action.isPending} onClick={() => setNotes([])}>
              <MessageSquare />
              Request changes
            </Button>
          </div>
        ) : (
          item.status === "changes_requested" && (
            <div className="between">
              <p>
                {action.isPending ? "Preparing the revision…" : "Revision queued for the next run."}
              </p>
              <Button
                disabled={action.isPending}
                onClick={() => action.mutate({ path: base + "/regenerate-now" })}
              >
                <RefreshCw />
                Regenerate now
              </Button>
            </div>
          )
        )}
      </section>
      {item.status === "in_review" && notes && (
        <Notes
          notes={notes}
          setNotes={setNotes}
          time={time}
          video={item.kind === "video"}
          busy={action.isPending}
          cancel={() => setNotes(null)}
          send={() =>
            action.mutate(
              { path: base + "/request-changes", data: { versionId: version.id, notes } },
              { onSuccess: () => setNotes(null) },
            )
          }
        />
      )}
    </>
  );
}
export function ItemPage() {
  const id = Number(useParams().id);
  const { data: item, error } = useData<Details>(itemPath(id));
  const { classes } = useSchool();
  const active = useActivity().find((j) => j.itemId === id);
  const [tab, setTab] = useState(sections[0]);
  if (!item) return <State error={error} />;
  const c = classes.find((c) => c.id === item.classId);
  const v = item.currentVersion;
  return (
    <>
      <Header
        title={item.title}
        subtitle={
          c && (
            <Link to={classPath(c.id)} className="text-link">
              {c.subjectNameEn} <ArrowUpRight size={15} />
            </Link>
          )
        }
      />
      <div className="stack">
        {item.status === "active" && (
          <div className="card padded">
            <Progress job={active} />
          </div>
        )}
        {v ? <ReviewPanel key={v.id} item={item} version={v} /> : <Status value={item.status} />}
        <Tabs values={sections} value={tab} onChange={setTab} />
        <Fade key={tab}>
          {tab === "Versions" ? (
            <Versions id={id} />
          ) : (
            <section className="card padded stack">
              {tab === "Script" ? (
                <>
                  <h2>Book references</h2>
                  {item.bookRefs.map((r, i) => (
                    <p key={i}>
                      Book {r.bookId} · pp. {r.pageStart}–{r.pageEnd}{" "}
                      <bdi dir="auto">{r.headingPath.join(" / ")}</bdi>
                    </p>
                  ))}
                  <h2>Script</h2>
                  <Report value={item.script} />
                </>
              ) : tab === "QA & criteria" ? (
                <>
                  <h2>Quality assurance</h2>
                  <Report value={v?.qa} />
                  <h2>Criteria check {v?.criteriaVersion && "· v" + v.criteriaVersion}</h2>
                  <Report value={item.criteriaCheck} />
                </>
              ) : (
                item.stages.map((job) => (
                  <div className="between" key={job.id}>
                    <span>{label(job.stage)}</span>
                    <div className="actions">
                      {job.percent}%<Status value={job.status} />
                    </div>
                  </div>
                ))
              )}
            </section>
          )}
        </Fade>
      </div>
    </>
  );
}
