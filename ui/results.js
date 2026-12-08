const PAGE = 256;
const filePathOrder = new Intl.Collator("en", { sensitivity: "base" });
let results = null;
function tint(element, term) {
  if (Object.hasOwn(terms, term)) {
    element.classList.add("tone-" + terms[term]);
    return;
  }
  let hash = 0;
  for (const char of term) hash = (hash * 31 + char.codePointAt(0)) | 0;
  const hue = Math.abs(hash) % 360;
  element.style.setProperty("--tone-bg", "hsl(" + hue + " 48% 80%)");
  element.style.setProperty("--tone-ink", "hsl(" + hue + " 45% 22%)");
}
function lineElement(row, names, activate) {
  const el = make("div", "match-line");
  if (row.location) el.classList.add("document-line");
  el.append(make("span", "line-number", row.location || row.lineNo));
  const text = make("span", "line-text");
  el.append(text);
  const events = new Map();
  for (const span of row.spans) {
    for (const pos of [span.start, span.end])
      if (!events.has(pos)) events.set(pos, { start: [], end: [], zero: [] });
    if (span.start === span.end) events.get(span.start).zero.push(span.termId);
    else {
      events.get(span.start).start.push(span.termId);
      events.get(span.end).end.push(span.termId);
    }
  }
  const active = new Set();
  let prev = 0;
  const segment = (content, id, zero = false) => {
    if (id === undefined) {
      text.append(content);
      return;
    }
    const mark = make("mark", zero ? "zero-match" : "", content);
    tint(mark, names[id]);
    text.append(mark);
  };
  for (const pos of [...events.keys()].sort((a, b) => a - b)) {
    if (pos > prev)
      segment(
        row.text.slice(prev, pos),
        active.size ? Math.min(...active) : undefined,
      );
    const e = events.get(pos);
    e.end.forEach((id) => active.delete(id));
    e.start.forEach((id) => active.add(id));
    e.zero.forEach((id) => segment("", id, true));
    prev = pos;
  }
  text.append(row.text.slice(prev));
  if (activate) {
    el.tabIndex = 0;
    el.setAttribute("role", "button");
    el.onmousedown = (event) => {
      if (event.button === 0 && event.detail === 2) event.preventDefault();
    };
    el.ondblclick = activate;
    el.onclick = (e) => {
      if (!e.detail) activate();
    };
    el.onkeydown = (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        if (!event.repeat) activate();
      }
    };
    el.title = "双击打开" + (row.location || ("第 " + row.lineNo + " 行"));
  }
  return el;
}
class Results {
  constructor(id, names) {
    this.id = id;
    this.names = names;
    this.groups = [];
    this.used = 0;
    this.notified = false;
    this.cache = new PageCache();
    this.list = new VirtualList(byId("file-list"), (i) => this.row(i));
  }
  applyBatch(group) {
    group.open = this.used + group.rows <= 1_000_000;
    if (group.open) this.used += group.rows;
    else if (!this.notified) {
      this.notified = true;
      const toast = make(
        "div",
        "result-toast",
        "匹配行超过自动展开上限，可手动展开文件。",
      );
      byId("results-panel").append(toast);
      setTimeout(() => toast.remove(), 4000);
    }
    let lo = 0;
    let hi = this.groups.length;
    while (lo < hi) {
      const mid = Math.floor((lo + hi) / 2);
      const path = this.groups[mid].path;
      const order = filePathOrder.compare(path, group.path);
      if (order < 0 || (order === 0 && path <= group.path)) lo = mid + 1;
      else hi = mid;
    }
    this.groups.splice(lo, 0, group);
    this.index();
  }
  index() {
    let n = 0;
    for (const g of this.groups) {
      g.first = n;
      n += 1 + (g.open ? g.rows : 0);
    }
    this.list.reset(n);
  }
  summary(s) {
    const legend = byId("legend");
    legend.replaceChildren(
      ...this.names.map((name, i) => {
        const chip = make("span", "legend-chip", name);
        tint(chip, name);
        chip.append(make("b", "", s.counts[i] || 0));
        return chip;
      }),
    );
    byId("totals").replaceChildren(
      make("strong", "", s.files),
      " 个文件",
      make("span", "separator", "·"),
      "共 ",
      make("strong", "", s.hits),
      " 处匹配",
    );
  }
  async row(index) {
    let lo = 0,
      hi = this.groups.length;
    while (lo + 1 < hi) {
      const mid = (lo + hi) >> 1;
      if (this.groups[mid].first <= index) lo = mid;
      else hi = mid;
    }
    const g = this.groups[lo],
      ordinal = index - g.first - 1;
    if (ordinal < 0) {
      const toggle = make("button", "file-toggle");
      toggle.type = "button";
      toggle.title = g.path;
      toggle.innerHTML = icon("chevron", "chevron") + icon("file", "file-icon");
      toggle.append(
        make("span", "file-name", g.path.split(/[\\/]/).pop()),
        make("span", "file-path", g.path),
        make("span", "file-count", g.hits + " 处匹配"),
      );
      toggle.setAttribute("aria-expanded", g.open);
      toggle.onclick = () => {
        g.open = !g.open;
        this.index();
      };
      return toggle;
    }
    const start = Math.floor(ordinal / PAGE) * PAGE;
    const rows = await this.cache.get(g.id + ":" + start, () =>
      invoke("get_rows", {
        jobId: this.id,
        sourceId: g.id,
        firstOrdinal: start,
        limit: PAGE,
      }),
    );
    const preview = rows[ordinal - start];
    const row =
      preview.text === undefined
        ? await loadLongRow(this.id, g.id, preview)
        : preview;
    return lineElement(row, this.names, () =>
      openSource(this, g, row.lineNo, index),
    );
  }
}
