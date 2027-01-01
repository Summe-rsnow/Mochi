use std::rc::Rc;
use std::sync::{Arc, Mutex};

use bento::DEFAULT_THEME_JSON;
use bento::motion::set_simulated_reduce_motion;
use bento::shell::desktop_window;
use mochi::hud::{
    apply_frameless_reader_chrome, bind_frameless_reader_chrome, reader_icon_button,
    reader_segmented_group, reader_segmented_group_full, reader_segmented_item,
    reader_segmented_item_fill, reader_status_bar, reader_toggle_switch,
};
use mochi::novel::{NovelBlock, NovelPageMode};
use mochi::{
    ChapterRequestGate, FitMode, MangaReaderHost, NovelReaderHost, NovelReaderSettings, PageLayout,
    ReaderChapterInfo, ReaderImageHooks, ReadingMode, manga_reader_screen,
    manga_reader_screen_with_hooks, novel_reader_screen,
};
use nsh_base::button;
use nsh_core::desktop::{DesktopCommand, WindowFrameStyle};
use nsh_core::element::desktop::current_window;
use nsh_core::element::{
    AnyValue, Children, Component, ImageSrc, NoEvent, PropError, PropSpec, Props, Root, Scope,
    Slot, TsTypes,
};
use nsh_core::platform::{Idiom, Lifecycle, Os};
use nsh_core::prelude::*;
use nsh_core::{Command, MountItem};
use nsh_engine::{EngineConfig, Environment, Size};
use nsh_testing::{Headless, windowed_root_with};

#[derive(Clone)]
struct HarnessProps<T: Clone + Send + Sync + 'static>(Option<T>);

impl<T: Clone + Send + Sync + 'static> PartialEq for HarnessProps<T> {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl<T: Clone + Send + Sync + 'static> Props for HarnessProps<T> {
    fn spec(_: &mut TsTypes) -> Vec<PropSpec> {
        Vec::new()
    }
    fn initial() -> Self {
        Self(None)
    }
    fn set(&mut self, _: &str, _: Option<AnyValue>) -> Result<bool, PropError> {
        Ok(false)
    }
    fn set_slot(&mut self, _: &str, _: Option<Slot>) -> bool {
        false
    }
    fn set_children(&mut self, _: Children) -> bool {
        false
    }
}

#[derive(Default)]
struct TestEventsInner {
    prev_chapter: Mutex<usize>,
    prev_chapter_at_end: Mutex<usize>,
    next_chapter: Mutex<usize>,
    saved_pages: Mutex<Vec<usize>>,
    went_back: Mutex<usize>,
}

#[derive(Clone, Default)]
struct TestEvents(Arc<TestEventsInner>);

#[derive(Clone)]
struct MangaHarnessArgs {
    events: TestEvents,
    initial_mode: ReadingMode,
    initial_page: usize,
    page_count: usize,
}

struct MangaHarness;

impl Component for MangaHarness {
    type Props = HarnessProps<MangaHarnessArgs>;
    type Event = NoEvent;

    fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
        bento::set_bento_locale(bento::BentoLocale::EnUs);
        let args = props.0.expect("MangaHarnessArgs");
        desktop_window("MochiMangaTest", 640.0, 480.0, 48.0, move || {
            let win = current_window();
            let ev = args.events.clone();
            let pages: Vec<String> = (0..args.page_count)
                .map(|i| format!("page-{i}.png"))
                .collect();
            let images_sig = signal(pages);
            let page_sig = signal(args.initial_page);
            let mode_sig = signal(args.initial_mode);
            let layout_sig = signal(PageLayout::Single);
            let fit_sig = signal(FitMode::Width);
            let rtl_sig = signal(false);
            let ch_idx_sig = signal(1usize);
            let hud_sig = signal(true);
            let cp_open = signal(false);
            let qs_open = signal(false);
            let status_bar_sig = signal(true);
            let scroll_gap_sig = signal(true);

            let chapters = vec![
                ReaderChapterInfo {
                    id: "ch1".into(),
                    name: "Chapter 1".into(),
                    page_count: Some(4),
                },
                ReaderChapterInfo {
                    id: "ch2".into(),
                    name: "Chapter 2".into(),
                    page_count: Some(args.page_count as u32),
                },
                ReaderChapterInfo {
                    id: "ch3".into(),
                    name: "Chapter 3".into(),
                    page_count: Some(6),
                },
            ];
            let chs_rc = Rc::new(chapters);

            // Exercise frameless reader chrome toggle on the desktop window.
            let chrome_active = signal(true);
            bind_frameless_reader_chrome(win.clone(), move || chrome_active.get());

            let ev_prev = ev.clone();
            let ev_prev_end = ev.clone();
            let ev_next = ev.clone();
            let ev_save = ev.clone();
            let ev_back = ev;
            let chs_list = Rc::clone(&chs_rc);
            let chs_name = Rc::clone(&chs_rc);

            let host = MangaReaderHost {
                is_active: Rc::new(|| true),
                loading: Rc::new(|| false),
                error: None,
                images: Rc::new(move || images_sig.get()),
                image_src: Rc::new(|_| Some(ImageSrc::from("data:image/png;base64,iVBORw0KGgo="))),
                request_image: Rc::new(|_| {}),
                page: Rc::new(move || page_sig.get()),
                set_page: Rc::new(move |p| page_sig.set(p)),
                prev_page: Rc::new({
                    let ev_p = ev_prev_end.clone();
                    move || {
                        let cur = page_sig.get_untracked();
                        if cur == 0 {
                            *ev_p.0.prev_chapter_at_end.lock().unwrap() += 1;
                        } else {
                            let step = if layout_sig.get_untracked() == PageLayout::Double {
                                2
                            } else {
                                1
                            };
                            page_sig.set(cur.saturating_sub(step));
                        }
                    }
                }),
                next_page: Rc::new({
                    let ev_n = ev_next.clone();
                    move || {
                        let total = images_sig.with_untracked(Vec::len);
                        let cur = page_sig.get_untracked();
                        let step = if layout_sig.get_untracked() == PageLayout::Double {
                            2
                        } else {
                            1
                        };
                        if cur + step >= total {
                            *ev_n.0.next_chapter.lock().unwrap() += 1;
                        } else {
                            page_sig.set(cur + step);
                        }
                    }
                }),
                mode: Rc::new(move || mode_sig.get()),
                set_mode: Rc::new(move |m| mode_sig.set(m)),
                layout: Rc::new(move || layout_sig.get()),
                set_layout: Rc::new(move |l| layout_sig.set(l)),
                fit_mode: Rc::new(move || fit_sig.get()),
                set_fit_mode: Rc::new(move |f| fit_sig.set(f)),
                rtl: Rc::new(move || rtl_sig.get()),
                set_rtl: Rc::new(move |r| rtl_sig.set(r)),
                chapters: Rc::new(move || (*chs_list).clone()),
                chapter_index: Rc::new(move || ch_idx_sig.get()),
                current_chapter_name: Rc::new(move || {
                    chs_name
                        .get(ch_idx_sig.get())
                        .map(|c| c.name.clone())
                        .unwrap_or_default()
                }),
                has_prev_chapter: Rc::new(move || ch_idx_sig.get() > 0),
                has_next_chapter: Rc::new(move || ch_idx_sig.get() + 1 < 3),
                prev_chapter: Rc::new(move || {
                    *ev_prev.0.prev_chapter.lock().unwrap() += 1;
                    ch_idx_sig.set(0);
                }),
                prev_chapter_at_end: Some(Rc::new(move || {
                    *ev_prev_end.0.prev_chapter_at_end.lock().unwrap() += 1;
                })),
                next_chapter: Rc::new(move || {
                    *ev_next.0.next_chapter.lock().unwrap() += 1;
                    ch_idx_sig.set(2);
                }),
                go_to_chapter: Rc::new(move |idx| ch_idx_sig.set(idx)),
                hud_visible: Rc::new(move || hud_sig.get()),
                toggle_hud: Rc::new(move || hud_sig.update(|v| *v = !*v)),
                chapter_picker_open: Rc::new(move || cp_open.get()),
                set_chapter_picker_open: Rc::new(move |v| cp_open.set(v)),
                quick_settings_open: Rc::new(move || qs_open.get()),
                set_quick_settings_open: Rc::new(move |v| qs_open.set(v)),
                close_popovers: Rc::new(move || {
                    let was = cp_open.get_untracked() || qs_open.get_untracked();
                    cp_open.set(false);
                    qs_open.set(false);
                    was
                }),
                go_back: Rc::new(move || {
                    *ev_back.0.went_back.lock().unwrap() += 1;
                    chrome_active.set(false);
                }),
                show_status_bar: Rc::new(move || status_bar_sig.get()),
                set_show_status_bar: Rc::new(move |v| status_bar_sig.set(v)),
                scroll_gap: Rc::new(move || scroll_gap_sig.get()),
                set_scroll_gap: Rc::new(move |v| scroll_gap_sig.set(v)),
                save_image: Some(Rc::new(move |idx| {
                    ev_save.0.saved_pages.lock().unwrap().push(idx);
                })),
            };

            manga_reader_screen(win, host)
        })
    }
}

