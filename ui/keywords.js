const byId = (id) => document.getElementById(id);
const icon = (name, extra = "") =>
  `<svg class="icon ${extra}" aria-hidden="true"><use href="#i-${name}"/></svg>`;
const make = (tag, className, content) => {
  const element = document.createElement(tag);
  element.className = className;
  if (content !== undefined) element.textContent = content;
  return element;
};

const terms = { ERROR: "error", WARN: "warn", timeout: "timeout" };
const term = (id, name, checked = true) => ({ id, name, checked });
const group = (id, name, children = []) => ({
  id,
  name,
  children,
  open: true,
  checked: true,
});
let keywords = [
  group("levels", "日志级别", [
    term("error", "ERROR"),
    term("warn", "WARN"),
    term("info", "INFO", false),
  ]),
  group("runtime", "运行诊断", [
    group("network", "网络", [
      term("timeout", "timeout"),
      term("retry", "retry", false),
    ]),
  ]),
];

const tree = byId("keyword-tree");
const dropRoot = byId("drop-root");
const addDialog = byId("add-dialog");
const nodeInput = byId("node-input");
const nodeParent = byId("node-parent");
let currentId = "levels";
let nextId = 0;
let addKind = "term";
let dragged = null;

function flatten(nodes) {
  return nodes.flatMap((node) =>
    node.children ? flatten(node.children) : [node],
  );
}

function locate(id, nodes = keywords, parent = null) {
  for (const node of nodes) {
    if (node.id === id) return { node, nodes, parent };
    if (node.children) {
      const found = locate(id, node.children, node);
      if (found) return found;
    }
  }
  return null;
}

function groupState(node) {
  if (!node.children?.length) return { checked: node.checked, mixed: false };
  const states = node.children.map(groupState);
  const checked = states.every((state) => state.checked);
  return {
    checked,
    mixed: !checked && states.some((state) => state.checked || state.mixed),
  };
}

function setChecked(node, checked) {
  node.checked = checked;
  node.children?.forEach((child) => setChecked(child, checked));
}

function renderTree(focusId, focusClass) {
  scheduleSave();
  tree.replaceChildren(renderNodes(keywords));
  const total = flatten(keywords).filter((node) => node.checked).length;
  byId("selection-count").textContent = `已选 ${total} 项`;
  if (focusId && focusClass) {
    const row = tree.querySelector(`[data-id="${focusId}"]`);
    row?.querySelector(`.${focusClass}`)?.focus({ preventScroll: true });
  }
}

function renderNodes(nodes) {
  const list = make("ul", "tree-list");
  for (const node of nodes) {
    const item = make("li", "tree-item");
    const row = make("div", "tree-row");
    row.dataset.id = node.id;
    row.classList.toggle("is-current", currentId === node.id);
    if (node.children) {
      const disclosure = make("button", "tree-disclosure");
      disclosure.type = "button";
      disclosure.innerHTML = icon("chevron", "chevron");
      disclosure.setAttribute("aria-expanded", node.open);
      disclosure.setAttribute(
        "aria-label",
        `${node.open ? "折叠" : "展开"}${node.name}`,
      );
      row.append(disclosure);
    } else {
      row.append(make("span", "tree-spacer"));
    }

    const checkbox = make("input", "node-check");
    checkbox.type = "checkbox";
    checkbox.setAttribute("aria-label", `选择 ${node.name}`);
    const state = groupState(node);
    checkbox.checked = state.checked;
    checkbox.indeterminate = state.mixed;

    const label = make(
      "button",
      `node-name ${node.children ? "group" : "term"}`,
    );
    label.type = "button";
    if (node.children) {
      label.innerHTML = icon("folder");
    } else {
      const tone = Object.hasOwn(terms, node.name) ? terms[node.name] : "";
      label.append(make("i", `term-dot ${tone ? `tone-${tone}` : ""}`));
    }
    label.title = node.name;
    label.append(make("span", "", node.name));
    row.append(checkbox, label);

    const handle = make("span", "drag-handle");
    handle.style.touchAction = "none";
    handle.title = "拖动排序或移动到分组";
    handle.innerHTML = icon("grip");
    row.append(handle);
    item.append(row);
    if (node.children && node.open && node.children.length)
      item.append(renderNodes(node.children));
    list.append(item);
  }
  return list;
}

tree.addEventListener("click", (event) => {
  const row = event.target.closest(".tree-row");
  if (!row) return;
  const { node } = locate(row.dataset.id);
  if (event.target.closest(".tree-disclosure")) {
    node.open = !node.open;
    renderTree(node.id, "tree-disclosure");
  } else if (event.target.closest(".node-name")) {
    currentId = node.id;
    renderTree(node.id, "node-name");
  }
});

