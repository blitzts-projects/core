# scriptc + Blitz（C ABI 集成）

以 **scriptc 为可执行主体**，通过自研 C ABI 链接 Blitz 的 DOM / CSS / 布局 / 渲染能力。TS/JS 侧提供贴近浏览器、Vue、React 的 DOM API，不需要在 JS 侧维护第二棵 DOM 树；Blitz 上游保持纯净，仅通过 3 个文件的最小补丁提供 Canvas 2D 位图接入。

## 架构

```
scriptc 编译的原生可执行文件 (main.ts)
  ├── dom.ts / canvas2d.ts        浏览器风格 API（句柄式，无 JS DOM 树）
  └── ffi.json (201 个 C ABI 函数)
        └── libblitz_capi.a  ← 本仓库 blitz-capi
              ├── Blitz 上游 (git rev c3884a0)
              └── [patch] blitz-dom / blitz-paint  ← patches/blitz-canvas-bitmap.patch
```

- **单一事实来源**：`blitz-capi/src/abi.rs` 的 `BINDINGS` 表生成 `include/blitz.h`、`examples/scriptc-app/blitz.d.ts`、`examples/scriptc-app/ffi.json`，执行 `scripts/build.sh` 自动同步。
- **上游零侵入**：所有 Blitz crate 以 git 依赖引入；`patches/blitz-canvas-bitmap.patch` 是唯一补丁，仅改 `blitz-dom/src/node/element.rs`、`blitz-dom/src/mutator.rs`、`blitz-paint/src/render.rs`（+63/−3）。`scripts/sync_patches.py` 生成薄补丁 crate，除这 3 个文件外全部 symlink 到纯净上游。
- **单线程模型**：C 侧 engine/state 使用 `thread_local!`，与 scriptc 单线程语义一致；跨线程访问不到 DOM 是预期行为。
- **回调通道**：事件、日志、重绘、动画帧均使用「C 侧单一 retained callback + TS 侧 Map 分发」，长时间运行不累积闭包。

## 双后端：ScriptC（默认）与 Boa（可选）

工具链把执行后端做成可选项，默认 `scriptc`，可切换 `boa`：

| 后端 | 执行主体 | 输入 | DOM 层 | 依赖视图 |
|---|---|---|---|---|
| `scriptc`（默认） | `scriptc` AOT 编译的原生二进制 | 零 JS 的原生 TS（`codemod` 生成） | `@blitzts/dom` → `libblitz_capi.a` | 需要 ScriptC 等价补丁 / pnpm patch |
| `boa`（可选） | `blitz-boa-runner`（内嵌 `blitz-vibey-script` + Boa） | `vite build` / `rsbuild build` 产出的标准浏览器 JS bundle | Boa 绑定的 Web API → `blitz-dom` | 官方未补丁依赖 |

切换方式（`vite-native-codemod` / `create-blitzts-app`）：

```bash
# 默认 scriptc 后端
node tools/vite-native-codemod/cli.mjs --build --backend scriptc \
  --config vite.config.ts --out-dir .native --ffi ffi.json --binary-out dist/app

# Boa 后端：直接调用 vite build 打包，再由 blitz-boa-runner 无头执行
node tools/vite-native-codemod/cli.mjs --build --backend boa \
  --config vite.config.ts --out-dir .boa --runner ./target/release/blitz-boa-runner

# create-app 脚手架
npm create @blitzts/app@latest my-app -- --backend boa
```

`--backend boa` 会自动检测 `pnpm-workspace.yaml` 的 `patchedDependencies`；如果项目启用了 ScriptC 补丁，它会创建一个隔离工作区（源码真实复制 + 去补丁的 `pnpm-lock.yaml` / `pnpm-workspace.yaml` + 官方依赖），避免把 JS 改名 TS 的补丁带进浏览器打包器，构建结束后自动清理。

无头 Boa 执行器可直接运行任意带相对资源路径的 HTML：

```bash
cargo build -p blitz-boa-runner --release
./target/release/blitz-boa-runner --mode web .boa/index.html --dump-dom --json .boa/boa-report.json
```

