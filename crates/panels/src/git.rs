use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, AsyncApp, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::process::hidden_command;

/// A single modified/untracked entry from `git status --porcelain=v1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitFileChange {
    status: String,
    path: String,
}

impl GitFileChange {
    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

/// A Git worktree entry parsed from `git worktree list --porcelain`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitWorktree {
    path: PathBuf,
    branch: String,
    head: String,
    is_main: bool,
}

impl GitWorktree {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn head(&self) -> &str {
        &self.head
    }

    pub fn is_main(&self) -> bool {
        self.is_main
    }
}

/// Parsed branch and working-tree changes for a Git repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitSnapshot {
    branch: String,
    changes: Vec<GitFileChange>,
}

impl GitSnapshot {
    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn changes(&self) -> &[GitFileChange] {
        &self.changes
    }
}

/// Parses `git status --porcelain=v1 -b` output into a `GitSnapshot`.
pub fn parse_git_status(output: &str) -> GitSnapshot {
    let mut branch = "detached".to_string();
    let mut changes = Vec::new();

    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let head = rest.split("...").next().unwrap_or(rest).trim();
            if let Some(initial) = head.strip_prefix("No commits yet on ") {
                branch = initial.trim().to_string();
            } else if !head.is_empty() {
                branch = head.to_string();
            }
            continue;
        }

        if line.len() >= 4 {
            let status = line[..2].trim().to_string();
            let path = line[3..].trim().to_string();
            if !path.is_empty() {
                changes.push(GitFileChange { status, path });
            }
        }
    }

    GitSnapshot { branch, changes }
}

/// Parses `git worktree list --porcelain` output into `GitWorktree` entries.
pub fn parse_worktree_list(output: &str) -> Vec<GitWorktree> {
    let mut worktrees = Vec::new();
    let mut cur_path: Option<PathBuf> = None;
    let mut cur_head = String::new();
    let mut cur_branch = "detached".to_string();

    let flush = |worktrees: &mut Vec<GitWorktree>,
                 path: &mut Option<PathBuf>,
                 head: &mut String,
                 branch: &mut String| {
        if let Some(p) = path.take() {
            let is_main = worktrees.is_empty();
            worktrees.push(GitWorktree {
                path: p,
                branch: std::mem::replace(branch, "detached".to_string()),
                head: std::mem::take(head),
                is_main,
            });
        }
    };

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut worktrees, &mut cur_path, &mut cur_head, &mut cur_branch);
            continue;
        }
        if let Some(p) = trimmed.strip_prefix("worktree ") {
            flush(&mut worktrees, &mut cur_path, &mut cur_head, &mut cur_branch);
            cur_path = Some(PathBuf::from(p.trim()));
        } else if let Some(h) = trimmed.strip_prefix("HEAD ") {
            cur_head = h.trim().chars().take(7).collect();
        } else if let Some(b) = trimmed.strip_prefix("branch ") {
            let b = b.trim();
            cur_branch = b.strip_prefix("refs/heads/").unwrap_or(b).to_string();
        }
    }
    flush(&mut worktrees, &mut cur_path, &mut cur_head, &mut cur_branch);

    worktrees
}

fn run_git_checked(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = hidden_command("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|err| format!("Failed to run git: {err}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "Git command failed".to_string()
        } else {
            stderr
        })
    }
}

pub fn inspect_git_repo(root: &Path) -> Result<GitSnapshot, String> {
    let stdout = run_git_checked(root, &["status", "--porcelain=v1", "-b"])?;
    Ok(parse_git_status(&stdout))
}

pub fn list_git_worktrees(root: &Path) -> Result<Vec<GitWorktree>, String> {
    let stdout = run_git_checked(root, &["worktree", "list", "--porcelain"])?;
    Ok(parse_worktree_list(&stdout))
}

pub fn add_git_worktree(root: &Path, target_path: &Path, branch: &str) -> Result<(), String> {
    let trimmed = branch.trim();
    if trimmed.is_empty() {
        return Err("Branch name cannot be empty".to_string());
    }
    let target_str = target_path.to_string_lossy().to_string();
    run_git_checked(root, &["worktree", "add", "-b", trimmed, &target_str]).map(|_| ())
}

