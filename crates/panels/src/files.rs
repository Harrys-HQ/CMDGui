use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, AsyncApp, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::process::hidden_command;

pub type OnOpenImage = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;

/// Resolves relative paths (e.g. `.`), canonicalizes existing directories, and
/// strips the Windows `\\?\` verbatim prefix for clean UI display.
pub fn normalize_explorer_path(path: &Path) -> PathBuf {
    let abs = if path.is_relative() {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };

    if let Ok(canon) = fs::canonicalize(&abs) {
        let s = canon.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
        return canon;
    }

    let mut clean = PathBuf::new();
    for comp in abs.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other.as_os_str()),
        }
    }
    if clean.as_os_str().is_empty() {
        abs
    } else {
        clean
    }
}

/// Splits `path` into ordered `(label, cumulative_path)` breadcrumb segments.
pub fn breadcrumb_segments(path: &Path) -> Vec<(String, PathBuf)> {
    let mut segments: Vec<(String, PathBuf)> = Vec::new();
    let mut acc = PathBuf::new();

    for comp in path.components() {
        match comp {
            std::path::Component::Prefix(prefix) => {
                acc.push(prefix.as_os_str());
                segments.push((prefix.as_os_str().to_string_lossy().to_string(), acc.clone()));
            }
            std::path::Component::RootDir => {
                acc.push(comp.as_os_str());
                if let Some((label, seg_path)) = segments.last_mut() {
                    if !label.ends_with(['\\', '/']) {
                        label.push(std::path::MAIN_SEPARATOR);
                    }
                    *seg_path = acc.clone();
                } else {
                    segments.push(("/".to_string(), acc.clone()));
                }
            }
            std::path::Component::Normal(part) => {
                acc.push(part);
                segments.push((part.to_string_lossy().to_string(), acc.clone()));
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                acc.pop();
                segments.pop();
            }
        }
    }

    segments
}

/// Shortens `path` for compact display by replacing the user's home directory with `~`.
pub fn compact_display_path(path: &Path) -> String {
    let raw = path.to_string_lossy().to_string();
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok();
    if let Some(home_dir) = home {
        let trimmed = home_dir.trim_end_matches(['\\', '/']);
        if !trimmed.is_empty() {
            let matches_home = if cfg!(target_os = "windows") {
                raw.to_ascii_lowercase()
                    .starts_with(&trimmed.to_ascii_lowercase())
            } else {
                raw.starts_with(trimmed)
            };
            if matches_home {
                let rest = &raw[trimmed.len()..];
                if rest.is_empty() {
                    return "~".to_string();
                }
                if rest.starts_with(['\\', '/']) {
                    return format!("~{rest}");
                }
            }
        }
    }
    raw
}

/// Returns `true` if `path` has a supported image file extension.
pub fn is_image_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg"
    )
}

/// Returns `true` if `path` is a text, markdown, config, or source file suitable for in-app preview.
pub fn is_text_preview_path(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        return matches!(
            ext.to_ascii_lowercase().as_str(),
            "md" | "txt"
                | "json"
                | "toml"
                | "yaml"
                | "yml"
                | "rs"
                | "ts"
                | "tsx"
                | "js"
                | "jsx"
                | "py"
                | "go"
                | "kt"
                | "java"
                | "c"
                | "cpp"
                | "h"
                | "css"
                | "html"
                | "xml"
                | "sql"
                | "sh"
                | "ps1"
                | "bat"
                | "cmd"
                | "log"
                | "env"
                | "ini"
                | "cfg"
                | "gitignore"
        );
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    matches!(
        name,
        ".env" | ".gitignore" | "Dockerfile" | "Makefile" | "LICENSE" | "README"
    )
}

/// A file or directory entry returned by `list_directory`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

impl FileEntry {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_dir(&self) -> bool {
        self.is_dir
    }
}

/// Lists entries in `dir`, sorted directories-first, then case-insensitive alphabetically.
pub fn list_directory(dir: &Path) -> Result<Vec<FileEntry>, String> {
    let read_dir = fs::read_dir(dir).map_err(|err| format!("Failed to read directory: {err}"))?;
    let mut entries = Vec::new();

    for item in read_dir.flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        let is_dir = item.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
        entries.push(FileEntry { name, path, is_dir });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

pub fn create_file_in(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("File name cannot be empty".to_string());
    }
    let target = dir.join(trimmed);
    fs::write(&target, "").map_err(|err| format!("Failed to create file: {err}"))?;
    Ok(target)
}