struct NovelHarness;

impl Component for NovelHarness {
    type Props = HarnessProps<TestEvents>;
    type Event = NoEvent;

    fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
        bento::set_bento_locale(bento::BentoLocale::EnUs);
        let events = props.0.expect("TestEvents");
        let win = current_window();
        let settings = signal(NovelReaderSettings::default());
        let char_offset = signal(0usize);
        let ch_idx = signal(1usize);
        let hud_visible = signal(true);
        let cp_open = signal(false);
        let qs_open = signal(false);
        let show_status_bar = signal(true);

        let chapters = Rc::new(vec![
            ReaderChapterInfo {
                id: "n1".into(),
                name: "序章".into(),
                page_count: None,
            },
            ReaderChapterInfo {
                id: "n2".into(),
                name: "第一章".into(),
                page_count: None,
            },
            ReaderChapterInfo {
                id: "n3".into(),
                name: "第二章".into(),
                page_count: None,
            },
        ]);
        let blocks = Rc::new(vec![
            NovelBlock::Heading {
                text: "異世界轉生".into(),
                char_offset: 0,
            },
            NovelBlock::Paragraph {
                text: "這是一段用於無頭集成測試的小說正文內容。".repeat(30),
                char_offset: 10,
            },
        ]);

        let ev_prev = events.clone();
        let ev_prev_end = events.clone();
        let ev_next = events.clone();
        let ev_back = events;
        let chs_cb = Rc::clone(&chapters);
        let blk_cb = Rc::clone(&blocks);

        let host = NovelReaderHost {
            is_active: Rc::new(|| true),
            loading: Rc::new(|| false),
            error: Rc::new(|| None),
            blocks: Rc::new(move || (*blk_cb).clone()),
            char_offset: Rc::new(move || char_offset.get()),
            set_char_offset: Rc::new(move |off| char_offset.set(off)),
            settings: Rc::new(move || settings.get()),
            set_page_mode: Rc::new(move |m| settings.update(|s| s.page_mode = m)),
            set_theme: Rc::new(move |t| settings.update(|s| s.theme = t)),
            set_font_size: Rc::new(move |v| settings.update(|s| s.font_size = v)),
            set_line_height_pct: Rc::new(move |v| settings.update(|s| s.line_height_pct = v)),
            set_padding: Rc::new(move |v| settings.update(|s| s.padding = v)),
            set_vertical_padding: Rc::new(move |v| settings.update(|s| s.vertical_padding = v)),
            set_paragraph_spacing: Rc::new(move |v| settings.update(|s| s.paragraph_spacing = v)),
            set_columns: Rc::new(move |c| settings.update(|s| s.columns = c)),
            set_convert_sc: Rc::new(move |v| settings.update(|s| s.convert_sc = v)),
            show_status_bar: Rc::new(move || show_status_bar.get()),
            set_show_status_bar: Rc::new(move |v| show_status_bar.set(v)),
            chapters: Rc::new(move || (*chs_cb).clone()),
            chapter_index: Rc::new(move || ch_idx.get()),
            prev_chapter: Rc::new(move || {
                *ev_prev.0.prev_chapter.lock().unwrap() += 1;
                ch_idx.set(0);
            }),
            prev_chapter_at_end: Some(Rc::new(move || {
                *ev_prev_end.0.prev_chapter_at_end.lock().unwrap() += 1;
            })),
            next_chapter: Rc::new(move || {
                *ev_next.0.next_chapter.lock().unwrap() += 1;
                ch_idx.set(2);
            }),
            select_chapter: Rc::new(move |idx, _| ch_idx.set(idx)),
            hud_visible: Rc::new(move || hud_visible.get()),
            toggle_hud: Rc::new(move || hud_visible.update(|v| *v = !*v)),
            chapter_picker_open: Rc::new(move || cp_open.get()),
            set_chapter_picker_open: Rc::new(move |v| cp_open.set(v)),
            quick_settings_open: Rc::new(move || qs_open.get()),
            set_quick_settings_open: Rc::new(move |v| qs_open.set(v)),
            close_popovers: Rc::new(move || {
                let was = cp_open.get_untracked() || qs_open.get_untracked();
                cp_open.set(false);
                qs_open.set(false);
                was
            }),
            go_back: Rc::new(move || *ev_back.0.went_back.lock().unwrap() += 1),
            image_src_for: Rc::new(|_| None),
            request_image: Rc::new(|_| {}),
            on_bind_flip: None,
        };

