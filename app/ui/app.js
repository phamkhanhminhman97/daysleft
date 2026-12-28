"use strict";
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const root = document.documentElement, body = $(".events");
const strip = $(".strip"), slider = $(".strip input"), lens = $(".lens");
const still = matchMedia("(prefers-reduced-motion: reduce)");

/** What the app last sent. Dates, words and counts all come from there. */
let D = null;
const ui = { mode: "list", all: false, sel: null, pos: 0, draft: null, text: "", undoTimer: 0, small: false };

const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const I = {
  plus: '<svg width="14" height="14" viewBox="0 0 14 14" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M7 1.5v11M1.5 7h11"/></svg>',
  set: '<svg width="16" height="14" viewBox="0 0 16 14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M1 3.5h6M12 3.5h3M1 10.5h3M9 10.5h6"/><circle cx="9.5" cy="3.5" r="2.2"/><circle cx="6.5" cy="10.5" r="2.2"/></svg>',
  back: '<svg width="10" height="14" viewBox="0 0 10 14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 2L2.5 7l5 5"/></svg>',
  pin: '<svg width="11" height="13" viewBox="0 0 11 13" fill="currentColor"><path d="M3 0h5v1L7.3 2v3.2L9.6 7.4v1H6.1L5.5 13l-.6-4.6H1.4v-1l2.3-2.2V2L3 1z"/></svg>',
};

/* The year strip and its lens. Positions are days from today. */
const LW = 112, H = 60;
let shown = 0, speed = 0, frame = 0, dragging = false, today0 = 0;
const range = () => D.days.length - 1;
const dayOf = n => { const t = new Date((today0 + n) * 864e5); return { d: t.getUTCDate(), m: t.getUTCMonth() + 1 }; };
const xOf = n => LW / 2 + n / range() * (strip.clientWidth - LW);

function drawBase() {
  arrange();
  if (ui.small) return;
  const W = strip.clientWidth, k = (W - LW) / range(), edge = Math.ceil(LW / 2 / k), long = range() > 800;
  let s = "";
  for (let n = -edge; n <= range() + edge; n++) {
    const p = dayOf(n), x = xOf(n).toFixed(1);
    if (p.d === 1 && (!long || p.m === 1)) s += '<path d="M' + x + ' 27v13" stroke="var(--ink2)" stroke-width="1.3"/><text x="' + x + '" y="54">' + (long ? new Date((today0 + n) * 864e5).getUTCFullYear() : p.m) + "</text>";
    else if (!long && (p.d === 8 || p.d === 15 || p.d === 22) || long && p.d === 1) s += '<path d="M' + x + ' 33v7" stroke="var(--tick)"/>';
  }
  for (const r of D.rows) {
    const pinned = r.event.id === D.pin;
    s += '<circle cx="' + xOf(r.offset).toFixed(1) + '" cy="15" r="' + (pinned ? 4 : 3) + '" fill="var(' + (pinned ? "--accent" : "--ink") + ')"/>';
  }
  const el = $(".base");
  el.setAttribute("viewBox", "0 0 " + W + " " + H);
  el.innerHTML = s;
  slider.max = range();
}

function drawLens() {
  const c = LW / 2, R = c - 3, marks = new Set(D.rows.map(r => r.offset));
  let s = "";
  for (let n = Math.floor(shown) - 9; n <= Math.ceil(shown) + 9; n++) {
    const u = (n - shown) * 11 / R;
    if (Math.abs(u) > 1.45) continue;
    const x = (c + R * Math.sin(u)).toFixed(2), f = Math.cos(u), p = dayOf(n), ev = marks.has(n), five = p.d === 1 || p.d % 5 === 0 && p.d < 30;
    s += '<g opacity="' + Math.max(.06, Math.min(1, f * 1.5 - .3)).toFixed(2) + '"><path d="M' + x + " " + (five || ev ? 25 : 29) + 'V38" stroke="var(' + (ev ? "--accent" : "--ink") + ')" stroke-width="' + (ev ? 2 : 1.1) + '" stroke-linecap="round"/>';
    if (ev) s += '<circle cx="' + x + '" cy="15" r="' + (5 * Math.max(.5, f)).toFixed(1) + '" fill="var(--accent)"/>';
    // Two events a few days apart would write over each other, so the one nearer the middle speaks.
    const near = [...marks].filter(k => k !== n && Math.abs(k - n) < 4 && Math.abs(k - shown) < 6);
    const speaks = near.every(k => Math.abs(k - shown) > Math.abs(n - shown) || Math.abs(k - shown) === Math.abs(n - shown) && k > n);
    if (ev ? speaks : five && !near.length) s += '<text x="' + x + '" y="52">' + p.d + (p.d === 1 || ev ? "/" + p.m : "") + "</text>";
    s += "</g>";
  }
  lens.firstElementChild.innerHTML = s;
  const q = Math.min(.14, Math.abs(speed) * .012), x = xOf(shown);
  strip.style.setProperty("--lx", x.toFixed(1) + "px");
  lens.style.transform = "translateX(" + x.toFixed(2) + "px) scale(" + (1 + q) + "," + (1 - q * .7) + ")";
}