它用虚拟时间 pump 定时器与 rAF（默认 60s / 1000 tick，足够应用释放启动 splash 并加载完延迟 chunk），输出节点数、`<body>` 文本长度、执行耗时与全部未捕获 JS 错误，`--dump-dom` 会序列化 `<body>` 子树，便于与 ScriptC 后端做行为对照。

#### 后端适配（WebSocket / HTTP）

真实 IDE 工作台需要后端 IPC。`--web-origin <url>` 把文档 `base_url` 设为后端 HTTP 源，自动注入 `<meta name="openidea-web" content="1">` 激活 OpenIDEA 的 `platform/webBridge.ts`，并将 `<script src>` / `fetch` 通过 `DistFetcher` 解析到本地 `dist/`（后端 `/api/...` 路径走同步 HTTP GET）。`globals.js` 提供标准 `WebSocket`，经 `__blitz_send_message` / `__blitz_net_dispatch` 与 Rust 侧 `tungstenite` 桥接，因此 `webBridge.ts` 的 `api/ws` 协议、`__TAURI_INTERNALS__` shim、流式 `Channel` 和 `ide://event` 事件总线全部原样工作：

```bash
# 启动 OpenIDEA Rust 后端（Web 模式）
openidea-server --web --no-auth --port 8080 --web-dir /workspace/boa-openidea/dist

# Boa 前端连接真实后端
./target/release/blitz-boa-runner --mode web /workspace/boa-openidea/dist/index.html \
  --web-origin http://127.0.0.1:8080 --dump-dom --json .boa/boa-report.json

# 工具链也支持透传 --web-origin（或 BLITZ_BOA_WEB_ORIGIN）
node tools/vite-native-codemod/cli.mjs --build --backend boa --web-origin http://127.0.0.1:8080
```

`globals.js` 为 Web bundle 补齐 blitz-vibey-script 尚未原生绑定的 Web API（localStorage/matchMedia/Event 构造器/`window.dispatchEvent`/`performance`/`MessageChannel`/`Intl.Segmenter` 兜底等）；因为 `blitz-vibey-script` 的模块加载器尚未实现 `init_import_meta`，ES 模块的 `import.meta.url` 为 `undefined`，所以还额外给 `URL` 加了相对路径以 `document.baseURI` 为 base 的兜底（解决 Vite preload helper 的 `relative URL without a base`）。Boa fork 已开启 `intl_bundled` feature 提供真实 Intl。

ScriptC 侧的 `MessageChannel` / `MessagePort` 走**模块化导入 + 预编译**：scriptc 0.6.1 的运行时归档里虽有动态全局构造器，但编译器前端不会 lower `MessageChannel` 标识符（`new MessageChannel()` 会生成 `scr_undef_global_read`，而 `typeof MessageChannel` 被折叠为 `"function"`），也不允许给 `globalThis.MessageChannel` 赋值。因此 `@blitzts/dom` 提供静态编译的 `message-channel.ts` 模块（导出 `MessageChannel`、`MessagePort` 及 `BlitzMessageChannel`、`BlitzMessagePort`），`window.MessageChannel` / `window.MessagePort` 指向同一实现；codemod 会在 native 入口注入具名导入，使入口源码可直接 `new MessageChannel()`。`message-channel-verify.ts` 锁定其行为（异步投递、`onmessage` 与 `addEventListener`、`once`、`close`、双向投递）。

runner 还内置 **FFI 模式**：复用与 ScriptC 完全相同的 `ffi.json` + `libblitz_capi.so` 契约（201 个 `blitz_*` 函数经 libffi 动态注册为 Boa 全局函数，含回调 trampoline），直接执行普通 ESM JS——用于在不经过打包器的情况下验证 `@blitzts/dom` 源码链路：

```bash
./target/release/blitz-boa-runner --mode ffi --entry main.js --import-map import-map.json
```

## 目录结构