        novel_reader_screen(win, host)
    }
}

#[derive(Default)]
struct HudStateInner {
    toggled: Mutex<bool>,
    segment: Mutex<usize>,
    icon_clicks: Mutex<usize>,
}

#[derive(Clone, Default)]
struct HudState(Arc<HudStateInner>);

struct HudControlsHarness;

impl Component for HudControlsHarness {
    type Props = HarnessProps<HudState>;
    type Event = NoEvent;

    fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
        let state = props.0.expect("HudState");
        let win = current_window();
        let seg_sig = signal(0usize);
        let sw_sig = signal(false);
        let status_vis = signal(false);

        let s_seg0 = state.clone();
        let s_seg1 = state.clone();
        let s_sw = state.clone();
        let s_btn = state;

        view()
            .w_full()
            .h_full()
            .p_4()
            .gap_3()
            .child(
                reader_segmented_group()
                    .child(reader_segmented_item(
                        move || seg_sig.get() == 0,
                        "OptA",
                        move || {
                            seg_sig.set(0);
                            *s_seg0.0.segment.lock().unwrap() = 0;
                        },
                    ))
                    .child(reader_segmented_item(
                        move || seg_sig.get() == 1,
                        "OptB",
                        move || {
                            seg_sig.set(1);
                            *s_seg1.0.segment.lock().unwrap() = 1;
                        },
                    )),
            )
            .child(reader_toggle_switch(
                move || sw_sig.get(),
                "SwitchLabel",
                move |v| {
                    sw_sig.set(v);
                    *s_sw.0.toggled.lock().unwrap() = v;
                    status_vis.set(v);
                },
            ))
            .child(reader_icon_button(
                bento::ui::icons::CHECK,
                "ConfirmAction",
                || "ConfirmAction",
                || false,
                move || *s_btn.0.icon_clicks.lock().unwrap() += 1,
            ))
            .child(
                button()
                    .on_press(move || apply_frameless_reader_chrome(&win, true))
                    .child(text("ApplyChrome")),
            )
            .child(reader_status_bar(
                Rc::new(|| true),
                Rc::new(move || status_vis.get()),
                Rc::new(|| "StatusLeft".to_owned()),
                Rc::new(|| nsh_base::theme().foreground),
            ))
    }
}

fn desktop_config(root: Root) -> EngineConfig {
    let (tokens, _) = nsh_base::registry()
        .tokens(Some(DEFAULT_THEME_JSON))
        .expect("bento default theme")
        .expect("valid theme json");
    let env = Environment {
        os: Os::Windows,
        idiom: Idiom::Desktop,
        reduce_motion: true,
        window: Size::new(px(1080.0), px(720.0)),
        ..Default::default()
    };
    EngineConfig {
        viewport: Size::new(px(1080.0), px(720.0)),
        environment: env,
        ..EngineConfig::new(root.tokens(tokens))
    }
}

#[test]
fn manga_reader_headless_flow_covers_page_jump_quick_settings_save_and_prev_chapter_at_end()
-> Result<(), String> {
    let events = TestEvents::default();
    let ev_check = events.clone();
    let root = Root::new::<MangaHarness>(move || {
        HarnessProps(Some(MangaHarnessArgs {
            events: events.clone(),
            initial_mode: ReadingMode::PageFlip,
            initial_page: 0,
            page_count: 4,
        }))
    });

    let frame_styles: Arc<Mutex<Vec<Option<WindowFrameStyle>>>> = Arc::new(Mutex::new(Vec::new()));
    let frame_obs = Arc::clone(&frame_styles);

    let mut app = Headless::start(desktop_config(root)).map_err(|e| e.to_string())?;
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: Command::Desktop(cmd),
                ..
            } = item
                && let DesktopCommand::SetAttributes(attrs) = cmd.as_ref()
            {
                frame_obs.lock().unwrap().push(attrs.frame);
            }
        }
    });

    app.wait_for("id:reader-hud-top")?;
    app.wait_for("id:reader-hud-bottom")?;
    app.wait_for("1 / 4")?;

    // At page 0 in PageFlip mode, pressing Prev invokes prev_chapter_at_end (NOT prev_chapter).
    app.press("label:Prev")?;
    assert_eq!(*ev_check.0.prev_chapter_at_end.lock().unwrap(), 1);
    assert_eq!(*ev_check.0.prev_chapter.lock().unwrap(), 0);

    // Top HUD Previous chapter button invokes prev_chapter directly.
    app.press("label:Previous chapter")?;
    assert_eq!(*ev_check.0.prev_chapter.lock().unwrap(), 1);

    // Page jump popover jumps to page 3 ("3 / 4").
    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-popup")?;
    app.type_text("id:reader-page-jump-input", "3")?;
    app.press("id:reader-page-jump-confirm")?;
    app.wait_for("3 / 4")?;

    // Save current page invokes save_image with 0-based index 2.
    app.press("label:Save Image")?;
    assert_eq!(*ev_check.0.saved_pages.lock().unwrap(), vec![2]);

    // Quick settings switches to Double layout ("3-4 / 4") and Scroll mode.
    app.press("label:Reader Settings")?;
    app.wait_for("id:reader-quick-settings-popup")?;
    app.press("Double")?;
    app.wait_for("3-4 / 4")?;

    app.press("Scroll")?;
    app.wait_for("Page Gap")?;

    // Going back restores normal desktop window chrome.
    app.press("label:Back")?;
    assert_eq!(*ev_check.0.went_back.lock().unwrap(), 1);
    let recorded = frame_styles.lock().unwrap();
    assert!(
        recorded.contains(&Some(WindowFrameStyle::Default)),
        "expected WindowFrameStyle::Default when leaving reader, got {recorded:?}"
    );
    Ok(())
}