pub fn create_dir_in(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Folder name cannot be empty".to_string());
    }
    let target = dir.join(trimmed);
    fs::create_dir_all(&target).map_err(|err| format!("Failed to create folder: {err}"))?;
    Ok(target)
}

pub fn delete_path(target: &Path) -> Result<(), String> {
    if target.is_dir() {
        fs::remove_dir_all(target).map_err(|err| format!("Failed to delete folder: {err}"))
    } else {
        fs::remove_file(target).map_err(|err| format!("Failed to delete file: {err}"))
    }
}

pub fn reveal_in_explorer(target: &Path) {
    #[cfg(target_os = "windows")]
    {
        if target.is_dir() {
            let _ = hidden_command("explorer.exe").arg(target).spawn();
        } else {
            let arg = format!("/select,{}", target.display());
            let _ = hidden_command("explorer.exe").arg(arg).spawn();
        }
    }
}

/// Sidebar File Explorer panel bound to the active workspace root.
pub struct FileExplorerView {
    root_path: PathBuf,
    current_path: PathBuf,
    back_stack: Vec<PathBuf>,
    forward_stack: Vec<PathBuf>,
    entries: Vec<FileEntry>,
    on_open_image: Option<OnOpenImage>,
    on_open_file: Option<OnOpenImage>,
    loading: bool,
    error: Option<String>,
}

impl FileExplorerView {
    pub fn new(root_path: PathBuf, cx: &mut Context<Self>) -> Self {
        let root = normalize_explorer_path(&root_path);
        let mut view = Self {
            current_path: root.clone(),
            root_path: root,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            entries: Vec::new(),
            on_open_image: None,
            on_open_file: None,
            loading: false,
            error: None,
        };
        view.refresh(cx);
        view
    }

    pub fn set_on_open_image(&mut self, cb: OnOpenImage) {
        self.on_open_image = Some(cb);
    }

    pub fn set_on_open_file(&mut self, cb: OnOpenImage) {
        self.on_open_file = Some(cb);
    }

    pub fn set_root(&mut self, root_path: PathBuf, cx: &mut Context<Self>) {
        let root = normalize_explorer_path(&root_path);
        if self.root_path != root || self.current_path != root {
            self.root_path = root.clone();
            self.current_path = root;
            self.back_stack.clear();
            self.forward_stack.clear();
            self.refresh(cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let target = self.current_path.clone();
        self.loading = true;
        self.error = None;
        cx.notify();

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let result = cx
                .background_spawn(async move { list_directory(&target) })
                .await;

            this.update(cx, |view, cx| {
                view.loading = false;
                match result {
                    Ok(entries) => {
                        view.entries = entries;
                        view.error = None;
                    }
                    Err(err) => {
                        view.entries.clear();
                        view.error = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn navigate_to(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let next = normalize_explorer_path(&target);
        if next != self.current_path {
            self.back_stack.push(self.current_path.clone());
            self.forward_stack.clear();
            self.current_path = next;
            self.refresh(cx);
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.back_stack.pop() {
            self.forward_stack.push(self.current_path.clone());
            self.current_path = prev;
            self.refresh(cx);
        }
    }

    fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.forward_stack.pop() {
            self.back_stack.push(self.current_path.clone());
            self.current_path = next;
            self.refresh(cx);
        }
    }

    fn go_root(&mut self, cx: &mut Context<Self>) {
        self.navigate_to(self.root_path.clone(), cx);
    }

    fn open_goto_path_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let current = self.current_path.to_string_lossy().to_string();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current));
        input.update(cx, |s, cx| s.focus(window, cx));

        window.open_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let input_clone = input.clone();
            dialog
                .title("Go to Folder")
                .child(Input::new(&input))
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(
                            DialogClose::new()
                                .child(Button::new("goto-cancel").outline().label("Cancel")),
                        )
                        .child(
                            Button::new("goto-ok")
                                .primary()
                                .label("Open")
                                .on_click(move |_, window, cx| {
                                    let raw = input_clone.read(cx).value().trim().to_string();
                                    let target = normalize_explorer_path(Path::new(&raw));
                                    if target.is_dir() {
                                        window.close_dialog(cx);
                                        view.update(cx, |this, cx| this.navigate_to(target, cx));
                                    } else {
                                        window.push_notification(
                                            format!("Folder not found: {raw}"),
                                            cx,
                                        );
                                    }
                                }),
                        ),
                )
        });
    }

    fn open_create_dialog(&self, is_dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let current_dir = self.current_path.clone();
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if is_dir {
                "New folder name..."
            } else {
                "New file name..."
            })
        });
        input.update(cx, |s, cx| s.focus(window, cx));

        let title = if is_dir { "New Folder" } else { "New File" };
        window.open_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let input_clone = input.clone();
            let dir = current_dir.clone();
            dialog
                .title(title)
                .child(Input::new(&input))
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(DialogClose::new().child(Button::new("create-cancel").outline().label("Cancel")))
                        .child(
                            Button::new("create-ok")
                                .primary()
                                .label("Create")
                                .on_click(move |_, window, cx| {
                                    let name = input_clone.read(cx).value().to_string();
                                    let res = if is_dir {
                                        create_dir_in(&dir, &name)
                                    } else {
                                        create_file_in(&dir, &name)
                                    };
                                    match res {
                                        Ok(_) => {
                                            window.close_dialog(cx);
                                            view.update(cx, |this, cx| this.refresh(cx));
                                        }
                                        Err(err) => window.push_notification(err, cx),
                                    }
                                }),
                        ),
                )
        });
    }

    fn confirm_delete(&self, entry: FileEntry, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let name = entry.name().to_string();
        let path = entry.path().to_path_buf();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            let path = path.clone();
            let name_note = name.clone();
            alert
                .title(format!("Delete \"{name}\"?"))
                .description("This removes the item from disk.")
                .confirm()
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    match delete_path(&path) {
                        Ok(()) => {
                            window.push_notification(format!("Deleted \"{name_note}\""), cx);
                            view.update(cx, |this, cx| this.refresh(cx));
                        }
                        Err(err) => window.push_notification(err, cx),
                    }
                    true
                })
        });
    }
}

