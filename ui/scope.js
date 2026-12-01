function parsePaths(value) {
  const paths = [];
  let text = "",
    spaces = "",
    quoted = false;
  function finish() {
    if (text) paths.push(text);
    text = "";
    spaces = "";
  }
  for (let i = 0; i < value.length; i++) {
    const ch = value[i];
    if (ch === '"') {
      if (quoted && value[i + 1] === '"') {
        text += '"';
        i++;
      } else {
        if (!quoted && text) text += spaces;
        spaces = "";
        quoted = !quoted;
      }
    } else if (ch === ";" && !quoted) finish();
    else if (!quoted && /\s/.test(ch)) {
      if (text) spaces += ch;
    } else {
      text += spaces + ch;
      spaces = "";
    }
  }
  if (quoted) throw Error("路径中的引号未闭合");
  finish();
  return paths;
}
const scopeInput = byId("search-path");
let picked = null;
function setPaths(paths) {
  picked = paths;
  scopeInput.value = paths
    .map((p) => (/[;"\s]/.test(p) ? '"' + p.replaceAll('"', '""') + '"' : p))
    .join("; ");
  scopeInput.focus();
}
function bindScope() {
  const picker = byId("path-picker"),
    side = document.querySelector(".sidebar");
  scopeInput.oninput = () => {
    picked = null;
  };
  for (const btn of picker.querySelectorAll("[data-pick]"))
    btn.onclick = async () => {
      picker.open = false;
      try {
        const folder = btn.dataset.pick === "folder";
        const paths = await invoke("plugin:dialog|open", {
          options: { directory: folder, multiple: !folder },
        });
        if (paths) setPaths(Array.isArray(paths) ? paths : [paths]);
      } catch (err) {
        byId("status").textContent = String(err);
      }
    };
  document.addEventListener("click", (e) => {
    if (!picker.contains(e.target)) picker.open = false;
  });
  picker.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      picker.open = false;
      picker.querySelector("summary").focus();
    }
  });
  window.__TAURI__.webview
    .getCurrentWebview()
    .onDragDropEvent(({ payload }) => {
      const point = payload.position,
        box = side.getBoundingClientRect(),
        scale = devicePixelRatio;
      const inside =
        point &&
        point.x / scale >= box.left &&
        point.x / scale <= box.right &&
        point.y / scale >= box.top &&
        point.y / scale <= box.bottom;
      side.classList.toggle(
        "native-drop",
        Boolean(inside && payload.type !== "drop"),
      );
      if (inside && payload.type === "drop" && payload.paths.length)
        setPaths(payload.paths);
    })
    .catch((err) => {
      byId("status").textContent = String(err);
    });
}
