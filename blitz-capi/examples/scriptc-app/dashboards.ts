/// <reference path="./blitz.d.ts" />
//! Renders three dashboard pages built with the browser-style DOM API in dom.ts,
//! and saves each one as a PNG so the layout can be inspected directly.

import { document } from "./dom.ts";
import { buildOverview } from "./pages/overview.ts";
import { buildAnalytics } from "./pages/analytics.ts";
import { buildTasks } from "./pages/tasks.ts";

const outDir = "/tmp/blitz-dashboards";

buildOverview();
console.log("overview.png bytes:", document.savePng(outDir + "/overview.png"));
document.destroy();

buildAnalytics();
console.log("analytics.png bytes:", document.savePng(outDir + "/analytics.png"));
const revenue = document.getElementById("gross-revenue")!;
const before = revenue.textContent;
document.getElementById("range-7D")!.click();
console.log("range switch:", before, "->", revenue.textContent);
document.destroy();

buildTasks();
console.log("tasks.png bytes:", document.savePng(outDir + "/tasks.png"));
const task = document.getElementById("task-NS-142")!;
console.log("task stage:", task.getAttribute("data-stage"), "-> click ->");
task.click();
console.log("task stage after:", task.getAttribute("data-stage"));
document.destroy();
console.log("done");