function glide() {
  cancelAnimationFrame(frame);
  if (ui.small) return;
  if (still.matches) { shown = ui.pos; speed = 0; return drawLens(); }
  const step = () => {
    speed = speed * .68 + (ui.pos - shown) * .13;
    shown += speed;
    if (Math.abs(speed) < .02 && Math.abs(ui.pos - shown) < .05) { shown = ui.pos; speed = 0; return drawLens(); }
    drawLens();
    frame = requestAnimationFrame(step);
  };
  frame = requestAnimationFrame(step);
}

/* Drawing */
const selected = () => D.rows.find(r => r.event.id === ui.sel && r.offset === ui.pos) || D.rows.find(r => r.offset === ui.pos);

function hero() {
  const day = D.days[ui.pos], hit = selected(), big = $(".hero .big");
  $(".hname").textContent = hit ? hit.event.name : day.title;
  big.innerHTML = ui.pos === 0 ? "<b>Hôm nay</b>" : day.parts.map(p => "<b>" + p[0] + "</b><span>" + p[1] + "</span>").join("");
  big.classList.toggle("long", day.parts.length > 2);
  const total = day.parts.length > 1 || day.parts[0]?.[1] !== "ngày" && ui.pos ? "tổng cộng " + ui.pos + " ngày" : "";
  $(".hdate").innerHTML = (hit ? esc(day.title) + "<br>" : "") + esc([day.lunar, total].filter(Boolean).join(", "));
  const mac = D.os === "mac";
  $(".acts").innerHTML = hit
    ? (hit.event.id === D.pin
        ? '<span class="pinned">' + I.pin + (mac ? "Đang ghim trên thanh menu" : "Đang ghim trên widget") + "</span>"
        : '<button class="pill" data-do="pin">' + I.pin + (mac ? "Ghim lên thanh menu" : "Ghim lên widget") + "</button>")
      + '<button class="pill right" data-do="edit">Sửa</button>'
    : '<button class="pill" data-do="add">' + I.plus + "Thêm sự kiện vào ngày này</button>";
  slider.value = ui.pos;
  slider.setAttribute("aria-valuetext", (hit ? hit.event.name + ", " : "") + day.title + ", " + (ui.pos ? "còn " : "") + day.say);
  for (const b of $$("[data-row]")) b.setAttribute("aria-pressed", b.dataset.row === ui.sel && +b.dataset.at === ui.pos);
}

const denied = () => D.denied ? '<div class="bar" role="alert"><span>Thông báo đang bị tắt nên app chưa nhắc được.</span><button class="pill" data-do="allow">Mở cài đặt</button></div>' : "";
const row = (r, past) => '<li><button class="row' + (past ? " past" : "") + '" ' + (past ? 'data-past="' : 'data-row="') + esc(r.event.id) + '" data-at="' + r.offset + '"><span class="n"><span>' + esc(r.event.name) + "</span>" + (r.event.id === D.pin ? I.pin : "") + '</span><span class="d">' + esc(r.date) + '</span><span class="l">' + (past ? -r.offset + " ngày trước" : esc(r.say)) + "</span></button></li>";

