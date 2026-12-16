import * as vscode from "vscode";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";

/** Mirrors devnotes-core's `Summary`. */
interface Summary {
  name: string;
  root: string;
  open: number;
  total: number;
}

interface Note {
  id: number;
  text: string;
  done: boolean;
  source?: string;
}

const TOKEN_FILE = path.join(os.homedir(), ".devnotes", "token");

let status: vscode.StatusBarItem;
let lastSent: string | undefined;
let focusTimer: NodeJS.Timeout | undefined;

function port(): number {
  return vscode.workspace.getConfiguration("devnotes").get<number>("port", 47821);
}

function token(): string | undefined {
  try {
    return fs.readFileSync(TOKEN_FILE, "utf8").trim();
  } catch {
    return undefined;
  }
}

async function api<T>(method: "GET" | "POST", route: string, body?: unknown): Promise<T> {
  const t = token();
  if (!t) throw new Error("DevNotes app has never run (no ~/.devnotes/token)");
  const res = await fetch(`http://127.0.0.1:${port()}${route}`, {
    method,
    headers: { "content-type": "application/json", "x-devnotes-token": t },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: AbortSignal.timeout(2000),
  });
  const data = (await res.json().catch(() => ({}))) as any;
  if (!res.ok) throw new Error(data?.error ?? `HTTP ${res.status}`);
  return data as T;
}

/** The project folder the user is looking at: the active file's folder in a
 *  multi-root workspace, otherwise the first folder. Local folders only. */
function currentFolder(): string | undefined {
  const active = vscode.window.activeTextEditor?.document.uri;
  const ws = active ? vscode.workspace.getWorkspaceFolder(active) : undefined;
  const folder = ws ?? vscode.workspace.workspaceFolders?.[0];
  if (!folder || folder.uri.scheme !== "file") return undefined;
  return folder.uri.fsPath;
}

function showSummary(s: Summary | undefined, offline = false) {
  if (offline) {
    status.text = "$(note) off";
    status.tooltip = "DevNotes app isn't running. Start it, then click to reconnect.";
    status.command = "devnotes.reconnect";
  } else if (s) {
    status.text = s.open ? `$(note) ${s.open}` : "$(note)";
    status.tooltip = s.open
      ? `${s.open} open note${s.open === 1 ? "" : "s"} for ${s.name}. Click to view.`
      : `No open notes for ${s.name}. Click to add one.`;
    status.command = s.open ? "devnotes.listNotes" : "devnotes.addNote";
  }
  status.show();
}

/** Tell the app which project is in front of the user. */
async function announce(force = false) {
  const folder = currentFolder();
  if (!folder) {
    status.hide();
    return;
  }
  if (!force && folder === lastSent) return;
  try {
    const s = await api<Summary>("POST", "/open", { path: folder, editor: vscode.env.appName });
    lastSent = folder;
    showSummary(s);
  } catch {
    lastSent = undefined;
    showSummary(undefined, true);
  }
}

/** Tell the app this window lost focus, so it can hide the note
 *  (if the user turned that on). Fire-and-forget. */
function blur() {
  if (!currentFolder()) return;
  api("POST", "/blur").catch(() => {});
}

async function addNote(withSource: boolean) {
  const folder = currentFolder();
  if (!folder) {
    vscode.window.showWarningMessage("DevNotes: open a local folder first.");
    return;
  }
  const editor = vscode.window.activeTextEditor;
  let source: string | undefined;
  let prefill = "";
  if (editor) {
    const sel = editor.document.getText(editor.selection).trim();
    if (sel && !sel.includes("\n") && sel.length < 120) prefill = sel;
    if (withSource && editor.document.uri.scheme === "file") {
      const rel = path.relative(folder, editor.document.uri.fsPath);
      source = `${rel}:${editor.selection.active.line + 1}`;
    }
  }
  const text = await vscode.window.showInputBox({
    title: source ? `DevNotes · ${source}` : "DevNotes",
    prompt: "What don't you want to forget in this codebase?",
    placeHolder: "e.g. create a template for production",
    value: prefill,
  });
  if (!text?.trim()) return;
  try {
    const s = await api<Summary>("POST", "/notes", { path: folder, text, source });
    showSummary(s);
  } catch (e: any) {
    vscode.window.showErrorMessage(`DevNotes: ${e.message}. Is the app running?`);
  }
}

async function listNotes() {
  const folder = currentFolder();
  if (!folder) return;
  try {
    const p = await api<{ name: string; root: string; notes: Note[] }>(
      "GET",
      `/notes?path=${encodeURIComponent(folder)}`
    );
    const open = p.notes.filter((n) => !n.done);
    const items: (vscode.QuickPickItem & { note?: Note })[] = open.map((n) => ({
      label: n.text,
      description: n.source,
      note: n,
    }));
    items.push({ label: "$(add) Add a note…" });
    const pick = await vscode.window.showQuickPick(items, { title: `DevNotes · ${p.name}` });
    if (!pick) return;
    if (!pick.note) return addNote(false);
    // Jump to where the note was taken.
    const src = pick.note.source?.match(/^(.*):(\d+)$/);
    if (src) {
      const doc = await vscode.workspace.openTextDocument(path.join(p.root, src[1]));
      const line = Math.max(0, Number(src[2]) - 1);
      await vscode.window.showTextDocument(doc, { selection: new vscode.Range(line, 0, line, 0) });
    }
  } catch (e: any) {
    vscode.window.showErrorMessage(`DevNotes: ${e.message}`);
  }
}

export function activate(ctx: vscode.ExtensionContext) {
  status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  ctx.subscriptions.push(
    status,
    vscode.commands.registerCommand("devnotes.addNote", () => addNote(false)),
    vscode.commands.registerCommand("devnotes.addNoteAtLine", () => addNote(true)),
    vscode.commands.registerCommand("devnotes.listNotes", listNotes),
    vscode.commands.registerCommand("devnotes.reconnect", () => announce(true)),
    // Switching between editor windows: re-announce so the note follows you.
    vscode.window.onDidChangeWindowState((s) => {
      clearTimeout(focusTimer);
      if (s.focused) {
        focusTimer = setTimeout(() => announce(true), 250);
      } else {
        blur();
      }
    }),
    // Multi-root workspaces: follow the active file's folder.
    vscode.window.onDidChangeActiveTextEditor(() => announce()),
    vscode.workspace.onDidChangeWorkspaceFolders(() => announce(true))
  );
  announce(true);
}

export function deactivate() {
  clearTimeout(focusTimer);
}