```
Cargo.toml                 独立 workspace + [patch] 覆盖
blitz-capi/
  src/abi.rs               C ABI 绑定表（单一事实来源）
  src/{document,node,events,frame,state}.rs
  src/canvas/              Canvas 2D（kurbo + peniko + anyrender::recording::Scene + VelloCpuImageRenderer）
blitz-boa-runner/
  src/main.rs              Boa 后端无头执行器（web/FFI 双模式 + 虚拟时间 pump）
  src/net.rs               WebSocket / HTTP 后端桥接（tungstenite + DistFetcher）
  src/ffi.rs               libffi 动态绑定 ffi.json 的 blitz_* C ABI（含回调 trampoline）
  src/ffi_main.rs          FFI 模式入口（ESM 模块加载 + import map）
  globals.js               Web bundle 的 Web API 兼容 shim
  include/blitz.h          生成的 C 头文件
  examples/gen_bindings.rs 生成 blitz.h / blitz.d.ts / ffi.json
  examples/scriptc-app/    TS 层与示例
  tests/abi.rs             Rust C ABI 测试
patches/blitz-canvas-bitmap.patch
scripts/{sync_patches.py,build.sh}
tools/publish/cli.mjs       生成并严格校验 @blitzts/dom 源码包
tools/css-compile/cli.mjs   本地预编译 CSS → 静态 TS 字符串常量
```

## 构建

需要 Rust 1.96+（edition 2024）、Python 3，以及一份**同 rev (`c3884a0`) 的纯净上游 Blitz 检出**。

```bash
git clone --recurse-submodules https://github.com/DioxusLabs/blitz.git /workspace/blitz
git -C /workspace/blitz checkout c3884a0

# 默认上游路径为 /workspace/blitz；其他位置用 BLITZ_UPSTREAM 指定
./scripts/build.sh
# 等价于：
#   BLITZ_UPSTREAM=/path/to/blitz ./scripts/build.sh
```

`build.sh` 会依次：同步补丁 crate → `cargo build -p blitz-capi --release` → 重新生成头文件与 FFI manifest。

## 运行 scriptc 示例

```bash
cd blitz-capi/examples/scriptc-app

scriptc coverage main.ts --ffi ffi.json   # 100% 静态编译检查
scriptc build main.ts --ffi ffi.json -o /tmp/main
/tmp/main
```

可用示例：

| 文件 | 内容 |
|---|---|
| `main.ts` | 最小 DOM 入口，`document.createElement` + 样式 + 事件 |
| `css-demo.ts` | 作者样式表：`init({ css })` + 兄弟选择器 + `:hover` / `:active` + 级联 |
| `history-demo.ts` | Web 语义 `window.location` / `window.history` 路由：`pushState` + `popstate` |
| `dashboards.ts` | 三页 dashboard（overview / analytics / tasks），含交互 |
| `canvas-smoke.ts` | Canvas 2D 最小端到端验证 |
| `canvas-demo.ts` | 渐变、路径、clip、变换、文字、`drawImage`、`getImageData/putImageData` |
| `canvas-path2d.ts` | `Path2D` SVG `d` 解析、even-odd、命中测试 |
| `canvas-pattern-shadow.ts` | `createPattern` 平铺、`setTransform`、阴影 |
| `canvas-animation.ts` | `requestAnimationFrame` 驱动的 12 帧动画 |

`ffi.json` 链接 `target/release/libblitz_capi.a`，系统库为 `pthread`、`dl`、`m`、`fontconfig`。使用 scriptc 0.6.1 实测时，若 `ffi.json` 中 `libraries[0]` 的相对路径触发 `SC5001 ENOENT`，可改为绝对路径。

`BlitzEvent` 的修饰键与鼠标字段（`altKey` / `ctrlKey` / `metaKey` / `shiftKey` / `button` / `buttons` / `detail` 等）均为构造时赋值的实例字段，`preventDefault` / `stopPropagation` 为实例函数字段而非原型方法：scriptc 按实例字段布局做静态校验，getter 与原型方法在跨包调用时会被误判为缺失字段或静态绑定到错误的接受者类型。`history-demo.ts` 在 scriptc 0.6.1 下 coverage 为 1663/1663（100% static），原生二进制运行输出：

```text
render: https://app.example.com/ title: Home
history length: 1
```

## API 概览