tree.addEventListener("change", (event) => {
  const { node } = locate(event.target.closest(".tree-row").dataset.id);
  setChecked(node, event.target.checked);
  renderTree(node.id, "node-check");
});

let dropIndicator = null;
function highlightDrop(target, position) {
  if (dropIndicator)
    dropIndicator.target.classList.remove(`drop-${dropIndicator.position}`);
  dropIndicator = target ? { target, position } : null;
  if (dropIndicator) target.classList.add(`drop-${position}`);
}

function resetDrag() {
  tree.querySelector(".is-dragging")?.classList.remove("is-dragging");
  dragged = null;
  dropRoot.hidden = true;
  highlightDrop(null);
}

function resolveDrop(event) {
  if (!dragged) return null;
  if (event.target === dropRoot)
    return { target: dropRoot, position: "inside", destination: keywords };
  const row = event.target.closest(".tree-row");
  if (!row || locate(row.dataset.id, [dragged.node])) return null;
  const target = locate(row.dataset.id);
  const bounds = row.getBoundingClientRect();
  const fraction = (event.clientY - bounds.top) / bounds.height;
  if (target.node.children && fraction > 0.26 && fraction < 0.74) {
    return {
      target: row,
      position: "inside",
      destination: target.node.children,
      parent: target.node,
    };
  }
  return {
    target: row,
    position: fraction < 0.5 ? "before" : "after",
    destination: target.nodes,
    reference: target.node,
  };
}

function appendGroupOptions(nodes, depth = 0) {
  for (const node of nodes) {
    if (!node.children) continue;
    nodeParent.add(new Option(`${"　".repeat(depth)}${node.name}`, node.id));
    appendGroupOptions(node.children, depth + 1);
  }
}

for (const button of document.querySelectorAll("[data-add]")) {
  button.addEventListener("click", () => {
    addKind = button.dataset.add;
    byId("add-title").textContent =
      addKind === "group" ? "新增分组" : "新增关键词";
    nodeInput.value = "";
    nodeInput.setCustomValidity("");
    const current = locate(currentId);
    const parent = current?.node.children ? current.node : current?.parent;
    nodeParent.replaceChildren(new Option("顶层", ""));
    appendGroupOptions(keywords);
    nodeParent.value = parent?.id ?? "";
    addDialog.showModal();
  });
}

nodeInput.addEventListener("input", () => nodeInput.setCustomValidity(""));
byId("add-form").addEventListener("submit", (event) => {
  event.preventDefault();
  const name = nodeInput.value.trim();
  if (!name) {
    nodeInput.setCustomValidity("请输入名称");
    nodeInput.reportValidity();
    return;
  }
  const id = `user-${++nextId}`;
  const parent = locate(nodeParent.value)?.node;
  const node = addKind === "group" ? group(id, name) : term(id, name);
  (parent?.children ?? keywords).push(node);
  for (let ancestor = parent; ancestor; ancestor = locate(ancestor.id).parent)
    ancestor.open = true;
  currentId = id;
  addDialog.close();
  renderTree(id, "node-name");
});

tree.addEventListener("pointerdown", (event) => {
  const row = event.target.closest(".drag-handle")?.closest(".tree-row");
  if (!row || event.button !== 0) return;
  event.preventDefault();
  dragged = locate(row.dataset.id);
  tree.setPointerCapture(event.pointerId);
  row.classList.add("is-dragging");
  dropRoot.hidden = false;
});
function pointerDrop(event) {
  const target = document.elementFromPoint(event.clientX, event.clientY);
  return target && resolveDrop({ target, clientY: event.clientY });
}
tree.addEventListener("pointermove", (event) => {
  if (!dragged) return;
  const drop = pointerDrop(event);
  highlightDrop(drop?.target, drop?.position);
});
tree.addEventListener("pointerup", (event) => {
  if (!dragged) return;
  const drop = pointerDrop(event);
  if (drop) {
    const { node, nodes } = dragged;
    nodes.splice(nodes.indexOf(node), 1);
    const index = drop.reference
      ? drop.destination.indexOf(drop.reference) +
        Number(drop.position === "after")
      : drop.destination.length;
    drop.destination.splice(index, 0, node);
    if (drop.parent) drop.parent.open = true;
    currentId = node.id;
  }
  resetDrag();
  renderTree();
});
tree.addEventListener("pointercancel", resetDrag);
