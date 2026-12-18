import { lazy, Suspense, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter, Link, NavLink, Routes, Route, useLocation } from "react-router-dom";
import { QueryClientProvider } from "@tanstack/react-query";
import { MotionConfig, LazyMotion } from "motion/react";
import { Toaster } from "sonner";
import {
  BookOpen,
  CalendarDays,
  ChevronRight,
  GraduationCap,
  Inbox,
  LayoutDashboard,
  Menu,
  Moon,
  Settings2,
  ShieldCheck,
  Sun,
  X,
} from "lucide-react";
import { Button } from "./components/ui/button";
import { client, useSchool, useLive } from "./api";
import { Fade, State } from "./ui";
import { Overview, School, NewClass } from "./school";
import "./style.css";

const motionFeatures = () => import("./features").then((m) => m.default);
const Classroom = lazy(() => import("./classroom").then((m) => ({ default: m.Classroom })));
const InboxPage = lazy(() => import("./review").then((m) => ({ default: m.InboxPage })));
const ItemPage = lazy(() => import("./review").then((m) => ({ default: m.ItemPage })));
const Criteria = lazy(() => import("./preferences").then((m) => ({ default: m.Criteria })));
const SettingsPage = lazy(() => import("./preferences").then((m) => ({ default: m.SettingsPage })));
const links = [
  ["/", LayoutDashboard, "Overview"],
  ["/school", GraduationCap, "School"],
  ["/review", Inbox, "Review inbox"],
  ["/criteria", ShieldCheck, "Video criteria"],
  ["/settings", Settings2, "Settings"],
] as const;
function App() {
  const { pathname } = useLocation();
  const [dark, setDark] = useState(
    () =>
      localStorage.theme === "dark" ||
      (!localStorage.theme && matchMedia("(prefers-color-scheme: dark)").matches),
  );
  const [open, setOpen] = useState(false);
  const { classes } = useSchool();
  const count = classes.reduce((n, c) => n + c.counts.inReview, 0);
  const online = useLive();
  const current = links.find((l) => l[0] === pathname);
  const parent = pathname.startsWith("/classes/") ? links[1] : links[2];
  const title = current?.[2] ?? (parent === links[1] ? "Class" : "Item review");
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    localStorage.theme = dark ? "dark" : "light";
  }, [dark]);
  useEffect(() => {
    document.title = title + " · School Studio";
    window.scrollTo(0, 0);
    setOpen(false);
  }, [pathname, title]);
  return (
    <>
      <a className="skip" href="#content">
        Skip to content
      </a>
      {open && (
        <button className="shade" aria-label="Close navigation" onClick={() => setOpen(false)} />
      )}
      <aside className={open ? "open" : ""}>
        <Link className="brand" to="/">
          <span>
            <BookOpen size={22} strokeWidth={2.3} />
          </span>
          School Studio
        </Link>
        <nav aria-label="Main">
          {links.map(([to, Icon, name], i) => (
            <div key={to}>
              {i === 0 && <small>Workspace</small>}
              {i === 3 && <small>Manage</small>}
              <NavLink
                to={to}
                onClick={() => setOpen(false)}
                className={({ isActive }) =>
                  isActive || (!current && to === parent[0]) ? "selected" : ""
                }
              >
                <Icon size={19} />
                {name}
                {i === 2 && count > 0 && <b>{count}</b>}
              </NavLink>
            </div>
          ))}
        </nav>
        <div className="bottom">
          <div className="connection">
            <i className={online ? "online" : ""} />
            {online ? "Live updates" : "Connecting…"}
          </div>
          <span>School Classes Studio</span>
        </div>
      </aside>
      <div className="workspace">
        <header>
          <Button
            className="menu"
            variant="ghost"
            size="icon"
            aria-label="Navigation"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? <X /> : <Menu />}
          </Button>
          <div className="crumb">
            {!current && (
              <>
                <Link to={parent[0]}>{parent[2]}</Link>
                <ChevronRight size={15} />
              </>
            )}
            {title}
          </div>
          <div className="actions">
            <span className="today">
              <CalendarDays size={16} />
              {new Date().toLocaleDateString("en-US", {
                weekday: "short",
                month: "short",
                day: "numeric",
                year: "numeric",
              })}
            </span>
            <Button
              variant="ghost"
              size="icon"
              aria-label={dark ? "Light mode" : "Dark mode"}
              onClick={() => setDark(!dark)}
            >
              {dark ? <Sun /> : <Moon />}
            </Button>
            <NewClass />
          </div>
        </header>
        <main id="content">
          <Fade key={pathname}>
            <Suspense fallback={<State />}>
              <Routes>
                <Route path="/" element={<Overview />} />
                <Route path="/school" element={<School />} />
                <Route path="/classes/:id" element={<Classroom />} />
                <Route path="/review" element={<InboxPage />} />
                <Route path="/items/:id" element={<ItemPage />} />
                <Route path="/criteria" element={<Criteria />} />
                <Route path="/settings" element={<SettingsPage />} />
                <Route path="*" element={<Link to="/">Return to Overview</Link>} />
              </Routes>
            </Suspense>
          </Fade>
        </main>
      </div>
      <Toaster theme={dark ? "dark" : "light"} richColors />
    </>
  );
}

createRoot(document.getElementById("root")!).render(
  <MotionConfig reducedMotion="user">
    <LazyMotion features={motionFeatures}>
      <QueryClientProvider client={client}>
        <BrowserRouter>
          <App />
        </BrowserRouter>
      </QueryClientProvider>
    </LazyMotion>
  </MotionConfig>,
);