- **DOM**：`document.createElement/appendChild/removeChild/insertBefore`、`textContent`、`id`、`className`、`classList`、`setAttribute`、`style.*`、`addEventListener`、`getBoundingClientRect`、`click`、`document.getElementById`、`document.defaultView`、`document.location`、`document.URL`、`document.baseURI`、`BlitzDocument.resolve/render/savePng`、`BlitzDocument.dispatchPointer`（驱动 `:hover` / `:active`）。
- **Location / History（Web 语义）**：`window.location`（`href`、`origin`、`protocol`、`host`、`hostname`、`port`、`pathname`、`search`、`hash`、`username`、`password`、`assign`、`replace`、`reload`、`toString`）与 `window.history`（`length`、`state`、`scrollRestoration`、`pushState`、`replaceState`、`back`、`forward`、`go`）；`window.addEventListener/removeEventListener/dispatchEvent` 支持 `popstate` / `hashchange`。由 `history.ts` 维护历史栈并通过 `blitzDocumentSetBaseUrl` 同步到 C ABI。
- **CSS 样式表**：`init({ html, css })` / `createDocument({ html, css })` 将 `css` 作为作者样式表注入 `<style>`，由 Blitz + Stylo 解析并计算级联，支持完整选择器、伪类、媒体查询与优先级；`window.getComputedStyle(el)` 读取级联后的计算样式。
- **Canvas 2D**：完整标准 2D 表面——路径与 `Path2D`（含 SVG `d` 与椭圆弧）、`CanvasGradient`、`CanvasPattern`、`ImageData`、`DOMMatrix`、`TextMetrics`、`drawImage`、`getImageData/putImageData`、变换、状态栈、裁剪、合成、阴影、文本布局。
- **帧与时钟**：`requestAnimationFrame` / `cancelAnimationFrame`、`performance.now()`、`window.runAnimationFrame(now?)`。每帧由宿主驱动（调用 `document.resolve(now)` 会先派发 rAF，再 flush Canvas、解析样式布局、派发事件），回调内新注册的 rAF 排到下一帧。
- **全局变量说明**：scriptc 是 AOT 静态编译器，未定义的裸标识符不会查 `globalThis`，因此 `document` / `window` 需从 `./dom.ts` 导入。

## 作者样式表与本地 CSS 预编译

`init({ html, css })` 把 `css` 注入文档的 `<style>` 元素，Blitz 的 `DocumentMutator::flush()` 将其作为 `Origin::Author` 样式表交给 Stylo，因此选择器（含 `+` / `~` / 后代）、`:hover` / `:active` / `:focus`、`!important`、级联优先级与 `@media` 均由引擎原生处理。

为避免运行时处理未规范化的 CSS，本地构建期用 LightningCSS 将 `.css` 规范化（合并 `@import`、展开嵌套、降级现代语法、压缩）并输出静态 TS 字符串常量：

```bash
npm --prefix tools/css-compile ci
node tools/css-compile/cli.mjs --out blitz-capi/examples/scriptc-app/css-demo.generated.ts \
  blitz-capi/examples/scriptc-app/css-demo.css
```

生成的常量直接传给 `init({ html, css: APP_CSS })`；scriptc 将字符串编译进二进制只读段，无运行时文件 IO。CI 使用 `--check` 校验生成物与源文件同步。

## Web 语义 Location / History 与路由

`history.ts` 在 `BlitzWindow` 上提供 Web 兼容的 `window.location` 与 `window.history`，`document.location === window.location`，`document.URL` / `document.baseURI` 反映当前条目。历史栈（URL + state）由 scriptc 侧维护，每次导航都通过 `blitzDocumentSetBaseUrl` 同步到 C ABI，无需改动 Rust 层。

```ts
import { init, document, window } from "./dom.ts";

init({ html: "<!doctype html><html><head><title>App</title></head><body></body></html>",
       url: "https://app.example.com/" });

window.addEventListener("popstate", (event) => {
  // event.state 为 pushState / replaceState 传入的状态
  render(window.location.pathname, event.state);
});

// 路由跳转（同源），不派发 popstate
window.history.pushState({ tab: "users" }, "", "/users?tab=all");
window.history.replaceState({ tab: "all" }, "", "/users");
// 浏览器后退 / 前进语义，派发 popstate（hash 变化时同时派发 hashchange）
window.history.back();
```

