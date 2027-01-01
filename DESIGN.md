# Mochi Design Document

> **Scope**: Shared NSH 0.12.0 comic & novel reader engine, paginator, `opencc-fmmseg` T2S converter, bounded `BoundedImageCache`/`ImageLruCache`, and immersive reader HUD/UI library (`Mochi/`).
> **Baseline**: NSH `0.12.0` · Bento `v2.4.0` · Mochi `v2.4.0` · Consumers: `Mango` (Desktop & Android local reader) and `Matcha` (Desktop & Android online reader).
> **Status**: **NSH 0.12.0, Bento v2.4.0 & ISSUE-017 Implemented** (`reader_gestures` shared wheel/swipe helpers, `NovelReaderHost::on_bind_flip`, `Arc<str>` LRU keys, `novel_reader/host.rs` split, `glassEffect`, native `bottom_sheet` drawers with predictive back, live PageFlip drag tracking & velocity-spring bounce, `48dp` mobile touch targets, `ReaderOrientationLock`, `reader_immersive_status_bar`, `file_dialog().save_file()`, and `on_aux_click` back navigation).

---

## 1. Architecture, Platform Targets & Semantic Tokens

### 1.1 Module Ownership (`src/lib.rs`)
- **Public Reader Screens & Host Adapters**:
  - `manga_reader::{manga_reader_screen, MangaReaderHost}` — continuous vertical scroll & single/double/RTL page-flip comic reader (`src/manga_reader/{mod,scroll,pageflip}.rs`, `src/manga_reader/hud/{mod,page_jump,quick_settings}.rs`).
  - `novel_reader::{novel_reader_screen, NovelReaderHost}` — paginated (`Slide`, `Cover`, `Fade`) & `Scroll` novel reader with single/double columns, 5 eye-care presets, typography steppers, T2S toggle, inline illustration lightbox, and optional `on_bind_flip` host callback (`src/novel_reader/{mod,host,surface,hud}.rs`).
- **Shared HUD & Gesture Primitives (`src/hud/`, `src/reader_gestures.rs`)**:
  - `hud/{mod,chapter_picker,controls,status_bar,window_controls}.rs` — dark-locked immersive HUD top bar, virtualized chapter picker, segmented/switch/icon controls, bottom clock/battery status bar, and frameless desktop window chrome switcher.
  - `reader_gestures.rs` — pure shared helpers (`WheelTurnThrottle`, signed `WheelOverscrollState`, `should_claim_horizontal_touch`, `evaluate_touch_swipe`, `evaluate_mouse_swipe`, `damped_edge_drag`).
- **Headless / Non-Visual Engine Modules (`§01` exempt from UI animation)**:
  - `models` (`FitMode`, `ReadingMode`, `PageLayout`, `ReaderChapterInfo`, `NovelReaderSettings`, `ReaderOrientationLock`, `reader_immersive_status_bar`).
  - `novel` (`NovelBlock`, `NovelColumns`, `NovelPageMode`, `NovelPageSlice`, `NovelThemePreset`, `paginate_blocks`, `paginate_blocks_with_margins`, `find_page_for_offset`, `align_page_for_columns`, `convert_blocks`) + `novel::converter` (`opencc-fmmseg` pure-Rust T2S).
  - `image_cache` (`BoundedImageCache`, `ImageLruCache`, `CachedImage`, `load_local_file_image_src`, `read_local_file_bytes`, `mime_from_bytes`, `ext_from_bytes`, `to_data_url`, `dimensions_from_*`, `save_page_bytes_dialog`, `save_page_bytes_to_dirs`, `clean_canonical_path`).
  - `i18n` (`tr`, `t`, `pages_count` over `assets/locales/{zh-CN,en-US}.json` + `bento::LocaleCatalog`).