#[test]
fn novel_reader_headless_flow_covers_prev_chapter_at_end_conversion_and_chapters()
-> Result<(), String> {
    let events = TestEvents::default();
    let ev_check = events.clone();
    let root = windowed_root_with::<NovelHarness>(move || HarnessProps(Some(events.clone())));
    let mut app = Headless::start(desktop_config(root)).map_err(|e| e.to_string())?;

    app.wait_for("id:reader-hud-top")?;
    app.wait_for("第一章")?;
    app.wait_for("異世界轉生")?;

    // Turning backward on page 0 invokes prev_chapter_at_end.
    app.press("label:Prev")?;
    assert_eq!(*ev_check.0.prev_chapter_at_end.lock().unwrap(), 1);
    assert_eq!(*ev_check.0.prev_chapter.lock().unwrap(), 0);

    // Open typography settings (default Typography tab), confirm desktop popover stays open (no double-toggle), switch to More tab, and enable Trad -> Simp conversion.
    app.press("label:Reader Settings")?;
    app.wait_for("id:novel-quick-settings-popup")?;
    app.wait_for("Typography")?;
    app.wait_for("Theme")?;
    app.press("More")?;
    app.wait_for("Trad → Simp")?;
    app.press("label:Trad → Simp")?;
    app.wait_for("异世界转生")?;
    app.press("label:Reader Settings")?;
    app.wait_for_gone(
        "id:novel-quick-settings-popup",
        std::time::Duration::from_secs(2),
    )?;

    // Open chapter picker and jump to Chapter 2 ("第二章").
    app.press("label:Chapters")?;
    app.wait_for("id:reader-chapter-picker-popup")?;
    app.press("第二章")?;
    app.wait_for("第二章")?;
    Ok(())
}

#[test]
fn hud_controls_headless_interactions() -> Result<(), String> {
    let state = HudState::default();
    let st_chk = state.clone();

    let root = windowed_root_with::<HudControlsHarness>(move || HarnessProps(Some(state.clone())));
    let mut app = Headless::start(desktop_config(root)).map_err(|e| e.to_string())?;

    app.wait_for("OptA")?;
    app.press("OptB")?;
    assert_eq!(*st_chk.0.segment.lock().unwrap(), 1);

    app.press("label:SwitchLabel")?;
    assert!(*st_chk.0.toggled.lock().unwrap());
    app.wait_for("id:reader-status-bar")?;
    app.wait_for("StatusLeft")?;

    app.press("label:ConfirmAction")?;
    assert_eq!(*st_chk.0.icon_clicks.lock().unwrap(), 1);
    Ok(())
}

#[derive(Default)]
struct HookEventsInner {
    chapters: Mutex<Vec<usize>>,
    prioritized: Mutex<Vec<Vec<usize>>>,
    prefetch_paused: Mutex<Vec<bool>>,
    trims: Mutex<usize>,
    requests: Mutex<Vec<String>>,
}

#[derive(Clone, Default)]
struct HookEvents(Arc<HookEventsInner>);

struct MangaHooksHarness;

impl Component for MangaHooksHarness {
    type Props = HarnessProps<HookEvents>;
    type Event = NoEvent;

    fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
        bento::set_bento_locale(bento::BentoLocale::EnUs);
        let events = props.0.expect("HookEvents");
        let gate = ChapterRequestGate::new();
        desktop_window("MochiHooksTest", 640.0, 480.0, 48.0, move || {
            let win = current_window();
            let ev = events.clone();
            let gate_ch = gate.clone();
            let pages: Vec<String> = (0..10).map(|i| format!("page-{i}.png")).collect();
            let images_sig = signal(pages);
            let page_sig = signal(0usize);
            let mode_sig = signal(ReadingMode::Scroll);
            let layout_sig = signal(PageLayout::Single);
            let fit_sig = signal(FitMode::Width);
            let rtl_sig = signal(false);
            let ch_idx_sig = signal(1usize);
            let hud_sig = signal(true);
            let cp_open = signal(false);
            let qs_open = signal(false);
            let sb_sig = signal(true);
            let gap_sig = signal(true);
            let chapters = Rc::new(vec![
                ReaderChapterInfo {
                    id: "c1".into(),
                    name: "Ch 1".into(),
                    page_count: Some(10),
                },
                ReaderChapterInfo {
                    id: "c2".into(),
                    name: "Ch 2".into(),
                    page_count: Some(10),
                },
                ReaderChapterInfo {
                    id: "c3".into(),
                    name: "Ch 3".into(),
                    page_count: Some(10),
                },
            ]);
            let chs_name = Rc::clone(&chapters);
            let ev_req = ev.clone();
            let host = MangaReaderHost {
                is_active: Rc::new(|| true),
                loading: Rc::new(|| false),
                error: None,
                images: Rc::new(move || images_sig.get()),
                image_src: Rc::new(|_| Some(ImageSrc::from("data:image/png;base64,iVBORw0KGgo="))),
                request_image: Rc::new(move |path| {
                    ev_req.0.requests.lock().unwrap().push(path.to_owned());
                }),
                page: Rc::new(move || page_sig.get()),
                set_page: Rc::new(move |p| page_sig.set(p)),
                prev_page: Rc::new(|| {}),
                next_page: Rc::new(|| {}),
                mode: Rc::new(move || mode_sig.get()),
                set_mode: Rc::new(move |m| mode_sig.set(m)),
                layout: Rc::new(move || layout_sig.get()),
                set_layout: Rc::new(move |l| layout_sig.set(l)),
                fit_mode: Rc::new(move || fit_sig.get()),
                set_fit_mode: Rc::new(move |f| fit_sig.set(f)),
                rtl: Rc::new(move || rtl_sig.get()),
                set_rtl: Rc::new(move |r| rtl_sig.set(r)),
                chapters: Rc::new(move || (*chapters).clone()),
                chapter_index: Rc::new(move || ch_idx_sig.get()),
                current_chapter_name: Rc::new(move || {
                    chs_name
                        .get(ch_idx_sig.get())
                        .map(|c| c.name.clone())
                        .unwrap_or_default()
                }),
                has_prev_chapter: Rc::new(move || ch_idx_sig.get() > 0),
                has_next_chapter: Rc::new(move || ch_idx_sig.get() + 1 < 3),
                prev_chapter: Rc::new(move || ch_idx_sig.set(0)),
                prev_chapter_at_end: None,
                next_chapter: Rc::new(move || ch_idx_sig.set(2)),
                go_to_chapter: Rc::new(move |idx| ch_idx_sig.set(idx)),
                hud_visible: Rc::new(move || hud_sig.get()),
                toggle_hud: Rc::new(move || hud_sig.update(|v| *v = !*v)),
                chapter_picker_open: Rc::new(move || cp_open.get()),
                set_chapter_picker_open: Rc::new(move |v| cp_open.set(v)),
                quick_settings_open: Rc::new(move || qs_open.get()),
                set_quick_settings_open: Rc::new(move |v| qs_open.set(v)),
                close_popovers: Rc::new(|| false),
                go_back: Rc::new(|| {}),
                show_status_bar: Rc::new(move || sb_sig.get()),
                set_show_status_bar: Rc::new(move |v| sb_sig.set(v)),
                scroll_gap: Rc::new(move || gap_sig.get()),
                set_scroll_gap: Rc::new(move |v| gap_sig.set(v)),
                save_image: None,
            };

            let ev_ch = ev.clone();
            let ev_pr = ev.clone();
            let ev_pa = ev.clone();
            let ev_tr = ev;
            let hooks = ReaderImageHooks {
                on_chapter_change: Some(Rc::new(move |idx| {
                    let _ = gate_ch.advance();
                    ev_ch.0.chapters.lock().unwrap().push(idx);
                })),
                prioritize_visible: Some(Rc::new(move |vis| {
                    ev_pr.0.prioritized.lock().unwrap().push(vis.to_vec());
                })),
                on_prefetch_paused: Some(Rc::new(move |paused| {
                    ev_pa.0.prefetch_paused.lock().unwrap().push(paused);
                })),
                on_background_trim: Some(Rc::new(move || {
                    *ev_tr.0.trims.lock().unwrap() += 1;
                })),
                ..Default::default()
            };
            manga_reader_screen_with_hooks(win, host, hooks)
        })
    }
}

