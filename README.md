<div align="center">

<img src="assets/logo.svg" alt="Mochi Logo" width="104" />

# Mochi

**NSH 阅读类桌面应用的共享漫画与小说阅读引擎及沉浸式阅读器 UI 库**

基于 **Rust (Edition 2024) + [NSH](https://github.com/longbridge/nsh) `0.11.0` + [Bento](https://github.com/Summe-rsnow/Bento) `v2.2.2` / Motion `2.1`** 构建，为 [**Mango**](https://github.com/Summe-rsnow/Mango)（本地阅读）与 [**Matcha**](https://github.com/Summe-rsnow/Matcha)（在线阅读）提供统一的阅读核心与交互体验。

<p>
  <a href="https://github.com/Summe-rsnow/Mochi/tags"><img src="https://img.shields.io/github/v/tag/Summe-rsnow/Mochi?style=flat-square&label=Tag&color=f472b6" alt="Latest Tag" /></a>
  <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/NSH-0.11.0-6366f1?style=flat-square" alt="NSH 0.11.0" />
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Android-0ea5e9?style=flat-square" alt="Platform Windows | Android" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-146c2e?style=flat-square" alt="License Apache-2.0" /></a>
</p>

</div>

---

## ✨ 核心模块

| 模块 | 职责 |
|---|---|
| `models` | 跨应用统一阅读领域模型（`FitMode`、`ReadingMode`、`PageLayout`、`ReaderChapterInfo`、`NovelReaderSettings`、`ReaderOrientationLock`、`reader_immersive_status_bar`） |
| `novel` | 确定性小说排版与分页引擎（单栏/双栏、插图独占页、字偏移定位）、5 套护眼主题预设及基于 `opencc-fmmseg` 的纯 Rust 繁转简转换器（`novel::converter`） |
| `image_cache` | 标准有界 L1 缓存封装 `BoundedImageCache`、底层 `ImageLruCache`、本地图片安全加载 `load_local_file_image_src` / `read_local_file_bytes` 与魔数识别 |
| `i18n` | 基于 `assets/locales/*.json` 与 `bento::LocaleCatalog` 的简体中文 / English 阅读器词典，自动跟随 `bento_locale()` 实时切换 |
| `hud` | 沉浸式暗色浮层 HUD 基础控件（联动滑入/滑出双态动效、基于 `nsh_base::sheet()` 的 `reader_adaptive_popover_or_sheet` 底部抽屉、移动端 ≥48dp 触控适配、底部时间/电量状态栏、分段控件、暗色开关与窗口控制按钮） |
| `novel_reader` | 通过 `NovelReaderHost` 适配器接入的沉浸式小说阅读器（跟手拖拽与 `drag_release_spring_with_velocity` 弹簧翻页/回弹、平移/覆盖/淡入淡出/滚动、单双栏、字号/行距/水平与垂直页边距/段间距、触控滑动、可选触感反馈、插图灯箱、快捷键与鼠标侧键返回） |
| `manga_reader` | 通过 `MangaReaderHost` 适配器接入的沉浸式漫画阅读器（滚动长条/跟手弹簧翻页、单双页与 RTL、屏幕方向锁定、缩放与拖拽平移、长按保存原图、触控滑动、可选触感反馈、页码跳转、章节选择、快捷键与鼠标侧键返回） |

---

## 🚀 使用与开发

在下游阅读应用（如 `Mango`、`Matcha`）的 `Cargo.toml` 中按 [Git Tag](https://github.com/Summe-rsnow/Mochi/tags) 引入：

```toml
[dependencies]
bento = { git = "https://github.com/Summe-rsnow/Bento.git", tag = "v2.2.2" }
mochi = { git = "https://github.com/Summe-rsnow/Mochi.git", tag = "v2.2.2" }
```

运行单元测试：

```bash
cargo test
```

> 完整的 Bento 食物家族工具清单与最新版本号，请参阅 [Bento 家族工具集](https://github.com/Summe-rsnow/Bento#-家族工具集)。

---

## 📄 开源协议

[Apache License 2.0](LICENSE)