### 1.2 Target Platforms & Geometry
- **Desktop (`Windows` / `macOS` / `Linux`)**: Frameless reader chrome via `apply_frameless_reader_chrome` (`WindowFrameStyle::None`, restoring `TitleBarStyle::Hidden` `48pt` on exit), `32×32pt` HUD icon buttons (`28pt` compact pill triggers, `16pt` icons), hover tooltips (`reader_hint_tooltip`), and scoped `on_key` / `on_key_with` shortcuts.
- **Mobile (`Android` / `iOS`)**: Edge-to-edge safe insets (`bento::shell::effective_safe_insets()` and `bottom_corner_horizontal()`), `48×48pt` (`>=48dp`) touch targets on all HUD triggers/buttons/inputs (`18pt` icons), `glassEffect` translucent floating HUD capsules, native `nsh_base::sheet()` bottom drawers for Chapter Picker / Quick Settings / Page Jump (predictive back + swipe dismiss), `ReaderOrientationLock` (`Auto`/`Portrait`/`Landscape`), live PageFlip drag tracking with boundary bounce (`drag_release_spring_with_velocity`) and haptic feedback, and `reader_immersive_status_bar`.

### 1.3 Semantic Reader Tokens (`theme.json` via `bento::ui::color` & `nsh_base::theme`)
Zero raw `rgb(0x...)` or hex literals exist in `Mochi/src/`. All immersive reader surfaces lock to dark variants via `reader_dark(...)` and `reader_color(...)` regardless of outer Light/Dark theme:

| Token / Helper | Purpose |
|---|---|
| `reader-canvas` | Full-bleed comic reader backdrop |
| `reader-overlay` | Floating top HUD bar, bottom pill, Chapter Picker, Quick Settings, Page Jump popovers, and double-page/placeholder backdrop |
| `reader-overlay-foreground` | Primary HUD text, active icons, switch thumb |
| `reader-overlay-muted` | Secondary HUD labels, chapter page counts, wheel hints, status bar text, loading/empty icons |
| `reader-overlay-border` | `1pt` hairline dividers, popover borders, rest hover washes |
| `reader_dark(theme().primary / primary_foreground / accent / secondary / muted / input / background / ring / popover)` | Selected states, primary confirm buttons, focus rings (`outline(px(2.0))`), popover/input surfaces |
| `reader_color("success")` / `theme().destructive` | Status bar battery charging & low-battery (`<= 15%`) fill; close button destructive hover |
| `novel-{paper,sepia,green,slate,oled}-{bg,fg,muted,border}` | Five independent eye-care palettes (`NovelThemePreset`) |
| `reader_dark(color("scrim"))` | Full-window backdrop for `illustration_lightbox` |

---

## 2. Direct `nsh_base` / `nsh_core` UI Call Audit

Audit of every direct NSH UI primitive in `Mochi/src/` per `BENTO_2_MOTION_PLAN.md` §01 (`复用` / `迁移` / `保留` / `不适用`):

| Call Site(s) | Primitive / API | Count | Disposition | M3/M4 Action Notes |
|---|---|---|---|---|
| `hud/chapter_picker.rs`, `hud/controls.rs` (3), `hud/window_controls.rs`, `manga_reader/scroll.rs` (2), `manga_reader/hud/{page_jump,quick_settings}.rs` (4), `novel_reader/hud.rs` (2), `novel_reader/surface.rs` (1) | `nsh_base::button` | 13 | **`迁移`** | Unify styling/press/hover/focus onto Bento M2/M3 `A01`/`A02` dark-reader button conventions (preserve `44pt` mobile & `30/32/28pt` desktop geometry) |
| `hud/controls.rs::reader_toggle_switch` | `nsh_base::switch` | 1 | **`迁移`** | Align track/thumb spacing and `S` (`180ms`) thumb transition + reactive `reduce_motion()` with Bento `B06` (`toggle_switch`) |
| `manga_reader/hud/page_jump.rs` | `nsh_base::input` | 1 | **`迁移`** | Align dark input border/focus ring (`2pt` outward `ring`) & IME/Esc behavior with Bento `B01` |
| `hud/mod.rs::reader_hint_tooltip` | `nsh_base::tooltip` | 1 | **`迁移`** | Align hover-intent delay (`250ms` → `400ms`), `O` (`200ms`/`140ms`) fade/offset, and Esc dismissal with Bento `A04` (`hint_tooltip`) |
| `hud/mod.rs::reader_styled_popover` + 4 consumers | `bento::ui::styled_popover` + `nsh_base::PopoverEvent` | 4 | **`复用` / `迁移`** | Inherited Bento `D01` `O` (`140ms` exit / `200ms` enter) origin-anchored animation with reactive `is_reduced_motion()` via `reader_styled_popover` & `reader_popover_surface` |
| `hud/controls.rs`, `manga_reader/hud/`, `novel_reader/hud.rs` | `bento::motion` (`bind_reader_overlay_entrance`, `drag_release_spring`, `is_reduced_motion`) | All HUD & scroll | **`迁移`** | Replaced mount-time `if reduce_motion()` and `450ms` `FadeInDown`/`FadeInUp` with reactive `O` (`200ms` / `6pt`) out-of-flow overlays, added `O` to `novel_bottom_hud` & `illustration_lightbox`, and unified `D` (`drag_release_spring()`) |
| `hud/`, `manga_reader/`, `novel_reader/` | `nsh_base::theme` | All UI | **`保留`** | Consumed via `reader_dark(theme().*)`; verify dark contrast ratios after Bento M2 semantic role additions |
| `hud/chapter_picker.rs`, `manga_reader/scroll.rs` | `nsh_core::prelude::list` (`scroll_to_index`, `Viewability`, `on_viewable_items_change`) | 2 | **`保留`** | Uses `list()` with stable `.keys(...)`, zero per-row signals, visible-first priority, and background prefetch suppression |
| `novel_reader/surface.rs::novel_scroll_surface` | `nsh_core::prelude::scroll` | 1 | **`保留`** | Wired `ElementRef::scroll_to` anchor restoration on font-size/line-height/mode changes |
| `manga_reader/scroll.rs`, `manga_reader/pageflip.rs`, `novel_reader/surface.rs` | `PanActivation`, `claim_touches`, `on_responder_*`, `AnimatedValue` | 3 | **`保留`** | Reactive `is_reduced_motion()` + `drag_release_spring()` (`D` `<=300ms`) |

