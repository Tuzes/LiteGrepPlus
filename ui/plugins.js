const pluginDialog = byId("plugin-dialog");
const installDialog = byId("install-dialog");
const pluginMessage = byId("plugin-message");

function renderPlugins(entries) {
  const list = byId("plugin-list");
  list.replaceChildren();
  for (const entry of entries) {
    const row = make("div", "plugin-row");
    const info = make("div", "plugin-info");
    info.append(make("strong", "", entry.name),
      make("small", "", (entry.builtin ? "内置" : "本地") + " · " + entry.extensions.join(" / ")));
    const label = make("label", "option");
    const toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.checked = entry.enabled;
    toggle.setAttribute("aria-label", "启用 " + entry.name);
    label.append(toggle, "启用");
    row.append(info, label);
    toggle.onchange = () => updatePlugins("set_plugin_enabled", {id: entry.id, enabled: toggle.checked});
    if (!entry.builtin) {
      const remove = make("button", "button", "移除");
      remove.onclick = () => updatePlugins("remove_plugin", {id: entry.id});
      row.append(remove);
    }
    list.append(row);
  }
}

async function updatePlugins(command, args) {
  const list = byId("plugin-list");
  list.inert = true;
  try {
    renderPlugins(await invoke(command, args));
    pluginMessage.textContent = "已保存，下次搜索生效。";
  } catch (err) {
    pluginMessage.textContent = String(err);
    renderPlugins(await invoke("list_plugins"));
  } finally {
    list.inert = false;
  }
}
byId("manage-plugins").onclick = async () => {
  pluginDialog.showModal();
  pluginMessage.textContent = "";
  try { renderPlugins(await invoke("list_plugins")); }
  catch (err) { pluginMessage.textContent = String(err); }
};
byId("show-add-plugin").onclick = () => {
  byId("install-message").textContent = "";
  installDialog.showModal();
};
byId("pick-plugin").onclick = async () => {
  const pick = byId("pick-plugin");
  pick.disabled = true;
  try {
    const entries = await invoke("add_plugin");
    if (entries) {
      renderPlugins(entries);
      installDialog.close();
      pluginMessage.textContent = "已添加并启用，下次搜索生效。";
    }
  } catch (err) { byId("install-message").textContent = String(err); }
  finally { pick.disabled = false; }
};
