const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
let state = null;

function render(s) {
  state = s;
  const list = $("list");
  list.replaceChildren();

  if (!s) {
    $("project").textContent = "No project";
    $("count").textContent = "";
    $("where").textContent = "Open a folder in your editor";
    $("empty").hidden = false;
    $("clear").hidden = true;
    $("input").disabled = true;
    return;
  }

  $("input").disabled = false;
  $("project").textContent = s.name;
  $("project").title = s.root;
  $("count").textContent = s.open ? `${s.open} open` : "";
  const repo = s.mode === "repo";
  $("mode").textContent = repo ? "📌" : "🗂";
  $("mode").title = repo
    ? "Stored in the repo (.devnotes.json). Click to move to ~/.devnotes"
    : "Stored in ~/.devnotes. Click to move into the repo (.devnotes.json)";
  $("where").textContent = repo ? "in repo · .devnotes.json" : "private · ~/.devnotes";

  // Open items first, then done; each oldest-first.
  const notes = [...s.notes].sort((a, b) => a.done - b.done || a.id - b.id);
  for (const n of notes) list.append(item(n));

  $("empty").hidden = s.notes.length > 0;
  const done = s.notes.length - s.open;
  $("clear").hidden = done === 0;
  $("clear").textContent = `Clear done (${done})`;
}

function item(n) {
  const li = document.createElement("li");
  li.className = n.done ? "done" : "";

  const cb = document.createElement("input");
  cb.type = "checkbox";
  cb.checked = n.done;
  cb.addEventListener("change", () => call("toggle_note", { id: n.id }));

  const body = document.createElement("div");
  body.className = "body";
  const text = document.createElement("div");
  text.className = "text";
  text.textContent = n.text;
  text.title = "Double-click to edit";
  text.addEventListener("dblclick", () => startEdit(body, text, n));
  body.append(text);
  if (n.source) {
    const src = document.createElement("span");
    src.className = "src";
    src.textContent = n.source;
    body.append(src);
  }

  const del = document.createElement("button");
  del.className = "del";
  del.textContent = "✕";
  del.title = "Delete";
  del.addEventListener("click", () => call("delete_note", { id: n.id }));

  li.append(cb, body, del);
  return li;
}

function startEdit(body, text, n) {
  const input = document.createElement("input");
  input.className = "edit";
  input.value = n.text;
  text.replaceWith(input);
  input.focus();
  input.select();
  let finished = false;
  const finish = (save) => {
    if (finished) return;
    finished = true;
    const v = input.value.trim();
    if (save && v && v !== n.text) call("edit_note", { id: n.id, text: v });
    else render(state);
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") finish(true);
    if (e.key === "Escape") finish(false);
  });
  input.addEventListener("blur", () => finish(true));
}

async function call(cmd, args = {}) {
  try {
    render(await invoke(cmd, args));
  } catch (e) {
    console.error(cmd, e);
  }
}

$("add").addEventListener("submit", async (e) => {
  e.preventDefault();
  const text = $("input").value.trim();
  if (!text) return;
  $("input").value = "";
  await call("add_note", { text });
});

$("clear").addEventListener("click", () => call("clear_done"));
$("mode").addEventListener("click", () =>
  call("set_mode", { mode: state?.mode === "repo" ? "central" : "repo" })
);
$("close").addEventListener("click", () => invoke("dismiss"));
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && document.activeElement === $("input")) invoke("dismiss");
});

listen("devnotes://project", (e) => render(e.payload));
listen("devnotes://focus-input", () => $("input").focus());
invoke("get_state").then(render);