/// Copies top-level `.env` / `.env.*` files (excluding example/sample/template) and any
/// files listed in `.worktreeinclude` from `source_root` to `target_root` without overwriting.
pub fn copy_worktree_env_files(source_root: &Path, target_root: &Path) -> usize {
    let mut copied = 0usize;
    let copy_if_missing = |src: &Path, dst: &Path, copied: &mut usize| {
        if src.is_file() && !dst.exists() {
            if let Some(parent) = dst.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if fs::copy(src, dst).is_ok() {
                *copied += 1;
            }
        }
    };

    if let Ok(entries) = fs::read_dir(source_root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let is_env = lower == ".env" || lower.starts_with(".env.");
            let is_template = lower.ends_with(".example")
                || lower.ends_with(".sample")
                || lower.ends_with(".template");
            if is_env && !is_template {
                copy_if_missing(&entry.path(), &target_root.join(&name), &mut copied);
            }
        }
    }

    let include_file = source_root.join(".worktreeinclude");
    if let Ok(contents) = fs::read_to_string(include_file) {
        for raw_line in contents.lines() {
            let rel = raw_line.trim();
            if rel.is_empty() || rel.starts_with('#') {
                continue;
            }
            let rel_path = Path::new(rel);
            if rel_path.is_absolute()
                || rel_path
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                continue;
            }
            copy_if_missing(&source_root.join(rel_path), &target_root.join(rel_path), &mut copied);
        }
    }

    copied
}

pub fn remove_git_worktree(root: &Path, target_path: &Path) -> Result<(), String> {
    let target_str = target_path.to_string_lossy().to_string();
    run_git_checked(root, &["worktree", "remove", &target_str]).map(|_| ())
}

pub fn git_stage_all(root: &Path) -> Result<(), String> {
    run_git_checked(root, &["add", "-A"]).map(|_| ())
}

pub fn git_unstage_all(root: &Path) -> Result<(), String> {
    run_git_checked(root, &["reset"]).map(|_| ())
}

pub fn git_commit(root: &Path, message: &str) -> Result<(), String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err("Commit message cannot be empty".to_string());
    }
    run_git_checked(root, &["commit", "-m", trimmed]).map(|_| ())
}

pub fn git_pull(root: &Path) -> Result<(), String> {
    run_git_checked(root, &["pull"]).map(|_| ())
}

pub fn git_push(root: &Path) -> Result<(), String> {
    run_git_checked(root, &["push"]).map(|_| ())
}

pub fn git_diff_file(root: &Path, file_path: &str) -> Result<String, String> {
    let diff = run_git_checked(root, &["diff", "--", file_path])?;
    if diff.trim().is_empty() {
        Ok("No unstaged diff (file may be staged or untracked).".to_string())
    } else {
        Ok(diff)
    }
}

pub type OnOpenWorktree = Rc<dyn Fn(PathBuf, String, &mut Window, &mut App)>;
pub type OnOpenWorktreeCli = Rc<dyn Fn(PathBuf, String, Option<String>, &mut Window, &mut App)>;

/// Sidebar Git Manager panel bound to the active workspace root, with worktree support.
pub struct GitPanelView {
    root_path: PathBuf,
    snapshot: Option<GitSnapshot>,
    worktrees: Vec<GitWorktree>,
    on_open_worktree: Option<OnOpenWorktree>,
    on_open_worktree_cli: Option<OnOpenWorktreeCli>,
    commit_input: Entity<InputState>,
    loading: bool,
    error: Option<String>,
}

impl GitPanelView {
    pub fn new(
        root_path: PathBuf,
        on_open_worktree: Option<OnOpenWorktree>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let commit_input = cx.new(|cx| InputState::new(window, cx).placeholder("Commit message..."));
        let mut view = Self {
            root_path,
            snapshot: None,
            worktrees: Vec::new(),
            on_open_worktree,
            on_open_worktree_cli: None,
            commit_input,
            loading: false,
            error: None,
        };
        view.refresh(cx);
        view
    }

    pub fn set_on_open_worktree_cli(&mut self, cb: OnOpenWorktreeCli) {
        self.on_open_worktree_cli = Some(cb);
    }

