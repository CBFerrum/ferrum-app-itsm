// What the screens share: the way between them, a person's rights, a dialog that asks for an action's words, the
// states a request goes through, and the marks of a service target.

import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import { type FormEvent, type ReactNode, useEffect, useState } from "react";
import { useLocation } from "react-router";
import { api, ApiError, docPath, fromZonedInput, isolate, refusal, t } from "@ferrum/client";
import { Alert, Badge, Button, ButtonLink, Dialog, Field, FormSkeleton, LoadFailed, type Tone } from "@ferrum/kit";
import { can, useMetaIndex, type Perms } from "@ferrum/records";
import { rows } from "./data";

/** The screens of the app, one press apart on every page; one the person may not read anything of is not offered. */
export function Nav() {
  const here = useLocation().pathname;
  const meta = useMetaIndex();
  const reads = (entity: string) => can(meta.data?.entities.find((e) => e.name === entity)?.permissions, "read");
  const items: [string, string, string, string | null][] = [
    ["/", t("Desk"), "home", null],
    ["/e/ItChange", t("Changes"), "list", "ItChange"],
    ["/calendar", t("Change calendar"), "calendar", "ItChange"],
    ["/problems", t("Problems"), "alert", "Problem"],
    ["/catalog", t("Catalog"), "store", null],
    ["/items", t("Configuration items"), "apps", "ConfigurationItem"],
  ];
  return (
    <nav className="row" aria-label={t("IT Services")}>
      {items
        .filter(([, , , entity]) => !entity || reads(entity))
        .map(([to, label, icon]) => (
          <ButtonLink key={to} to={to} size="sm" icon={icon} variant={(to === "/" ? here === "/" : here.startsWith(to)) ? "default" : "ghost"}>
            {label}
          </ButtonLink>
        ))}
    </nav>
  );
}

/** What the person may do with an entity (`undefined` until the metadata is in): the server decides; this only keeps buttons
 *  from being offered that it will refuse. */
export function useRights(entity: string): Perms | undefined {
  return useMetaIndex().data?.entities.find((e) => e.name === entity)?.permissions;
}

/** The workspace's settings (who approves a change, what a freeze does, where the scores turn, what closing a problem does); a person
 *  who may not read them gets none, and the screens read that as the defaults the server uses. */
export function useSettings() {
  return useQuery({ queryKey: ["itsm", "settings"], queryFn: () => rows("ItsmSettings").then((r) => r[0] ?? null).catch(() => null), staleTime: 60_000 });
}

/** A request's three states, told apart: waiting (a skeleton the shape of the content), refused or failed (with its words and a
 *  way to try again), and the data. */
export function Await<T>({ q, skeleton, children }: { q: UseQueryResult<T>; skeleton?: ReactNode; children: (data: T) => ReactNode }) {
  if (q.isPending) return <>{skeleton ?? <FormSkeleton />}</>;
  if (q.isError) return <LoadFailed error={q.error} onRetry={() => void q.refetch()} />;
  return <>{children(q.data)}</>;
}

// ── a refused save, made to be seen ──

/** Moves to a field and puts the cursor in it: a refused save has to be seen where the person is, not far down the page. */
export function focusField(id: string) {
  const el = document.getElementById(id);
  if (!el) return;
  el.scrollIntoView?.({ block: "center" });
  el.focus({ preventScroll: true });
}

export interface Gap {
  /** The control's id. */
  id: string;
  label: string;
  message: string;
}

/** What a refused save lists at the top, each line a link to its field; the first field is focused as it appears. */
export function Gaps({ gaps, turn = 0 }: { gaps: Gap[]; turn?: number }) {
  // `turn` counts the refusals, so the same refusal pressed again takes the focus again.
  const key = `${turn}|${gaps.map((g) => `${g.id}:${g.message}`).join("|")}`;
  useEffect(() => {
    if (gaps.length) focusField(gaps[0].id);
  }, [key]);
  if (!gaps.length) return null;
  return (
    <Alert tone="error">
      <strong>{t("Not saved. These need attention:")}</strong>
      <ul className="stack">
        {gaps.map((g) => (
          <li key={g.id}>
            <a
              href={`#${g.id}`}
              onClick={(e) => {
                e.preventDefault();
                focusField(g.id);
              }}
            >
              {isolate(g.label)}
            </a>
            : {isolate(g.message)}
          </li>
        ))}
      </ul>
    </Alert>
  );
}

