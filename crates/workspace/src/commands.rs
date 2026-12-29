use gpui_kit::{App, KeyBinding, actions};

pub const WORKSPACE_KEY_CONTEXT: &str = "Workspace";

actions!(
    workspace,
    [
        OpenCommandPalette,
        NewTab,
        CloseTab,
        NextTab,
        PrevTab,
        SplitHorizontal,
        SplitVertical,
        ClosePane,
        ToggleZoomPane,
        ToggleBroadcast,
        FindInTerminal,
        OpenSettings,
        ToggleTheme,
        AddWorkspace,
        ShowProjectsPanel,
        ShowFilesPanel,
        ShowGitPanel,
        ShowPortsPanel,
    ]
);

/// Registers shell-safe global keyboard shortcuts for the workspace shell.
pub fn bind_workspace_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-p", OpenCommandPalette, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-k", OpenCommandPalette, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-t", NewTab, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-w", CloseTab, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-tab", NextTab, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-tab", PrevTab, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-d", SplitHorizontal, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-e", SplitVertical, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-x", ClosePane, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-z", ToggleZoomPane, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-b", ToggleBroadcast, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-f", FindInTerminal, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-,", OpenSettings, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-1", ShowProjectsPanel, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-2", ShowFilesPanel, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-3", ShowGitPanel, Some(WORKSPACE_KEY_CONTEXT)),
        KeyBinding::new("ctrl-4", ShowPortsPanel, Some(WORKSPACE_KEY_CONTEXT)),
    ]);
}
