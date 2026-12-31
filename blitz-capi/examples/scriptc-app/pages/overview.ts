//! Dashboard page 1: operations overview.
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
  blueSoft: "rgb(219,234,254)",
  green: "rgb(22,163,74)",
  greenSoft: "rgb(220,252,231)",
  red: "rgb(220,38,38)",
  redSoft: "rgb(254,226,226)",
  amber: "rgb(217,119,6)",
  amberSoft: "rgb(254,243,199)",
  purple: "rgb(124,58,237)",
  purpleSoft: "rgb(243,232,255)",
  track: "rgb(229,231,235)",
};
const W = 1200;
const H = 800;

export function buildOverview(): void {
  init({
    html: `<!doctype html><html><head><title>Overview | Northstar</title></head><body style="margin:0;background:${C.canvas};font-family:sans-serif"></body></html>`,
    width: W,
    height: H,
  });
  document.title = "Overview | Northstar";

  // Root shell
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
    if (navItems[i] === "Overview") {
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
  heading.textContent = "Overview";
  heading.style.fontSize = "26px";
  heading.style.fontWeight = "700";
  heading.style.color = C.ink;
  heading.style.marginBottom = "4px";
  titleWrap.appendChild(heading);
  const sub = document.createElement("div");
  sub.className = "page-subtitle";
  sub.textContent = "Tuesday, December 31, 2026  ·  Last 30 days";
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

  // KPI strip
  const kpis = document.createElement("div");
  kpis.className = "row";
  kpis.style.display = "flex";
  kpis.style.gap = "16px";
  kpis.style.marginBottom = "16px";

  const kpiData = [
    ["Total revenue", "$128,430", "+12.4%", "true", C.blue],
    ["Active users", "8,942", "+6.1%", "true", C.green],
    ["Conversion", "3.28%", "-0.4%", "false", C.amber],
    ["Avg. order", "$84.20", "+2.8%", "true", C.purple],
  ];
  for (let i = 0; i < kpiData.length; i++) {
    const k = kpiData[i];
    const node = document.createElement("div");
    node.className = "card";
    node.style.backgroundColor = C.card;
    node.style.border = "1px solid " + C.border;
    node.style.borderRadius = "10px";
    node.style.padding = "18px";
    node.style.boxSizing = "border-box";
    node.style.width = "219px";
    node.style.height = "112px";

    const head = document.createElement("div");
    head.className = "kpi-label";
    head.textContent = k[0];
    head.style.fontSize = "12px";
    head.style.color = C.muted;
    head.style.fontWeight = "600";
    head.style.marginBottom = "10px";
    node.appendChild(head);

    const valueNode = document.createElement("div");
    valueNode.className = "kpi-value";
    valueNode.textContent = k[1];
    valueNode.style.fontSize = "30px";
    valueNode.style.fontWeight = "700";
    valueNode.style.color = C.ink;
    valueNode.style.marginBottom = "8px";
    node.appendChild(valueNode);

    const foot = document.createElement("div");
    foot.className = "kpi-foot";
    foot.style.display = "flex";
    foot.style.alignItems = "center";
    foot.style.gap = "8px";
    const tag = document.createElement("span");
    tag.className = "badge";
    tag.textContent = k[2];
    tag.style.backgroundColor = k[3] === "true" ? C.greenSoft : C.redSoft;
    tag.style.color = k[3] === "true" ? C.green : C.red;
    tag.style.padding = "3px 8px";
    tag.style.borderRadius = "4px";
    tag.style.fontSize = "11px";
    tag.style.fontWeight = "600";
    foot.appendChild(tag);
    const caption = document.createElement("span");
    caption.className = "kpi-caption";
    caption.textContent = "vs last month";
    caption.style.fontSize = "11px";
    caption.style.color = C.muted;
    foot.appendChild(caption);
    node.appendChild(foot);
    kpis.appendChild(node);
  }
  main.appendChild(kpis);

  // Charts row
  const charts = document.createElement("div");
  charts.className = "row";
  charts.style.display = "flex";
  charts.style.gap = "16px";
  charts.style.marginBottom = "16px";

  const trend = document.createElement("div");
  trend.className = "card";
  trend.style.backgroundColor = C.card;
  trend.style.border = "1px solid " + C.border;
  trend.style.borderRadius = "10px";
  trend.style.padding = "18px";
  trend.style.boxSizing = "border-box";
  trend.style.width = "570px";
  trend.style.height = "260px";

  const trendTitle = document.createElement("div");
  trendTitle.className = "card-title";
  trendTitle.textContent = "Revenue trend";
  trendTitle.style.fontSize = "15px";
  trendTitle.style.fontWeight = "700";
  trendTitle.style.color = C.ink;
  trendTitle.style.marginBottom = "4px";
  trend.appendChild(trendTitle);
  const trendSub = document.createElement("div");
  trendSub.className = "card-subtitle";
  trendSub.textContent = "Weekly gross revenue, USD";
  trendSub.style.fontSize = "11px";
  trendSub.style.color = C.muted;
  trendSub.style.marginBottom = "16px";
  trend.appendChild(trendSub);

  const bars = document.createElement("div");
  bars.className = "bar-chart";
  bars.style.display = "flex";
  bars.style.height = "176px";
  bars.style.alignItems = "flex-end";
  bars.style.gap = "16px";
  bars.style.padding = "8px 4px 0 4px";
  bars.style.boxSizing = "border-box";

  const values = [58, 72, 65, 88, 96, 82, 110, 104, 126, 118, 142, 156];
  const labels = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];
  for (let i = 0; i < values.length; i++) {
    const col = document.createElement("div");
    col.className = "bar-col";
    col.style.display = "flex";
    col.style.flexDirection = "column";
    col.style.alignItems = "center";
    col.style.justifyContent = "flex-end";
    col.style.width = "28px";
    col.style.height = "176px";

    const bar = document.createElement("div");
    bar.className = "bar";
    bar.style.width = "28px";
    bar.style.height = (values[i] * 0.95).toFixed(0) + "px";
    bar.style.backgroundColor = i === values.length - 1 ? C.blue : C.blueSoft;
    bar.style.borderRadius = "4px";
    bar.style.marginBottom = "8px";

    const label = document.createElement("span");
    label.className = "bar-label";
    label.textContent = labels[i];
    label.style.fontSize = "11px";
    label.style.color = C.muted;

    col.appendChild(bar);
    col.appendChild(label);
    bars.appendChild(col);
  }
  trend.appendChild(bars);
  charts.appendChild(trend);

  const sources = document.createElement("div");
  sources.className = "card";
  sources.style.backgroundColor = C.card;
  sources.style.border = "1px solid " + C.border;
  sources.style.borderRadius = "10px";
  sources.style.padding = "18px";
  sources.style.boxSizing = "border-box";
  sources.style.width = "338px";
  sources.style.height = "260px";

  const sourcesTitle = document.createElement("div");
  sourcesTitle.className = "card-title";
  sourcesTitle.textContent = "Traffic sources";
  sourcesTitle.style.fontSize = "15px";
  sourcesTitle.style.fontWeight = "700";
  sourcesTitle.style.color = C.ink;
  sourcesTitle.style.marginBottom = "4px";
  sources.appendChild(sourcesTitle);
  const sourcesSub = document.createElement("div");
  sourcesSub.className = "card-subtitle";
  sourcesSub.textContent = "Sessions by channel";
  sourcesSub.style.fontSize = "11px";
  sourcesSub.style.color = C.muted;
  sourcesSub.style.marginBottom = "16px";
  sources.appendChild(sourcesSub);

  const channelNames = ["Direct", "Organic search", "Referral", "Social"];
  const channelPcts = [46, 28, 16, 10];
  const channelColors = [C.blue, C.green, C.amber, C.purple];
  for (let i = 0; i < channelNames.length; i++) {
    const head = document.createElement("div");
    head.className = "source-head";
    head.style.display = "flex";
    head.style.justifyContent = "space-between";
    head.style.marginBottom = "6px";
    const left = document.createElement("span");
    left.className = "source-name";
    left.textContent = channelNames[i];
    left.style.fontSize = "12px";
    left.style.color = C.ink;
    const right = document.createElement("span");
    right.className = "source-pct";
    right.textContent = channelPcts[i] + "%";
    right.style.fontSize = "12px";
    right.style.fontWeight = "600";
    right.style.color = C.muted;
    head.appendChild(left);
    head.appendChild(right);
    sources.appendChild(head);

    const track = document.createElement("div");
    track.className = "source-track";
    track.style.width = "100%";
    track.style.height = "8px";
    track.style.backgroundColor = C.track;
    track.style.borderRadius = "4px";
    track.style.marginBottom = "16px";
    const fill = document.createElement("div");
    fill.className = "source-fill";
    fill.style.width = (channelPcts[i] * 2.6).toFixed(0) + "px";
    fill.style.height = "8px";
    fill.style.backgroundColor = channelColors[i];
    fill.style.borderRadius = "4px";
    track.appendChild(fill);
    sources.appendChild(track);
  }
  charts.appendChild(sources);
  main.appendChild(charts);

  // Recent orders table
  const tableCard = document.createElement("div");
  tableCard.className = "card";
  tableCard.style.backgroundColor = C.card;
  tableCard.style.border = "1px solid " + C.border;
  tableCard.style.borderRadius = "10px";
  tableCard.style.padding = "18px";
  tableCard.style.boxSizing = "border-box";
  tableCard.style.width = "924px";
  tableCard.style.height = "252px";

  const tableTitle = document.createElement("div");
  tableTitle.className = "card-title";
  tableTitle.textContent = "Recent orders";
  tableTitle.style.fontSize = "15px";
  tableTitle.style.fontWeight = "700";
  tableTitle.style.color = C.ink;
  tableTitle.style.marginBottom = "4px";
  tableCard.appendChild(tableTitle);
  const tableSub = document.createElement("div");
  tableSub.className = "card-subtitle";
  tableSub.textContent = "Latest transactions across all regions";
  tableSub.style.fontSize = "11px";
  tableSub.style.color = C.muted;
  tableSub.style.marginBottom = "16px";
  tableCard.appendChild(tableSub);

  const widths = [110, 220, 160, 140, 130, 120];
  const headers = ["Order", "Customer", "Plan", "Amount", "Status", "Date"];
  const headRow = document.createElement("div");
  headRow.className = "table-head";
  headRow.style.display = "flex";
  headRow.style.padding = "6px 0";
  headRow.style.borderBottom = "1px solid " + C.border;
  headRow.style.marginBottom = "4px";
  for (let c = 0; c < headers.length; c++) {
    const cell = document.createElement("div");
    cell.className = "th";
    cell.textContent = headers[c];
    cell.style.width = widths[c] + "px";
    cell.style.fontSize = "11px";
    cell.style.fontWeight = "700";
    cell.style.color = C.muted;
    headRow.appendChild(cell);
  }
  tableCard.appendChild(headRow);

  const orders = [
    ["#10482", "Acme Corp", "Enterprise", "$1,240", "Paid", C.greenSoft, C.green, "Dec 31"],
    ["#10481", "Northwind Ltd", "Pro", "$320", "Paid", C.greenSoft, C.green, "Dec 31"],
    ["#10480", "Globex Inc", "Pro", "$320", "Pending", C.amberSoft, C.amber, "Dec 30"],
    ["#10479", "Initech", "Starter", "$89", "Paid", C.greenSoft, C.green, "Dec 30"],
    ["#10478", "Umbrella Co", "Enterprise", "$1,240", "Refund", C.redSoft, C.red, "Dec 29"],
  ];
  for (let r = 0; r < orders.length; r++) {
    const line = document.createElement("div");
    line.className = "table-row";
    line.style.display = "flex";
    line.style.alignItems = "center";
    line.style.padding = "5px 0";
    line.style.borderBottom = "1px solid " + C.border;
    for (let c = 0; c < 4; c++) {
      const cell = document.createElement("div");
      cell.className = "td";
      cell.textContent = orders[r][c];
      cell.style.width = widths[c] + "px";
      cell.style.fontSize = "12px";
      cell.style.color = c === 0 ? C.blue : C.ink;
      if (c === 0) cell.style.fontWeight = "600";
      line.appendChild(cell);
    }
    const statusCell = document.createElement("div");
    statusCell.className = "td-status";
    statusCell.style.width = widths[4] + "px";
    const badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = orders[r][4];
    badge.style.backgroundColor = orders[r][5];
    badge.style.color = orders[r][6];
    badge.style.padding = "3px 8px";
    badge.style.borderRadius = "4px";
    badge.style.fontSize = "11px";
    badge.style.fontWeight = "600";
    statusCell.appendChild(badge);
    line.appendChild(statusCell);
    const dateCell = document.createElement("div");
    dateCell.className = "td";
    dateCell.textContent = orders[r][7];
    dateCell.style.width = widths[5] + "px";
    dateCell.style.fontSize = "12px";
    dateCell.style.color = C.muted;
    line.appendChild(dateCell);
    tableCard.appendChild(line);
  }
  main.appendChild(tableCard);

  document.body!.appendChild(root);
  document.resolve(0);
  console.log("overview ready, orders:", orders.length);
}