/** The server's plain refusal, as it said it. */
export function Refused({ error }: { error: unknown }) {
  return error ? <Alert tone="error">{isolate(refusal(error))}</Alert> : null;
}

// ── a dialog that asks for an action's words ──

export interface Param {
  name: string;
  label: string;
  kind?: "text" | "line" | "select" | "check" | "moment" | "email";
  required?: boolean;
  /** The stored value, or the stored value with the words a person reads for it. */
  options?: (string | [string, string])[];
  hint?: string;
}

type Values = Record<string, string | boolean>;

/** What a dialog hands the action: a moment as an instant, a box as true or false, empty answers left out. */
export function bodyOf(params: Param[], values: Values): Record<string, unknown> {
  const body: Record<string, unknown> = {};
  for (const p of params) {
    const v = values[p.name];
    if (p.kind === "check") body[p.name] = v === true;
    else if (typeof v === "string" && v.trim()) body[p.name] = p.kind === "moment" ? (fromZonedInput(v) ?? v) : v.trim();
  }
  return body;
}

/** Which of the parameters a person must still answer. */
export const unanswered = (params: Param[], values: Values) => params.filter((p) => p.required && p.kind !== "check" && !String(values[p.name] ?? "").trim());

/** The words an action needs, asked in one dialog; the server's refusal is shown in it as it is said, on the field it names. */
export function Ask({
  title,
  description,
  params,
  confirm,
  danger,
  onSubmit,
  onClose,
  onDone,
  preview,
}: {
  title: string;
  description?: string;
  params: Param[];
  confirm: string;
  danger?: boolean;
  onSubmit: (body: Record<string, unknown>) => Promise<unknown>;
  onClose: () => void;
  onDone: (answer: unknown) => void;
  /** Shown under the fields and kept in step with them (what will be sent, to whom). */
  preview?: (values: Values) => ReactNode;
}) {
  const [values, setValues] = useState<Values>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [turn, setTurn] = useState(0);
  useEffect(() => setErrors({}), [values]);
  const gaps = params.filter((p) => errors[p.name]).map((p) => ({ id: `ask-${p.name}`, label: p.label, message: errors[p.name] }));
  const set = (name: string, v: string | boolean) => setValues((cur) => ({ ...cur, [name]: v }));
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    const missing = unanswered(params, values);
    if (missing.length) {
      setErrors(Object.fromEntries(missing.map((p) => [p.name, t("is needed")])));
      setTurn((n) => n + 1);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      onDone(await onSubmit(bodyOf(params, values)));
    } catch (err) {
      const own = err instanceof ApiError ? err.fields.filter((f) => params.some((p) => p.name === f.field)) : [];
      setErrors(Object.fromEntries(own.map((f) => [f.field, f.message])));
      setTurn((n) => n + 1);
      if (!own.length || (err instanceof ApiError && own.length < err.fields.length)) setError(err);
      setBusy(false);
    }
  };
  const control = (p: Param) => {
    const id = `ask-${p.name}`;
    const v = values[p.name];
    switch (p.kind) {
      case "text":
        return <textarea id={id} className="textarea" rows={4} value={String(v ?? "")} onChange={(e) => set(p.name, e.target.value)} />;
      case "select":
        return (
          <select id={id} className="select" value={String(v ?? "")} onChange={(e) => set(p.name, e.target.value)}>
            <option value="">{p.required ? t("Choose…") : "—"}</option>
            {(p.options ?? []).map((o) => {
              const [value, label] = typeof o === "string" ? [o, o] : o;
              return (
                <option key={value} value={value}>
                  {isolate(label)}
                </option>
              );
            })}
          </select>
        );
      case "moment":
        return <input id={id} className="input" type="datetime-local" value={String(v ?? "")} onChange={(e) => set(p.name, e.target.value)} />;
      case "email":
        return <input id={id} className="input" type="email" value={String(v ?? "")} onChange={(e) => set(p.name, e.target.value)} />;
      default:
        return <input id={id} className="input" value={String(v ?? "")} onChange={(e) => set(p.name, e.target.value)} />;
    }
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={title}
      description={description}
      footer={
        <>
          <Button onClick={onClose}>{t("Cancel")}</Button>
          <Button variant={danger ? "danger" : "primary"} type="submit" form="itsm-ask" loading={busy}>
            {confirm}
          </Button>
        </>
      }
    >
      <form id="itsm-ask" className="stack" onSubmit={submit} noValidate>
        <Refused error={error} />
        <Gaps gaps={gaps} turn={turn} />
        {params.map((p) =>
          p.kind === "check" ? (
            <label key={p.name} className="check-field">
              <input type="checkbox" checked={values[p.name] === true} onChange={(e) => set(p.name, e.target.checked)} />
              {p.label}
            </label>
          ) : (
            <Field key={p.name} label={p.label} htmlFor={`ask-${p.name}`} required={p.required} error={errors[p.name]} hint={p.hint}>
              {control(p)}
            </Field>
          ),
        )}
        {preview?.(values)}
      </form>
    </Dialog>
  );
}

