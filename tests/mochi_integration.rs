use std::rc::Rc;
use std::sync::{Arc, Mutex};

use bento::shell::desktop_window;
use bento::DEFAULT_THEME_JSON;
use nsh_base::button;
use mochi::hud::{
    apply_frameless_reader_chrome, bind_frameless_reader_chrome, reader_icon_button,
    reader_segmented_group, reader_segmented_item, reader_status_bar, reader_toggle_switch,
};
use mochi::novel::NovelBlock;
use mochi::{
    manga_reader_screen, novel_reader_screen, FitMode, MangaReaderHost, NovelReaderHost,
    NovelReaderSettings, PageLayout, ReaderChapterInfo, ReadingMode,
};
use nsh_core::desktop::{DesktopCommand, WindowFrameStyle};
use nsh_core::element::desktop::current_window;
use nsh_core::element::{
    AnyValue, Children, Component, ImageSrc, NoEvent, PropError, PropSpec, Props, Root, Scope,
    Slot, TsTypes,
};
use nsh_core::platform::{Idiom, Os};
use nsh_core::prelude::*;
use nsh_core::{Command, MountItem};
use nsh_engine::{EngineConfig, Environment, Size};
use nsh_testing::{windowed_root_with, Headless};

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
        desktop_window(
            "MochiMangaTest",
            640.0,
            480.0,
            48.0,
            move || {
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
                    images: Rc::new(move || images_sig.get()),
                    image_src: Rc::new(|_| {
                        Some(ImageSrc::from("data:image/png;base64,iVBORw0KGgo="))
                    }),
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
            },
        )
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
    let mut env = Environment::default();
    env.os = Os::Windows;
    env.idiom = Idiom::Desktop;
    env.reduce_motion = true;
    env.window = Size::new(px(1080.0), px(720.0));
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
            {
                if let DesktopCommand::SetAttributes(attrs) = cmd.as_ref() {
                    frame_obs.lock().unwrap().push(attrs.frame);
                }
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

    // Open typography settings and enable Trad -> Simp conversion.
    app.press("label:Reader Settings")?;
    app.wait_for("Trad → Simp")?;
    app.press("label:Trad → Simp")?;
    app.wait_for("异世界转生")?;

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