---

## 3. Component Ledger (`Mochi`)

> Columns: `组件 ID / 导出名 / 使用页 / 变体 / 状态 / 负责人 / 证据 / 结论`
> M4 status: Motion 2.0 HUD alignment and §06 paginator/anchor/image-budget enhancements implemented; headless tests cover behavior & non-reflow, while live Light/Dark & Android visual inspection remain `未验证` until §08.

### 3.1 Public Reader Screens & HUD Primitives (`src/lib.rs`, `src/hud/`)

| 组件 ID | 导出名 | 使用页 / 场景 | 变体 | 状态 | 负责人 | 证据 | 结论 |
|---|---|---|---|---|---|---|---|
| M-S01 | `manga_reader_screen`, `manga_reader_screen_with_hooks`, `MangaReaderHost`, `ReaderImageHooks` | `Mango` / `Matcha` 漫画阅读页 | Scroll / PageFlip (Single, Double, RTL), Fit (`Width`/`Height`/`Best`/`Actual`), Desktop / Mobile | Loading(`B`), Empty, Scroll, PageFlip, Zoomed/Pan, HUD Visible/Hidden | `@mochi-m1` | `src/manga_reader/mod.rs`, `tests/mochi_integration.rs` | 已完成 M4 `O`/`D`/`B` 动效与 §06 取消/后台暂停/Trim 钩子（保留 `manga_reader_screen` 向后兼容） |
| M-S02 | `novel_reader_screen`, `novel_reader_screen_with_hooks`, `NovelReaderHost` | `Mango` / `Matcha` 小说阅读页 | `Slide` / `Cover` / `Fade` / `Scroll`, Single / Double 栏, 5 套 `NovelThemePreset` | Loading, Error, Paginated, Scroll, Flipping(`Slide`/`Cover`/`Fade`), Lightbox, HUD Visible/Hidden | `@mochi-m1` | `src/novel_reader/mod.rs`, `tests/mochi_integration.rs` | 已完成 M4 底栏/灯箱 `O` 动效、§06 标题行高/底部保留区统一及滚动锚点恢复 |
| M-H01 | `hud::reader_top_bar` | 漫画 & 小说阅读器顶部浮层栏 | Desktop (`48pt` + 窗口控制) / Mobile (safe-area + `44pt` 触控) | Hidden, Visible(`O` `200ms`/`-6pt`), Fullscreen (隐藏窗口按钮) | `@mochi-m1` | `src/hud/controls.rs`, `tests/mochi_integration.rs` | 已完成响应式 `is_reduced_motion()` + `O` 淡入（无正文重排） |
| M-H02 | `hud::reader_chapter_picker` | 漫画/小说章节与卷选择浮层 | 顶部触发胶囊 (`30pt` 桌面 / `44pt` 移动) + `280pt` 虚拟列表弹窗 | Closed, Open(`O`), Selected Row(`primary`), Hover, Focus, Scrolling(`list` + `scroll_to_index`) | `@mochi-m1` | `src/hud/chapter_picker.rs`, `tests/mochi_integration.rs` | 已完成 `reader_popover_surface` + `P` (`80/120ms`) 齐平 |
| M-H03 | `hud::reader_status_bar` | HUD 隐藏时的底部状态条 | Desktop (`12pt` 边距) / Mobile (`bottom_corner_horizontal` + `effective_safe_insets().bottom`) | Hidden, Visible (30s 定时刷新时间/电量), Charging(`success`), LowBattery(`<=15%` `destructive`) | `@mochi-m1` | `src/hud/status_bar.rs`, `tests/mochi_integration.rs` | 已完成 `Lifecycle::Background` 暂停 30s 轮询 |
| M-H04 | `hud::reader_window_controls`, `apply_frameless_reader_chrome`, `bind_frameless_reader_chrome` | 阅读器桌面无边框窗口标题栏右侧 | Minimize, Maximize/Restore, Close (移动端自动隐藏) | Normal, Maximized, Hover(`120ms`), Focus (无缩放) | `@mochi-m1` | `src/hud/window_controls.rs`, `tests/mochi_integration.rs` | 已移除窗口键按压缩放并统一 `H` (`120ms`) |
| M-H05 | `hud::reader_segmented_group`, `hud::reader_segmented_item` | 阅读模式、单双栏、单双页、适应方式分段切换 | 紧凑暗色分段 (`24pt` 高, `6pt` 内圆角) | Rest, Hover, Pressed(`0.97` `P`), Selected(`accent`), Focus | `@mochi-m1` | `src/hud/controls.rs`, `tests/mochi_integration.rs` | 已完成 `P` (`80/120ms`) 与 `effective_scale` 对齐 |
| M-H06 | `hud::reader_toggle_switch` | 页间隔、RTL、状态栏、繁简转换开关 | 暗色开关 (`36×20pt` 轨道 / `14pt` 滑块) | Off, On(`primary`), Focus, Hover | `@mochi-m1` | `src/hud/controls.rs`, `tests/mochi_integration.rs` | 已完成 `S` (`180ms`) 滑块/轨道过渡 |
| M-H07 | `hud::reader_icon_button`, `hud::reader_icon_button_reactive_icon` | HUD 翻页、章节前后、设置、全屏、下载、字体步进 | `32×32pt` 桌面(`16pt` 图标) / `44×44pt` 移动(`18pt` 图标); 静态与响应式 SVG | Rest, Hover, Pressed(`0.95` `P`), Disabled(`0.35`), Focus, Tooltip(仅桌面) | `@mochi-m1` | `src/hud/controls.rs`, `tests/mochi_integration.rs` | 已合并共享外壳并用 `P` (`PRESS_ICON_SCALE`) |
| M-H08 | `hud::reader_hint_tooltip`, `hud::reader_styled_popover`, `hud::reader_focus_ring`, `hud::reader_svg_icon`, `hud::reader_dark`, `hud::reader_color` | 阅读器 HUD 基础工具与浮层装饰 | Tooltip (`400ms` 延迟), Popover 封装, `2pt` 外焦点环, SVG 渲染, 暗色锁定器 | Hover Tooltip(`O`), Open/Close Popover(`O`), FocusVisible | `@mochi-m1` | `src/hud/mod.rs` | 已完成 `A04` (`400ms`) 与响应式 `O` (`140ms`/`200ms`) |