function list() {
  const more = D.rows.length + D.past.length > 5, rows = ui.all || !more ? D.rows : D.rows.slice(0, 5), rest = D.rows.length + D.past.length - rows.length;
  return '<div class="head"><h2>Sắp tới</h2><button class="ib" data-do="settings" aria-label="Cài đặt">' + I.set + '</button><button class="ib" data-do="add" aria-label="Thêm sự kiện">' + I.plus + "</button></div>"
    + (D.problem ? '<div class="bar" role="alert"><span>' + esc(D.problem) + "</span></div>" : "") + denied()
    + (D.undo ? '<div class="bar" role="status"><span>Đã xoá ' + esc(D.undo) + '</span><button class="pill" data-do="undo">Hoàn tác</button></div>' : "")
    + '<div class="scroll">'
    + (D.rows.length ? '<ul class="rows">' + rows.map(r => row(r)).join("") + "</ul>" : '<p class="none">Chưa có sự kiện nào sắp tới. Bấm dấu cộng rồi gõ một câu, ví dụ "Giỗ bà nội 12/3 âm".</p>')
    + ((ui.all || !more) && D.past.length ? '<p class="sub">Đã qua</p><ul class="rows">' + D.past.map(r => row(r, true)).join("") + "</ul>" : "")
    + "</div>" + (more ? '<button class="more" data-do="more">' + (ui.all ? "Thu gọn" : "Xem thêm " + rest + " sự kiện") + "</button>" : "");
}

const opt = (v, t, cur) => '<option value="' + v + '"' + (String(v) === String(cur) ? " selected" : "") + ">" + t + "</option>";
const seg = (name, cur, items) => '<div class="seg">' + items.map(([v, t]) => '<label><input type="radio" name="' + name + '" value="' + v + '"' + (v === cur ? " checked" : "") + ">" + t + "</label>").join("") + "</div>";
const span = n => Array.from({ length: n }, (_, i) => i + 1);

function rest() {
  const f = ui.draft, once = f.repeat === "once", monthly = f.repeat === "monthly", year = +D.today.slice(0, 4);
  const years = [...new Set([...span(11).map(i => year - 2 + i), f.year ?? year])].sort();
  return '<div class="ln"><span>Tính theo</span>' + seg("calendar", f.calendar, [["solar", "Dương lịch"], ["lunar", "Âm lịch"]]) + "</div>"
    + '<div class="ln"><span>Lặp lại</span>' + seg("repeat", f.repeat, [["once", "Một lần"], ["monthly", "Tháng"], ["yearly", "Năm"]]) + "</div>"
    + '<div class="ln"><span>Ngày</span><div class="dmy" style="grid-template-columns:' + (monthly ? "1fr" : once ? ".8fr 1.25fr 1fr" : ".8fr 1.6fr") + '">'
    + '<select class="sel" data-f="day" aria-label="Ngày">' + span(f.calendar === "lunar" ? 30 : 31).map(d => opt(d, monthly ? "Ngày " + d : d, f.day)).join("") + "</select>"
    + (monthly ? "" : '<select class="sel" data-f="month" aria-label="Tháng">' + span(12).map(m => opt(m, "Tháng " + m, f.month)).join("") + "</select>")
    + (once ? '<select class="sel" data-f="year" aria-label="Năm">' + years.map(y => opt(y, y, f.year)).join("") + "</select>" : "") + "</div></div>"
    + "<fieldset><legend>Nhắc trước, lúc " + esc(D.hour) + '</legend><div class="chips">' + [[30, "30 ngày"], [7, "7 ngày"], [1, "1 ngày"], [0, "Đúng ngày"]].map(([v, t]) => '<label><input type="checkbox" data-ahead="' + v + '"' + (f.remind.includes(v) ? " checked" : "") + ">" + t + "</label>").join("") + "</div></fieldset>";
}

const form = () => '<div class="head"><button class="ib" data-do="back" aria-label="Quay lại">' + I.back + "</button><h2>" + (ui.draft.id ? "Sửa sự kiện" : "Thêm sự kiện") + '</h2></div><form class="form" novalidate>'
  + '<div class="fld"><label for="name">Tên, có thể kèm ngày</label><input class="tx" id="name" autocomplete="off" autocorrect="off" spellcheck="false" placeholder="Giỗ bà nội 12/3 âm" value="' + esc(ui.text) + '"></div>'
  + '<div class="rest">' + rest() + '</div><div class="prev" aria-live="polite"></div>'
  + '<div class="foot">' + (ui.draft.id ? '<button class="pill del" type="button" data-do="delete">Xoá</button>' : "") + '<button class="pill" type="button" data-do="back">Huỷ</button><button class="pill main" type="submit">Lưu</button></div></form>';

