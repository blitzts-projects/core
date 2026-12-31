//! Dashboard page 2: sales analytics with interactive range switching.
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
  track: "rgb(229,231,235)",
};
const W = 1200;
const H = 800;

export function buildAnalytics(): void {
  init({
    html: `<!doctype html><html><head><title>Analytics | Northstar</title></head><body style="margin:0;background:${C.canvas};font-family:sans-serif"></body></html>`,
    width: W,
    height: H,
  });
  document.title = "Analytics | Northstar";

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
    if (navItems[i] === "Analytics") {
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
  heading.textContent = "Sales analytics";
  heading.style.fontSize = "26px";
  heading.style.fontWeight = "700";
  heading.style.color = C.ink;
  heading.style.marginBottom = "4px";
  titleWrap.appendChild(heading);
  const sub = document.createElement("div");
  sub.className = "page-subtitle";
  sub.textContent = "Revenue, conversion and regional performance";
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

  // Reactive state (Vue-like): changing `range` re-renders only touched nodes.
  let range = "30D";

  function seriesFor(r: string): number[] {
    if (r === "7D") return [42, 58, 50, 72, 66, 84, 92];
    if (r === "90D") return [36, 44, 52, 60, 68, 74, 82, 90, 98, 106, 114, 124];
    return [58, 72, 65, 88, 96, 82, 110, 104, 126, 118];
  }
  function totalFor(r: string): string {
    if (r === "7D") return "$31,840";
    if (r === "90D") return "$364,920";
    return "$128,430";
  }
  function ordersFor(r: string): string {
    if (r === "7D") return "412";
    if (r === "90D") return "4,338";
    return "1,526";
  }

  const filterRow = document.createElement("div");
  filterRow.className = "row";
  filterRow.style.display = "flex";
  filterRow.style.gap = "12px";
  filterRow.style.marginBottom = "12px";
  filterRow.style.alignItems = "center";
  const rangeButtons: BlitzElement[] = [];
  const names = ["7D", "30D", "90D"];
  for (let i = 0; i < names.length; i++) {
    const btn = document.createElement("div");
    btn.className = "range-btn";
    btn.textContent = names[i];
    btn.id = "range-" + names[i];
    btn.style.padding = "8px 14px";
    btn.style.borderRadius = "6px";
    btn.style.backgroundColor = C.card;
    btn.style.color = C.muted;
    btn.style.border = "1px solid " + C.border;
    btn.style.fontSize = "13px";
    btn.style.fontWeight = "600";
    btn.style.width = "64px";
    btn.style.textAlign = "center";
    btn.addEventListener("click", () => {
      range = names[i];
      render();
    });
    rangeButtons.push(btn);
    filterRow.appendChild(btn);
  }
  const activeHint = document.createElement("span");
  activeHint.className = "range-hint";
  activeHint.textContent = "";
  activeHint.style.fontSize = "12px";
  activeHint.style.color = C.muted;
  activeHint.style.marginLeft = "8px";
  filterRow.appendChild(activeHint);
  main.appendChild(filterRow);

  // Headline metrics
  const metrics = document.createElement("div");
  metrics.className = "row";
  metrics.style.display = "flex";
  metrics.style.gap = "16px";
  metrics.style.marginBottom = "16px";

  const headline = document.createElement("div");
  headline.className = "card";
  headline.style.backgroundColor = C.card;
  headline.style.border = "1px solid " + C.border;
  headline.style.borderRadius = "10px";
  headline.style.padding = "20px";
  headline.style.boxSizing = "border-box";
  headline.style.width = "600px";
  headline.style.height = "136px";

  const headlineTitle = document.createElement("div");
  headlineTitle.className = "card-title";
  headlineTitle.textContent = "Gross revenue";
  headlineTitle.style.fontSize = "15px";
  headlineTitle.style.fontWeight = "700";
  headlineTitle.style.color = C.ink;
  headlineTitle.style.marginBottom = "4px";
  headline.appendChild(headlineTitle);

  const bigNumber = document.createElement("div");
  bigNumber.className = "big-number";
  bigNumber.id = "gross-revenue";
  bigNumber.style.fontSize = "40px";
  bigNumber.style.fontWeight = "700";
  bigNumber.style.color = C.ink;
  bigNumber.style.marginBottom = "8px";
  headline.appendChild(bigNumber);

  const deltaLine = document.createElement("div");
  deltaLine.className = "delta-line";
  deltaLine.style.display = "flex";
  deltaLine.style.gap = "8px";
  const deltaBadge = document.createElement("span");
  deltaBadge.className = "badge";
  deltaBadge.textContent = "+12.4%";
  deltaBadge.style.backgroundColor = C.greenSoft;
  deltaBadge.style.color = C.green;
  deltaBadge.style.padding = "3px 8px";
  deltaBadge.style.borderRadius = "4px";
  deltaBadge.style.fontSize = "11px";
  deltaBadge.style.fontWeight = "600";
  deltaLine.appendChild(deltaBadge);
  const deltaCaption = document.createElement("span");
  deltaCaption.className = "delta-caption";
  deltaCaption.textContent = "vs previous period";
  deltaCaption.style.fontSize = "12px";
  deltaCaption.style.color = C.muted;
  deltaLine.appendChild(deltaCaption);
  headline.appendChild(deltaLine);
  metrics.appendChild(headline);

  const ordersCard = document.createElement("div");
  ordersCard.className = "card";
  ordersCard.style.backgroundColor = C.card;
  ordersCard.style.border = "1px solid " + C.border;
  ordersCard.style.borderRadius = "10px";
  ordersCard.style.padding = "20px";
  ordersCard.style.boxSizing = "border-box";
  ordersCard.style.width = "308px";
  ordersCard.style.height = "136px";

  const ordersTitle = document.createElement("div");
  ordersTitle.className = "card-title";
  ordersTitle.textContent = "Completed orders";
  ordersTitle.style.fontSize = "15px";
  ordersTitle.style.fontWeight = "700";
  ordersTitle.style.color = C.ink;
  ordersTitle.style.marginBottom = "4px";
  ordersCard.appendChild(ordersTitle);
  const orderNumber = document.createElement("div");
  orderNumber.className = "order-number";
  orderNumber.style.fontSize = "36px";
  orderNumber.style.fontWeight = "700";
  orderNumber.style.color = C.blue;
  orderNumber.style.marginBottom = "8px";
  ordersCard.appendChild(orderNumber);
  const aov = document.createElement("div");
  aov.className = "aov";
  aov.textContent = "Avg. order value  $84.20";
  aov.style.fontSize = "12px";
  aov.style.color = C.muted;
  ordersCard.appendChild(aov);
  metrics.appendChild(ordersCard);
  main.appendChild(metrics);

  // Bar chart (columns are patched in place on range change)
  const chart = document.createElement("div");
  chart.className = "card";
  chart.style.backgroundColor = C.card;
  chart.style.border = "1px solid " + C.border;
  chart.style.borderRadius = "10px";
  chart.style.padding = "18px";
  chart.style.boxSizing = "border-box";
  chart.style.width = "924px";
  chart.style.height = "266px";

  const chartTitle = document.createElement("div");
  chartTitle.className = "card-title";
  chartTitle.textContent = "Revenue by period";
  chartTitle.style.fontSize = "15px";
  chartTitle.style.fontWeight = "700";
  chartTitle.style.color = C.ink;
  chartTitle.style.marginBottom = "4px";
  chart.appendChild(chartTitle);
  const chartSub = document.createElement("div");
  chartSub.className = "card-subtitle";
  chartSub.textContent = "Click 7D / 30D / 90D to update the chart";
  chartSub.style.fontSize = "11px";
  chartSub.style.color = C.muted;
  chartSub.style.marginBottom = "16px";
  chart.appendChild(chartSub);

  const bars = document.createElement("div");
  bars.className = "bars";
  bars.style.display = "flex";
  bars.style.height = "170px";
  bars.style.alignItems = "flex-end";
  bars.style.gap = "18px";
  bars.style.padding = "4px 8px 0 8px";
  bars.style.boxSizing = "border-box";
  chart.appendChild(bars);
  main.appendChild(chart);

  // Regional breakdown
  const regions = document.createElement("div");
  regions.className = "card";
  regions.style.backgroundColor = C.card;
  regions.style.border = "1px solid " + C.border;
  regions.style.borderRadius = "10px";
  regions.style.padding = "18px";
  regions.style.boxSizing = "border-box";
  regions.style.width = "924px";
  regions.style.height = "146px";

  const regionsTitle = document.createElement("div");
  regionsTitle.className = "card-title";
  regionsTitle.textContent = "Top regions";
  regionsTitle.style.fontSize = "15px";
  regionsTitle.style.fontWeight = "700";
  regionsTitle.style.color = C.ink;
  regionsTitle.style.marginBottom = "4px";
  regions.appendChild(regionsTitle);

  const regionRow = document.createElement("div");
  regionRow.className = "region-row";
  regionRow.style.display = "flex";
  regionRow.style.gap = "16px";
  const data = [
    ["North America", "48%", "$61,646", C.blue],
    ["Europe", "27%", "$34,676", C.green],
    ["Asia Pacific", "17%", "$21,833", C.amber],
    ["LATAM", "8%", "$10,275", C.purple],
  ];
  for (let i = 0; i < data.length; i++) {
    const cell = document.createElement("div");
    cell.className = "region-cell";
    cell.style.width = "211px";
    cell.style.padding = "10px 12px";
    cell.style.backgroundColor = C.canvas;
    cell.style.borderRadius = "6px";
    cell.style.borderLeft = "3px solid " + data[i][3];
    const name = document.createElement("div");
    name.className = "region-name";
    name.textContent = data[i][0];
    name.style.fontSize = "12px";
    name.style.color = C.muted;
    name.style.marginBottom = "6px";
    const val = document.createElement("div");
    val.className = "region-val";
    val.textContent = data[i][1] + "  ·  " + data[i][2];
    val.style.fontSize = "14px";
    val.style.fontWeight = "700";
    val.style.color = C.ink;
    cell.appendChild(name);
    cell.appendChild(val);
    regionRow.appendChild(cell);
  }
  regions.appendChild(regionRow);
  main.appendChild(regions);

  function render(): void {
    bigNumber.textContent = totalFor(range);
    orderNumber.textContent = ordersFor(range);
    activeHint.textContent = "Showing " + range + " window";

    for (let i = 0; i < rangeButtons.length; i++) {
      const selected = rangeButtons[i].textContent === range;
      rangeButtons[i].style.backgroundColor = selected ? C.blue : C.card;
      rangeButtons[i].style.color = selected ? "rgb(255,255,255)" : C.muted;
      rangeButtons[i].style.border = "1px solid " + (selected ? C.blue : C.border);
    }

    // Rebuild bar children using DOM APIs (no JS tree retained).
    const old = bars.childNodes;
    for (let i = 0; i < old.length; i++) bars.removeChild(old[i]);
    const series = seriesFor(range);
    const gap = series.length > 10 ? 12 : 18;
    bars.style.gap = gap + "px";
    for (let i = 0; i < series.length; i++) {
      const col = document.createElement("div");
      col.className = "bar-col";
      col.style.display = "flex";
      col.style.flexDirection = "column";
      col.style.alignItems = "center";
      col.style.justifyContent = "flex-end";
      col.style.width = "44px";
      col.style.height = "170px";
      const bar = document.createElement("div");
      bar.className = "bar";
      bar.style.width = "44px";
      bar.style.height = (series[i] * 1.2).toFixed(0) + "px";
      bar.style.backgroundColor = i === series.length - 1 ? C.blue : C.blueSoft;
      bar.style.borderRadius = "4px";
      bar.style.marginBottom = "6px";
      const label = document.createElement("span");
      label.className = "bar-label";
      label.textContent = "W" + (i + 1);
      label.style.fontSize = "10px";
      label.style.color = C.muted;
      col.appendChild(bar);
      col.appendChild(label);
      bars.appendChild(col);
    }
    document.resolve(16);
  }

  document.body!.appendChild(root);
  document.resolve(0);
  render();
  console.log("analytics ready, range:", range);
}
