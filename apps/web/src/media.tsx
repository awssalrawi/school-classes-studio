import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Clapperboard } from "lucide-react";
import { clock, type Version } from "./api";
import { State } from "./ui";
import { Button } from "./components/ui/button";

type Scene = { startSec: number; title: string };
function markers(script: unknown): Scene[] {
  if (
    !script ||
    typeof script !== "object" ||
    !("scenes" in script) ||
    !Array.isArray(script.scenes)
  )
    return [];
  return script.scenes.flatMap((s, i) =>
    Number.isFinite(s?.startSec)
      ? [{ startSec: s.startSec, title: String(s.title ?? "Scene " + (i + 1)) }]
      : [],
  );
}
function Video({
  version,
  script,
  onTime,
}: {
  version: Version;
  script?: unknown;
  onTime?: (n: number) => void;
}) {
  const video = useRef<HTMLVideoElement>(null);
  const [time, setTime] = useState(0);
  const url = (extension: string) => version.outputUrls.find((u) => u.endsWith(extension));
  function change(t: number) {
    setTime(t);
    onTime?.(t);
  }
  const stub = version.qa.warnings.some((w) => w.startsWith("Stub outputs"));
  return (
    <div className="player">
      {stub ? (
        <div className="placeholder">
          <Clapperboard size={36} />
          <strong>Stub preview · v{version.version}</strong>
          <span>No playable video. Select a time for feedback.</span>
          <label>
            <span>{clock(time)}</span>
            <input
              aria-label="Video time"
              aria-valuetext={clock(time)}
              type="range"
              min="0"
              max="240"
              value={time}
              onChange={(e) => change(+e.target.value)}
            />
            4:00
          </label>
        </div>
      ) : (
        <video
          controls
          ref={video}
          src={url(".mp4")}
          poster={url(".jpg")}
          preload="metadata"
          onTimeUpdate={(e) => change(e.currentTarget.currentTime)}
        >
          {url(".vtt") && <track default kind="captions" label="Captions" src={url(".vtt")} />}
        </video>
      )}
      <div className="actions">
        {markers(script).map((s, i) => (
          <Button
            size="sm"
            variant="outline"
            key={i}
            onClick={() => {
              if (video.current) video.current.currentTime = s.startSec;
              change(s.startSec);
            }}
          >
            {clock(s.startSec)} <bdi dir="auto">{s.title}</bdi>
          </Button>
        ))}
      </div>
    </div>
  );
}

// Keep the document in an opaque origin. The bridge only sends a section
// identifier. A message can never submit a note or trigger a decision.
const prefix =
  "<!doctype html><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; media-src 'self' data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; font-src data:\"><style>body>p:only-child{font:16px/1.65 system-ui;margin:2rem;color:#172338;padding:1rem;background:#eff6ff;border-radius:10px}</style>";
const direction = '<script>if(!document.documentElement.dir)document.body.dir="auto"</script>';
const bridge =
  '<script>document.querySelectorAll(document.querySelector("[data-block]")?"[data-block]":"section,[id],p,h1,h2,h3,figure,li").forEach((el,i)=>{el.tabIndex=0;el.style.cursor="crosshair";const pin=e=>{e.preventDefault();e.stopPropagation();document.querySelectorAll("[data-pin]").forEach(n=>n.style.outline="");el.dataset.pin="true";el.style.outline="2px solid #2563eb";parent.postMessage({section:el.dataset.block||el.closest("[id]")?.id||el.textContent.trim().slice(0,100)||"Section "+(i+1)},"*")};el.onclick=pin;el.onkeydown=e=>{if(e.key==="Enter")pin(e)}})</script>';
function PageFrame({ url, onPin }: { url: string; onPin?: (s: string) => void }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const html = useQuery({
    queryKey: ["page", url],
    queryFn: async () => {
      const res = await fetch(url);
      if (!res.ok) throw Error("Could not load the page.");
      return res.text();
    },
    staleTime: Infinity,
  });
  useEffect(() => {
    function message(e: MessageEvent) {
      if (
        e.source === frame.current?.contentWindow &&
        typeof e.data?.section === "string" &&
        e.data.section.trim()
      )
        onPin?.(e.data.section.slice(0, 200));
    }
    window.addEventListener("message", message);
    return () => window.removeEventListener("message", message);
  }, [onPin]);
  if (!html.data) return <State error={html.error} />;
  // srcdoc resolves sibling files against the dashboard. Keep fragment links
  // in the frame and resolve only the three versioned media references.
  const page = html.data.replace(
    /(src|poster)="(video\.mp4|thumb\.jpg|captions\.vtt)"/g,
    (_, attr: string, file: string) => `${attr}="${new URL(file, new URL(url, location.href)).href}"`,
  );
  return (
    <iframe
      ref={frame}
      sandbox="allow-scripts"
      title="Page preview"
      dir="auto"
      srcDoc={prefix + page + direction + (onPin ? bridge : "")}
    />
  );
}
export function Preview({
  version,
  script,
  onTime,
  onPin,
}: {
  version: Version;
  script?: unknown;
  onTime?: (t: number) => void;
  onPin?: (s: string) => void;
}) {
  const page = version.outputUrls.find((u) => u.endsWith(".html"));
  const video = version.outputUrls.some((u) => u.endsWith(".mp4"));
  return (
    <div className={"preview " + (video ? "with-video" : "")}>
      {video && <Video version={version} script={script} onTime={onTime} />}
      {page && <PageFrame url={page} onPin={onPin} />}
    </div>
  );
}
