import { View, div, image } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { exec, appHome, checking, layout, panes, props, run, settings, shared, setShared, spaces, theme, window } from "herdr";

const TOOLS = {
  claude: { name: "Claude Code", icon: "icons/claude.svg" },
  codex: { name: "Codex", icon: "icons/codex.svg" },
};
const KEY = "usage.data";
const WINDOWS = [["h", "5-hour"], ["w", "Weekly"]];
const MAX_TIMER_DELAY = 2_147_483_647;
const BAR_WIDTH = { padding: 11, gap: 16, icon: 14, separation: 8 };
const COLUMN_WIDTH = { label: 44, percent: 34, meter: 90, compactReset: 48, fullReset: 108, gap: 8 };

// An ordinary shell keeps the last provider displayed in this view.
function activeTool() {
  const tab = spaces().find(space => space.active)?.tabs.find(tab => tab.active)?.id;
  let first;
  for (const pane of panes()) {
    if (pane.tab !== tab) continue;
    const key = pane.program?.key;
    if (!Object.hasOwn(TOOLS, key)) continue;
    if (pane.focused) return key;
    first ??= key;
  }
  return first;
}

function findNode(node, id) {
  if (node?.id === id) return node;
  for (const child of node?.children ?? []) {
    const found = findNode(child, id);
    if (found) return found;
  }
  return null;
}

// The reset time is an estimate from the last sample. Only a new sample confirms the remaining quota.
function read(limit, now, showResetTime) {
  if (!limit) return null;
  const reset = limit.reset * 1000;
  const until = reset - now;
  if (until <= 0) return { left: null, until: null, at: "" };
  return {
    left: Math.max(0, Math.min(100, Math.round(100 - limit.used))),
    until: span(until),
    at: showResetTime ? clock(reset, now) : "",
  };
}

function nextReset(data, now) {
  let next = Infinity;
  for (const key of Object.keys(TOOLS)) {
    for (const [period] of WINDOWS) {
      const reset = data?.[key]?.[period]?.reset * 1000;
      if (reset > now && reset < next) next = reset;
    }
  }
  return next;
}

function span(ms) {
  const m = Math.max(1, Math.ceil(ms / 60000)), h = Math.floor(m / 60), d = Math.floor(h / 24);
  return d ? `${d}d ${h % 24}h` : h ? `${h}h ${m % 60}m` : `${m}m`;
}

function clock(ms, now) {
  const at = new Date(ms);
  const time = `${String(at.getHours()).padStart(2, "0")}:${String(at.getMinutes()).padStart(2, "0")}`;
  if (at.toDateString() === new Date(now).toDateString()) return `Today ${time}`;
  return `${at.getMonth() + 1}/${at.getDate()} ${time}`;
}

function ago(seconds, now) {
  const m = Math.floor((now / 1000 - seconds) / 60);
  if (m < 1) return "Updated just now";
  if (m < 60) return `Updated ${m}m ago`;
  if (m < 1440) return `Updated ${Math.floor(m / 60)}h ago`;
  return `Updated ${Math.floor(m / 1440)}d ago`;
}

function resetLabel(value, compact = false) {
  if (!value) return "No data";
  if (value.left === null) return compact ? "Pending" : "Waiting for update";
  if (compact) return value.until;
  return `Resets in ${value.until}`;
}

function tone(left, t) {
  if (left <= 15) return t.ansi1;
  if (left <= 40) return t.ansi3;
  return t.ansi2;
}

const meter = (left, t) => div().h(4).rounded(2).bg(t.border).overflow_hidden()
  .child(div().h(4).rounded(2).bg(tone(left, t)).w(`${left}%`));
const percent = (left, t) => div().flex_none().font_semibold().text_color(tone(left, t)).child(`${left}%`);

function barFits(width, reset, showMeter) {
  const fixed = 2 * BAR_WIDTH.padding + 2 * BAR_WIDTH.gap + BAR_WIDTH.icon + BAR_WIDTH.separation;
  const base = COLUMN_WIDTH.label + COLUMN_WIDTH.percent + COLUMN_WIDTH.gap;
  const resetColumn = reset ? reset + COLUMN_WIDTH.gap : 0;
  const meterColumn = showMeter ? COLUMN_WIDTH.meter + COLUMN_WIDTH.gap : 0;
  return width >= fixed + WINDOWS.length * (base + resetColumn + meterColumn);
}

function barColumns(width) {
  if (barFits(width, COLUMN_WIDTH.fullReset, true)) {
    return { reset: COLUMN_WIDTH.fullReset, showMeter: true, compact: false };
  }
  if (barFits(width, COLUMN_WIDTH.compactReset, true)) {
    return { reset: COLUMN_WIDTH.compactReset, showMeter: true, compact: true };
  }
  if (barFits(width, COLUMN_WIDTH.compactReset, false)) {
    return { reset: COLUMN_WIDTH.compactReset, showMeter: false, compact: true };
  }
  return { reset: 0, showMeter: false, compact: true };
}

function barGroup(label, value, columns, t) {
  const hasAmount = value?.left != null;
  const group = h_flex().gap(COLUMN_WIDTH.gap).items_center().flex_none()
    .child(div().w(COLUMN_WIDTH.label).flex_none().child(label));
  if (columns.showMeter) {
    const track = div().w(COLUMN_WIDTH.meter).flex_none();
    if (hasAmount) track.child(meter(value.left, t));
    group.child(track);
  }
  const amount = hasAmount ? percent(value.left, t) : div().text_color(t.dim).child("—");
  group.child(h_flex().w(COLUMN_WIDTH.percent).flex_none().justify_end().child(amount));
  if (columns.reset) {
    const time = resetLabel(value, columns.compact);
    group.child(div().w(columns.reset).flex_none().truncate().text_color(t.dim).child(time));
  }
  return group;
}