function settings() {
  const hours = [...new Set([...span(17).map(h => String(h + 4).padStart(2, "0") + ":00"), D.hour])].sort();
  const sw = (k, t) => "<label>" + t + '<input class="sw" type="checkbox" role="switch" data-s="' + k + '"' + (D[k] ? " checked" : "") + "></label>";
  return '<div class="head"><button class="ib" data-do="back" aria-label="Quay lại">' + I.back + "</button><h2>Cài đặt</h2></div>" + denied() + '<div class="set">'
    + sw("autostart", "Mở cùng máy tính")
    + (D.os === "win" ? sw("float", "Luôn nổi trên cửa sổ khác") : "")
    + '<label>Giờ nhắc<select class="sel" data-s="hour">' + hours.map(h => opt(h, h, D.hour)).join("") + "</select></label>"
    + (D.os === "mac" ? '<label>Chữ trên thanh menu<select class="sel" data-s="bar">' + opt("full", "Tên và thời gian", D.bar) + opt("time", "Chỉ thời gian", D.bar) + opt("days", "Số ngày", D.bar) + "</select></label>" : "")
    + sw("solid", "Giảm trong suốt")
    + '<div class="end"><span>DaysLeft ' + esc(D.version) + '</span><button class="pill" data-do="quit">Thoát DaysLeft</button></div></div>';
}

/** The widget as it lies on the Windows desktop: the pinned event and three others. */
function peek() {
  const top = D.rows.find(r => r.event.id === D.pin) ?? D.rows[0], next = D.rows.filter(r => r !== top).slice(0, 3);
  const parts = top?.offset ? top.say.match(/\d+ \S+/g).map(p => p.split(" ")) : [];
  return '<button class="ib" data-do="add" aria-label="Thêm sự kiện">' + I.plus + "</button>"
    + (D.problem || D.denied ? '<div class="bar" role="alert"><span>' + (D.problem ? "Có lỗi với danh sách sự kiện." : "Thông báo đang bị tắt.") + '</span><button class="pill" data-do="unfold">Xem</button></div>' : "")
    + (top
      ? '<button class="now" data-do="unfold"><b>' + esc(top.event.name) + '</b><span class="big' + (parts.length > 2 ? " long" : "") + '">'
        + (top.offset ? parts.map(([n, unit]) => "<b>" + n + "</b><span>" + unit + "</span>").join("") : "<b>Hôm nay</b>") + "</span><small>" + esc(top.date) + "</small></button>"
      : '<button class="now" data-do="unfold"><b>Chưa có sự kiện nào sắp tới</b><small>Bấm dấu cộng để thêm.</small></button>')
    + (next.length ? '<ul class="rows">' + next.map(r => '<li><button class="row" data-row="' + esc(r.event.id) + '" data-at="' + r.offset + '"><span>' + esc(r.event.name) + "</span><span>" + esc(r.say) + "</span></button></li>").join("") + "</ul>" : "");
}

/** Shows the panes that belong to what is open. A low screen has room for the form only by itself. */
function arrange() {
  const alone = D.os === "win" && ui.mode === "form" && screen.availHeight < 760;
  root.toggleAttribute("data-small", ui.small);
  $(".peek").hidden = !ui.small;
  $(".hero").hidden = ui.small || alone;
  body.hidden = ui.small;
}

function draw() {
  arrange();
  if (ui.small) { $(".peek").innerHTML = peek(); return report(); }
  body.innerHTML = ui.mode === "form" ? form() : ui.mode === "settings" ? settings() : list();
  if (ui.mode === "form") preview();
  hero();
  // The list scrolls when the screen has no room for all of it beside everything else.
  const scroll = $(".scroll");
  if (scroll) scroll.style.maxHeight = Math.max(150, screen.availHeight - 16 - (document.body.offsetHeight - scroll.offsetHeight)) + "px";
  return report();
}

/** Tells the app where the glass goes. It shows the window after the first of these. On Windows the
    app answers with its place on the screen, and the glass is drawn here. */
async function report() {
  const panes = $$(".pane:not([hidden])").map(p => ({ left: p.offsetLeft, top: p.offsetTop, width: p.offsetWidth, height: p.offsetHeight, radius: parseFloat(getComputedStyle(p).borderTopLeftRadius) }));
  const main = $("#app"), size = { width: main.offsetWidth + 2 * main.offsetLeft, height: document.body.offsetHeight };
  const at = await invoke("layout", { shape: { ...size, panes, busy: ui.mode === "form" && ui.text !== "", solid: D.solid, small: ui.small } });
  if (D.os === "win" && at) glass.lay(D.solid ? [] : panes, size, at);
}

/** Windows: opens the widget up, or makes it small again. It is out of sight while its window changes
    size. It waits by the clock, because a window that is covered gets no animation frames. */