impl Render for FileExplorerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let at_root = self.current_path == self.root_path;
        let can_back = !self.back_stack.is_empty();
        let can_forward = !self.forward_stack.is_empty();
        let parent_dir = self.current_path.parent().map(Path::to_path_buf);
        let full_path = self.current_path.to_string_lossy().to_string();
        let compact_path = compact_display_path(&self.current_path);
        let copy_current_path = full_path.clone();

        let all_segments = breadcrumb_segments(&self.current_path);
        let visible_start = all_segments.len().saturating_sub(2);
        let hidden_ancestor = (visible_start > 0).then(|| all_segments[visible_start - 1].1.clone());
        let visible_segments: Vec<(String, PathBuf, bool)> = all_segments[visible_start..]
            .iter()
            .enumerate()
            .map(|(idx, (label, path))| {
                let is_last = visible_start + idx + 1 == all_segments.len();
                (label.clone(), path.clone(), is_last)
            })
            .collect();

        v_flex()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .p_2()
            .gap_1p5()
            .child(
                h_flex()
                    .px_1()
                    .justify_between()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_0p5()
                            .child(
                                Button::new("files-back")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::ChevronLeft)
                                    .tooltip("Back")
                                    .disabled(!can_back)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.go_back(cx);
                                    })),
                            )
                            .child(
                                Button::new("files-forward")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::ChevronRight)
                                    .tooltip("Forward")
                                    .disabled(!can_forward)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.go_forward(cx);
                                    })),
                            )
                            .child(
                                Button::new("files-root")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::FolderTree)
                                    .tooltip("Go to Project Root")
                                    .disabled(at_root)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.go_root(cx);
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_0p5()
                            .child(
                                Button::new("files-new-file")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::FilePlus)
                                    .tooltip("New File")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_create_dialog(false, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("files-new-dir")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::FolderPlus)
                                    .tooltip("New Folder")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_create_dialog(true, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("files-copy-path")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::Copy)
                                    .tooltip("Copy Current Path")
                                    .on_click(move |_, window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_current_path.clone(),
                                        ));
                                        window.push_notification("Copied folder path", cx);
                                    }),
                            )
                            .child(
                                Button::new("files-refresh")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::RefreshCw)
                                    .tooltip("Refresh")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .px_2()
                    .py_1()
                    .gap_0p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary)
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .w_full()
                            .gap_0p5()
                            .items_center()
                            .overflow_hidden()
                            .children(hidden_ancestor.map(|ancestor| {
                                h_flex()
                                    .gap_0p5()
                                    .items_center()
                                    .child(
                                        div()
                                            .id("crumb-ellipsis")
                                            .px_1()
                                            .rounded_sm()
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .hover(|s| s.bg(theme.muted).text_color(theme.foreground))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.navigate_to(ancestor.clone(), cx);
                                            }))
                                            .child("…"),
                                    )
                                    .child(
                                        Icon::new(LucideIcon::ChevronRight)
                                            .xsmall()
                                            .text_color(theme.muted_foreground),
                                    )
                            }))
                            .children(visible_segments.into_iter().enumerate().map(
                                |(idx, (label, seg_path, is_last))| {
                                    let crumb_id: SharedString = format!("crumb-{idx}").into();
                                    h_flex()
                                        .min_w_0()
                                        .when(is_last, |s| s.flex_shrink_0())
                                        .gap_0p5()
                                        .items_center()
                                        .children((idx > 0).then(|| {
                                            Icon::new(LucideIcon::ChevronRight)
                                                .xsmall()
                                                .text_color(theme.muted_foreground)
                                        }))
                                        .child(
                                            div()
                                                .id(crumb_id)
                                                .min_w_0()
                                                .px_1()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .whitespace_nowrap()
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .text_xs()
                                                .font_weight(if is_last {
                                                    gpui_kit::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui_kit::FontWeight::NORMAL
                                                })
                                                .text_color(if is_last {
                                                    theme.foreground
                                                } else {
                                                    theme.muted_foreground
                                                })
                                                .hover(|s| {
                                                    s.bg(theme.muted).text_color(theme.foreground)
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.navigate_to(seg_path.clone(), cx);
                                                }))
                                                .child(label),
                                        )
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("files-full-path")
                            .w_full()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .cursor_pointer()
                            .font_family("Consolas")
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .hover(|s| s.text_color(theme.foreground))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_goto_path_dialog(window, cx);
                            }))
                            .child(compact_path),
                    ),
            )
            .child(
                v_flex()
                    .id("files-scroll-list")
                    .flex_1()
                    .overflow_y_scroll()
                    .gap_0p5()
                    .children(parent_dir.map(|parent| {
                        h_flex()
                            .id("file-parent-dir")
                            .w_full()
                            .px_2()
                            .py_1()
                            .gap_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(|row| row.bg(theme.muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.navigate_to(parent.clone(), cx);
                            }))
                            .child(Icon::new(LucideIcon::Folder).xsmall().text_color(theme.primary))
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme.muted_foreground)
                                    .child(".."),
                            )
                    }))
                    .children(self.error.as_ref().map(|err| {
                        div()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .text_color(theme.danger)
                            .child(err.clone())
                    }))
                    .children(
                        (self.entries.is_empty() && !self.loading && self.error.is_none()).then(
                            || {
                                div()
                                    .px_2()
                                    .py_2()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Empty folder")
                            },
                        ),
                    )
                    .children(self.entries.iter().map(|entry| {
                        let path = entry.path().to_path_buf();
                        let reveal_path = path.clone();
                        let del_entry = entry.clone();
                        let is_dir = entry.is_dir();
                        let is_img = !is_dir && is_image_path(&path);
                        let is_text = !is_dir && !is_img && is_text_preview_path(&path);
                        let name = entry.name().to_string();
                        let element_id: SharedString =
                            format!("file-{}", entry.path().display()).into();
                        let reveal_id: SharedString =
                            format!("reveal-{}", entry.path().display()).into();
                        let del_id: SharedString =
                            format!("del-{}", entry.path().display()).into();

                        h_flex()
                            .id(element_id)
                            .w_full()
                            .px_2()
                            .py_1()
                            .gap_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(|row| row.bg(theme.muted))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if is_dir {
                                    this.navigate_to(path.clone(), cx);
                                } else if is_img
                                    && let Some(cb) = &this.on_open_image
                                {
                                    cb(path.clone(), window, cx);
                                } else if is_text
                                    && let Some(cb) = &this.on_open_file
                                {
                                    cb(path.clone(), window, cx);
                                } else {
                                    let text = path.to_string_lossy().to_string();
                                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                                    window.push_notification(
                                        format!("Copied path for \"{name}\""),
                                        cx,
                                    );
                                }
                            }))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .child(
                                        Icon::new(if is_dir {
                                            LucideIcon::Folder
                                        } else {
                                            LucideIcon::File
                                        })
                                        .xsmall()
                                        .text_color(if is_dir {
                                            theme.primary
                                        } else if is_img {
                                            theme.primary_hover
                                        } else {
                                            theme.muted_foreground
                                        }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .text_xs()
                                    .text_color(theme.foreground)
                                    .child(entry.name().to_string()),
                            )
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .gap_0p5()
                                    .opacity(0.4)
                                    .hover(|s| s.opacity(1.0))
                                    .child(
                                        Button::new(reveal_id)
                                            .xsmall()
                                            .ghost()
                                            .icon(LucideIcon::ExternalLink)
                                            .tooltip("Reveal in Explorer")
                                            .on_click(move |_, _, _| {
                                                reveal_in_explorer(&reveal_path);
                                            }),
                                    )
                                    .child(
                                        Button::new(del_id)
                                            .xsmall()
                                            .ghost()
                                            .icon(LucideIcon::Close)
                                            .tooltip("Delete")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.confirm_delete(del_entry.clone(), window, cx);
                                            })),
                                    ),
                            )
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_directory_sorts_dirs_first_case_insensitively() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::create_dir(dir.path().join("zeta")).expect("mkdir zeta");
        fs::create_dir(dir.path().join("Alpha")).expect("mkdir Alpha");
        fs::write(dir.path().join("b.txt"), "").expect("write b");
        fs::write(dir.path().join("a.txt"), "").expect("write a");

        let entries = list_directory(dir.path()).expect("list");
        let names: Vec<(&str, bool)> = entries.iter().map(|e| (e.name(), e.is_dir())).collect();
        assert_eq!(
            names,
            vec![
                ("Alpha", true),
                ("zeta", true),
                ("a.txt", false),
                ("b.txt", false),
            ]
        );
    }

    #[test]
    fn create_and_delete_file_and_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        let f = create_file_in(dir.path(), "notes.txt").expect("create file");
        let d = create_dir_in(dir.path(), "sub").expect("create dir");
        assert!(f.exists());
        assert!(d.is_dir());
        delete_path(&f).expect("delete file");
        delete_path(&d).expect("delete dir");
        assert!(!f.exists());
        assert!(!d.exists());
    }

    #[test]
    fn is_image_path_recognizes_common_extensions() {
        assert!(is_image_path(Path::new("docs/screenshot.png")));
        assert!(is_image_path(Path::new("photo.JPEG")));
        assert!(is_image_path(Path::new("icon.svg")));
        assert!(!is_image_path(Path::new("src/main.rs")));
        assert!(!is_image_path(Path::new("README")));
    }

    #[test]
    fn is_text_preview_path_recognizes_code_and_config_files() {
        assert!(is_text_preview_path(Path::new("README.md")));
        assert!(is_text_preview_path(Path::new("crates/app/src/main.rs")));
        assert!(is_text_preview_path(Path::new(".env")));
        assert!(is_text_preview_path(Path::new("Dockerfile")));
        assert!(!is_text_preview_path(Path::new("dist/setup.exe")));
    }

    #[test]
    fn normalize_explorer_path_resolves_dot_without_verbatim_prefix() {
        let resolved = normalize_explorer_path(Path::new("."));
        assert!(resolved.is_absolute());
        assert!(!resolved.to_string_lossy().starts_with(r"\\?\"));
    }

    #[test]
    fn breadcrumb_segments_builds_ordered_ancestors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let nested = dir.path().join("alpha").join("beta");
        fs::create_dir_all(&nested).expect("mkdir");
        let segs = breadcrumb_segments(&nested);
        assert!(segs.len() >= 3);
        let (last_label, last_path) = segs.last().expect("last");
        assert_eq!(last_label, "beta");
        assert_eq!(last_path, &nested);
        let (prev_label, prev_path) = &segs[segs.len() - 2];
        assert_eq!(prev_label, "alpha");
        assert_eq!(prev_path, &dir.path().join("alpha"));
    }

    #[test]
    fn compact_display_path_shortens_home_prefix() {
        if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
            let sample = PathBuf::from(&home).join("Documents").join("App-Dev");
            let compact = compact_display_path(&sample);
            assert!(compact.starts_with('~'));
            assert!(compact.ends_with("App-Dev"));
        }
    }
}