### 3.2 Internal Reader Surfaces & Popovers (`src/manga_reader/`, `src/novel_reader/`)

| 组件 ID | 内部符号 | 所属页面 | 变体 | 状态 | 负责人 | 证据 | 结论 |
|---|---|---|---|---|---|---|---|
| M-MR01 | `manga_reader::scroll::scroll_reader_view` | `manga_reader_screen` (Scroll) | 单章节虚拟长条 (`list()`) + 页间隔开关 + 上/下一话头尾按钮 | Image Loading Placeholder, Loaded, NearTop/NearBottom Overscroll (`PanActivation` + `drag_release_spring()`), Chapter Ready | `@mochi-m1` | `src/manga_reader/scroll.rs`, `tests/mochi_integration.rs` | 已完成 `D` 阻尼回弹、可见页优先请求与后台暂停预取 |
| M-MR02 | `manga_reader::pageflip::pageflip_reader_view` | `manga_reader_screen` (PageFlip) | Single / Double (LTR/RTL) + 25%/50%/25% 点击区 + 拖拽平移/滑动翻页 | Single, Spread, Zoomed(`0.5..=3.0`), Dragging/Swiping | `@mochi-m1` | `src/manga_reader/pageflip.rs` | 保留手势与 1:1 跟手平移；待真机视觉复核 |
| M-MR03 | `manga_reader::hud::hud_bottom_pill` & `page_jump_popover` | `manga_reader_screen` HUD 底部胶囊 | 胶囊栏 (`Prev` / `Page Indicator` / `Next` / 可选 `Save Image`) + 页码跳转输入浮层 | Visible(`O` `200ms`/`6pt`), Hidden, Popover Closed/Open, Input Focused(`Number`), Confirm(`primary`) | `@mochi-m1` | `src/manga_reader/hud/{mod,page_jump}.rs`, `tests/mochi_integration.rs` | 已完成响应式 `O` 淡入（无正文重排） |
| M-MR04 | `manga_reader::hud::quick_settings_popover` | `manga_reader_screen` 设置浮层 | `312pt` 暗色浮层 / 移动端半高实时预览抽屉 (`0.48` 屏高 + 轻透遮罩; `ReaderFit` 4 项等宽满铺) | Closed, Open(`O`), Scroll vs PageFlip 条件行(`when`) | `@mochi-m1` | `src/manga_reader/hud/quick_settings.rs`, `tests/mochi_integration.rs` | 已完成半高 `live_preview` 实时预览抽屉、`ReaderFit` 等宽满铺与 `P` 按压态 |
| M-NR01 | `novel_reader::surface::novel_scroll_surface` | `novel_reader_screen` (Scroll) | `scroll()` 连续正文 + 首行两全角缩进 + 插图按钮 | Empty, Scrolling(比例估算页码), Tap Toggle HUD | `@mochi-m1` | `src/novel_reader/surface.rs`, `tests/mochi_integration.rs` | 已完成字号/行高/模式切换后 `scroll_to` 文本锚点恢复 |
| M-NR02 | `novel_reader::surface::novel_paginated_surface` | `novel_reader_screen` (Slide/Cover/Fade) | 3 层合成画布 (`prev_under_snap` / `curr` / `prev_over_snap`), Single / Double 栏中缝分割线 | Static, Slide(`260ms` `N`), Cover(`260ms`), Fade(`220ms`), Touch/Mouse Swipe | `@mochi-m1` | `src/novel_reader/surface.rs`, `tests/mochi_integration.rs` | 已统一 `Heading` 显式行高、`Paragraph` `LineHeight::Multiple` 与 `NAVIGATION_MS` |
| M-NR03 | `novel_reader::hud::{novel_top_hud, novel_bottom_hud, novel_settings_popover}` | `novel_reader_screen` HUD | `reader_top_bar` + `320pt` 排版浮层 / 移动端半高 `0.46` 实时预览双分组抽屉 (`排版`/`更多`，4 项翻页动画等宽满铺) + 底部胶囊 | HUD Visible/Hidden, Popover Closed/Open, Preset Selected(`primary` 边框) | `@mochi-m1` | `src/novel_reader/hud.rs`, `tests/mochi_integration.rs` | 已完成半高 `live_preview` 实时预览双分组抽屉、等宽分段控件与 `O` 进场 |
| M-NR04 | `novel_reader::hud::illustration_lightbox` | `novel_reader_screen` 插图灯箱 | 全屏 `scrim` 遮罩 + `Contain` 原图 (`92%×86%`) + 提示文案 | Closed, Open (`O` `200ms` 淡入，点击或 Esc 关闭) | `@mochi-m1` | `src/novel_reader/hud.rs` | 已完成 `O` 淡入与响应式 `is_reduced_motion()` |

