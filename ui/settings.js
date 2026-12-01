for (const button of document.querySelectorAll("[data-close]")) {
  button.addEventListener("click", () => button.closest("dialog").close());
}

const defaults = {
  fontSizePx: 13,
  cachePath: "",
  cacheLimitMb: 1024,
  maxThreads: 4,
  theme: "light",
  highlightTransparency: 0,
  wrapLines: true,
  showLineNumbers: true,
  regex: false,
};
const controls = {
  fontSizePx: byId("font-size"),
  cachePath: byId("cache-path"),
  cacheLimitMb: byId("cache-limit"),
  maxThreads: byId("worker-limit"),
  theme: byId("theme"),
  highlightTransparency: byId("highlight-transparency"),
  wrapLines: byId("wrap-lines"),
  showLineNumbers: byId("show-lines"),
  regex: byId("regex"),
};
const storageKey = "litegrepplus.settings.v1";
const feedback = byId("settings-feedback");
const settingsDialog = byId("settings-dialog");
let settings = { ...defaults };

function validSetting(key, value) {
  if (key === "fontSizePx")
    return Number.isInteger(value) && value >= 10 && value <= 32;
  if (key === "theme") return value === "light" || value === "dark";
  if (key === "highlightTransparency")
    return Number.isInteger(value) && value >= 0 && value <= 100;
  if (key === "maxThreads")
    return Number.isInteger(value) && value >= 1 && value <= 1024;
  if (key === "cacheLimitMb")
    return Number.isSafeInteger(value) && value >= 1 && value <= 18446744073709;
  return typeof value === typeof defaults[key];
}

function validatedSettings(values) {
  const keys = Object.keys(defaults);
  if (
    !values ||
    !keys.every(
      (key) => Object.hasOwn(values, key) && validSetting(key, values[key]),
    )
  )
    return null;
  return Object.fromEntries(keys.map((key) => [key, values[key]]));
}

function applyDisplaySettings() {
  document.documentElement.style.setProperty(
    "--result-font",
    settings.fontSizePx + "px",
  );
  document.documentElement.dataset.theme = settings.theme;
  document.documentElement.style.setProperty(
    "--highlight-strength",
    `${100 - settings.highlightTransparency}%`,
  );
  document.body.classList.toggle("no-wrap", !settings.wrapLines);
  document.body.classList.toggle("no-line-numbers", !settings.showLineNumbers);
  window.dispatchEvent(new Event("result-style"));
  byId("transparency-value").value = `${settings.highlightTransparency}%`;
}

function syncSettingsControls() {
  for (const [key, control] of Object.entries(controls)) {
    if (control.type === "checkbox") control.checked = settings[key];
    else control.value = settings[key];
  }
  applyDisplaySettings();
}

for (const [key, control] of Object.entries(controls)) {
  control.addEventListener("input", () => {
    let value = control.value;
    if (control.type === "checkbox") value = control.checked;
    if (control.type === "range" || control.type === "number")
      value = control.valueAsNumber;
    if (!validSetting(key, value)) return;
    settings[key] = value;
    applyDisplaySettings();
  });
  control.addEventListener("change", () => {
    if (
      control.type === "number" &&
      !validSetting(key, control.valueAsNumber)
    ) {
      control.value = settings[key];
      feedback.textContent = "请输入范围内的整数。";
      return;
    }
    feedback.textContent = "";
    scheduleSave();
  });
}

byId("open-settings").addEventListener("click", () => {
  feedback.textContent = "";
  settingsDialog.showModal();
});

let ready = false,
  serial = Promise.resolve(),
  saved = "",
  extras = {},
  saveTimer;
const persistedIds = new WeakMap();
function encodeNode(node) {
  const { id, children, ...fields } = node;
  return {
    ...fields,
    ...(persistedIds.has(node) ? { id: persistedIds.get(node) } : {}),
    ...(children ? { children: children.map(encodeNode) } : {}),
  };
}
function snapshot() {
  return {
    ...extras,
    version: 1,
    settings: { ...settings },
    keywords: keywords.map(encodeNode),
  };
}
function scheduleSave() {
  if (!ready) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    const config = snapshot(),
      json = JSON.stringify(config);
    serial = serial
      .then(async () => {
        if (json === saved) return;
        await invoke("save_config", { config });
        saved = json;
      })
      .catch((err) => {
        feedback.textContent = String(err);
        byId("status").textContent = "配置保存失败";
      });
  }, 0);
}
function applyConfig(config) {
  const { keywords: nodes, settings: values, version, ...unknown } = config;
  extras = unknown;
  function hydrate(node) {
    const hydrated = {
      ...node,
      id: "user-" + ++nextId,
      ...(node.children ? { children: node.children.map(hydrate) } : {}),
    };
    if (Object.hasOwn(node, "id")) persistedIds.set(hydrated, node.id);
    return hydrated;
  }
  keywords = nodes.map(hydrate);
  currentId = keywords[0]?.id;
  settings = { ...defaults, ...values };
  syncSettingsControls();
  renderTree();
}
async function bindSettings() {
  try {
    const config = await invoke("load_config");
    if (config) applyConfig(config);
    else {
      try {
        const old = JSON.parse(localStorage.getItem(storageKey));
        settings = validatedSettings({ ...defaults, ...old }) ?? {
          ...defaults,
        };
      } catch {}
    }
  } catch (err) {
    feedback.textContent = String(err);
    byId("status").textContent = "配置读取失败";
  }
  syncSettingsControls();
  renderTree();
  ready = true;
}
byId("import-json").onclick = async () => {
  try {
    const value = await invoke("import_config");
    if (value) {
      applyConfig(value);
      scheduleSave();
      feedback.textContent = "已导入关键词和设置。";
    }
  } catch (err) {
    feedback.textContent = String(err);
  }
};
byId("export-json").onclick = async () => {
  try {
    if (await invoke("export_config", { config: snapshot() }))
      feedback.textContent = "已导出关键词和设置。";
  } catch (err) {
    feedback.textContent = String(err);
  }
};
