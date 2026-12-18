import { lazy, useRef, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router-dom";
import {
  BookOpen,
  ChevronLeft,
  ChevronRight,
  FileText,
  Pause,
  Play,
  RotateCcw,
  UploadCloud,
} from "lucide-react";
import { Button } from "./components/ui/button";
import { Bar, Fade, Header, Kind, Progress, State, Status, Subject } from "./ui";
import {
  classPath,
  itemPath,
  itemsOf,
  label,
  nextItem,
  upcoming,
  nextSlot,
  useAction,
  useActivity,
  useData,
  useSchool,
  type Settings,
  type Active,
} from "./api";
import type { Book, CurriculumPlan, Heading, Item } from "./types/generated";
const Editor = lazy(() => import("./editor").then((m) => ({ default: m.Editor })));

const tabs = ["Curriculum", "Books", "Plan editor", "Timeline"];
export function Classroom() {
  const id = Number(useParams().id),
    base = classPath(id);
  const { classes, branches, error, isPending } = useSchool();
  const c = classes.find((c) => c.id === id);
  const {
    data: plan,
    isPending: loading,
    error: planError,
  } = useData<CurriculumPlan | null>(base + "/plan");
  const books = useData<Book[]>(base + "/books");
  const settings = useData<Settings>("/settings").data;
  const active = useActivity().find((j) => j.classId === id);
  const [params] = useSearchParams();
  const current = tabs.find((t) => params.get("tab") === t) ?? tabs[0];
  const action = useAction();
  if (!c) return <State error={error}>{isPending ? "Loading class…" : "Class not found."}</State>;
  const running = c.status === "running",
    paused = c.status === "paused";
  const items = itemsOf(plan);
  const next = nextItem(c, items, settings?.reviewBacklogLimit ?? 5);
  const time = settings?.nightlyAt ?? "23:00";
  const pending = books.data?.some((b) => ["queued", "active"].includes(b.ingestStatus));
  return (
    <>
      <Header
        title={c.subjectNameEn}
        subtitle={
          <>
            <bdi dir="auto">{c.subjectNameAr}</bdi> ·{" "}
            {branches.find((b) => b.id === c.branchId)?.label} <Status value={c.status} />
          </>
        }
      >
        {c.status === "ready" && (
          <Button
            disabled={action.isPending}
            onClick={() => action.mutate({ path: base + "/start" })}
          >
            <Play />
            Start class
          </Button>
        )}
        {(running || paused) && (
          <Button
            disabled={action.isPending}
            variant="outline"
            onClick={() =>
              action.mutate({
                path: base,
                method: "PATCH",
                data: { status: running ? "paused" : "running" },
              })
            }
          >
            {running ? (
              <>
                <Pause />
                Pause
              </>
            ) : (
              <>
                <Play />
                Resume
              </>
            )}
          </Button>
        )}
        {running && (
          <Button
            disabled={!next || !!active || action.isPending}
            onClick={() => action.mutate({ path: base + "/run-next" })}
          >
            <Play />
            Run next now
          </Button>
        )}
      </Header>
      <nav className="tabs" aria-label="Class">
        {tabs.map((t) => (
          <Link
            key={t}
            aria-current={current === t ? "page" : undefined}
            to={"?tab=" + encodeURIComponent(t)}
          >
            {t}
          </Link>
        ))}
      </nav>
      <Fade key={current} className="stack">
        {current === "Books" ? (
          <Books
            base={base}
            draft={c.status === "draft"}
            books={books.data}
            error={books.error}
            ready={!!plan && !pending}
          />
        ) : loading || planError ? (
          <State error={planError} />
        ) : !plan ? (
          <div className="card">
            <State icon={BookOpen}>
              {pending
                ? "Reading your book and planning the curriculum…"
                : "Upload a textbook to create a draft plan."}
              <Button asChild>
                <Link to="?tab=Books">Open Books</Link>
              </Button>
            </State>
          </div>
        ) : current === "Plan editor" ? (
          <Editor
            key={plan.id}
            plan={plan}
            books={books.data ?? []}
            canEdit={running || paused}
            processing={!!pending}
          />
        ) : current === "Timeline" ? (
          <Timeline items={items} next={next} time={time} />
        ) : (
          <>
            <section className="card summary">
              <div className="between">
                <Subject value={c} />
                <span>
                  {c.counts.done} of {items.length} done
                </span>
              </div>
              <Bar value={(100 * c.counts.done) / (items.length || 1)} />
              <div className="between">
                <p>
                  {plan.chapters.length} chapters · {items.length} items
                </p>
                {plan.status === "draft" ? (
                  <Button size="sm" asChild>
                    <Link to="?tab=Plan%20editor">Review draft plan</Link>
                  </Button>
                ) : (
                  <span>Plan v{plan.version} · Approved</span>
                )}
              </div>
              {running && !next && c.counts.inReview >= (settings?.reviewBacklogLimit ?? 5) && (
                <Link className="text-link" to="/review">
                  Review backlog limit reached. Open inbox
                </Link>
              )}
            </section>
            {plan.chapters.map((chapter, i) => (
              <Fade index={i} key={chapter.id}>
                <details
                  className="card chapter"
                  open={
                    i === 0 ||
                    chapter.parts.some((p) =>
                      p.items.some((item) => item.id === active?.itemId || item.id === next?.id),
                    )
                  }
                >
                  <summary>
                    <span className="number">{String(i + 1).padStart(2, "0")}</span>
                    <bdi dir="auto">{chapter.title}</bdi>
                    <span className="meta">{chapter.parts.length} parts</span>
                    <ChevronRight />
                  </summary>
                  {chapter.parts.map((part) => (
                    <details key={part.id} open className="part">
                      <summary>
                        <ChevronRight />
                        <bdi dir="auto">{part.title}</bdi>
                      </summary>
                      {part.items.map((item) => (
                        <CurriculumItem
                          key={item.id}
                          item={item}
                          tonight={item.id === next?.id ? nextSlot(time) : undefined}
                          job={active}
                        />
                      ))}
                    </details>
                  ))}
                </details>
              </Fade>
            ))}
          </>
        )}
      </Fade>
    </>
  );
}
function CurriculumItem({ item, tonight, job }: { item: Item; tonight?: Date; job?: Active }) {
  const action = useAction(),
    path = itemPath(item.id);
  const title = <bdi dir="auto">{item.title}</bdi>;
  return (
    <div className={"curriculum-row " + item.status}>
      <Kind kind={item.kind} />
      <div className="grow">
        {item.currentVersionId ? <Link to={path}>{title}</Link> : title}
        {item.status === "active" && <Progress job={job} />}
        {item.status === "failed" && <p className="danger">{item.error}</p>}
      </div>
      <div className="actions">
        {tonight && (
          <span className="badge tonight">
            Tonight · {tonight.toLocaleDateString("en-US", { month: "short", day: "numeric" })}
          </span>
        )}
        <Status value={item.status} />
        {item.status === "in_review" && (
          <Button size="sm" asChild>
            <Link to={path}>Review</Link>
          </Button>
        )}
        {item.status === "failed" && (
          <Button
            size="sm"
            variant="outline"
            disabled={action.isPending}
            onClick={() => action.mutate({ path: path + "/retry" })}
          >
            <RotateCcw />
            Retry
          </Button>
        )}
      </div>
    </div>
  );
}
function Headings({ nodes }: { nodes: Heading[] }) {
  return (
    <ul>
      {nodes.map((h, i) => (
        <li key={i}>
          <bdi dir="auto">{h.title}</bdi>{" "}
          <span>
            · pp. {h.pageStart}–{h.pageEnd}
          </span>
          {h.children.length > 0 && <Headings nodes={h.children} />}
        </li>
      ))}
    </ul>
  );
}
function Books({
  base,
  draft,
  books,
  error,
  ready,
}: {
  base: string;
  draft: boolean;
  books?: Book[];
  error: Error | null;
  ready: boolean;
}) {
  const upload = useAction(),
    input = useRef<HTMLInputElement>(null);
  const [over, setOver] = useState(false);
  function add(file?: File) {
    if (!file || upload.isPending) return;
    const data = new FormData();
    data.set("file", file);
    upload.mutate({ path: base + "/books", data });
  }
  return (
    <>
      {draft && (
        <>
          <input
            type="file"
            hidden
            ref={input}
            accept=".pdf,application/pdf"
            aria-label="Textbook PDF"
            onChange={(e) => {
              add(e.target.files?.[0]);
              e.target.value = "";
            }}
          />
          <button
            className={"card drop " + (over ? "over" : "")}
            onDragOver={(e) => {
              e.preventDefault();
              setOver(true);
            }}
            onDragLeave={() => setOver(false)}
            onDrop={(e) => {
              e.preventDefault();
              setOver(false);
              add(e.dataTransfer.files[0]);
            }}
            disabled={upload.isPending}
            onClick={() => input.current?.click()}
          >
            <UploadCloud size={30} />
            <strong>
              {upload.isPending ? "Uploading…" : "Drop a PDF here or click to upload"}
            </strong>
            <span>Up to 128 MB · The curriculum planner uses Claude Code to read the book.</span>
          </button>
        </>
      )}
      <div className="between">
        <h2>Textbooks</h2>
        {ready && draft && (
          <Button asChild>
            <Link to="?tab=Plan%20editor">
              Open draft plan
              <ChevronRight />
            </Link>
          </Button>
        )}
      </div>
      {!books && <State error={error} />}
      {books?.map((book) => (
        <details className="card book" open key={book.id}>
          <summary>
            <FileText />
            <bdi dir="auto">{book.title}</bdi>
            <span className="meta">{book.pages} pages</span>
            <Status value={book.ingestStatus} />
            <ChevronRight />
          </summary>
          {book.ingestStatus === "failed" && (
            <p className="danger">
              Processing failed. Check the server log before uploading again.
            </p>
          )}
          {book.structure?.length ? (
            <Headings nodes={book.structure} />
          ) : (
            <p>
              {book.ingestStatus === "done"
                ? "No headings detected."
                : "Waiting for detected headings."}
            </p>
          )}
        </details>
      ))}
    </>
  );
}
function Timeline({ items, next, time }: { items: Item[]; next?: Item; time: string }) {
  const [offset, setOffset] = useState(0);
  const start = nextSlot(time);
  const month = new Date(start.getFullYear(), start.getMonth() + offset, 1);
  const days = new Date(month.getFullYear(), month.getMonth() + 1, 0).getDate();
  const events = new Map<number, Item[]>();
  // Manual runs consume work without consuming a night. Forecast the
  // remaining queue from the next local slot, not the initial start dates.
  const planned = new Map<number, Date>();
  if (next) {
    upcoming(items).forEach((item, index) => {
      const slot = new Date(start);
      slot.setDate(slot.getDate() + index);
      planned.set(item.id, slot);
    });
  }
  for (const item of items) {
    const stamp = item.finishedAt ?? item.startedAt;
    const day = planned.get(item.id) ?? (stamp ? new Date(stamp.replace(" ", "T") + "Z") : null);
    if (day && day.getMonth() === month.getMonth() && day.getFullYear() === month.getFullYear())
      events.set(day.getDate(), [...(events.get(day.getDate()) ?? []), item]);
  }
  return (
    <div className="card padded">
      <div className="between">
        <h2>{month.toLocaleDateString("en-US", { month: "long", year: "numeric" })}</h2>
        <div className="actions">
          <Button
            aria-label="Previous month"
            variant="outline"
            size="icon"
            onClick={() => setOffset(offset - 1)}
          >
            <ChevronLeft />
          </Button>
          <Button variant="outline" onClick={() => setOffset(0)}>
            Today
          </Button>
          <Button
            aria-label="Next month"
            variant="outline"
            size="icon"
            onClick={() => setOffset(offset + 1)}
          >
            <ChevronRight />
          </Button>
        </div>
      </div>
      <div className="overflow-auto">
        <div className="calendar">
          {["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map((d) => (
            <strong key={d}>{d}</strong>
          ))}
          {Array.from({ length: days }, (_, i) => (
            <div key={i} style={i ? {} : { gridColumnStart: month.getDay() + 1 }}>
              {i + 1}
              {events.get(i + 1)?.map((item) => (
                <div key={item.id}>
                  <Status value={item.status}>{label(item.kind)}</Status>
                  <div dir="auto">{item.title}</div>
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