### 3.3 Non-Visual Engine & Utility Modules (`§01` exempt)

| 组件 ID | 导出名 | 职责 | 负责人 | 证据 | 结论 |
|---|---|---|---|---|---|
| M-E01 | `models::*` | 阅读领域枚举与设置结构体 | `@mochi-m1` | `src/models.rs` | `不适用`（纯数据模型） |
| M-E02 | `novel::*`, `novel::converter::to_simplified` | 确定性单/双栏小说分页器、字偏移定位、`opencc-fmmseg` T2S | `@mochi-m1` | `src/novel/{mod,converter}.rs` | `不适用`（见 §5.1–§5.3 精度与锚点审计） |
| M-E03 | `image_cache::*` | `ImageLruCache`、魔数 MIME/扩展名、尺寸解析、Base64 编码与保存文件/目录辅助 | `@mochi-m1` | `src/image_cache.rs` | `不适用`（见 §5.4 缓存/解码预算审计） |
| M-E04 | `i18n::{tr, t, pages_count}` | `assets/locales/*.json` 词典与 `bento_locale()` 绑定 | `@mochi-m1` | `src/i18n.rs` | `不适用`（纯词典查表） |

---

## 4. Per-Screen Motion Inventory

All motion states adhere to Bento Motion 2.0 (`I` 0ms, `P` 80/120ms, `H` 120ms, `G` 150ms, `S` 180ms, `O` 200/140ms, `L` 220ms, `N` 260ms, `X` 300ms, `D` ≤300ms spring, `B` ~1000ms loop) and must remain `未验证` until M4 runtime/visual checks pass in Light & Dark and normal/reduced motion.

