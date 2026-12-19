import { useState } from "react";
import {
  Check,
  ChevronRight,
  Clock,
  Database,
  Monitor,
  Moon,
  Pencil,
  Plug,
  ShieldCheck,
  X,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "./components/ui/button";
import { Switch } from "./components/ui/switch";
import { label, useAction, useData, type Settings } from "./api";
import { Fade, Header, State, Status } from "./ui";
import type { CriteriaProposal } from "./types/generated";

function Proposal({ proposal }: { proposal: CriteriaProposal }) {
  const [edit, setEdit] = useState(false);
  const [text, setText] = useState(proposal.proposedText);
  const action = useAction();
  function decide(decision: string) {
    action.mutate({
      path: "/criteria/proposals/" + proposal.id,
      data: { decision, editedText: edit ? text : undefined },
    });
  }
  return (
    <div className="stack proposal">
      {edit ? (
        <textarea
          dir="auto"
          aria-label="Edit proposal"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
      ) : (
        <strong dir="auto">{proposal.proposedText}</strong>
      )}
      <div className="actions">
        <Button
          size="sm"
          disabled={action.isPending || !text.trim()}
          onClick={() => decide("accept")}
        >
          <Check />
          Accept
        </Button>
        <Button
          variant="outline"
          size="sm"
          onClick={() => {
            setEdit(!edit);
            setText(proposal.proposedText);
          }}
        >
          <Pencil />
          {edit ? "Cancel edit" : "Edit"}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={action.isPending}
          onClick={() => decide("reject")}
        >
          <X />
          Reject
        </Button>
      </div>
    </div>
  );
}
function rules(html: string) {
  const doc = new DOMParser().parseFromString(html, "text/html");
  return Array.from(doc.querySelectorAll("h2"))
    .filter((h) => h.textContent !== "Feedback log")
    .map((h) => {
      const lines: string[] = [];
      for (let n = h.nextElementSibling; n && n.tagName !== "H2"; n = n.nextElementSibling) {
        if (n.tagName === "UL")
          lines.push(...Array.from(n.children).map((li) => li.textContent ?? ""));
        else lines.push(n.textContent ?? "");
      }
      return { name: h.textContent ?? "", lines };
    });
}
export function Criteria() {
  const { data, error } = useData<{ version: number; html: string; feedbackLog: string }>(
    "/criteria",
  );
  const pending = useData<CriteriaProposal[]>("/criteria/proposals");
  if (!data) return <State error={error} />;
  return (
    <>
      <Header
        title="Video criteria"
        subtitle="The production rules for every video and practice page."
      >
        <span className="badge tonight">
          <ShieldCheck size={16} />
          Version {data.version}
        </span>
      </Header>
      <div className="columns">
        <section className="card rules">
          {rules(data.html).map(({ name, lines }, i) => (
            <details key={name} open={!i}>
              <summary>
                <span className="number">{name[0]}</span>
                {name.slice(3)}
                <ChevronRight />
              </summary>
              {lines.map((line, j) => (
                <p dir="auto" key={j}>
                  {line}
                </p>
              ))}
            </details>
          ))}
        </section>
        <div className="stack">
          <section className="card padded stack">
            <h2>
              Pending proposals <span className="count">{pending.data?.length ?? 0}</span>
            </h2>
            {pending.error && <State error={pending.error} />}
            {pending.data?.length === 0 && (
              <p>Feedback marked for future videos will appear here.</p>
            )}
            {pending.data?.map((p) => (
              <Proposal key={p.id} proposal={p} />
            ))}
          </section>
          <section className="card padded stack">
            <h2>Feedback log</h2>
            {data.feedbackLog ? (
              data.feedbackLog
                .split("\n")
                .filter((x) => x.startsWith("- "))
                .map((line, i) => (
                  <p className="feedback" dir="auto" key={i}>
                    {line.slice(2)}
                  </p>
                ))
            ) : (
              <p>No feedback yet.</p>
            )}
          </section>
        </div>
      </div>
    </>
  );
}
export function SettingsPage() {
  const { data, error } = useData<Settings>("/settings");
  const save = useAction();
  if (!data) return <State error={error} />;
  const [hours, minutes] = data.nightlyAt.split(":").map(Number);
  const wake = (hours * 60 + minutes + 1435) % 1440;
  const hhmm = [Math.floor(wake / 60), wake % 60].map((n) => String(n).padStart(2, "0")).join(":");
  return (
    <>
      <Header title="Settings" subtitle="Manage the nightly schedule and check local services." />
      <div className="columns">
        <div className="stack">
          <form
            key={data.nightlyAt + data.reviewBacklogLimit}
            className="card padded stack"
            onSubmit={(e) => {
              e.preventDefault();
              const values = new FormData(e.currentTarget);
              save.mutate(
                {
                  path: "/settings",
                  method: "PUT",
                  data: {
                    nightlyAt: values.get("time"),
                    reviewBacklogLimit: Number(values.get("limit")),
                  },
                },
                { onSuccess: () => toast.success("Schedule saved") },
              );
            }}
          >
            <h2>
              <Moon />
              Nightly schedule
            </h2>
            <label>
              Nightly run time
              <input name="time" type="time" required defaultValue={data.nightlyAt} />
            </label>
            <p>Uses your Mac’s local time. Each running class gets one item per night.</p>
            <label>
              Review backlog limit
              <input
                name="limit"
                type="number"
                min="1"
                required
                defaultValue={data.reviewBacklogLimit}
              />
            </label>
            <p>
              New work pauses when this many items in a class need review. Revisions still run
              first.
            </p>
            <div>
              <Button disabled={save.isPending}>
                <Clock />
                Save settings
              </Button>
            </div>
          </form>
          <section className="card padded stack">
            <h2>
              <Monitor />
              Mac wake schedule
            </h2>
            <p>
              Run <code>pmset -g sched</code> in Terminal to check your schedule. This optional
              command replaces your repeating wake schedule and wakes the Mac five minutes before
              the run.
            </p>
            <code>sudo pmset repeat wakeorpoweron MTWRFSU {hhmm}:00</code>
            <p>
              Keep Studio running or use <code>school setup-launchd</code> and follow the login
              agent instructions in README.
            </p>
          </section>
        </div>
        <div className="stack">
          <section className="card padded stack">
            <h2>
              <Plug />
              Providers
            </h2>
            {(
              [
                ["ElevenLabs", data.providers.elevenLabs],
                ["Higgsfield", data.providers.higgsfield],
                ["MiniMax", data.providers.minimax],
              ] as const
            ).map(([name, on], i) => (
              <Fade key={name} className="between" index={i}>
                {name}
                <Status value={on ? "done" : "queued"}>{on ? "On" : "Off"}</Status>
              </Fade>
            ))}
            <p>
              Availability reflects keys configured in your local environment. Restart the server
              after changes.
            </p>
            <label className="between">
              AI video via MiniMax
              <Switch
                checked={data.aiVideoEnabled}
                disabled={save.isPending || (!data.aiVideoEnabled && !data.providers.minimax)}
                onCheckedChange={(aiVideoEnabled) =>
                  save.mutate({ path: "/settings", method: "PUT", data: { aiVideoEnabled } })
                }
              />
            </label>
            <p>
              Allows paid real-world clips up to six seconds each, covering at most 20% of a video.
              {!data.providers.minimax && " Configure MINIMAX_API_KEY in .env.local to enable."}
            </p>
          </section>
          <section className="card padded stack">
            <h2>
              <Database />
              Storage
            </h2>
            <div className="between">
              Storage backend<strong>{label(data.storageBackend)}</strong>
            </div>
          </section>
        </div>
      </div>
    </>
  );
}