const pause = ms => new Promise(done => setTimeout(done, ms));
async function fold(small) {
  if (D.os !== "win" || ui.small === small) return;
  root.classList.add("turning");
  ui.small = small;
  if (small) { ui.mode = "list"; ui.draft = null; ui.text = ""; ui.all = false; }
  await pause(35);
  const done = draw();
  if (!ui.small) { drawBase(); shown = ui.pos; speed = 0; drawLens(); }
  await done;
  await pause(35);
  root.classList.remove("turning");
}

/** The wallpaper, which the glass is made from. */
async function hang() {
  const desk = await invoke("desk");
  if (!desk) { root.dataset.flat = ""; return; }
  let image = null;
  // The second is the copy Windows keeps, for a picture in a format the page cannot read.
  for (const copy of desk.picture ? [false, true] : []) {
    try { image = await createImageBitmap(new Blob([await invoke("wallpaper", { copy })])); break; } catch { /* try the next */ }
  }
  glass.hang(desk, image);
  image?.close();
}

/** Takes in fresh data and keeps the lens where it was, or on the event it was on. */
function take(view, go) {
  D = view;
  today0 = Date.parse(D.today + "T00:00:00Z") / 864e5;
  root.dataset.os = D.os;
  root.dataset.solid = D.solid;
  const id = go ?? ui.sel, hit = D.rows.find(r => r.event.id === id) ?? (go === undefined && ui.sel === null && ui.opened ? null : D.rows.find(r => r.event.id === D.pin) ?? D.rows[0]);
  if (hit) { ui.sel = hit.event.id; ui.pos = hit.offset; }
  ui.pos = Math.min(ui.pos, range());
  clearTimeout(ui.undoTimer);
  if (D.undo) ui.undoTimer = setTimeout(async () => { const v = await invoke("forget_undo"); if (ui.mode === "list") { take(v); } else D = v; }, 8000);
  drawBase();
  if (ui.mode === "form") hero(); else draw();
  glide();
}

async function open(unfold) {
  const [view, event] = await Promise.all([invoke("load"), invoke("wanted_event")]);
  const first = view.os === "win" && ui.opened === undefined;
  if (first) { ui.small = true; root.classList.add("turning"); await hang(); }
  if (ui.mode !== "form" || !ui.text) { ui.mode = "list"; ui.draft = null; ui.all = false; ui.sel = null; }
  ui.opened = false;
  if (ui.mode === "form") { D = view; draw(); return; }
  take(view, event ?? view.pin);
  ui.opened = true;
  if (ui.small && (unfold || event)) return fold(false);
  if (first) pause(60).then(() => root.classList.remove("turning"));
  if (!ui.small) { shown = ui.pos; speed = 0; drawLens(); }
}

/* The form */
let turn = 0;
async function preview() {
  const mine = ++turn, p = await invoke("preview", { event: clean(ui.draft) }), el = $(".prev");
  if (mine === turn && el) el.innerHTML = (p.title ? "<b>" + esc(p.title) + "</b><br>" : "") + p.lines.map(esc).join("<br>");
  return p;
}
const clean = f => ({ ...f, name: f.name.trim(), year: f.repeat === "once" ? f.year : undefined });
async function openForm(event) {
  await fold(false);
  ui.draft = event ? { ...event } : await invoke("blank", { offset: ui.pos });
  ui.text = ui.draft.name;
  ui.mode = "form";
  draw();
  $("#name").focus();
}
let reading = 0;
async function read(line) {
  ui.text = line;
  const mine = ++reading, found = await invoke("parse", { line });
  if (mine !== reading || ui.mode !== "form") return;
  if (found) { ui.draft = { ...ui.draft, ...found, id: ui.draft.id, remind: ui.draft.remind }; $(".rest").innerHTML = rest(); }
  else ui.draft.name = line;
  preview(); report();
}
async function submit() {
  await read($("#name").value);
  const f = clean(ui.draft), p = await preview();
  if (!f.name) { $(".prev").textContent = "Nhập tên sự kiện để lưu."; $("#name").focus(); return; }
  if (!p.ok) return;
  const [view, id] = await invoke("save", { event: f });
  ui.mode = "list"; ui.draft = null; ui.text = "";
  if (view.rows.findIndex(r => r.event.id === id) > 4) ui.all = true;
  take(view, id);
}
function leave() { ui.mode = "list"; ui.draft = null; ui.text = ""; draw(); $('[aria-label="Thêm sự kiện"]').focus(); }