function panelLimit(label, value, t) {
  const hasAmount = value?.left != null;
  const amount = hasAmount ? percent(value.left, t) : div().text_color(t.dim).child("—");
  return v_flex().gap(5).mb(14)
    .child(h_flex().justify_between().child(label)
      .child(h_flex().w(100).flex_none().gap(4)
        .child(h_flex().w(COLUMN_WIDTH.percent).flex_none().justify_end().child(amount))
        .child("remaining")))
    .child(hasAmount ? meter(value.left, t) : div().h(4).rounded(2).bg(t.border))
    .child(h_flex().gap(8).text_size(12).text_color(t.dim)
      .child(div().flex_1().min_w(0).truncate().child(resetLabel(value)))
      .child(div().w(84).flex_none().truncate().child(value?.at ?? "")));
}

function providerSection(key, data, now, t) {
  const { name, icon } = TOOLS[key];
  const rows = WINDOWS.map(([window, label]) => panelLimit(label, read(data?.[window], now, true), t));
  return v_flex().id(`usage-${key}`).mb(16)
    .child(h_flex().gap(8).mb(10).items_center().child(image(icon).size(14).flex_none())
      .child(div().flex_1().min_w(0).truncate().font_semibold().child(name))
      .child(div().w(110).flex_none().truncate().text_size(12).text_color(t.dim)
        .child(data?.seen ? ago(data.seen, now) : "")))
    .children(rows);
}

export default class Usage extends View {
  init(_props, cx) {
    this.last = "claude";
    // The bar is always on screen, so it alone collects; the panel reads what it shares.
    if (props()?.part !== "bar" || checking()) return;
    this.collect(cx);
    cx.timer.every(15000, cx => { if (window()?.visible !== false) this.collect(cx); });
  }

  collect(cx) {
    if (this.busy) return;
    this.busy = true;
    this.collectStartedAt = Date.now();
    cx.spawn(async cx => {
      try {
        const r = await exec(`${appHome()}/mods/usage/herdr-usage`, ["collect"], { timeout: 10000 });
        const error = r.stderr.trim();
        if (error) console.log("usage: " + error);
        if (r.code !== 0) return;
        const text = r.stdout.trim();
        // Publishing an unchanged snapshot redraws every mod.
        if (!text || text === this.text) return;
        setShared(KEY, JSON.parse(text));
        this.text = text;
      } catch (e) {
        console.log("usage: " + e);
      } finally {
        this.busy = false;
        // Countdowns move once a minute.
        const minute = Math.floor(Date.now() / 60000);
        if (minute !== this.minute) { this.minute = minute; cx.notify(); }
        if (this.collectAfterReset) {
          this.collectAfterReset = false;
          if (window()?.visible !== false) this.collect(cx);
        }
      }
    });
  }

  scheduleReset(cx, data, now, isBar) {
    const reset = nextReset(data, now);
    if (reset === this.scheduledReset) return;
    this.resetTimer?.cancel();
    this.resetTimer = null;
    this.scheduledReset = reset;
    if (!Number.isFinite(reset)) return;

    const delay = Math.min(MAX_TIMER_DELAY, Math.max(1, Math.ceil(reset - now)));
    this.resetTimer = cx.timer.after(delay, cx => {
      this.resetTimer = null;
      this.scheduledReset = null;
      cx.notify();
      if (Date.now() < reset) return;
      if (!isBar || window()?.visible === false) return;
      if (this.collectStartedAt >= reset) return;
      if (this.busy) {
        this.collectAfterReset = true;
        return;
      }
      this.collect(cx);
    });
  }

  toggle() {
    const root = layout(), panel = findNode(root, "panel"), body = findNode(root, "panel-body");
    if (panel && !panel.hidden && body?.active === "usage") return run("layout.hide", { id: "panel" });
    run("layout.select", { stack: "panel-body", child: "usage" });
    run("layout.show", { id: "panel" });
  }

  render(cx) {
    this.last = activeTool() ?? this.last;
    const data = shared(KEY);
    const now = Date.now();
    const t = theme();
    const isBar = props()?.part === "bar";
    if (!checking()) this.scheduleReset(cx, data, now, isBar);
    if (isBar) return this.bar(this.last, data?.[this.last], now, t);
    return this.panel(data, now, t);
  }

  bar(key, data, now, t) {
    const width = (this.width ?? Infinity) / settings().zoom;
    const columns = barColumns(width);
    const [hourly, weekly] = WINDOWS.map(([window, label]) =>
      barGroup(label, read(data?.[window], now, false), columns, t));
    return h_flex().id("usage-bar").size_full().px(BAR_WIDTH.padding).gap(BAR_WIDTH.gap)
      .items_center().overflow_hidden()
      .text_size(12).text_color(t.muted).cursor_pointer().hover(s => s.bg(t.hover))
      .accessibility_label(`${TOOLS[key].name} usage details`)
      .on_size_change(({ width }, cx) => { if (width !== this.width) { this.width = width; cx.notify(); } })
      .on_click(() => this.toggle())
      .child(image(TOOLS[key].icon).size(BAR_WIDTH.icon).flex_none())
      .child(hourly)
      .child(div().ml(BAR_WIDTH.separation).flex_none().child(weekly));
  }

  panel(data, now, t) {
    return v_flex().id("usage-panel").size_full().p(16).overflow_y_scrollbar().text_size(13).text_color(t.foreground)
      .children(Object.keys(TOOLS).map(key => providerSection(key, data?.[key], now, t)));
  }
}