#[derive(Default)]
struct AnchorProbeInner {
    last_offset: Mutex<usize>,
}

#[derive(Clone, Default)]
struct AnchorProbe(Arc<AnchorProbeInner>);

struct NovelAnchorHarness;

impl Component for NovelAnchorHarness {
    type Props = HarnessProps<AnchorProbe>;
    type Event = NoEvent;

    fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
        bento::set_bento_locale(bento::BentoLocale::EnUs);
        let probe = props.0.expect("AnchorProbe");
        let win = current_window();
        let settings = signal(NovelReaderSettings {
            font_size: 18,
            line_height_pct: 155,
            ..NovelReaderSettings::default()
        });
        let char_offset = signal(0usize);
        let hud_visible = signal(true);
        let cp_open = signal(false);
        let qs_open = signal(false);
        let show_status_bar = signal(true);

        let mut blocks_vec = vec![NovelBlock::Heading {
            text: "第一章 测试长章".into(),
            char_offset: 0,
        }];
        let mut cursor = 10usize;
        for i in 0..8 {
            let txt = format!(
                "第{}段：{}",
                i + 1,
                "这是用于测试小数行高与字号变化后锚点恢复的小说正文。".repeat(6)
            );
            let len = txt.chars().count();
            blocks_vec.push(NovelBlock::Paragraph {
                text: txt,
                char_offset: cursor,
            });
            cursor += len;
        }
        let blocks = Rc::new(blocks_vec);
        let chapters = Rc::new(vec![ReaderChapterInfo {
            id: "n1".into(),
            name: "第一章".into(),
            page_count: None,
        }]);

        let probe_set = probe.clone();
        let host = NovelReaderHost {
            is_active: Rc::new(|| true),
            loading: Rc::new(|| false),
            error: Rc::new(|| None),
            blocks: Rc::new(move || (*blocks).clone()),
            char_offset: Rc::new(move || char_offset.get()),
            set_char_offset: Rc::new(move |off| {
                char_offset.set(off);
                *probe_set.0.last_offset.lock().unwrap() = off;
            }),
            settings: Rc::new(move || settings.get()),
            set_page_mode: Rc::new(move |m| settings.update(|s| s.page_mode = m)),
            set_theme: Rc::new(move |t| settings.update(|s| s.theme = t)),
            set_font_size: Rc::new(move |v| settings.update(|s| s.font_size = v)),
            set_line_height_pct: Rc::new(move |v| settings.update(|s| s.line_height_pct = v)),
            set_padding: Rc::new(move |v| settings.update(|s| s.padding = v)),
            set_vertical_padding: Rc::new(move |v| settings.update(|s| s.vertical_padding = v)),
            set_paragraph_spacing: Rc::new(move |v| settings.update(|s| s.paragraph_spacing = v)),
            set_columns: Rc::new(move |c| settings.update(|s| s.columns = c)),
            set_convert_sc: Rc::new(move |v| settings.update(|s| s.convert_sc = v)),
            show_status_bar: Rc::new(move || show_status_bar.get()),
            set_show_status_bar: Rc::new(move |v| show_status_bar.set(v)),
            chapters: Rc::new(move || (*chapters).clone()),
            chapter_index: Rc::new(|| 0),
            prev_chapter: Rc::new(|| {}),
            prev_chapter_at_end: None,
            next_chapter: Rc::new(|| {}),
            select_chapter: Rc::new(|_, _| {}),
            hud_visible: Rc::new(move || hud_visible.get()),
            toggle_hud: Rc::new(move || hud_visible.update(|v| *v = !*v)),
            chapter_picker_open: Rc::new(move || cp_open.get()),
            set_chapter_picker_open: Rc::new(move |v| cp_open.set(v)),
            quick_settings_open: Rc::new(move || qs_open.get()),
            set_quick_settings_open: Rc::new(move |v| qs_open.set(v)),
            close_popovers: Rc::new(|| false),
            go_back: Rc::new(|| {}),
            image_src_for: Rc::new(|_| None),
            request_image: Rc::new(|_| {}),
            on_bind_flip: None,
        };

        view()
            .flex_1()
            .w_full()
            .h_full()
            .child(novel_reader_screen(win, host))
            .child(
                view()
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .z_index(40)
                    .flex_row()
                    .gap_1()
                    .child(
                        button()
                            .test_id("test-font-26-lh-185")
                            .on_press(move || {
                                settings.update(|s| {
                                    s.font_size = 26;
                                    s.line_height_pct = 185;
                                });
                            })
                            .child(text("Font26")),
                    )
                    .child(
                        button()
                            .test_id("test-font-22-scroll")
                            .on_press(move || {
                                settings.update(|s| {
                                    s.page_mode = NovelPageMode::Scroll;
                                    s.font_size = 22;
                                });
                            })
                            .child(text("Scroll22")),
                    ),
            )
    }
}

