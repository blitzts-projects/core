//! Dashboard page 3: kanban board with click-to-advance cards.
//! Pure standard DOM API: document.createElement(tag) + style + appendChild.

import { document, init, BlitzElement } from "../dom.ts";

const C = {
  canvas: "rgb(243,244,246)",
  sidebar: "rgb(17,24,39)",
  sidebarText: "rgb(156,163,175)",
  sidebarActive: "rgb(37,99,235)",
  card: "rgb(255,255,255)",
  ink: "rgb(17,24,39)",
  muted: "rgb(107,114,128)",
  border: "rgb(229,231,235)",
  blue: "rgb(37,99,235)",
  green: "rgb(22,163,74)",
  greenSoft: "rgb(220,252,231)",
  red: "rgb(220,38,38)",
  redSoft: "rgb(254,226,226)",
  amber: "rgb(217,119,6)",
  amberSoft: "rgb(254,243,199)",
  track: "rgb(229,231,235)",
};
const W = 1200;
const H = 800;

export function buildTasks(): void {
  init({
    html: `<!doctype html><html><head><title>Tasks | Northstar</title></head><body style="margin:0;background:${C.canvas};font-family:sans-serif"></body></html>`,
    width: W,
    height: H,
  });
  document.title = "Tasks | Northstar";

  const root = document.createElement("div");
  root.className = "app-shell";
  root.style.display = "flex";
  root.style.width = W + "px";
  root.style.height = H + "px";
  root.style.backgroundColor = C.canvas;
  root.style.fontFamily = "sans-serif";

  const side = document.createElement("aside");
  side.className = "sidebar";
  side.style.width = "220px";
  side.style.height = H + "px";
  side.style.backgroundColor = C.sidebar;
  side.style.padding = "24px";
  side.style.boxSizing = "border-box";

  const brand = document.createElement("div");
  brand.className = "brand";
  brand.textContent = "NORTHSTAR";
  brand.style.color = "rgb(255,255,255)";
  brand.style.fontSize = "20px";
  brand.style.fontWeight = "700";
  brand.style.letterSpacing = "1px";
  brand.style.marginBottom = "8px";
  side.appendChild(brand);

  const brandSub = document.createElement("div");
  brandSub.className = "brand-sub";
  brandSub.textContent = "Analytics workspace";
  brandSub.style.color = C.sidebarText;
  brandSub.style.fontSize = "12px";
  brandSub.style.marginBottom = "32px";
  side.appendChild(brandSub);

  const navItems = ["Overview", "Analytics", "Tasks", "Reports", "Settings"];
  for (let i = 0; i < navItems.length; i++) {
    const item = document.createElement("div");
    item.className = "nav-item";
    item.textContent = navItems[i];
    item.style.padding = "10px 14px";
    item.style.marginBottom = "6px";
    item.style.borderRadius = "6px";
    item.style.fontSize = "14px";
    item.style.color = C.sidebarText;
    if (navItems[i] === "Tasks") {
      item.style.backgroundColor = C.sidebarActive;
      item.style.color = "rgb(255,255,255)";
      item.style.fontWeight = "600";
      item.classList.add("active");
    }
    side.appendChild(item);
  }

  const sideFooter = document.createElement("div");
  sideFooter.className = "side-footer";
  sideFooter.textContent = "v2.4  ·  Production";
  sideFooter.style.color = C.sidebarText;
  sideFooter.style.fontSize = "11px";
  sideFooter.style.marginTop = "48px";
  side.appendChild(sideFooter);
  root.appendChild(side);

  const main = document.createElement("main");
  main.className = "main";
  main.style.width = (W - 220) + "px";
  main.style.height = H + "px";
  main.style.padding = "28px 28px";
  main.style.boxSizing = "border-box";

  const top = document.createElement("div");
  top.className = "topbar";
  top.style.display = "flex";
  top.style.alignItems = "center";
  top.style.justifyContent = "space-between";
  top.style.marginBottom = "24px";

  const titleWrap = document.createElement("div");
  titleWrap.className = "title-wrap";
  const heading = document.createElement("h1");
  heading.className = "page-title";
  heading.textContent = "Sprint board";
  heading.style.fontSize = "26px";
  heading.style.fontWeight = "700";
  heading.style.color = C.ink;
  heading.style.marginBottom = "4px";
  titleWrap.appendChild(heading);
  const sub = document.createElement("div");
  sub.className = "page-subtitle";
  sub.textContent = "Sprint 24  ·  Dec 28 - Jan 10  ·  Click a card to advance";
  sub.style.fontSize = "13px";
  sub.style.color = C.muted;
  titleWrap.appendChild(sub);
  top.appendChild(titleWrap);

  const actions = document.createElement("div");
  actions.className = "actions";
  actions.style.display = "flex";
  actions.style.gap = "10px";
  const exportBtn = document.createElement("div");
  exportBtn.className = "btn-secondary";
  exportBtn.textContent = "Export";
  exportBtn.style.padding = "8px 14px";
  exportBtn.style.borderRadius = "6px";
  exportBtn.style.backgroundColor = C.card;
  exportBtn.style.color = C.ink;
  exportBtn.style.border = "1px solid " + C.border;
  exportBtn.style.fontSize = "13px";
  exportBtn.style.fontWeight = "600";
  const primaryBtn = document.createElement("div");
  primaryBtn.className = "btn-primary";
  primaryBtn.textContent = "+ New report";
  primaryBtn.style.padding = "8px 14px";
  primaryBtn.style.borderRadius = "6px";
  primaryBtn.style.backgroundColor = C.blue;
  primaryBtn.style.color = "rgb(255,255,255)";
  primaryBtn.style.border = "1px solid " + C.blue;
  primaryBtn.style.fontSize = "13px";
  primaryBtn.style.fontWeight = "600";
  actions.appendChild(exportBtn);
  actions.appendChild(primaryBtn);
  top.appendChild(actions);
  main.appendChild(top);
  root.appendChild(main);

  const stages = ["To do", "In progress", "Done"];
  const accents = [C.muted, C.blue, C.green];

  const summary = document.createElement("div");
  summary.className = "row";
  summary.style.display = "flex";
  summary.style.gap = "16px";
  summary.style.marginBottom = "16px";
  const counts: BlitzElement[] = [];
  for (let i = 0; i < 3; i++) {
    const box = document.createElement("div");
    box.className = "card";
    box.style.backgroundColor = C.card;
    box.style.border = "1px solid " + C.border;
    box.style.borderRadius = "10px";
    box.style.padding = "14px";
    box.style.boxSizing = "border-box";
    box.style.width = "296px";
    box.style.height = "68px";
    const label = document.createElement("div");
    label.className = "stage-label";
    label.textContent = stages[i];
    label.style.fontSize = "11px";
    label.style.fontWeight = "600";
    label.style.color = C.muted;
    label.style.marginBottom = "6px";
    const num = document.createElement("div");
    num.className = "stage-count";
    num.textContent = "0";
    num.style.fontSize = "24px";
    num.style.fontWeight = "700";
    num.style.color = accents[i];
    box.appendChild(label);
    box.appendChild(num);
    counts.push(num);
    summary.appendChild(box);
  }
  main.appendChild(summary);

  const board = document.createElement("div");
  board.className = "row";
  board.style.display = "flex";
  board.style.gap = "18px";
  board.style.marginBottom = "18px";
  board.style.alignItems = "flex-start";
  const columns: BlitzElement[] = [];
  for (let i = 0; i < 3; i++) {
    const col = document.createElement("div");
    col.className = "card";
    col.style.backgroundColor = "rgb(249,250,251)";
    col.style.border = "1px solid " + C.border;
    col.style.borderRadius = "10px";
    col.style.padding = "14px";
    col.style.boxSizing = "border-box";
    col.style.width = "296px";
    col.style.height = "470px";
    col.setAttribute("data-stage", i.toString());

    const head = document.createElement("div");
    head.className = "col-head";
    head.textContent = stages[i];
    head.style.fontSize = "14px";
    head.style.fontWeight = "700";
    head.style.color = C.ink;
    head.style.marginBottom = "14px";
    col.appendChild(head);
    columns.push(col);
    board.appendChild(col);
  }
  main.appendChild(board);

  const tasks = [
    ["0", "NS-142", "Design billing webhooks", "High", C.redSoft, C.red, "Backend · 3 pts", "Alex"],
    ["0", "NS-143", "Audit empty states", "Low", C.track, C.muted, "Design · 1 pt", "Mia"],
    ["0", "NS-144", "Add CSV export", "Medium", C.amberSoft, C.amber, "Frontend · 2 pts", "Sam"],
    ["1", "NS-138", "Role-based permissions", "High", C.redSoft, C.red, "Backend · 5 pts", "Jordan"],
    ["1", "NS-139", "Dashboard skeleton loader", "Medium", C.amberSoft, C.amber, "Frontend · 2 pts", "Mia"],
    ["2", "NS-130", "SSO login flow", "High", C.redSoft, C.red, "Platform · 5 pts", "Alex"],
    ["2", "NS-131", "Keyboard shortcuts", "Low", C.track, C.muted, "Frontend · 1 pt", "Sam"],
  ];

  function refreshCounts(): void {
    for (let i = 0; i < 3; i++) {
      let n = 0;
      let cur = columns[i].firstChild;
      while (cur !== null) {
        if (cur instanceof BlitzElement && cur.getAttribute("data-task") !== null) n++;
        cur = cur.nextSibling;
      }
      counts[i].textContent = n.toString();
    }
  }

  for (let i = 0; i < tasks.length; i++) {
    const t = tasks[i];
    const stage = t[0] === "0" ? 0 : (t[0] === "1" ? 1 : 2);
    const item = document.createElement("div");
    item.className = "card";
    item.style.backgroundColor = C.card;
    item.style.border = "1px solid " + C.border;
    item.style.borderRadius = "10px";
    item.style.padding = "12px";
    item.style.boxSizing = "border-box";
    item.style.width = "266px";
    item.style.marginBottom = "10px";
    item.id = "task-" + t[1];
    item.setAttribute("data-task", t[1]);
    item.setAttribute("data-stage", t[0]);

    const top = document.createElement("div");
    top.className = "task-top";
    top.style.display = "flex";
    top.style.justifyContent = "space-between";
    top.style.marginBottom = "8px";
    const id = document.createElement("span");
    id.className = "task-id";
    id.textContent = t[1];
    id.style.fontSize = "11px";
    id.style.fontWeight = "700";
    id.style.color = C.muted;
    top.appendChild(id);
    const badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = t[3];
    badge.style.backgroundColor = t[4];
    badge.style.color = t[5];
    badge.style.padding = "3px 8px";
    badge.style.borderRadius = "4px";
    badge.style.fontSize = "11px";
    badge.style.fontWeight = "600";
    top.appendChild(badge);
    item.appendChild(top);

    const title = document.createElement("div");
    title.className = "task-title";
    title.textContent = t[2];
    title.style.fontSize = "13px";
    title.style.fontWeight = "600";
    title.style.color = C.ink;
    title.style.marginBottom = "10px";
    item.appendChild(title);

    const foot = document.createElement("div");
    foot.className = "task-foot";
    foot.style.display = "flex";
    foot.style.justifyContent = "space-between";
    const meta = document.createElement("span");
    meta.className = "task-meta";
    meta.textContent = t[6];
    meta.style.fontSize = "11px";
    meta.style.color = C.muted;
    const owner = document.createElement("span");
    owner.className = "task-owner";
    owner.textContent = t[7];
    owner.style.fontSize = "11px";
    owner.style.fontWeight = "600";
    owner.style.color = C.blue;
    foot.appendChild(meta);
    foot.appendChild(owner);
    item.appendChild(foot);

    columns[stage].appendChild(item);
    item.addEventListener("click", () => {
      const cur = item.getAttribute("data-stage");
      const current = cur === "0" ? 0 : (cur === "1" ? 1 : 2);
      const next = current === 2 ? 0 : current + 1;
      columns[current].removeChild(item);
      columns[next].appendChild(item);
      item.setAttribute("data-stage", next.toString());
      refreshCounts();
      document.resolve(16);
      console.log("moved", item.getAttribute("data-task"), "to", stages[next]);
    });
  }

  refreshCounts();
  document.body!.appendChild(root);
  document.resolve(0);
  console.log("tasks ready");
}
