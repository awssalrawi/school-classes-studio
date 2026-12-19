import { useState, useEffect } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useQueries } from "@tanstack/react-query";
import {
  ArrowRight,
  ChevronRight,
  CircleCheck,
  Clapperboard,
  Clock,
  GraduationCap,
  Inbox,
  ListOrdered,
  Moon,
  Play,
  Plus,
  Sparkles,
} from "lucide-react";
import { Button } from "./components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogTrigger,
  DialogDescription,
} from "./components/ui/dialog";
import {
  classPath,
  itemPath,
  itemsOf,
  label,
  nextItem,
  nextSlot,
  query,
  useSchool,
  useActivity,
  useData,
  useAction,
  type Settings,
  type Summary,
  type Details,
} from "./api";
import { accent, Fade, Header, Kind, Progress, State, Subject } from "./ui";
import type { Class, CurriculumPlan, Item } from "./types/generated";

const palette = ["#0284c7", "#7c3aed", "#0d9488", "#e46a16", "#db2777", "#4f46e5"];
export function NewClass({ branchId }: { branchId?: number }) {
  const [open, setOpen] = useState(false);
  const { branches } = useSchool();
  const create = useAction(),
    navigate = useNavigate();
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button
          size={branchId ? "sm" : "default"}
          variant={branchId ? "ghost" : "default"}
          className={branchId ? "add" : ""}
        >
          <Plus />
          New class
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-auto">
        <DialogTitle>New class</DialogTitle>
        <DialogDescription>Choose a grade and add the subject in both languages.</DialogDescription>
        <form
          className="stack"
          onSubmit={(e) => {
            e.preventDefault();
            const data = Object.fromEntries(new FormData(e.currentTarget));
            create.mutate(
              { path: "/classes", data: { ...data, branchId: Number(data.branchId) } },
              {
                onSuccess: (result) => {
                  setOpen(false);
                  navigate(classPath((result as Class).id) + "?tab=Books");
                },
              },
            );
          }}
        >
          <label>
            Grade and branch
            <select name="branchId" defaultValue={branchId}>
              {branches.map((b) => (
                <option key={b.id} value={b.id}>
                  {b.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            English subject name
            <input name="subjectNameEn" required placeholder="Physics" />
          </label>
          <label>
            Arabic subject name
            <input dir="auto" name="subjectNameAr" required placeholder="الفيزياء" />
          </label>
          <label>
            Content language
            <select name="language">
              <option value="ar">Arabic</option>
              <option value="en">English</option>
            </select>
          </label>
          <fieldset>
            <legend>Subject color</legend>
            <div className="actions">
              {palette.map((color, i) => (
                <input
                  key={color}
                  className="swatch"
                  aria-label={["Blue", "Violet", "Teal", "Orange", "Pink", "Sky"][i]}
                  value={color}
                  defaultChecked={!i}
                  type="radio"
                  name="color"
                  style={accent(color)}
                />
              ))}
            </div>
          </fieldset>
          <Button disabled={create.isPending || !branches.length}>Create class</Button>
        </form>
      </DialogContent>
    </Dialog>
  );
}
function ClassLink({ c }: { c: Summary }) {
  const total = Object.values(c.counts).reduce((x, y) => x + y, 0);
  const pct = total ? Math.round((100 * c.counts.done) / total) : 0;
  return (
    <Link className="class-link" to={classPath(c.id)} style={accent(c.color)}>
      <svg width="40" height="40" viewBox="0 0 40 40" aria-hidden>
        <circle cx="20" cy="20" r="17" stroke="var(--border)" strokeWidth="3" fill="none" />
        <circle
          cx="20"
          cy="20"
          r="17"
          pathLength="100"
          transform="rotate(-90 20 20)"
          stroke="var(--subject)"
          strokeWidth="3"
          strokeDasharray={pct + " 100"}
          fill="none"
        />
        <text x="20" y="23" textAnchor="middle" fontSize="10" fill="currentColor">
          {pct}%
        </text>
      </svg>
      <div className="grow">
        <strong dir="auto">
          <i className="class-accent" />
          {c.subjectNameEn}
        </strong>{" "}
        {c.counts.active > 0 && <i className="pulse" title="Active" />}
        <p dir="auto">{c.subjectNameAr}</p>
      </div>
      <ChevronRight size={16} />
    </Link>
  );
}
export function School() {
  const { grades, error } = useSchool();
  return (
    <>
      <Header title="School" subtitle="Manage subjects across all six grades." />
      {!grades.length && <State error={error} />}
      {["intermediate", "preparatory"].map((stage, i) => (
        <section key={stage}>
          <h2 className="section-title">
            {label(stage)} <span>Grades {i ? "4–6" : "1–3"}</span>
          </h2>
          <div className="grades">
            {grades
              .filter((g) => g.stage === stage)
              .map((g, j) => (
                <Fade className="card grade" index={j} key={g.id}>
                  <h3>
                    <span>{g.id}</span>
                    {g.nameEn}
                  </h3>
                  {g.branches.map((b) => (
                    <div key={b.id} className="branch">
                      {i > 0 && <small>{label(b.kind)}</small>}
                      {b.classes.map((c) => (
                        <ClassLink c={c} key={c.id} />
                      ))}
                      <NewClass branchId={b.id} />
                    </div>
                  ))}
                </Fade>
              ))}
          </div>
        </section>
      ))}
    </>
  );
}
function Countdown({ time }: { time: string }) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const tick = setInterval(() => setNow(new Date()), 1000);
    return () => clearInterval(tick);
  }, []);
  const seconds = Math.ceil((+nextSlot(time, now) - +now) / 1000);
  return (
    <div className="kpi night">
      <div>
        <Moon size={17} /> Next run · {time}
      </div>
      <strong>
        {[Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
          .map((n) => String(n).padStart(2, "0"))
          .join(":")}
      </strong>
    </div>
  );
}
function Wave() {
  return (
    <svg aria-hidden viewBox="0 0 560 150" className="wave" preserveAspectRatio="none">
      {Array.from({ length: 27 }, (_, i) => (
        <path
          key={i}
          fill="none"
          stroke="currentColor"
          strokeWidth="1"
          d={
            "M-10 " +
            (105 + i) +
            " C135 " +
            (40 - i * 2) +
            " 180 " +
            (125 + i * 2) +
            " 315 " +
            (94 + i) +
            " S470 " +
            (20 + i * 3) +
            " 570 " +
            (51 + i * 2)
          }
        />
      ))}
    </svg>
  );
}
function Recent({ item, c }: { item: Item; c: Class }) {
  const { data } = useData<Details>(itemPath(item.id));
  const thumbnail = data?.currentVersion?.outputUrls.find((u) => u.endsWith(".jpg"));
  const stub = data?.currentVersion?.qa.warnings.some((x) => x.startsWith("Stub outputs"));
  return (
    <Link className="card recent" to={itemPath(item.id)} style={accent(c.color)}>
      <div className="cover">
        {thumbnail && !stub ? <img src={thumbnail} alt="" /> : <Wave />}
        <span>
          <Play size={18} fill="currentColor" />
        </span>
        {stub && <small>Stub</small>}
      </div>
      <div>
        <Subject value={c} />
        <h3 dir="auto">{item.title}</h3>
      </div>
    </Link>
  );
}
export function Overview() {
  const { classes, error, isPending } = useSchool();
  const active = useActivity();
  const settings = useData<Settings>("/settings").data;
  const relevant = classes
    .filter((c) => c.status === "running" || c.counts.done || c.counts.active)
    .sort((a, b) => (a.startedAt ?? "").localeCompare(b.startedAt ?? "") || a.id - b.id);
  const plans = useQueries({
    queries: relevant.map((c) => query<CurriculumPlan>(classPath(c.id) + "/plan")),
  });
  const groups = relevant.map((c, i) => ({ c, items: itemsOf(plans[i].data) }));
  const queue = groups.flatMap(({ c, items }) => {
    const item = nextItem(c, items, settings?.reviewBacklogLimit ?? 5);
    return item ? [{ c, item }] : [];
  });
  const blocked = groups.filter(
    ({ c, items }) =>
      c.status === "running" &&
      c.counts.inReview >= (settings?.reviewBacklogLimit ?? 5) &&
      !items.some((i) => i.status === "changes_requested"),
  );
  const recent = groups
    .flatMap(({ c, items }) =>
      items.filter((i) => i.kind === "video" && i.status === "done").map((item) => ({ item, c })),
    )
    .sort((a, b) => (b.item.finishedAt ?? "").localeCompare(a.item.finishedAt ?? ""))
    .slice(0, 4);
  const stats = [
    [
      "Classes running",
      classes.filter((c) => c.status === "running").length,
      GraduationCap,
      "blue",
      "/school",
    ],
    ["Items done", classes.reduce((n, c) => n + c.counts.done, 0), CircleCheck, "green", "/school"],
    [
      "Waiting for your review",
      classes.reduce((n, c) => n + c.counts.inReview, 0),
      Inbox,
      "amber",
      "/review",
    ],
    ["Items tonight", queue.length, ListOrdered, "purple", "#queue"],
  ] as const;
  if (isPending || error) return <State error={error} />;
  return (
    <>
      <Header title="Overview" subtitle="Track production and see what’s ready for review." />
      <div className="stats">
        {stats.map(([name, value, Icon, color, to]) => (
          <Link className={"card kpi " + color} key={name} to={to}>
            <div>
              <Icon size={18} />
              {name}
            </div>
            <strong>{value}</strong>
          </Link>
        ))}
        {settings && <Countdown time={settings.nightlyAt} />}
      </div>
      <div className="pair">
        <section className="card live">
          <Wave />
          <h2>
            <Sparkles />
            AI is working now{" "}
            {active.length > 0 && (
              <span className="live-label">
                <i className="pulse" />
                Live
              </span>
            )}
          </h2>
          {active.length ? (
            active.map((job) => {
              const group = groups.find((g) => g.c.id === job.classId);
              const item = group?.items.find((i) => i.id === job.itemId);
              return (
                <Link className="work" key={job.itemId} to={classPath(job.classId)}>
                  {group && <Subject value={group.c} />}
                  <h3 dir="auto">{item?.title ?? "Preparing item"}</h3>
                  <Progress job={job} />
                </Link>
              );
            })
          ) : (
            <div className="quiet">
              <h3>{classes.length ? "No active jobs" : "Start with a class"}</h3>
              <p>
                {classes.length
                  ? "Live progress will appear here when a run begins."
                  : "Add a subject and upload its textbook to plan lessons."}
              </p>
              <Link className="text-link" to="/school">
                Go to School <ArrowRight size={15} />
              </Link>
            </div>
          )}
        </section>
        <section className="card queue" id="queue">
          <h2>
            <Clock />
            Tonight’s queue <span className="count">{queue.length}</span>
          </h2>
          {blocked.map(({ c }) => (
            <Link className="warning" to="/review" key={c.id}>
              {c.subjectNameEn} · Review backlog limit reached
            </Link>
          ))}
          {!queue.length && !blocked.length && (
            <State icon={Moon}>No items scheduled for tonight.</State>
          )}
          {queue.map(({ c, item }, i) => (
            <Fade key={c.id} index={i}>
              <Link className="queue-row" to={classPath(c.id)}>
                <Kind kind={item.kind} />
                <div className="min-w-0 grow">
                  <strong dir="auto">{item.title}</strong>
                  <Subject value={c} />
                </div>
                <span>
                  {item.status === "changes_requested"
                    ? "Revision"
                    : item.status === "failed"
                      ? "Retry"
                      : label(item.kind)}
                </span>
                <ChevronRight size={16} />
              </Link>
            </Fade>
          ))}
        </section>
      </div>
      <h2 className="section-title">Recent videos</h2>
      {recent.length ? (
        <div className="videos">
          {recent.map(({ item, c }) => (
            <Recent key={item.id} item={item} c={c} />
          ))}
        </div>
      ) : (
        <div className="card">
          <State icon={Clapperboard}>Approved videos will appear here.</State>
        </div>
      )}
    </>
  );
}