const acts = {
  async settings() { await fold(false); ui.mode = "settings"; draw(); $('[data-do="back"]').focus(); },
  unfold() { const r = D.rows.find(r => r.event.id === D.pin); if (r) { ui.sel = D.pin; ui.pos = Math.min(r.offset, range()); } return fold(false); },
  add: () => openForm(null),
  edit: () => openForm(selected().event),
  back: leave,
  more() { ui.all = !ui.all; draw(); $(".more").focus(); },
  async pin() { take(await invoke("pin", { id: selected().event.id })); },
  async delete() { const id = ui.draft.id; ui.mode = "list"; ui.draft = null; ui.text = ""; ui.sel = null; take(await invoke("remove", { id }), null); },
  async undo() { const [view, id] = await invoke("undo"); take(view, id); },
  allow: () => invoke("notification_settings"),
  quit: () => invoke("quit"),
};
/* Windows: the widget can be carried by any part that does not use the pointer itself. */
let press = null, carried = false;
addEventListener("pointerdown", e => {
  carried = false;
  press = D?.os === "win" && e.button === 0 && !e.target.closest("input,select,label,.strip,.scroll") ? [e.screenX, e.screenY] : null;
});
addEventListener("pointermove", e => {
  if (!press || Math.hypot(e.screenX - press[0], e.screenY - press[1]) < 5) return;
  press = null; carried = true;
  invoke("carry");
});
document.addEventListener("click", e => {
  const b = e.target.closest("button");
  if (!b || carried) return;
  if (b.dataset.row) { ui.sel = b.dataset.row; ui.pos = Math.min(+b.dataset.at, range()); if (ui.small) fold(false); else { hero(); glide(); } }
  else if (b.dataset.past) openForm(D.past.find(r => r.event.id === b.dataset.past).event);
  else if (b.dataset.do) acts[b.dataset.do]();
});
document.addEventListener("submit", e => { e.preventDefault(); submit(); });
slider.addEventListener("pointerdown", () => dragging = true);
addEventListener("pointerup", () => { dragging = false; press = null; });
slider.addEventListener("input", () => {
  let n = +slider.value;
  if (dragging) {
    const reach = Math.max(1, Math.round(range() / 180)), near = D.rows.filter(r => Math.abs(r.offset - n) <= reach).sort((a, b) => Math.abs(a.offset - n) - Math.abs(b.offset - n))[0];
    if (near) n = near.offset;
  }
  ui.pos = n;
  ui.sel = D.rows.find(r => r.offset === n)?.event.id ?? null;
  hero(); glide();
});
document.addEventListener("input", async e => {
  const t = e.target, f = ui.draft;
  if (t.id === "name") read(t.value);
  else if (t.dataset.f) { f[t.dataset.f] = +t.value; preview(); }
  else if (t.name === "calendar" || t.name === "repeat") {
    ui.draft = await invoke("convert", { event: clean(f), calendar: f.calendar, repeat: f.repeat, [t.name]: t.value });
    ui.draft.name = f.name;
    $(".rest").innerHTML = rest();
    $('[name="' + t.name + '"]:checked').focus();
    preview(); report();
  }
  else if (t.dataset.ahead) { const v = +t.dataset.ahead; f.remind = t.checked ? [...f.remind, v] : f.remind.filter(x => x !== v); }
  else if (t.dataset.s) {
    D[t.dataset.s] = t.type === "checkbox" ? t.checked : t.value;
    const view = await invoke("set", { bar: D.bar, hour: D.hour, solid: D.solid, autostart: D.autostart, float: D.float });
    D = view; root.dataset.solid = D.solid; report();
  }
});
document.addEventListener("keydown", e => {
  if (e.key === "Escape") { e.preventDefault(); ui.mode !== "list" ? leave() : D.os === "win" ? fold(true) : invoke("close"); }
  else if ((e.metaKey || e.ctrlKey) && e.key === "n") { e.preventDefault(); if (ui.mode !== "form") openForm(null); }
  else if ((e.metaKey || e.ctrlKey) && e.key === ",") { e.preventDefault(); if (ui.mode === "list") acts.settings(); }
});
document.addEventListener("contextmenu", e => { if (!e.target.closest(".tx")) e.preventDefault(); });

listen("open", () => open(true));
listen("fold", () => { if (ui.mode !== "form" || !ui.text) fold(true); });
listen("moved", e => glass.lay(null, null, e.payload));
listen("desk", () => hang().then(report));
listen("changed", async () => { if (ui.mode === "list" && ui.opened) take(await invoke("load")); });
open(false);