#[test]
fn manga_hud_non_reflow_and_reactive_reduce_motion() -> Result<(), String> {
    set_simulated_reduce_motion(false);
    let events = TestEvents::default();
    let root = Root::new::<MangaHarness>(move || {
        HarnessProps(Some(MangaHarnessArgs {
            events: events.clone(),
            initial_mode: ReadingMode::PageFlip,
            initial_page: 0,
            page_count: 4,
        }))
    });

    let mut cfg = desktop_config(root);
    cfg.environment.reduce_motion = false;
    let mut app = Headless::start(cfg.clone()).map_err(|e| e.to_string())?;

    app.wait_for("id:reader-hud-top")?;
    app.wait_for("id:reader-hud-bottom")?;
    let body_with_hud = app.screen().layout("id:reader-manga-body")?;

    // Toggle HUD off -> status bar appears, and reader body bounds remain 100% unchanged (0 reflow).
    app.press("id:reader-tap-toggle-hud")?;
    app.wait_for("id:reader-status-bar")?;
    let body_without_hud = app.screen().layout("id:reader-manga-body")?;
    assert_eq!(body_with_hud, body_without_hud);

    // Enable reactive reduced motion at runtime and re-open HUD -> opacity reaches 1.0 immediately.
    set_simulated_reduce_motion(true);
    app.press("id:reader-tap-toggle-hud")?;
    app.wait_for("id:reader-hud-top")?;
    app.wait_for("id:reader-hud-bottom")?;
    let top_style = app.screen().view_style("id:reader-hud-top")?;
    let bot_style = app.screen().view_style("id:reader-hud-bottom")?;
    assert_eq!(top_style.map(|s| s.opacity), Some(1.0));
    assert_eq!(bot_style.map(|s| s.opacity), Some(1.0));

    set_simulated_reduce_motion(false);
    let _ = cfg;
    Ok(())
}

#[test]
fn novel_decimal_line_height_and_text_anchor_restore() -> Result<(), String> {
    let probe = AnchorProbe::default();
    let probe_chk = probe.clone();
    let root = windowed_root_with::<NovelAnchorHarness>(move || HarnessProps(Some(probe.clone())));
    let mut app = Headless::start(desktop_config(root)).map_err(|e| e.to_string())?;

    app.wait_for("id:novel-reader-canvas")?;
    app.wait_for("id:novel-hud-bottom")?;
    let initial_layout = app.screen().layout("id:novel-reader-canvas")?;

    // Turn forward 2 pages so char_offset advances into the chapter.
    app.press("label:Next")?;
    app.press("label:Next")?;
    let anchor_before = *probe_chk.0.last_offset.lock().unwrap();
    assert!(
        anchor_before > 0,
        "expected char_offset > 0 after turning pages"
    );

    // Change font_size=26 & decimal line_height=185 (1.85x): anchor stays preserved, canvas layout unchanged.
    app.press("id:test-font-26-lh-185")?;
    let after_resize_layout = app.screen().layout("id:novel-reader-canvas")?;
    assert_eq!(initial_layout, after_resize_layout);
    let anchor_after_font = *probe_chk.0.last_offset.lock().unwrap();
    assert_eq!(anchor_after_font, anchor_before);

    // Switch to Scroll mode and adjust font size -> scroll restore does not clobber char_offset.
    app.press("id:test-font-22-scroll")?;
    let anchor_after_scroll = *probe_chk.0.last_offset.lock().unwrap();
    assert!(anchor_after_scroll >= anchor_before);
    Ok(())
}

#[test]
fn manga_scroll_chapter_switch_cancels_requests_and_background_pauses_prefetch()
-> Result<(), String> {
    let events = HookEvents::default();
    let ev_chk = events.clone();
    let root = Root::new::<MangaHooksHarness>(move || HarnessProps(Some(events.clone())));
    let mut app = Headless::start(desktop_config(root)).map_err(|e| e.to_string())?;

    app.wait_for("id:reader-hud-top")?;
    assert!(
        !ev_chk.0.chapters.lock().unwrap().contains(&1),
        "on_chapter_change must not fire redundantly on initial mount"
    );
    assert!(
        !ev_chk.0.requests.lock().unwrap().is_empty(),
        "expected initial visible page requests in Scroll mode"
    );

    // Chapter switch notifies on_chapter_change(2) so stale ch1 work can cancel.
    app.press("id:reader-hud-top >> label:Next chapter")?;
    assert!(ev_chk.0.chapters.lock().unwrap().contains(&2));

    // Entering Lifecycle::Background pauses prefetch and triggers background cache trim.
    app.set_environment("background", |env| env.lifecycle = Lifecycle::Background)?;
    assert!(
        ev_chk.0.prefetch_paused.lock().unwrap().contains(&true),
        "expected prefetch_paused(true) on Lifecycle::Background"
    );
    assert_eq!(*ev_chk.0.trims.lock().unwrap(), 1);

    // Returning to Lifecycle::Active unpauses prefetch.
    app.set_environment("active", |env| env.lifecycle = Lifecycle::Active)?;
    assert_eq!(
        ev_chk.0.prefetch_paused.lock().unwrap().last(),
        Some(&false)
    );
    Ok(())
}

#[test]
fn mobile_reader_bottom_sheets_and_orientation_lock() -> Result<(), String> {
    let (tokens, _) = nsh_base::registry()
        .tokens(Some(DEFAULT_THEME_JSON))
        .expect("bento default theme")
        .expect("valid theme json");
    let env = Environment {
        os: Os::Android,
        idiom: Idiom::Phone,
        reduce_motion: true,
        window: Size::new(px(390.0), px(844.0)),
        ..Default::default()
    };

    let events = TestEvents::default();
    let root = Root::new::<MangaHarness>(move || {
        HarnessProps(Some(MangaHarnessArgs {
            events: events.clone(),
            initial_mode: ReadingMode::PageFlip,
            initial_page: 0,
            page_count: 3,
        }))
    });
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(px(390.0), px(844.0)),
        environment: env,
        ..EngineConfig::new(root.tokens(tokens))
    })
    .map_err(|e| e.to_string())?;

    app.wait_for("id:reader-hud-top")?;
    let top_bar_bounds = app
        .screen()
        .layout("id:reader-hud-top")?
        .expect("reader-hud-top layout")
        .bounds;
    let ch_btn_bounds = app
        .screen()
        .layout("id:reader-hud-top >> label:Chapters")?
        .expect("chapters trigger layout")
        .bounds;
    let top_gap = ch_btn_bounds.origin.y.0 - top_bar_bounds.origin.y.0;
    let bottom_gap = (top_bar_bounds.origin.y.0 + top_bar_bounds.size.height.0)
        - (ch_btn_bounds.origin.y.0 + ch_btn_bounds.size.height.0);
    assert!(
        top_gap >= 6.0 && bottom_gap >= 6.0,
        "expected >= 6pt vertical clearance around mobile chapter pill, got top={top_gap}, bottom={bottom_gap}"
    );

    // Open chapter picker bottom sheet and verify row pill stays inset symmetrically from sheet edges.
    app.press("id:reader-hud-top >> label:Chapters")?;
    app.wait_for("id:reader-chapter-picker-popup")?;
    let popup_bounds = app
        .screen()
        .layout("id:reader-chapter-picker-popup")?
        .expect("reader-chapter-picker-popup layout")
        .bounds;
    let ch2_bounds = app
        .screen()
        .layout("id:reader-chapter-picker-popup >> label:Chapter 2")?
        .expect("chapter 2 row layout")
        .bounds;
    let left_inset = ch2_bounds.origin.x.0 - popup_bounds.origin.x.0;
    let right_inset = (popup_bounds.origin.x.0 + popup_bounds.size.width.0)
        - (ch2_bounds.origin.x.0 + ch2_bounds.size.width.0);
    assert!(
        left_inset >= 16.0 && right_inset >= 16.0,
        "expected >= 16pt horizontal inset inside edge-to-edge mobile chapter picker, got left={left_inset}, right={right_inset}"
    );
    app.press("id:reader-chapter-picker-popup >> label:Chapter 3")?;
    app.wait_for("Chapter 3")?;

    // Reopen chapter picker and verify the explicit header Close button dismisses it cleanly
    // (swipe-to-dismiss is disabled on the chapter picker to prevent scroll mis-operations).
    app.press("id:reader-hud-top >> label:Chapters")?;
    app.wait_for("id:reader-chapter-picker-popup")?;
    app.press("label:Close")?;
    app.wait_for_gone(
        "id:reader-chapter-picker-popup",
        std::time::Duration::from_secs(2),
    )?;

    // Open Quick Settings mobile bottom_sheet via the 48dp trigger button.
    app.press("id:reader-hud-top >> label:Reader Settings")?;
    app.wait_for("id:reader-quick-settings-popup")?;
    // Mobile quick settings exposes 3-state orientation lock selector ("Auto" / "Portrait" / "Landscape").
    app.wait_for("Orientation")?;
    app.wait_for("Portrait")?;
    app.wait_for("Landscape")?;
    app.press("Landscape")?;
    Ok(())
}