// ── service targets ──

/** The platform's target states, each with its tone: the tone follows the stored id, never the words. */
const TARGET: Record<string, { tone: Tone; word: () => string }> = {
  running: { tone: "blue", word: () => t("Running") },
  paused: { tone: "neutral", word: () => t("Paused") },
  met: { tone: "green", word: () => t("Met") },
  met_late: { tone: "amber", word: () => t("Met late") },
  breached: { tone: "red", word: () => t("Breached") },
};

export function TargetBadge({ state, label }: { state: unknown; label?: string }) {
  const known = typeof state === "string" && Object.prototype.hasOwnProperty.call(TARGET, state) ? TARGET[state] : null;
  if (!known) return null;
  return <Badge tone={known.tone}>{label ? `${label}: ${known.word()}` : known.word()}</Badge>;
}

/** What HR's directory says of a caller (`caller_in_hr`, the connector with HR). */
interface InHr {
  known: boolean;
  name?: string | null;
  department?: string | null;
  designation?: string | null;
  manager?: string | null;
}

/** The caller as HR knows them, under the caller's address, where the connector with HR is installed: read as the person
 *  looking when the page opens. Not known, or HR does not answer this person: nothing is shown; an error is logged. */
export function CallerInHr({ entity, id }: { entity: "Incident" | "CatalogRequest"; id: string }) {
  const meta = useMetaIndex();
  const installed = !!meta.data?.packages.includes("itsm_hr");
  const q = useQuery({
    queryKey: ["itsm", "caller-in-hr", entity, id],
    enabled: installed && !!id,
    retry: false,
    queryFn: () => api.post<InHr>(docPath(entity, id, "actions", "caller_in_hr"), {}),
  });
  useEffect(() => {
    if (q.error) console.warn("the caller in HR could not be read", q.error);
  }, [q.error]);
  if (!installed || q.isError) return null;
  if (q.isPending) {
    return (
      <section className="card card-pad" aria-busy="true" aria-label={t("Caller in HR")}>
        <FormSkeleton fields={1} />
      </section>
    );
  }
  const p = q.data;
  if (!p?.known) return null;
  return (
    <section className="card card-pad stack" aria-labelledby={`itsm-hr-${id}`}>
      <h2 id={`itsm-hr-${id}`} className="section-title">
        {t("Caller in HR")}
      </h2>
      <p>
        <strong>{isolate(p.name ?? "")}</strong>
      </p>
      <p className="muted">{isolate([p.designation, p.department].filter(Boolean).join(" · "))}</p>
      {p.manager ? <p className="muted">{t("Manager: {name}", { name: isolate(p.manager) })}</p> : null}
    </section>
  );
}