| Surface / Screen | Trigger → End State | Motion 2.0 Preset & Mechanics | `reduce_motion()` & Interruption | Keyboard / Back Path | Status |
|---|---|---|---|---|---|
| **Shared HUD Controls (`hud/controls.rs`)** | Button/Segmented/Switch hover, press, focus, toggle | `H` (`120ms` ease-out wash), `P` (`80ms`/`120ms` wash + `0.97`/`0.95` scale; window controls no scale), `S` (`180ms` switch thumb & segmented indicator), `I` (`2pt` `focus_ring`) | `scale = 1.0`, `duration = 0ms` evaluated reactively; pointer-leave/blur/cancel clears transient press | Tab/Shift+Tab focus order, Enter/Space activate, `accessibility_label` on all icon buttons | 未验证 |
| **HUD Tooltips (`hud/mod.rs`)** | Pointer hover / focus → tooltip visible / hidden | `A04`: `400ms` pointer hover-intent delay (instant on keyboard focus) + `O` (`200ms` in / `140ms` out opacity + `0.95→1.0` scale) | Instant show/hide (`0ms`, `scale = 1.0`); pointer exit before `400ms` cancels timer; hidden on mobile | Never steals focus; `Escape` dismisses | 未验证 |
| **Reader Top Bar (`hud_top_bar` / `novel_top_hud`)** | `hud_visible` false ↔ true | `O` (`200ms` ease-out in / `140ms` ease-in out, opacity `0→1` + `≤4–8pt` or pure fade; **never pushes body layout**; replace current `450ms` `FadeInDown` + mount-time `reduce_motion()`) | Reactive `reduce_motion()` → instant show/hide; rapid HUD tap cancels pending hide/exit | Back button exits fullscreen first if active then calls `go_back()`; `f` toggles fullscreen (`F11` is OS-reserved) | 未验证 |
| **Reader Bottom Pill (`hud_bottom_pill` / `novel_bottom_hud`)** | `hud_visible` false ↔ true | `O` (`200ms` in / `140ms` out, opacity + `≤4–8pt` rise/fade; unify `manga_reader` & `novel_reader` so `novel_bottom_hud` also has `O` and never shifts text) | Reactive `reduce_motion()` → instant show/hide; rapid tap redirects cleanly | Prev/Next pill buttons + `tabular_nums` page indicator | 未验证 |
| **Chapter Picker Popover (`reader_chapter_picker`)** | Trigger press → popover open & centered on active chapter; row select → closed | `O` (`200ms` in / `140ms` out from trigger edge) + initial `scroll_to_index(..., 0.5, false)`; rows use `H`/`I` (no enter animation on virtualized `list()` rows) | Instant popover open/close; click-outside or `Escape` closes via `PopoverEvent` & `close_popovers` | `Escape` (`When::Always`) closes popover without exiting reader | 未验证 |
| **Manga Page Jump Popover (`page_jump_popover`)** | Page indicator press → popover open + numeric input auto-focused; Enter/Confirm → jump & close | `O` (`200ms` in / `140ms` out); `scroll_to_index(..., !reduce_motion())` in Scroll mode | Instant show/hide & instant scroll jump when `reduce_motion()`; typing digits blocked from reader shortcuts (`When::Auto`) | `Escape` exits input edit / closes popover cleanly before fullscreen/back; `Enter` submits clamped `1..=total` | 未验证 |
| **Manga Quick Settings & Novel Settings Popovers** | Gear/Type button press → popover open; Scroll/PageFlip or Columns toggle → conditional rows | `O` (`200ms` in / `140ms` out); `L` (`220ms`) or `G` (`150ms`) for conditional `PageGap`/`Layout` row swap; `S` (`180ms`) on segmented & switch controls | Instant show/hide/swap; last-target-wins on rapid theme/mode/stepper clicks | `Escape` or outside press closes popover (`close_popovers`) | 未验证 |
| **Manga Scroll Surface (`scroll_reader_view`)** | Continuous scroll; top/bottom overscroll pull or wheel accumulate → chapter transition / spring back | Virtualized `list()` (zero row enter animation); `D` 1:1 `raw_pull_y` rubber-band damping + `Spring::new(260.0).damping_ratio(0.88)` release (`≤300ms`); ready state `G` (`150ms`) text/border swap | `reduce_motion()` sets `pull = 0.0` immediately (no translate/spring); reverse wheel/drag cancels accumulator immediately; `dynamic` chapter key resets offset | `ArrowUp/Down/Left/Right`, `Space` smooth/instant scroll per `!reduce_motion()`; prev/next chapter buttons reachable | 未验证 |
| **Manga PageFlip Surface (`pageflip_reader_view`)** | Page turn (tap/swipe/wheel/key); Zoom (`0.5..=3.0`) & Pan | Instant or `I` 1:1 drag pan while zoomed; swipe threshold (`dx >= 36pt` or `vx >= 350`) deferred out of `on_responder_release` | `I` 1:1 tracking preserved; `Escape` / `0` resets or navigates; zoom `<= 1.0` resets pan `(0, 0)` | `ArrowLeft/Right/Up/Down`, `Space`, `+/-`, `0`, RTL mirrored | 未验证 |
| **Novel Paginated Surface (`novel_paginated_surface`)** | Page flip in `Slide` / `Cover` / `Fade` / `Scroll` modes | Compositor `AnimatedValue::timing`: `Slide` (`MOTION_BASE_MS` / `N` `260ms` ease-out), `Cover` (`260ms` ease-out + `shadow_lg`), `Fade` (`220ms` ease-out), `Scroll` (`0ms`) | `reduce_motion()` snaps `curr_x=0`, `curr_opacity=1`, clears snapshots immediately; `anim_seq` token cancels stale cleanup when flipping rapidly | `ArrowLeft/Right`, `PageUp/Down`, `Space` (`When::Auto`), Ctrl+Wheel font size | 未验证 |
| **Novel Illustration Lightbox (`illustration_lightbox`)** | Inline illustration tap → full-window scrim + image; tap/Esc → dismiss | Target `O` (`200ms` in / `140ms` out scrim + image opacity; currently instant `when`) | Instant appear/dismiss | `Escape` (`When::Always`) closes lightbox first in priority stack | 未验证 |
| **Loading / Empty / Error States** | Chapter fetch/decode pending or failed | `B` (`animate_spin` on `icons::REFRESH` in `manga_reader`); static icon + localized label for empty/error | `style_when(\|\| !reduce_motion(), \|s\| s.animate_spin())` stops spin immediately when `reduce_motion()` toggles; stops when unmounted | Tap toggles HUD while loading/empty; `Escape` goes back | 未验证 |

