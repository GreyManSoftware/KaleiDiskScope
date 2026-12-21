use crate::{
    scene::{Mark, Scene, SceneView},
    *,
};
use iced::{
    Background, Border, Center, Color, Element, Fill, Font, color, font,
    widget::{
        self, Column, Row, button, column, container, row, scrollable, space, svg, text, text_input,
    },
};
type El<'a> = Element<'a, Msg>;
const BASE: Color = color!(0x171d26);
const STAGE: Color = color!(0x0b131e);
const RAIL: Color = color!(0x121922);
const LINE: Color = color!(0x2b3643);
const INK: Color = color!(0xecf3f9);
const MUTED: Color = color!(0xa4b4c5);
const MINT: Color = color!(0x91ecd9);
const TINT: Color = color!(0x223d40);
const WARN: Color = color!(0xffbf88);
const RED: Color = color!(0xff958d);
const BOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};
fn label<'a>(s: impl Into<String>, sz: f32, c: Color) -> widget::Text<'a> {
    text(s.into()).size(sz).color(c)
}
fn strong<'a>(s: impl Into<String>, sz: f32) -> widget::Text<'a> {
    label(s, sz, INK).font(BOLD)
}
fn hint<'a>(s: impl Into<String>) -> widget::Text<'a> {
    label(s, 12., MUTED)
}
fn bg(c: Color) -> container::Style {
    container::Style {
        background: Some(c.into()),
        ..Default::default()
    }
}
fn line<'a>() -> El<'a> {
    container(space::horizontal())
        .height(1)
        .style(|_| bg(LINE))
        .into()
}
fn panel(c: Color, r: f32) -> container::Style {
    container::Style {
        border: Border {
            color: LINE,
            width: 1.,
            radius: r.into(),
        },
        ..bg(c)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Plain,
    Button,
    Primary,
    On,
    Danger,
    File,
}
fn style(t: Style, status: button::Status) -> button::Style {
    let hover = status == button::Status::Hovered;
    let (color, back) = match t {
        Style::Plain | Style::File => (
            if hover { INK } else { MUTED },
            if hover { LINE } else { Color::TRANSPARENT },
        ),
        Style::On => (MINT, if hover { color!(0x295054) } else { TINT }),
        Style::Button => (INK, if hover { LINE } else { BASE }),
        Style::Primary => (
            color!(0x0b312c),
            if hover { color!(0xb4ffef) } else { MINT },
        ),
        Style::Danger => (color!(0x39140e), RED),
    };
    button::Style {
        text_color: if status == button::Status::Disabled {
            MUTED
        } else {
            color
        },
        background: Some(Background::Color(if status == button::Status::Disabled {
            RAIL
        } else {
            back
        })),
        border: Border {
            radius: 8.into(),
            color: LINE,
            width: if t == Style::Button { 1. } else { 0. },
        },
        ..Default::default()
    }
}
fn btn<'a>(body: impl Into<El<'a>>, t: Style) -> widget::Button<'a, Msg> {
    button(body)
        .padding([9, 12])
        .style(move |_, status| style(t, status))
}
fn word<'a>(s: impl Into<String>, m: Msg, t: Style) -> El<'a> {
    btn(text(s.into()).size(13).font(BOLD), t)
        .on_press(m)
        .into()
}
fn chip<'a>(s: impl Into<String>, m: Msg, on: bool) -> El<'a> {
    word(s, m, if on { Style::On } else { Style::Button })
}
fn svg_path<'a>(s: &str, size: f32) -> El<'a> {
    svg(svg::Handle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{s}</svg>"#).into_bytes())).width(size).height(size).into()
}
fn icon<'a>(name: &str, color: Color, size: f32) -> El<'a> {
    let d = match name {
        "Prism" => {
            "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0M12 2v6M15 9l4-4M6 20l4-5"
        }
        "Skyline" => "M3 20V10h4v10H3ZM10 20V3h4v17h-4ZM17 20V7h4v13h-4Z",
        "Orbit" => "M2 7l10-5 10 5-10 5L2 7Zm0 5 10 5 10-5M2 17l10 5 10-5",
        "drive" => "M5 5h14l3 10v4H2v-4L5 5ZM2 14h20M6 16.5h1m3 0h1",
        "down" => "m6 9 6 6 6-6",
        "left" => "m15 6-6 6 6 6",
        "right" => "m9 6 6 6-6 6",
        "add" => "M12 5v14M5 12h14",
        "check" => "m4 12 5 5L20 6",
        "close" => "M6 6l12 12M6 18 18 6",
        "queue" => "M3 14h5l2 3h4l2-3h5M3 14l3-9h12l3 9v6H3Z",
        "folder" => "M2 6a1 1 0 0 1 1-1h6l2 2h10a1 1 0 0 1 1 1v11H2ZM2 10h20",
        "hidden" => "M3 4l18 16M10 5q7-2 12 7l-3 4M6 7l-4 5q6 10 15 6M10 10q-2 5 4 4",
        "Video" => "M3 5h18v14H3ZM7 5v14M17 5v14M3 10h4m-4 4h4m10-4h4m-4 4h4",
        "Disk image" => {
            "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0M5 12q0-5 6-7m8 7q0 5-6 7"
        }
        "Archive" => "M4 7h16v14H4ZM3 3h18v4H3ZM9 11h6",
        "Data" => "M4 6c0-5 16-5 16 0s-16 5-16 0v12c0 5 16 5 16 0V6M4 12c0 5 16 5 16 0",
        "Image" => "M3 4h18v16H3ZM3 17l5-6 4 4 3-4 6 7M15 8h1",
        "Audio" => {
            "M9 17V6l11-3v12M9 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0M20 15a3 3 0 1 1-6 0 3 3 0 1 1 6 0"
        }
        "filter" => "M3 7h5m4 0h9M3 17h10m4 0h4M8 4h4v6H8ZM13 14h4v6h-4Z",
        "reset" => "M3 5v6h6M3 11a9 9 0 1 1 3 8",
        "list" => "M4 6h1m4 0h12M4 12h1m4 0h12M4 18h1m4 0h12",
        _ => "M5 3h9l5 5v13H5ZM14 3v6h5M9 13h6m-6 4h5",
    };
    let [r, g, b, _] = color.into_rgba8();
    svg_path(
        &format!(
            r##"<path d="{d}" fill="none" stroke="#{r:02x}{g:02x}{b:02x}" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round"/>"##
        ),
        size,
    )
}
fn logo<'a>() -> El<'a> {
    let s=(0..8).map(|i|format!(r##"<path d="M10 7 5 1 14 0 18 5Z" transform="rotate({} 12 12)" fill="#99f4e3" opacity="{}"/>"##,i*45,0.52+i as f32*0.068)).collect::<String>();
    svg_path(&s, 29.)
}
fn pair<'a>(name: &str, s: impl Into<String>, c: Color) -> Row<'a, Msg> {
    row![icon(name, c, 17.), text(s.into()).font(BOLD).size(13)]
        .spacing(7)
        .align_y(Center)
}
fn tool<'a>(name: &str, msg: Option<Msg>) -> El<'a> {
    btn(
        icon(name, if msg.is_some() { MUTED } else { LINE }, 16.),
        Style::Plain,
    )
    .padding(6)
    .on_press_maybe(msg)
    .into()
}
trait FileIcon {
    fn icon<'a>(self) -> El<'a>;
}
impl FileIcon for Type {
    fn icon<'a>(self) -> El<'a> {
        icon(self.label(), self.color(), 19.)
    }
}
impl App {
    fn header<'a>(&self) -> El<'a> {
        let mut modes = Row::new().spacing(3);
        for mode in Mode::ALL {
            let on = self.mode == mode && !self.list;
            modes = modes.push(
                btn(
                    pair(mode.label(), mode.label(), if on { MINT } else { MUTED }),
                    if on { Style::On } else { Style::Plain },
                )
                .on_press(Msg::View(mode)),
            );
        }
        let scope = self
            .filter
            .drive
            .map(|i| short(&self.volumes[i].name, 15))
            .unwrap_or_else(|| {
                if self.custom {
                    "Folder scan".into()
                } else {
                    "All drives".into()
                }
            });
        let drive = btn(
            row![pair("drive", scope, INK), icon("down", MUTED, 14.)]
                .spacing(10)
                .align_y(Center),
            Style::Button,
        )
        .on_press(Msg::Panel(Panel::Drives));
        let hidden = self.filter.hidden;
        let toggle = btn(
            row![
                text("Hidden only").size(13),
                widget::toggler(self.filter.hidden)
                    .size(17)
                    .on_toggle(|_| Msg::Hidden)
                    .style(move |theme, s| widget::toggler::Style {
                        background: if hidden { MINT } else { MUTED }.into(),
                        foreground: BASE.into(),
                        ..widget::toggler::default(theme, s)
                    })
            ]
            .spacing(9)
            .align_y(Center),
            Style::Plain,
        )
        .on_press(Msg::Hidden);
        container(
            row![
                logo(),
                strong("KaleiDiskScope", 19.),
                space::horizontal(),
                container(modes).padding(3).style(|_| panel(RAIL, 11.)),
                space::horizontal(),
                drive,
                toggle
            ]
            .align_y(Center)
            .spacing(10),
        )
        .padding([12, 20])
        .width(Fill)
        .style(|_| bg(BASE))
        .into()
    }
    fn chart<'a>(&self) -> El<'a> {
        let marks: Vec<_> = self
            .data
            .rows
            .iter()
            .enumerate()
            .map(|(index, f)| Mark {
                index,
                size: f.size(),
                color: f.kind.color(),
                selected: self.selected.as_ref().is_some_and(|a| a.same(f)),
                name: f.display(),
                volume: f.drive,
            })
            .collect();
        let shown = marks.len();
        let sum = marks.iter().map(|m| m.size).sum();
        let first = self.data.filter.chunk * CHUNK;
        let caption = if self.data.count > shown {
            format!(
                "Files {}–{} of {}   /   {}",
                first + 1,
                first + shown,
                self.data.count,
                bytes(sum)
            )
        } else {
            format!("{} files   /   {}", shown, bytes(sum))
        };
        let scene = Scene {
            mode: self.mode,
            cam: self.cameras[self.mode as usize],
            marks,
            drives: self.volumes.iter().map(|v| v.name.clone()).collect(),
        };
        let mut keys = Row::new().spacing(13).align_y(Center);
        for k in Type::TYPES {
            if self.filter.kind == k || self.data.rows.iter().any(|f| f.kind == k) {
                keys = keys.push(
                    btn(
                        row![
                            container(space::horizontal().width(8))
                                .height(8)
                                .style(move |_| container::rounded_box(&iced::Theme::Dark)
                                    .background(k.color())
                                    .border(iced::border::rounded(2))),
                            label(
                                k.label(),
                                12.,
                                if self.filter.kind == k { MINT } else { INK }
                            )
                        ]
                        .spacing(6)
                        .align_y(Center),
                        Style::Plain,
                    )
                    .padding([4, 1])
                    .on_press(Msg::Kind(if self.filter.kind == k { Type::All } else { k })),
                )
            }
        }
        let head = row![
            word(
                if self.sharing.is_some() {
                    "Sharing"
                } else if !self.suggested.is_empty() {
                    "Phone •"
                } else {
                    "Phone"
                },
                Msg::Panel(Panel::Companion),
                if self.sharing.is_some() || !self.suggested.is_empty() {
                    Style::On
                } else {
                    Style::Button
                }
            ),
            space::horizontal(),
            hint(caption).font(Font::MONOSPACE),
            tool("reset", Some(Msg::Reset)),
            tool("list", Some(Msg::List))
        ]
        .spacing(9)
        .align_y(Center);
        let mut col = column![container(head).padding([8, 18])];
        if let Some(p) = &self.filter.folder {
            col = col.push(
                container(
                    row![
                        icon("folder", MINT, 16.),
                        hint(short(&p.to_string_lossy(), 56)),
                        tool("close", Some(Msg::Folder(None)))
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([0, 18]),
            );
        }
        if shown == 0 {
            let empty = if self.scanning() || self.waiting {
                "Scanning for files…"
            } else {
                "No matching files"
            };
            col = col.push(
                container(
                    column![
                        strong(empty, 20.),
                        hint("Check drive access or adjust your filters."),
                        row![
                            word("Drives", Msg::Panel(Panel::Drives), Style::Button),
                            word("Clear filters", Msg::ClearFilters, Style::Button)
                        ]
                        .spacing(8)
                    ]
                    .align_x(Center)
                    .spacing(14),
                )
                .center(Fill),
            )
        } else {
            col = col
                .push(scene.view())
                .push(container(keys).center_x(Fill).padding([11, 5]))
        }
        container(col)
            .width(Fill)
            .height(Fill)
            .style(|_| bg(STAGE))
            .into()
    }
    fn actions<'a>(&self, f: &File) -> El<'a> {
        let has = self.queue.iter().any(|a| a.same(f));
        let reveal = btn(pair("folder", "Reveal", INK), Style::Button).on_press(Msg::Reveal);
        let queue = btn(
            container(pair(
                if has { "check" } else { "add" },
                if has { "Queued" } else { "Add to queue" },
                if has { MINT } else { STAGE },
            ))
            .center_x(Fill),
            if has { Style::On } else { Style::Primary },
        )
        .width(Fill)
        .on_press_maybe((has || self.locked(f).is_none()).then_some(Msg::Toggle));
        row![reveal, queue].spacing(9).into()
    }
    fn detail<'a>(&self) -> El<'a> {
        let Some(f) = &self.selected else {
            return container(hint("Choose a file to inspect it."))
                .padding(20)
                .into();
        };
        let meta = row![
            f.kind.icon(),
            hint(format!(
                "{}{}",
                f.kind.label(),
                if f.hidden { "  ·  Hidden" } else { "" }
            )),
            space::horizontal(),
            hint(format!("{} on disk", bytes(f.size())))
        ]
        .align_y(Center)
        .spacing(7);
        let path = btn(
            column![
                strong(short(&f.display(), 34), 16.),
                hint(short(&f.parent.to_string_lossy(), 77)).font(Font::MONOSPACE),
                label("File details  ›", 12., MINT)
            ]
            .spacing(5),
            Style::Plain,
        )
        .padding(0)
        .on_press(Msg::Panel(Panel::Details));
        let mut c = column![meta, path].spacing(10);
        if let Some(reason) = self.locked(f) {
            c = c.push(label(reason, 12., WARN))
        }
        container(c.push(self.actions(f)))
            .padding([16, 19])
            .width(Fill)
            .style(|_| bg(RAIL))
            .into()
    }
    fn rail<'a>(&self) -> El<'a> {
        let p = self.data.filter.chunk * CHUNK / PAGE + self.page;
        let pages = self.data.count.div_ceil(PAGE);
        let title = row![
            strong("Largest files", 16.),
            space::horizontal(),
            tool("left", (p > 0).then_some(Msg::Page(-1))),
            hint(format!("{} / {}", (p + 1).min(pages), pages)),
            tool("right", (p + 1 < pages).then_some(Msg::Page(1)))
        ]
        .align_y(Center)
        .spacing(3);
        let filtered =
            self.filter.min != 0 || self.filter.days != 0 || self.filter.kind != Type::All;
        let search = row![
            text_input("Search file names and paths", &self.search)
                .size(13)
                .padding(9)
                .on_input(Msg::Search)
                .style(|_, s| text_input::Style {
                    background: RAIL.into(),
                    border: Border {
                        width: 1.,
                        color: if matches!(s, text_input::Status::Focused { .. }) {
                            MINT
                        } else {
                            LINE
                        },
                        radius: 7.into()
                    },
                    icon: INK,
                    placeholder: MUTED,
                    value: INK,
                    selection: TINT
                }),
            btn(
                icon("filter", if filtered { MINT } else { MUTED }, 17.),
                if filtered { Style::On } else { Style::Button }
            )
            .on_press(Msg::Panel(Panel::Filters))
        ]
        .spacing(8)
        .align_y(Center);
        let mut entries = Column::new().spacing(3);
        for (i, f) in self
            .data
            .rows
            .iter()
            .enumerate()
            .skip(self.page * PAGE)
            .take(PAGE)
        {
            let on = self.selected.as_ref().is_some_and(|s| s.same(f));
            let mut sub = row![hint(short(&self.volumes[f.drive].name, 19))]
                .spacing(6)
                .align_y(Center);
            if f.hidden {
                sub = sub.push(icon("hidden", MUTED, 13.)).push(hint("Hidden"))
            }
            let mut row = row![
                f.kind.icon(),
                column![strong(short(&f.display(), 25), 14.), sub].spacing(3),
                space::horizontal()
            ]
            .align_y(Center)
            .spacing(9);
            if self.queue.iter().any(|a| a.same(f)) {
                row = row.push(icon("check", MINT, 15.))
            }
            entries = entries.push(
                btn(
                    row.push(label(bytes(f.size()), 13., INK)),
                    if on { Style::On } else { Style::File },
                )
                .padding([10, 11])
                .width(Fill)
                .on_press(Msg::Pick(i)),
            )
        }
        let mut c = column![
            container(column![title, search].spacing(9)).padding([12, 18]),
            container(scrollable(entries).height(Fill))
                .padding([0, 9])
                .height(Fill),
            line(),
            self.detail()
        ];
        if self.list {
            c = c.push(word("Show visualization", Msg::List, Style::Button))
        }
        container(c)
            .width(if self.list {
                iced::Length::Fill
            } else {
                iced::Length::Fixed(390.)
            })
            .height(Fill)
            .style(|_| bg(BASE))
            .into()
    }
    fn tray<'a>(&self) -> El<'a> {
        let n = self.queue.len();
        let d = self
            .queue
            .iter()
            .map(|f| f.drive)
            .collect::<std::collections::HashSet<_>>()
            .len();
        let scans: usize = self.data.progress.iter().map(|s| s.files).sum();
        let skipped: usize = self.data.progress.iter().map(|s| s.skipped).sum();
        let status = if self.demo {
            "Sample files".into()
        } else {
            format!(
                "{}  ·  {} files{}",
                if self.scanning() {
                    "Scanning"
                } else if self.data.progress.iter().any(|p| p.state == State::Paused) {
                    "Paused"
                } else {
                    "Indexed"
                },
                scans,
                if skipped > 0 {
                    format!("  ·  {skipped} skipped")
                } else {
                    String::new()
                }
            )
        };
        let state = btn(
            label(status, 12., if skipped > 0 { WARN } else { MUTED }),
            Style::Plain,
        )
        .on_press(Msg::Panel(Panel::Drives));
        let info = column![
            strong("Cleanup queue", 15.),
            hint(format!(
                "{n} file{}  ·  {d} drive{}",
                if n == 1 { "" } else { "s" },
                if d == 1 { "" } else { "s" }
            ))
        ]
        .spacing(3);
        let total = column![
            strong(format!("≈ {}", bytes(estimate(&self.queue))), 18.),
            hint("After emptying Trash")
        ]
        .align_x(iced::Right)
        .spacing(2);
        let review =
            btn(pair("right", "Review", MINT), Style::On).on_press(Msg::Panel(Panel::Review));
        container(
            row![
                icon("queue", INK, 23.),
                info,
                space::horizontal(),
                state,
                space::horizontal(),
                total,
                review
            ]
            .spacing(15)
            .align_y(Center),
        )
        .padding([14, 22])
        .width(Fill)
        .style(|_| bg(BASE))
        .into()
    }
    fn drives_panel<'a>(&self) -> El<'a> {
        let mut c = Column::new().spacing(12);
        let mut actions = row![word("All drives", Msg::Drive(None), Style::On)].spacing(10);
        #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
        {
            actions = actions.push(word("Choose folders…", Msg::ChooseFolders, Style::Primary));
        }
        if self.demo && !STORE {
            actions = actions.push(word("Scan my drives", Msg::Refresh, Style::Primary));
        } else if !self.demo && !self.volumes.is_empty() {
            actions = actions.push(word(
                if STORE {
                    "Rescan"
                } else if self.custom {
                    "Rescan folder"
                } else {
                    "Refresh mounts & rescan"
                },
                Msg::Refresh,
                Style::Button,
            ))
        }
        #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
        {
            actions = actions.push(word("Privacy policy", Msg::Privacy, Style::Button));
        }
        let guidance = if STORE {
            "Choose folders or drives to scan. You can add more during this session."
        } else {
            "Local drives scan automatically. Start network and system scans individually. Virtual filesystems are listed for reference."
        };
        c = c.push(actions).push(hint(guidance));
        for (i, v) in self.volumes.iter().enumerate() {
            let s = &self.data.progress[i];
            let space = if v.total > 0 {
                format!("{} free of {}", bytes(v.free), bytes(v.total))
            } else {
                "Capacity unavailable".into()
            };
            let mut details = column![
                strong(
                    format!(
                        "{}    ·    {}{}",
                        v.name,
                        v.fs,
                        if v.readonly {
                            "    ·    Read only"
                        } else {
                            ""
                        }
                    ),
                    15.
                ),
                hint(format!(
                    "{}   ·   {:?}   ·   {}",
                    v.root.display(),
                    v.kind,
                    space
                )),
                label(
                    format!(
                        "{:?}    ·    {} files    ·    {} skipped",
                        s.state, s.files, s.skipped
                    ),
                    12.,
                    MINT
                )
            ]
            .spacing(5)
            .width(Fill);
            for p in &v.aliases {
                details = details.push(hint(format!("Also mounted at {}", p.display())))
            }
            if s.skipped > 0 {
                details = details.push(label(short(&s.last_error, 85), 12., WARN))
            }
            let mut r = row![icon("drive", MUTED, 20.), details]
                .align_y(Center)
                .spacing(10);
            if !matches!(v.kind, Kind::Virtual | Kind::Offline) {
                if !self.demo {
                    if matches!(s.state, State::Scanning | State::Paused) {
                        r = r
                            .push(word(
                                if s.state == State::Paused {
                                    "Resume"
                                } else {
                                    "Pause"
                                },
                                Msg::Pause(i),
                                Style::Button,
                            ))
                            .push(word("Stop", Msg::Stop(i), Style::Button));
                    } else {
                        r = r.push(word(
                            if s.state == State::Idle {
                                "Scan"
                            } else {
                                "Rescan"
                            },
                            Msg::Scan(i),
                            Style::Button,
                        ))
                    }
                }
                r = r.push(word("Explore", Msg::Drive(Some(i)), Style::On))
            }
            c = c.push(
                container(r)
                    .padding(14)
                    .width(Fill)
                    .style(|_| panel(RAIL, 10.)),
            );
        }
        c.into()
    }
    fn review_panel<'a>(&self) -> El<'a> {
        let mut c = Column::new().spacing(16);
        if self.queue.is_empty() {
            return c
                .push(hint(
                    "Select a file and choose Add to queue to review it here.",
                ))
                .into();
        }
        let confirm = self.panel == Panel::Confirm;
        c=c.push(label(if confirm{"Check each path below. Moving files to Trash can affect apps and synced folders."}else{"Estimated space after emptying Trash. Shared blocks and snapshots can reduce the space recovered."},14.,if confirm{WARN}else{MUTED}));
        if self.demo {
            c = c.push(label(
                "Sample mode · File operations are disabled.",
                13.,
                WARN,
            ))
        }
        for (d, v) in self.volumes.iter().enumerate() {
            let group = self.queue.iter().enumerate().filter(|(_, f)| f.drive == d);
            let total = estimate(group.clone().map(|(_, f)| f));
            if group.clone().next().is_none() {
                continue;
            }
            c = c.push(row![
                strong(v.name.clone(), 16.),
                space::horizontal(),
                strong(format!("≈ {}", bytes(total)), 15.)
            ]);
            for (idx, f) in group {
                let mut desc = column![strong(f.display(), 14.), hint(f.path().to_string_lossy())]
                    .spacing(6)
                    .width(Fill);
                if f.info.links > 1 {
                    desc = desc.push(label(
                        format!(
                            "{} hard links · counted once only if all are queued",
                            f.info.links
                        ),
                        12.,
                        WARN,
                    ))
                }
                if let Some(reason) = self.locked(f) {
                    desc = desc.push(label(reason, 13., WARN));
                }
                if let Some(e) = self.failures.get(&f.path()) {
                    desc = desc.push(label(e, 13., RED))
                }
                let mut r = row![f.kind.icon(), desc, label(bytes(f.size()), 13., MUTED)]
                    .align_y(Center)
                    .spacing(14);
                if !confirm {
                    r = r.push(word("Remove", Msg::Remove(idx), Style::Button))
                }
                c = c.push(
                    container(r)
                        .padding(13)
                        .width(Fill)
                        .style(|_| panel(RAIL, 9.)),
                )
            }
        }
        let mut actions = Row::new().spacing(12).align_y(Center);
        if confirm {
            actions = actions
                .push(word("Cancel", Msg::Panel(Panel::Review), Style::Button))
                .push(space::horizontal())
                .push(word(
                    if self.busy {
                        "Moving…"
                    } else if cfg!(windows) {
                        "Move to Recycle Bin"
                    } else {
                        "Move to Trash"
                    },
                    Msg::Delete,
                    Style::Danger,
                ))
        } else {
            actions = actions
                .push(word("Clear queue", Msg::Clear, Style::Button))
                .push(space::horizontal());
            if !self.demo {
                actions = actions.push(word(
                    "Continue to confirmation",
                    Msg::Panel(Panel::Confirm),
                    Style::Primary,
                ))
            }
        }
        c.push(actions).into()
    }
    fn filters<'a>(&self) -> El<'a> {
        let mut types = Row::new().spacing(6);
        for t in std::iter::once(Type::All).chain(Type::TYPES) {
            types = types.push(chip(t.label(), Msg::Kind(t), t == self.filter.kind))
        }
        let mut sizes = Row::new().spacing(8);
        for i in [
            0,
            1_000_000,
            10_000_000,
            100_000_000,
            1_000_000_000,
            10_000_000_000u64,
        ] {
            sizes = sizes.push(chip(
                if i == 0 { "Any size".into() } else { bytes(i) },
                Msg::Min(i),
                i == self.filter.min,
            ))
        }
        let mut days = Row::new().spacing(8);
        for (d, name) in [
            (0, "Any time"),
            (30, "30 days ago"),
            (180, "6 months ago"),
            (365, "1 year ago"),
        ] {
            days = days.push(chip(name, Msg::Days(d), d == self.filter.days))
        }
        column![
            strong("File type", 16.),
            types,
            strong("Minimum size on disk", 16.),
            sizes,
            strong("Last modified before", 16.),
            days,
            chip(
                "Hidden files and folders only",
                Msg::Hidden,
                self.filter.hidden
            ),
            line(),
            row![
                word("Clear all filters", Msg::ClearFilters, Style::Button),
                space::horizontal(),
                word(
                    format!("Show {} matches", self.data.count),
                    Msg::Panel(Panel::Explore),
                    Style::Primary
                )
            ]
        ]
        .spacing(16)
        .into()
    }
    fn info<'a>(&self) -> El<'a> {
        let Some(f) = self.selected.as_ref() else {
            return hint("Select a file first.").into();
        };
        let mut c = column![
            strong(f.display(), 20.),
            label(f.path().to_string_lossy(), 14., MUTED).font(Font::MONOSPACE),
            hint(format!(
                "{}  ·  {}  ·  {}{}",
                f.kind.label(),
                mime_guess::from_path(&f.name)
                    .first_raw()
                    .unwrap_or("Unknown extension"),
                self.volumes[f.drive].name,
                if f.hidden {
                    "  ·  Hidden file or parent folder"
                } else {
                    ""
                }
            )),
            strong(
                format!(
                    "{} on disk    /    {} logical size",
                    bytes(f.size()),
                    bytes(f.logical)
                ),
                16.
            ),
            hint(format!(
                "Modified {}    ·    {} hard link(s)",
                f.date(),
                f.info.links
            )),
            row![
                word("Copy path", Msg::Copy, Style::Button),
                word("Check file header", Msg::Identify, Style::Button),
                self.actions(f)
            ]
            .spacing(10),
            line(),
            strong("Explore a parent folder", 16.)
        ]
        .spacing(13);
        if let Some(reason) = self.locked(f) {
            c = c.push(label(reason, 13., WARN))
        }
        for p in f
            .parent
            .ancestors()
            .take_while(|p| p.starts_with(&self.volumes[f.drive].root))
        {
            c = c.push(
                btn(
                    row![
                        icon("folder", MINT, 17.),
                        label(p.to_string_lossy(), 13., INK)
                    ]
                    .align_y(Center)
                    .spacing(10),
                    Style::Button,
                )
                .width(Fill)
                .on_press(Msg::Folder(Some(p.into()))),
            )
        }
        c.into()
    }
    fn companion_panel<'a>(&self) -> El<'a> {
        let mut c = Column::new().spacing(14);
        if let Some(s) = &self.sharing {
            let seconds = s
                .until
                .saturating_duration_since(std::time::Instant::now())
                .as_secs();
            c=c.push(strong(format!("Sharing {} results   /   {}:{:02} remaining",s.rows.len(),seconds/60,seconds%60),18.))
                .push(hint("On iPhone or iPad, open Connect to computer and scan this code. Keep the code private."))
                .push(svg(s.qr.clone()).width(290).height(290))
                .push(row![word("Stop sharing",Msg::EndShare,Style::Primary),word("Copy private code",Msg::CopyCode,Style::Button)].spacing(10));
        } else if !self.suggested.is_empty() {
            c=c.push(strong("Phone suggestions",18.))
                .push(hint("Sharing has ended. Accept to merge these files into your cleanup queue for review."))
                .push(row![word("Add to queue",Msg::Accept,Style::Primary),word("Discard",Msg::EndShare,Style::Button)].spacing(10));
            for f in &self.suggested {
                c = c.push(label(
                    format!("{}    {}", bytes(f.size()), f.path().display()),
                    14.,
                    INK,
                ));
            }
        } else {
            c=c.push(strong(format!("Share the current {} results for 10 minutes",self.data.rows.len()),18.))
                .push(label("Anyone with the code and a connection to this address can read the file names, full paths, sizes, types and hidden status below. They can suggest a cleanup once. Only you can remove files on this computer.",14.,INK))
                .push(hint("Choose an address reachable from your phone over Wi-Fi or a private VPN."));
            if !self.data.rows.is_empty() {
                for &ip in &self.addresses {
                    c = c.push(word(
                        if ip.is_loopback() {
                            "Local simulator (127.0.0.1)".into()
                        } else {
                            format!("Share via {ip}")
                        },
                        Msg::Share(ip),
                        Style::Button,
                    ));
                }
                c = c.push(line());
                for f in &self.data.rows {
                    c = c.push(hint(f.path().to_string_lossy()));
                }
            }
        }
        c.into()
    }
    fn panel_view<'a>(&self) -> El<'a> {
        let (title, body) = match self.panel {
            Panel::Companion => ("Connect a phone", self.companion_panel()),
            Panel::Drives => ("Mounted drives", self.drives_panel()),
            Panel::Review => ("Cleanup queue", self.review_panel()),
            Panel::Confirm => ("Confirm removal", self.review_panel()),
            Panel::Filters => ("Filter files", self.filters()),
            Panel::Details => ("File details", self.info()),
            Panel::Explore => unreachable!(),
        };
        let head = row![
            strong(title, 23.),
            space::horizontal(),
            word(
                "Back to explorer",
                Msg::Panel(Panel::Explore),
                Style::Button
            )
        ]
        .align_y(Center);
        container(
            column![
                head,
                line(),
                scrollable(container(body).padding([4, 12]).width(Fill)).height(Fill)
            ]
            .spacing(19)
            .max_width(930),
        )
        .center_x(Fill)
        .height(Fill)
        .padding(24)
        .style(|_| bg(STAGE))
        .into()
    }
    pub fn view<'a>(&'a self) -> El<'a> {
        let content = if self.panel != Panel::Explore {
            self.panel_view()
        } else if self.list {
            self.rail()
        } else {
            row![self.chart(), self.rail()].height(Fill).into()
        };
        let mut ui = column![self.header(), line(), content, line()];
        if !self.note.is_empty() {
            ui = ui.push(
                container(label(self.note.clone(), 13., WARN))
                    .padding([6, 20])
                    .width(Fill)
                    .style(|_| bg(RAIL)),
            )
        }
        container(ui.push(self.tray()))
            .width(Fill)
            .height(Fill)
            .style(|_| bg(BASE))
            .into()
    }
}
