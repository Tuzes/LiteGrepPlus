// Sparse Fenwick tree for height corrections. Untouched rows use the default height.
class Heights {
  constructor(count, base) {
    this.count = count;
    this.base = base;
    this.tree = new Map();
    this.measured = new Map();
  }
  top(index) {
    let px = index * this.base;
    for (let i = index; i > 0; i -= i & -i) px += this.tree.get(i) || 0;
    return px;
  }
  set(index, height) {
    const old = this.measured.get(index) ?? this.base,
      delta = height - old;
    if (Math.abs(delta) < 0.2) return false;
    this.measured.set(index, height);
    for (let i = index + 1; i <= this.count; i += i & -i)
      this.tree.set(i, (this.tree.get(i) || 0) + delta);
    return true;
  }
  at(offset) {
    let lo = 0,
      hi = this.count;
    while (lo < hi) {
      const mid = Math.floor((lo + hi) / 2);
      if (this.top(mid + 1) <= offset) lo = mid + 1;
      else hi = mid;
    }
    return Math.min(lo, this.count - 1);
  }
}
const scrollArea = byId("results-scroll");
class VirtualList {
  constructor(container, load) {
    this.container = container;
    this.load = load;
    this.nodes = new Map();
    this.epoch = 0;
    this.width = 0;
    this.frame = 0;
    this.active = true;
    this.heights = new Heights(0, 24);
    this.onScroll = () => this.schedule();
    scrollArea.addEventListener("scroll", this.onScroll, { passive: true });
  }
  reset(count) {
    this.epoch++;
    this.nodes.clear();
    this.container.replaceChildren();
    this.width = 0;
    this.container.style.minWidth = "";
    this.heights = new Heights(
      count,
      Math.max(20, settings.fontSizePx * 1.5 + 4),
    );
    this.schedule();
  }
  remeasure() {
    const count = this.heights.count;
    if (!count) return;
    const previous = this.mapScrollOffset(),
      index = this.heights.at(previous);
    const offset = previous - this.heights.top(index);
    this.reset(count);
    if (this.active) {
      const { physical } = this.metrics();
      this.container.style.height = physical + "px";
      this.jumpToOffset(this.heights.top(index) + Math.min(offset, this.heights.base - 1));
    }
  }
  close() {
    this.active = false;
    this.epoch++;
    cancelAnimationFrame(this.frame);
    scrollArea.removeEventListener("scroll", this.onScroll);
  }
  schedule() {
    if (!this.active || this.frame) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = 0;
      this.renderWindow();
    });
  }
  metrics() {
    const total = this.heights.top(this.heights.count),
      physical = Math.min(total, 8_000_000);
    const view = scrollArea.clientHeight;
    const limit = Math.max(0, physical - view);
    return {
      physical,
      limit,
      ratio: Math.max(1, (total - view) / Math.max(1, limit)),
    };
  }
  mapScrollOffset({ limit, ratio } = this.metrics()) {
    const top = scrollArea.scrollTop;
    return Math.min(top, limit) * ratio + Math.max(0, top - limit);
  }
  jumpToOffset(offset) {
    const { limit, ratio } = this.metrics();
    const end = limit * ratio;
    scrollArea.scrollTop = Math.min(offset, end) / ratio + Math.max(0, offset - end);
  }
  jump(index) {
    this.jumpToOffset(this.heights.top(index));
    this.schedule();
  }
  renderWindow() {
    if (!this.active || !this.container.getClientRects().length) return;
    const h = this.heights;
    const metrics = this.metrics();
    const top = scrollArea.scrollTop;
    const { physical } = metrics;
    this.container.style.height = physical + "px";
    if (!h.count) return;
    const logical = this.mapScrollOffset(metrics),
      first = Math.max(0, h.at(logical) - 5);
    const end = Math.min(
      h.count,
      Math.max(first + 1, h.at(logical + scrollArea.clientHeight) + 7),
    );
    for (const [index, node] of this.nodes)
      if (index < first || index >= end) {
        node.remove();
        this.nodes.delete(index);
      }
    let next = this.container.firstElementChild;
    for (let i = first; i < end; i++) {
      let node = this.nodes.get(i);
      if (!node) {
        node = make("div", "virtual-entry");
        node.dataset.index = i;
        this.nodes.set(i, node);
        this.container.insertBefore(node, next);
        const epoch = this.epoch;
        Promise.resolve(this.load(i))
          .then((el) => {
            if (this.epoch !== epoch || this.nodes.get(i) !== node) return;
            el.classList.add("virtual-entry");
            el.dataset.index = i;
            el.style.transform = node.style.transform;
            node.replaceWith(el);
            this.nodes.set(i, el);
            this.schedule();
          })
          .catch((err) => {
            if (this.nodes.get(i) === node) node.textContent = String(err);
          });
      } else {
        next = node.nextElementSibling;
      }
      node.style.transform = "translateY(" + (h.top(i) - logical + top) + "px)";
    }
    const anchor = h.at(logical),
      offset = logical - h.top(anchor);
    let changed = false;
    for (const [index, node] of this.nodes) {
      const height = node.getBoundingClientRect().height;
      if (height > 0 && h.set(index, height)) changed = true;
      if (!settings.wrapLines)
        this.width = Math.max(this.width, node.scrollWidth);
    }
    if (this.width) this.container.style.minWidth = this.width + "px";
    if (changed) {
      if (Math.abs(h.top(anchor) + offset - this.mapScrollOffset()) > 1)
        this.jumpToOffset(h.top(anchor) + offset);
      this.schedule();
    }
  }
}
class PageCache {
  constructor() {
    this.pages = new Map();
  }
  get(key, load) {
    const value = this.pages.get(key) || Promise.resolve().then(load);
    this.pages.delete(key);
    this.pages.set(key, value);
    if (this.pages.size > 8) this.pages.delete(this.pages.keys().next().value);
    value.catch(() => {
      if (this.pages.get(key) === value) this.pages.delete(key);
    });
    return value;
  }
}