#[test]
fn reader_segmented_groups_hug_or_equal_fill_correctly() -> Result<(), String> {
    #[component]
    fn SegmentedLayoutApp() -> impl IntoElement {
        view()
            .w(px(380.0))
            .gap_3()
            .child(
                reader_segmented_group()
                    .test_id("hug-group")
                    .child(reader_segmented_item(|| true, "A", || {}))
                    .child(reader_segmented_item(|| false, "B", || {})),
            )
            .child(
                reader_segmented_group_full()
                    .test_id("fill-group")
                    .child(reader_segmented_item_fill(|| true, "Slide", || {}))
                    .child(reader_segmented_item_fill(|| false, "Cover", || {}))
                    .child(reader_segmented_item_fill(|| false, "Fade", || {}))
                    .child(reader_segmented_item_fill(|| false, "Scroll", || {})),
            )
    }

    let tokens = nsh_base::tokens_of(Some(DEFAULT_THEME_JSON)).expect("tokens");
    let mut cfg = EngineConfig::new(Root::of::<SegmentedLayoutApp>().tokens(tokens));
    cfg.viewport = Size::new(Points(400.0), Points(300.0));
    cfg.environment.os = Os::Android;
    cfg.environment.idiom = Idiom::Phone;
    let mut app = Headless::start(cfg).map_err(|e| e.to_string())?;
    app.wait_for("Slide")?;

    let hug = app
        .screen()
        .layout("id:hug-group")?
        .expect("hug-group bounds")
        .bounds;
    assert!(
        hug.size.width.0 < 150.0,
        "reader_segmented_group stretched to {} inside 380px column",
        hug.size.width.0
    );

    let fill = app
        .screen()
        .layout("id:fill-group")?
        .expect("fill-group bounds")
        .bounds;
    assert!(
        (fill.size.width.0 - 380.0).abs() <= 2.0,
        "reader_segmented_group_full should fill 380px, got {}",
        fill.size.width.0
    );
    let mut centers = Vec::new();
    for label in ["Slide", "Cover", "Fade", "Scroll"] {
        let b = app.screen().layout(label)?.expect("segment bounds").bounds;
        centers.push(b.origin.x.0 + b.size.width.0 * 0.5);
    }
    let steps: Vec<f32> = centers.windows(2).map(|w| w[1] - w[0]).collect();
    for step in &steps {
        assert!(
            (*step - 94.0).abs() <= 4.0,
            "reader_segmented_item_fill centers should be evenly spaced across 380px (~94px apart), got centers={centers:?}, steps={steps:?}"
        );
    }
    Ok(())
}

#[test]
fn manga_reader_renders_error_message_when_host_reports_error() -> Result<(), String> {
    struct MangaErrorHarness;
    impl Component for MangaErrorHarness {
        type Props = ();
        type Event = NoEvent;

        fn view(_: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
            bento::set_bento_locale(bento::BentoLocale::EnUs);
            desktop_window("MochiErrorTest", 640.0, 480.0, 48.0, || {
                let win = current_window();
                let hud = signal(true);
                let host = MangaReaderHost {
                    is_active: Rc::new(|| true),
                    loading: Rc::new(|| false),
                    error: Some(Rc::new(|| Some("Failed to load chapter".to_owned()))),
                    images: Rc::new(Vec::new),
                    image_src: Rc::new(|_| None),
                    request_image: Rc::new(|_| {}),
                    page: Rc::new(|| 0),
                    set_page: Rc::new(|_| {}),
                    prev_page: Rc::new(|| {}),
                    next_page: Rc::new(|| {}),
                    mode: Rc::new(|| ReadingMode::Scroll),
                    set_mode: Rc::new(|_| {}),
                    layout: Rc::new(|| PageLayout::Single),
                    set_layout: Rc::new(|_| {}),
                    fit_mode: Rc::new(|| FitMode::Width),
                    set_fit_mode: Rc::new(|_| {}),
                    rtl: Rc::new(|| false),
                    set_rtl: Rc::new(|_| {}),
                    chapters: Rc::new(Vec::new),
                    chapter_index: Rc::new(|| 0),
                    current_chapter_name: Rc::new(|| "Ch 1".to_owned()),
                    has_prev_chapter: Rc::new(|| false),
                    has_next_chapter: Rc::new(|| false),
                    prev_chapter: Rc::new(|| {}),
                    prev_chapter_at_end: None,
                    next_chapter: Rc::new(|| {}),
                    go_to_chapter: Rc::new(|_| {}),
                    hud_visible: Rc::new(move || hud.get()),
                    toggle_hud: Rc::new(move || hud.update(|v| *v = !*v)),
                    chapter_picker_open: Rc::new(|| false),
                    set_chapter_picker_open: Rc::new(|_| {}),
                    quick_settings_open: Rc::new(|| false),
                    set_quick_settings_open: Rc::new(|_| {}),
                    close_popovers: Rc::new(|| false),
                    go_back: Rc::new(|| {}),
                    show_status_bar: Rc::new(|| false),
                    set_show_status_bar: Rc::new(|_| {}),
                    scroll_gap: Rc::new(|| false),
                    set_scroll_gap: Rc::new(|_| {}),
                    save_image: None,
                };
                manga_reader_screen(win, host)
            })
        }
    }

    let mut app = Headless::start(desktop_config(Root::of::<MangaErrorHarness>()))
        .map_err(|e| e.to_string())?;
    app.wait_for("id:reader-manga-error")?;
    app.wait_for("Failed to load chapter")?;
    Ok(())
}

