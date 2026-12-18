import { useState, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  SortableContext,
  useSortable,
  sortableKeyboardCoordinates,
  verticalListSortingStrategy,
  arrayMove,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  Check,
  ChevronRight,
  GripVertical,
  Merge,
  Plus,
  Save,
  Scissors,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "./components/ui/button";
import { Bar, State } from "./ui";
import { classPath, editable, itemsOf, label, useAction, useData } from "./api";
import type {
  Book,
  CoverageReport,
  CurriculumPlan,
  Item,
  ItemKind,
  PageRange,
} from "./types/generated";

function Row({ id, children, locked }: { id: number; children: ReactNode; locked: boolean }) {
  const sort = useSortable({ id, disabled: locked });
  return (
    <div
      ref={sort.setNodeRef}
      className="sort-row"
      style={{
        transform: CSS.Transform.toString(sort.transform),
        transition: sort.transition,
        zIndex: sort.isDragging ? 5 : undefined,
      }}
    >
      {!locked && (
        <Button
          variant="ghost"
          size="icon-sm"
          className="touch-none cursor-grab"
          ref={sort.setActivatorNodeRef}
          {...sort.attributes}
          {...sort.listeners}
          aria-label="Drag to reorder"
        >
          <GripVertical />
        </Button>
      )}
      <div className="grow">{children}</div>
    </div>
  );
}
function SortList<T extends { id: number }>({
  nodes,
  render,
  move,
  locked = () => false,
}: {
  nodes: T[];
  render: (n: T, i: number) => ReactNode;
  move: (arr: T[]) => void;
  locked?: (n: T) => boolean;
}) {
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );
  const enabled = nodes.filter((n) => !locked(n));
  return (
    <DndContext
      sensors={sensors}
      collisionDetection={closestCenter}
      onDragEnd={({ active, over }) => {
        if (!over || active.id === over.id) return;
        const reordered = arrayMove(
          enabled,
          enabled.findIndex((n) => n.id === active.id),
          enabled.findIndex((n) => n.id === over.id),
        );
        let index = 0;
        move(nodes.map((n) => (locked(n) ? n : reordered[index++])));
      }}
    >
      <SortableContext items={enabled} strategy={verticalListSortingStrategy}>
        {nodes.map((n, i) => (
          <Row key={n.id} id={n.id} locked={enabled.length < 2 || locked(n)}>
            {render(n, i)}
          </Row>
        ))}
      </SortableContext>
    </DndContext>
  );
}
let temporaryId = -1;
function newItem(book: Book): Item {
  return {
    id: temporaryId--,
    order: 0,
    title: "",
    kind: "video",
    goal: "",
    bookRefs: [{ bookId: book.id, pageStart: 1, pageEnd: 1, headingPath: [] }],
    status: "queued",
    scheduledFor: null,
    startedAt: null,
    finishedAt: null,
    attempts: 0,
    currentVersionId: null,
    criteriaVersion: null,
    outputs: [],
    error: null,
  };
}
function snapshot(plan: CurriculumPlan) {
  const order = <T extends { id: number }>(n: T, i: number) => ({
    ...n,
    id: Math.max(0, n.id),
    order: i + 1,
  });
  return {
    ...plan,
    chapters: plan.chapters.map((c, i) => ({
      ...order(c, i),
      parts: c.parts.map((p, j) => ({ ...order(p, j), items: p.items.map(order) })),
    })),
  };
}
function rangeLabel(range: PageRange, books: Book[]) {
  return (
    <>
      <bdi dir="auto">{books.find((b) => b.id === range.bookId)?.title}</bdi> · pp.{" "}
      {range.pageStart}–{range.pageEnd}
    </>
  );
}
export function Editor({
  plan,
  books,
  canEdit,
  processing,
}: {
  plan: CurriculumPlan;
  books: Book[];
  canEdit: boolean;
  processing: boolean;
}) {
  const base = classPath(plan.classId),
    navigate = useNavigate();
  const { data: report, error } = useData<CoverageReport>(base + "/coverage");
  const [local, setLocal] = useState<CurriculumPlan>();
  const action = useAction();
  const draft = plan.status === "draft",
    tree = local ?? plan;
  const stale =
    !!local &&
    !draft &&
    itemsOf(local)
      .filter(editable)
      .some((i) => !itemsOf(plan).some((n) => n.id === i.id && editable(n)));
  const pages = books.reduce((n, b) => n + (b.pages ?? 0), 0);
  const gaps = report?.uncovered.reduce((n, r) => n + r.pageEnd - r.pageStart + 1, 0) ?? 0;
  const percentage = report?.complete
    ? 100
    : pages
      ? Math.min(99, Math.floor((100 * (pages - gaps)) / pages))
      : 0;
  // Keep edits separate from query cache snapshots.
  function update(change: (copy: CurriculumPlan) => void) {
    const copy = structuredClone(tree);
    change(copy);
    setLocal(copy);
  }
  function save() {
    const data = draft
      ? snapshot(tree)
      : itemsOf(tree)
          .filter(editable)
          .map(({ id, title, goal, kind }) => ({ id, title, goal, kind }));
    action.mutate(
      { path: base + "/plan", method: draft ? "PUT" : "PATCH", data },
      {
        onSuccess: () => {
          setLocal(undefined);
          toast.success("Plan saved");
        },
      },
    );
  }
  if (!report) return <State error={error} />;
  return (
    <>
      <section className="card padded stack">
        <div className="between">
          <h2>Book coverage</h2>
          <strong>{percentage}%</strong>
        </div>
        <Bar value={percentage} />
        <p>
          {local
            ? "Save your changes to recalculate coverage."
            : report.complete
              ? "All pages are assigned or explicitly skipped."
              : "Every page needs an item or a skip decision."}
        </p>
        {report.unknownBooks.length > 0 && <p className="danger">Waiting for page counts.</p>}
        {report.uncovered.map((r, i) => (
          <div className="between danger" key={i}>
            <span>{rangeLabel(r, books)}</span>
            <Button
              variant="outline"
              size="sm"
              disabled={
                !draft ||
                tree.skippedRanges.some((s) => s.bookId === r.bookId && s.pageStart === r.pageStart)
              }
              onClick={() => update((t) => t.skippedRanges.push(r))}
            >
              Mark as skip
            </Button>
          </div>
        ))}
        {tree.skippedRanges.map((r, i) => (
          <div key={i} className="between">
            <span>Skipped · {rangeLabel(r, books)}</span>
            {draft && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => update((t) => t.skippedRanges.splice(i, 1))}
              >
                Undo skip
              </Button>
            )}
          </div>
        ))}
        {!draft && (
          <p>
            {canEdit
              ? "You can rename, change kind, edit goals and reorder unstarted items in their part. Approved page references stay fixed."
              : "The approved plan is locked."}
          </p>
        )}
        {stale && (
          <p className="danger">An item has started. Discard changes to refresh the queue.</p>
        )}
        {processing && <p>Waiting for book processing to finish.</p>}
        <div className="actions">
          {local && (
            <Button variant="ghost" onClick={() => setLocal(undefined)}>
              Discard changes
            </Button>
          )}
          <Button
            variant="outline"
            disabled={!local || action.isPending || processing || stale}
            onClick={save}
          >
            <Save />
            Save changes
          </Button>
          {draft && (
            <Button
              disabled={
                !!local ||
                !report.complete ||
                !itemsOf(plan).length ||
                processing ||
                action.isPending
              }
              onClick={() =>
                action.mutate({ path: base + "/plan/approve" }, { onSuccess: () => navigate(base) })
              }
            >
              <Check />
              Approve plan
            </Button>
          )}
        </div>
      </section>
      <fieldset className="card padded" disabled={action.isPending || processing || stale}>
        <SortList
          nodes={tree.chapters}
          locked={() => !draft}
          move={(nodes) => update((t) => (t.chapters = nodes))}
          render={(chapter, ci) => (
            <div className="edit-chapter">
              <input
                className="font-semibold"
                aria-label="Chapter title"
                dir="auto"
                disabled={!draft}
                value={chapter.title}
                onChange={(e) => update((t) => (t.chapters[ci].title = e.target.value))}
              />
              <SortList
                nodes={chapter.parts}
                locked={() => !draft}
                move={(nodes) => update((t) => (t.chapters[ci].parts = nodes))}
                render={(part, pi) => {
                  const get = (t: CurriculumPlan) => t.chapters[ci].parts[pi];
                  return (
                    <div className="edit-part">
                      <div className="actions">
                        <input
                          className="grow"
                          aria-label="Part title"
                          dir="auto"
                          disabled={!draft}
                          value={part.title}
                          onChange={(e) => update((t) => (get(t).title = e.target.value))}
                        />
                        {draft && pi > 0 && (
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() =>
                              update((t) => {
                                const parts = t.chapters[ci].parts;
                                parts[pi - 1].items.push(...get(t).items);
                                parts.splice(pi, 1);
                              })
                            }
                          >
                            <Merge />
                            Merge with previous
                          </Button>
                        )}
                      </div>
                      <SortList
                        nodes={part.items}
                        locked={(i) => !draft && (!canEdit || !editable(i))}
                        move={(nodes) => update((t) => (get(t).items = nodes))}
                        render={(item, ii) => {
                          const edit = (change: (n: Item) => void) =>
                            update((t) => change(get(t).items[ii]));
                          if (!draft && (!canEdit || !editable(item)))
                            return (
                              <p className="locked">
                                <bdi dir="auto">{item.title}</bdi> · {label(item.status)}
                              </p>
                            );
                          return (
                            <>
                              <div className="actions">
                                <input
                                  className="grow"
                                  dir="auto"
                                  aria-label="Item title"
                                  placeholder="Item title"
                                  value={item.title}
                                  onChange={(e) => edit((n) => (n.title = e.target.value))}
                                />
                                <select
                                  aria-label="Item kind"
                                  value={item.kind}
                                  onChange={(e) =>
                                    edit((n) => (n.kind = e.target.value as ItemKind))
                                  }
                                >
                                  {["video", "practice", "chapter_review"].map((k) => (
                                    <option key={k} value={k}>
                                      {label(k)}
                                    </option>
                                  ))}
                                </select>
                                {draft && ii > 0 && (
                                  <Button
                                    variant="ghost"
                                    size="icon-sm"
                                    title="Split part here"
                                    aria-label="Split part here"
                                    onClick={() =>
                                      update((t) => {
                                        const items = get(t).items.splice(ii);
                                        t.chapters[ci].parts.splice(pi + 1, 0, {
                                          id: temporaryId--,
                                          title: part.title + " (2)",
                                          order: 0,
                                          items,
                                        });
                                      })
                                    }
                                  >
                                    <Scissors />
                                  </Button>
                                )}
                                {draft && (
                                  <Button
                                    variant="ghost"
                                    size="icon-sm"
                                    aria-label="Remove item"
                                    onClick={() => update((t) => get(t).items.splice(ii, 1))}
                                  >
                                    <Trash2 />
                                  </Button>
                                )}
                              </div>
                              <details open={item.id < 0}>
                                <summary>
                                  <ChevronRight />
                                  Goal and book references
                                </summary>
                                <label>
                                  Goal
                                  <textarea
                                    dir="auto"
                                    value={item.goal}
                                    onChange={(e) => edit((n) => (n.goal = e.target.value))}
                                  />
                                </label>
                                {item.bookRefs.map((ref, ri) => (
                                  <div key={ri} className="actions reference">
                                    {draft ? (
                                      <>
                                        <select
                                          aria-label="Book"
                                          dir="auto"
                                          value={ref.bookId}
                                          onChange={(e) =>
                                            edit(
                                              (n) =>
                                                (n.bookRefs[ri] = {
                                                  bookId: +e.target.value,
                                                  pageStart: 1,
                                                  pageEnd: 1,
                                                  headingPath: [],
                                                }),
                                            )
                                          }
                                        >
                                          {books.map((b) => (
                                            <option key={b.id} value={b.id}>
                                              {b.title}
                                            </option>
                                          ))}
                                        </select>
                                        {(["pageStart", "pageEnd"] as const).map((key, k) => (
                                          <label key={key}>
                                            {k ? "To" : "From"}
                                            <input
                                              type="number"
                                              min={1}
                                              value={ref[key]}
                                              onChange={(e) =>
                                                edit((n) => {
                                                  n.bookRefs[ri][key] = +e.target.value;
                                                  n.bookRefs[ri].headingPath = [];
                                                })
                                              }
                                            />
                                          </label>
                                        ))}
                                        <Button
                                          variant="ghost"
                                          size="icon-sm"
                                          aria-label="Remove reference"
                                          disabled={item.bookRefs.length === 1}
                                          onClick={() => edit((n) => n.bookRefs.splice(ri, 1))}
                                        >
                                          <Trash2 />
                                        </Button>
                                      </>
                                    ) : (
                                      rangeLabel(ref, books)
                                    )}
                                  </div>
                                ))}
                                {draft && (
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    onClick={() =>
                                      edit((n) => n.bookRefs.push({ ...n.bookRefs[0] }))
                                    }
                                  >
                                    <Plus />
                                    Add reference
                                  </Button>
                                )}
                              </details>
                            </>
                          );
                        }}
                      />
                      {draft && (
                        <Button
                          variant="ghost"
                          size="sm"
                          disabled={!books.length}
                          onClick={() => update((t) => get(t).items.push(newItem(books[0])))}
                        >
                          <Plus />
                          Add item
                        </Button>
                      )}
                    </div>
                  );
                }}
              />
            </div>
          )}
        />
      </fieldset>
    </>
  );
}