    pub fn set_root(&mut self, root_path: PathBuf, cx: &mut Context<Self>) {
        if self.root_path != root_path {
            self.root_path = root_path;
            self.refresh(cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let root = self.root_path.clone();
        self.loading = true;
        self.error = None;
        cx.notify();

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let result = cx
                .background_spawn(async move {
                    let snap = inspect_git_repo(&root)?;
                    let wts = list_git_worktrees(&root).unwrap_or_default();
                    Ok::<_, String>((snap, wts))
                })
                .await;

            this.update(cx, |view, cx| {
                view.loading = false;
                match result {
                    Ok((snapshot, worktrees)) => {
                        view.snapshot = Some(snapshot);
                        view.worktrees = worktrees;
                        view.error = None;
                    }
                    Err(err) => {
                        view.snapshot = None;
                        view.worktrees.clear();
                        view.error = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn run_bg_op(
        &mut self,
        notice: &'static str,
        op: impl FnOnce(PathBuf) -> Result<(), String> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root_path.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx.background_spawn(async move { op(root) }).await;
            this.update_in(cx, |view, window, cx| match res {
                Ok(()) => {
                    window.push_notification(notice, cx);
                    view.refresh(cx);
                }
                Err(err) => window.push_notification(err, cx),
            })
            .ok();
        })
        .detach();
    }

    fn open_add_worktree_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let root = self.root_path.clone();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("New branch name (e.g. feat-ui)..."));
        input.update(cx, |s, cx| s.focus(window, cx));

        window.open_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let input_clone = input.clone();
            let root = root.clone();
            dialog
                .title("New Git Worktree")
                .child(Input::new(&input))
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(DialogClose::new().child(Button::new("wt-cancel").outline().label("Cancel")))
                        .child(
                            Button::new("wt-create")
                                .primary()
                                .label("Create Worktree")
                                .on_click(move |_, window, cx| {
                                    let branch = input_clone.read(cx).value().trim().to_string();
                                    let folder_name = root
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("repo");
                                    let safe_branch = branch.replace(['/', '\\', ' '], "-");
                                    let target = root
                                        .parent()
                                        .unwrap_or(&root)
                                        .join(format!("{folder_name}-{safe_branch}"));
                                    match add_git_worktree(&root, &target, &branch) {
                                        Ok(()) => {
                                            let copied = copy_worktree_env_files(&root, &target);
                                            window.close_dialog(cx);
                                            let notice = if copied > 0 {
                                                format!("Created worktree \"{branch}\" (+{copied} env file(s))")
                                            } else {
                                                format!("Created worktree \"{branch}\"")
                                            };
                                            window.push_notification(notice, cx);
                                            view.update(cx, |this, cx| this.refresh(cx));
                                        }
                                        Err(err) => window.push_notification(err, cx),
                                    }
                                }),
                        ),
                )
        });
    }

    fn confirm_remove_worktree(&self, wt: GitWorktree, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let root = self.root_path.clone();
        let wt_path = wt.path().to_path_buf();
        let branch = wt.branch().to_string();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            let root = root.clone();
            let wt_path = wt_path.clone();
            let branch_note = branch.clone();
            alert
                .title(format!("Remove worktree \"{branch}\"?"))
                .description(format!("{}", wt_path.display()))
                .confirm()
                .ok_text("Remove")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    match remove_git_worktree(&root, &wt_path) {
                        Ok(()) => {
                            window.push_notification(
                                format!("Removed worktree \"{branch_note}\""),
                                cx,
                            );
                            view.update(cx, |this, cx| this.refresh(cx));
                        }
                        Err(err) => window.push_notification(err, cx),
                    }
                    true
                })
        });
    }

    fn open_diff(&self, file_path: String, window: &mut Window, cx: &mut Context<Self>) {
        let diff_text = git_diff_file(&self.root_path, &file_path)
            .unwrap_or_else(|err| format!("Error: {err}"));
        window.open_dialog(cx, move |dialog, _, cx| {
            let theme = cx.theme();
            let bg = theme.background;
            let fg = theme.foreground;
            let add_fg = theme.success;
            let add_bg = theme.success.opacity(0.12);
            let del_fg = theme.danger;
            let del_bg = theme.danger.opacity(0.12);
            let hunk_fg = theme.primary_hover;
            let lines: Vec<String> = diff_text.lines().map(str::to_string).collect();

            dialog
                .w(px(680.))
                .title(format!("Diff — {file_path}"))
                .child(
                    v_flex()
                        .id("git-diff-scroll")
                        .max_h(px(400.))
                        .overflow_y_scroll()
                        .p_2()
                        .gap_0p5()
                        .rounded_lg()
                        .bg(bg)
                        .font_family("Consolas")
                        .text_xs()
                        .children(lines.into_iter().map(move |line| {
                            let (color, line_bg) = if line.starts_with('+') && !line.starts_with("+++") {
                                (add_fg, Some(add_bg))
                            } else if line.starts_with('-') && !line.starts_with("---") {
                                (del_fg, Some(del_bg))
                            } else if line.starts_with("@@") {
                                (hunk_fg, None)
                            } else {
                                (fg, None)
                            };
                            let mut row = div().px_2().py_0p5().rounded_sm().text_color(color);
                            if let Some(b) = line_bg {
                                row = row.bg(b);
                            }
                            row.child(line)
                        })),
                )
                .footer(
                    DialogFooter::new().child(
                        DialogClose::new().child(Button::new("diff-close").primary().label("Close")),
                    ),
                )
        });
    }
}