---

## 5. §06 Readiness & NSH 0.12.0 Platform Audit Notes

Verified against `Mochi/src/` and NSH `0.12.0` (`nsh-core`, `nsh-engine`):

### 5.1 Fractional Line Height vs. Paginator Precision (`src/novel/mod.rs`, `src/novel_reader/surface.rs`)
- **Current behavior**:
  - `NovelBlock::Paragraph` (`src/novel_reader/surface.rs`) sets `.line_height(LineHeight::Multiple(...))` and `NovelBlock::Heading` sets explicit `.line_height(px(font_size * line_height_mult * 1.25))` matching `paginate_blocks_with_reserve`.
  - `paginate_blocks_with_reserve` uses actual `bottom_reserve` (`show_status_bar`, `is_mobile_platform()`).
- **NSH capability**:
  - `nsh_core::style::LineHeight` supports `LineHeight::Multiple(f32)`, `LineHeight::Points(Points)`, and `LineHeight::Em(f32)`.
  - `nsh_core::element::Text::on_text_layout(&crate::TextGeometry)` gives Rust-only access to the platform text engine's real measured lines/metrics when needed.
- **Note**: Validate fractional `line_height_pct` steps (e.g., `1.35x` / `1.55x` / `1.75x`) against real devices to confirm zero bottom-line clipping.

