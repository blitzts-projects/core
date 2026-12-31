# scriptc + Blitz（C ABI 集成）

以 **scriptc 为可执行主体**，通过自研 C ABI 链接 Blitz 的 DOM / CSS / 布局 / 渲染能力。TS/JS 侧提供贴近浏览器、Vue、React 的 DOM API，不需要在 JS 侧维护第二棵 DOM 树；Blitz 上游保持纯净，仅通过 3 个文件的最小补丁提供 Canvas 2D 位图接入。

## 架构

```
scriptc 编译的原生可执行文件 (main.ts)
  ├── dom.ts / canvas2d.ts        浏览器风格 API（句柄式，无 JS DOM 树）
  └── ffi.json (155 个 C ABI 函数)
        └── libblitz_capi.a  ← 本仓库 blitz-capi
              ├── Blitz 上游 (git rev c3884a0)
              └── [patch] blitz-dom / blitz-paint  ← patches/blitz-canvas-bitmap.patch
```

- **单一事实来源**：`blitz-capi/src/abi.rs` 的 `BINDINGS` 表生成 `include/blitz.h`、`examples/scriptc-app/blitz.d.ts`、`examples/scriptc-app/ffi.json`，执行 `scripts/build.sh` 自动同步。
- **上游零侵入**：所有 Blitz crate 以 git 依赖引入；`patches/blitz-canvas-bitmap.patch` 是唯一补丁，仅改 `blitz-dom/src/node/element.rs`、`blitz-dom/src/mutator.rs`、`blitz-paint/src/render.rs`（+63/−3）。`scripts/sync_patches.py` 生成薄补丁 crate，除这 3 个文件外全部 symlink 到纯净上游。
- **单线程模型**：C 侧 engine/state 使用 `thread_local!`，与 scriptc 单线程语义一致；跨线程访问不到 DOM 是预期行为。
- **回调通道**：事件、日志、重绘、动画帧均使用「C 侧单一 retained callback + TS 侧 Map 分发」，长时间运行不累积闭包。

## 目录结构

```
Cargo.toml                 独立 workspace + [patch] 覆盖
blitz-capi/
  src/abi.rs               C ABI 绑定表（单一事实来源）
  src/{document,node,events,frame,state}.rs
  src/canvas/              Canvas 2D（kurbo + peniko + anyrender::recording::Scene + VelloCpuImageRenderer）
  include/blitz.h          生成的 C 头文件
  examples/gen_bindings.rs 生成 blitz.h / blitz.d.ts / ffi.json
  examples/scriptc-app/    TS 层与示例
  tests/abi.rs             Rust C ABI 测试
patches/blitz-canvas-bitmap.patch
scripts/{sync_patches.py,build.sh}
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
| `dashboards.ts` | 三页 dashboard（overview / analytics / tasks），含交互 |
| `canvas-smoke.ts` | Canvas 2D 最小端到端验证 |
| `canvas-demo.ts` | 渐变、路径、clip、变换、文字、`drawImage`、`getImageData/putImageData` |
| `canvas-path2d.ts` | `Path2D` SVG `d` 解析、even-odd、命中测试 |
| `canvas-pattern-shadow.ts` | `createPattern` 平铺、`setTransform`、阴影 |
| `canvas-animation.ts` | `requestAnimationFrame` 驱动的 12 帧动画 |

`ffi.json` 链接 `target/release/libblitz_capi.a`，系统库为 `pthread`、`dl`、`m`、`fontconfig`。

## API 概览

- **DOM**：`document.createElement/appendChild/removeChild/insertBefore`、`textContent`、`id`、`className`、`classList`、`setAttribute`、`style.*`、`addEventListener`、`getBoundingClientRect`、`click`、`document.getElementById`、`document.defaultView`、`BlitzDocument.resolve/render/savePng`。
- **Canvas 2D**：完整标准 2D 表面——路径与 `Path2D`（含 SVG `d` 与椭圆弧）、`CanvasGradient`、`CanvasPattern`、`ImageData`、`DOMMatrix`、`TextMetrics`、`drawImage`、`getImageData/putImageData`、变换、状态栈、裁剪、合成、阴影、文本布局。
- **帧与时钟**：`requestAnimationFrame` / `cancelAnimationFrame`、`performance.now()`、`window.runAnimationFrame(now?)`。每帧由宿主驱动（调用 `document.resolve(now)` 会先派发 rAF，再 flush Canvas、解析样式布局、派发事件），回调内新注册的 rAF 排到下一帧。
- **全局变量说明**：scriptc 是 AOT 静态编译器，未定义的裸标识符不会查 `globalThis`，因此 `document` / `window` 需从 `./dom.ts` 导入。

## 发布 DOM 包（原生 TS，`@blitzts/dom`）

DOM / Canvas 2D / rAF 层以**未编译 `.ts` 源码**发布为独立 npm 包 `@blitzts/dom`，与 `@blitzts/react`、`@blitzts/react-dom` 同 scope：

```bash
node tools/publish/cli.mjs                                    # 生成 + 严格校验
node tools/publish/cli.mjs --pack                             # 预览 tarball
node tools/publish/cli.mjs --scope @blitzts --access public --publish --yes
```

产物包含 `index.ts`、`dom.ts`、`canvas2d.ts`、`blitz.d.ts`、`ffi.json`、`LICENSE`、`README.md`（0 `.js`、0 `any`、0 `__DEV__`）。`ffi.json` 保留全部 155 个 C ABI 绑定与系统库，`libraries` 默认为空数组；使用时指向自己编译的 `target/release/libblitz_capi.a` 即可：

```ts
import { document, init, requestAnimationFrame } from '@blitzts/dom/index.ts';
```

GitHub Actions：`ci.yml` 在 push 时做严格校验，`publish.yml` 手动触发发布（使用仓库 `NPM_TOKEN` secret）。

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