- `location` 支持 `href`、`origin`、`protocol`、`host`、`hostname`、`port`、`pathname`、`search`、`hash`、`username`、`password` 读写，以及 `assign`、`replace`、`reload`、`toString`；URL 解析是纯字符串实现，不依赖宿主 `URL` 全局。
- `history` 支持 `length`、`state`、`scrollRestoration`、`pushState`、`replaceState`、`back`、`forward`、`go`；`pushState` / `replaceState` 强制同源，跨源抛 `SecurityError`。
- `init({ url })` / `createDocument({ url })` 指定初始 URL，默认为 `http://localhost/`（loopback origin，便于直接 `pushState({}, "", "/path")`）。每个文档句柄有独立历史栈，多文档互不干扰。
- **与浏览器的差异**：Blitz 没有网络加载器，`location.assign` / `location.replace` / `location.href =` 不会重新解析 HTML，而是更新当前 URL 并派发 `popstate`（hash 变化时另派发 `hashchange`）通知路由；`reload()` 仅派发 `popstate`；`scrollRestoration` 仅作兼容字段，不执行滚动恢复。

行为回归测试：`node tools/history-test/cli.mjs`（使用 Node 原生 TS 类型剥离 + C ABI stub，无需 Rust 产物）。

## 发布 DOM 包（原生 TS，`@blitzts/dom`）

DOM / Canvas 2D / rAF 层以**未编译 `.ts` 源码**发布为独立 npm 包 `@blitzts/dom`，与 `@blitzts/react`、`@blitzts/react-dom` 同 scope：

```bash
node tools/publish/cli.mjs                                    # 生成 + 严格校验
node tools/publish/cli.mjs --pack                             # 预览 tarball
node tools/publish/cli.mjs --scope @blitzts --access public --publish --yes
```

产物包含 `index.ts`、`dom.ts`、`canvas2d.ts`、`history.ts`、`blitz-abi.ts`、`ffi.json`、`LICENSE`、`README.md`（0 `.js`、0 `any`、0 `__DEV__`）。`ffi.json` 保留全部 201 个 C ABI 绑定与系统库，`libraries` 默认为空数组；平台原生库由可选依赖提供：

```bash
node tools/publish/platform-cli.mjs                                    # 生成 + ELF 校验
node tools/publish/platform-cli.mjs --pack                             # 预览 tarball（7.8 MB）
node tools/publish/platform-cli.mjs --scope @blitzts --access public --publish --yes
```

平台包按 OS/CPU 拆分，由 `build-platform.yml` 矩阵在 Linux / macOS (arm64 + x64) / Windows runner 上构建、校验二进制头并上传到 GitHub Release `v<version>`，随后以 `optionalDependencies` 供 `@blitzts/dom` 按平台自动安装：

| 平台包 | 库文件 | 目标 |
|---|---|---|
| `@blitzts/blitz-capi-linux-x64` | `libblitz_capi.so` | Linux x64 (glibc) |
| `@blitzts/blitz-capi-darwin-arm64` | `libblitz_capi.dylib` | macOS Apple Silicon |
| `@blitzts/blitz-capi-darwin-x64` | `libblitz_capi.dylib` | macOS Intel |
| `@blitzts/blitz-capi-win32-x64` | `blitz_capi.dll` | Windows x64 |

Linux x64 的 strip 后库 17.9 MB，npm tarball gzip 后 7.8 MB；无需 postinstall 或解压。其他平台可自行构建并传入 `--ffi <path>`。

GitHub Actions：`ci.yml` 在 push 时做严格校验，`publish.yml` 发布 `@blitzts/dom`，`build-platform.yml` 构建并发布平台原生库（发布需仓库 `NPM_TOKEN` secret）。

## 验证

```bash
cargo test -p blitz-capi
cargo fmt -p blitz-capi -- --check
cargo clippy -p blitz-capi --all-targets
```

## 已知边界

- 只实现 Canvas **2D**，不做 WebGL。
- `ctx.filter` 与 CSS `filter` 受 anyrender Vello CPU 多线程路径限制，当前仅保存值、不生效；`box-shadow` 正常。
- `createPattern` 支持的 source 为另一个 `<canvas>` 或 `CanvasRenderingContext2D`；`drawImage` 同样以 canvas 为 source。
- 补丁 crate 的 symlink 相对路径依赖上游检出位置，切换机器时用 `BLITZ_UPSTREAM` 指定；升级上游 rev 时更新 `Cargo.toml` 中的 git rev 并重跑 `scripts/sync_patches.py`，补丁冲突会立即暴露。