impl Render for GitPanelView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let branch = self
            .snapshot
            .as_ref()
            .map(|s| s.branch().to_string())
            .unwrap_or_else(|| "Git".to_string());

        v_flex()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .p_2()
            .gap_2()
            .child(
                h_flex()
                    .px_2()
                    .py_1()
                    .justify_between()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(
                                Icon::new(LucideIcon::GitBranch)
                                    .xsmall()
                                    .text_color(theme.primary),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child(branch),
                            ),
                    )
                    .child(
                        Button::new("git-refresh")
                            .xsmall()
                            .ghost()
                            .icon(LucideIcon::RefreshCw)
                            .tooltip("Refresh Git Status")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh(cx);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .px_2()
                    .gap_1()
                    .child(Input::new(&self.commit_input).xsmall())
                    .child(
                        h_flex()
                            .gap_1()
                            .flex_wrap()
                            .child(
                                Button::new("git-commit")
                                    .xsmall()
                                    .primary()
                                    .label("Commit")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let msg = this.commit_input.read(cx).value().to_string();
                                        this.run_bg_op(
                                            "Committed changes",
                                            move |root| git_commit(&root, &msg),
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("git-stage-all")
                                    .xsmall()
                                    .outline()
                                    .label("Stage")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_bg_op(
                                            "Staged all changes",
                                            |root| git_stage_all(&root),
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("git-unstage-all")
                                    .xsmall()
                                    .outline()
                                    .label("Unstage")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_bg_op(
                                            "Unstaged all changes",
                                            |root| git_unstage_all(&root),
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("git-pull")
                                    .xsmall()
                                    .ghost()
                                    .label("Pull")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_bg_op("Pulled latest", |r| git_pull(&r), window, cx);
                                    })),
                            )
                            .child(
                                Button::new("git-push")
                                    .xsmall()
                                    .ghost()
                                    .label("Push")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_bg_op("Pushed commits", |r| git_push(&r), window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .id("git-scroll-list")
                    .flex_1()
                    .overflow_y_scroll()
                    .gap_0p5()
                    .children(self.error.as_ref().map(|err| {
                        div()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .text_color(theme.danger)
                            .child(err.clone())
                    }))
                    .children(self.snapshot.as_ref().and_then(|snap| {
                        (snap.changes().is_empty() && !self.loading).then(|| {
                            div()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Working tree clean")
                        })
                    }))
                    .children(
                        self.snapshot
                            .iter()
                            .flat_map(|snap| snap.changes().iter())
                            .map(|change| {
                                let file_path = change.path().to_string();
                                let id: SharedString = format!("git-{}", change.path()).into();
                                let status_color = match change.status() {
                                    "A" => theme.success,
                                    "D" => theme.danger,
                                    "??" => theme.primary,
                                    _ => theme.warning,
                                };
                                h_flex()
                                    .id(id)
                                    .w_full()
                                    .px_2()
                                    .py_1()
                                    .gap_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(|row| row.bg(theme.muted))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_diff(file_path.clone(), window, cx);
                                    }))
                                    .child(
                                        h_flex()
                                            .w(px(24.))
                                            .py_0p5()
                                            .justify_center()
                                            .rounded_sm()
                                            .bg(status_color.opacity(0.15))
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(status_color)
                                            .child(change.status().to_string()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .text_xs()
                                            .text_color(theme.foreground)
                                            .child(change.path().to_string()),
                                    )
                            }),
                    ),
            )
            .children((!self.worktrees.is_empty()).then(|| {
                v_flex()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .gap_1()
                    .child(
                        h_flex()
                            .px_2()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("WORKTREES ({})", self.worktrees.len())),
                            )
                            .child(
                                Button::new("add-worktree")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::Plus)
                                    .tooltip("New Git Worktree")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_add_worktree_dialog(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .id("git-worktrees-scroll")
                            .max_h(px(140.))
                            .overflow_y_scroll()
                            .gap_1()
                            .children(self.worktrees.iter().map(|wt| {
                                let wt_open_path = wt.path().to_path_buf();
                                let wt_open_branch = wt.branch().to_string();
                                let wt_cli_path = wt.path().to_path_buf();
                                let wt_cli_branch = wt.branch().to_string();
                                let wt_rm = wt.clone();
                                let is_main = wt.is_main();
                                let id: SharedString =
                                    format!("wt-{}", wt.path().display()).into();

                                h_flex()
                                    .id(id)
                                    .w_full()
                                    .px_2()
                                    .py_1()
                                    .gap_1()
                                    .justify_between()
                                    .rounded_md()
                                    .bg(theme.secondary.opacity(0.6))
                                    .border_1()
                                    .border_color(theme.border.opacity(0.5))
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_medium()
                                                    .text_color(theme.foreground)
                                                    .child(wt.branch().to_string()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child(wt.head().to_string()),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_0p5()
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "open-wt-ai-{}",
                                                    wt.path().display()
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .icon(LucideIcon::Sparkles)
                                                .tooltip("Open Worktree with AI CLI")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    if let Some(cb) = &this.on_open_worktree_cli {
                                                        cb(
                                                            wt_cli_path.clone(),
                                                            wt_cli_branch.clone(),
                                                            None,
                                                            window,
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "open-wt-{}",
                                                    wt.path().display()
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .icon(LucideIcon::Play)
                                                .tooltip("Open Worktree in Terminal")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    if let Some(cb) = &this.on_open_worktree {
                                                        cb(
                                                            wt_open_path.clone(),
                                                            wt_open_branch.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            )
                                            .children((!is_main).then(|| {
                                                Button::new(SharedString::from(format!(
                                                    "rm-wt-{}",
                                                    wt.path().display()
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .icon(LucideIcon::Close)
                                                .tooltip("Remove Worktree")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.confirm_remove_worktree(
                                                        wt_rm.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                            })),
                                    )
                            })),
                    )
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_and_changes() {
        let sample = "## main...origin/main\n M crates/app/src/main.rs\n?? new_file.txt\nA  staged.rs\n";
        let snap = parse_git_status(sample);
        assert_eq!(snap.branch(), "main");
        assert_eq!(snap.changes().len(), 3);
        assert_eq!(snap.changes()[0].status(), "M");
        assert_eq!(snap.changes()[0].path(), "crates/app/src/main.rs");
        assert_eq!(snap.changes()[1].status(), "??");
        assert_eq!(snap.changes()[2].status(), "A");
    }

    #[test]
    fn parses_initial_branch_clean() {
        let sample = "## No commits yet on master\n";
        let snap = parse_git_status(sample);
        assert_eq!(snap.branch(), "master");
        assert!(snap.changes().is_empty());
    }

    #[test]
    fn parses_git_worktree_porcelain() {
        let sample = "\
worktree C:/repo/main
HEAD 1234567890abcdef
branch refs/heads/main

worktree C:/repo/feat-ui
HEAD abcdef1234567890
branch refs/heads/feat-ui
";
        let wts = parse_worktree_list(sample);
        assert_eq!(wts.len(), 2);
        assert!(wts[0].is_main());
        assert_eq!(wts[0].branch(), "main");
        assert_eq!(wts[0].head(), "1234567");
        assert!(!wts[1].is_main());
        assert_eq!(wts[1].branch(), "feat-ui");
    }

    #[test]
    fn git_diff_file_returns_unified_diff_for_modified_file() {
        let unique = format!(
            "cmdgui-git-diff-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let run_git = |args: &[&str]| {
            let out = hidden_command("git")
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("run git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&["init"]);
        run_git(&["config", "user.email", "test@example.com"]);
        run_git(&["config", "user.name", "Test"]);
        let file = dir.join("hello.txt");
        std::fs::write(&file, "old line\n").expect("write initial");
        run_git(&["add", "hello.txt"]);
        run_git(&["commit", "-m", "init"]);

        std::fs::write(&file, "new line\n").expect("modify file");
        let diff = git_diff_file(&dir, "hello.txt").expect("git_diff_file");
        assert!(diff.contains("@@"), "diff missing hunk header: {diff}");
        assert!(diff.contains("-old line"), "diff missing deletion: {diff}");
        assert!(diff.contains("+new line"), "diff missing addition: {diff}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_worktree_env_files_copies_dotenv_and_worktreeinclude() {
        let src = tempfile::tempdir().expect("src");
        let dst = tempfile::tempdir().expect("dst");
        fs::write(src.path().join(".env"), "API_KEY=123").unwrap();
        fs::write(src.path().join(".env.local"), "PORT=3000").unwrap();
        fs::write(src.path().join(".env.example"), "API_KEY=").unwrap();
        fs::create_dir_all(src.path().join("config")).unwrap();
        fs::write(src.path().join("config/local.json"), "{}").unwrap();
        fs::write(
            src.path().join(".worktreeinclude"),
            "# local config\nconfig/local.json\n",
        )
        .unwrap();

        let copied = copy_worktree_env_files(src.path(), dst.path());
        assert_eq!(copied, 3);
        assert!(dst.path().join(".env").is_file());
        assert!(dst.path().join(".env.local").is_file());
        assert!(!dst.path().join(".env.example").exists());
        assert!(dst.path().join("config/local.json").is_file());
    }
}