#[test]
fn novel_reader_on_bind_flip_binds_flips_and_clears_on_unmount() -> Result<(), String> {
    use std::cell::RefCell;

    #[derive(Clone, Default)]
    struct FlipProbe(Arc<Mutex<Vec<bool>>>);

    struct FlipBindHarness;
    impl Component for FlipBindHarness {
        type Props = HarnessProps<FlipProbe>;
        type Event = NoEvent;

        fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
            let probe = props.0.expect("FlipProbe");
            let mounted = signal(true);
            let char_offset = signal(0usize);
            type FlipSlot = Rc<RefCell<Option<Rc<dyn Fn(i32)>>>>;
            let bound_cb: FlipSlot = Rc::new(RefCell::new(None));
            let bound_for_btn = Rc::clone(&bound_cb);
            let probe_bind = probe.clone();
            let blocks = Rc::new(vec![NovelBlock::Paragraph {
                text: "这是一段用于测试外部翻页回调的长段落。".repeat(120),
                char_offset: 0,
            }]);
            let chapters = Rc::new(vec![ReaderChapterInfo {
                id: "c1".into(),
                name: "Ch 1".into(),
                page_count: None,
            }]);

            view()
                .w_full()
                .h_full()
                .child(when(
                    move || mounted.get(),
                    move || {
                        let win = current_window();
                        let bound_slot = Rc::clone(&bound_cb);
                        let p = probe_bind.clone();
                        let blocks = Rc::clone(&blocks);
                        let chapters = Rc::clone(&chapters);
                        let settings = signal(NovelReaderSettings {
                            page_mode: NovelPageMode::Slide,
                            font_size: 22,
                            ..NovelReaderSettings::default()
                        });
                        let hud = signal(false);
                        let cp = signal(false);
                        let qs = signal(false);
                        let sb = signal(false);
                        let host = NovelReaderHost {
                            is_active: Rc::new(|| true),
                            loading: Rc::new(|| false),
                            error: Rc::new(|| None),
                            blocks: Rc::new(move || (*blocks).clone()),
                            char_offset: Rc::new(move || char_offset.get()),
                            set_char_offset: Rc::new(move |off| char_offset.set(off)),
                            settings: Rc::new(move || settings.get()),
                            set_page_mode: Rc::new(move |m| settings.update(|s| s.page_mode = m)),
                            set_theme: Rc::new(move |t| settings.update(|s| s.theme = t)),
                            set_font_size: Rc::new(move |v| settings.update(|s| s.font_size = v)),
                            set_line_height_pct: Rc::new(move |v| {
                                settings.update(|s| s.line_height_pct = v)
                            }),
                            set_padding: Rc::new(move |v| settings.update(|s| s.padding = v)),
                            set_vertical_padding: Rc::new(move |v| {
                                settings.update(|s| s.vertical_padding = v)
                            }),
                            set_paragraph_spacing: Rc::new(move |v| {
                                settings.update(|s| s.paragraph_spacing = v)
                            }),
                            set_columns: Rc::new(move |c| settings.update(|s| s.columns = c)),
                            set_convert_sc: Rc::new(move |v| settings.update(|s| s.convert_sc = v)),
                            show_status_bar: Rc::new(move || sb.get()),
                            set_show_status_bar: Rc::new(move |v| sb.set(v)),
                            chapters: Rc::new(move || (*chapters).clone()),
                            chapter_index: Rc::new(|| 0),
                            prev_chapter: Rc::new(|| {}),
                            prev_chapter_at_end: None,
                            next_chapter: Rc::new(|| {}),
                            select_chapter: Rc::new(|_, _| {}),
                            hud_visible: Rc::new(move || hud.get()),
                            toggle_hud: Rc::new(move || hud.update(|v| *v = !*v)),
                            chapter_picker_open: Rc::new(move || cp.get()),
                            set_chapter_picker_open: Rc::new(move |v| cp.set(v)),
                            quick_settings_open: Rc::new(move || qs.get()),
                            set_quick_settings_open: Rc::new(move |v| qs.set(v)),
                            close_popovers: Rc::new(|| false),
                            go_back: Rc::new(|| {}),
                            image_src_for: Rc::new(|_| None),
                            request_image: Rc::new(|_| {}),
                            on_bind_flip: Some(Rc::new(move |cb| {
                                p.0.lock().unwrap().push(cb.is_some());
                                *bound_slot.borrow_mut() = cb;
                            })),
                        };
                        novel_reader_screen(win, host)
                    },
                ))
                .child(
                    view()
                        .absolute()
                        .top_0()
                        .right_0()
                        .z_index(40)
                        .flex_row()
                        .child(
                            button()
                                .test_id("ext-flip-next")
                                .on_press(move || {
                                    if let Some(cb) = bound_for_btn.borrow().clone() {
                                        cb(1);
                                    }
                                })
                                .child(text("FlipNext")),
                        )
                        .child(
                            button()
                                .test_id("ext-unmount")
                                .on_press(move || mounted.set(false))
                                .child(text("Unmount")),
                        )
                        .child(text(move || format!("off:{}", char_offset.get()))),
                )
        }
    }

    let probe = FlipProbe::default();
    let probe_chk = probe.clone();
    let root = windowed_root_with::<FlipBindHarness>(move || HarnessProps(Some(probe.clone())));
    let mut app = Headless::start(desktop_config(root)).map_err(|e| e.to_string())?;
    app.wait_for("id:novel-reader-canvas")?;
    assert_eq!(*probe_chk.0.lock().unwrap(), vec![true]);

    app.press("id:ext-flip-next")?;
    app.wait_for_gone("text:off:0", std::time::Duration::from_secs(2))?;
    app.press("id:ext-unmount")?;
    app.wait_for_gone("id:novel-reader-canvas", std::time::Duration::from_secs(2))?;
    assert_eq!(*probe_chk.0.lock().unwrap(), vec![true, false]);
    Ok(())
}