### 5.2 CJK / T2S Independence & Shaping Locale (`src/novel/converter.rs`, `src/novel/mod.rs`)
- **Current behavior**:
  - `NovelReaderSettings.convert_sc` (`opencc-fmmseg` T2S in `src/novel/converter.rs`) is completely independent of `bento_locale()` (UI language `zh-CN` / `en-US` does not force T2S conversion, and `en-US` UI still converts Traditional novel text when `convert_sc == true`).
- **Shaping locale note**:
  - `AttributedText.locale` is populated globally from `Core`'s `shaping_locale` (derived from `Translations` + `Environment::locale`), keeping UI language, content language, and `convert_sc` decoupled.
  - **OpenType tabular figures (`tnum`)**: `Styled::tabular_nums()` is used on Mochi counters/clocks (`reader_chapter_picker`, `reader_status_bar`, `page_jump_popover`, `quick_settings_popover`, `novel_reader/hud.rs`); retain `text_right` / fixed-width slots (`w(px(46.0))`) as fallback per §00.4.

### 5.3 Text-Anchor Restore After Font-Size / Layout / T2S Change (`src/novel_reader/mod.rs`, `src/novel_reader/surface.rs`)
- **Current behavior**:
  - **Paginated modes (`Slide` / `Cover` / `Fade`)**: `novel_reader_screen` stores `char_offset` in the host and runs an `effect` whenever `pages` updates, restoring `page_idx` via `align_page_for_columns(find_page_for_offset(&list, offset), cols, list.len())`.
  - **`Scroll` mode (`novel_scroll_surface`)**: Restores position via `ElementRef::scroll_to` when `font_size` / `line_height_pct` changes or switching from Paginated → Scroll.
  - **Intra-paragraph `convert_sc` offset drift**: Split paragraphs advance `offset_cursor += take_chars` using post-conversion character counts, so toggling `convert_sc` mid-paragraph on OpenCC phrases whose character count differs from source yields an approximate restore page.

### 5.4 Image Decode, LRU & Prefetch Budget Hooks (`src/image_cache.rs`, `src/manga_reader/`)
- **Current behavior**:
  - `ImageLruCache` (`src/image_cache.rs`) is an amortized O(1) bounded cache keyed by `Arc<str>` (zero heap allocations on `get()` hits and compaction; `BoundedImageCache::get(&str)` / `insert(String, CachedImage)` remain backward-compatible) with `max_entries`, `max_bytes`, and optional `max_decoded_bytes` (estimated RGBA8 footprint).
  - `ReaderImageHooks` coordinates `on_chapter_change`, `prioritize_visible`, `on_prefetch_paused`, and `on_background_trim` across both readers.
- **NSH 0.12.0 note**:
  - Touch `onPress` no longer fires after a view claims touches on movement on Android/iOS (matching desktop), so verify tap vs swipe gestures on `manga_reader/pageflip.rs` and `novel_reader/surface.rs` during device testing.
  - Keep `ImageLruCache` alongside framework image caches and measure disk cache, app `ImageLruCache` bytes + estimated decoded RGBA footprint, and platform texture retention separately on Windows and Android.
