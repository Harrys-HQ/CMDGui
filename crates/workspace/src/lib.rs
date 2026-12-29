mod command_palette;
mod commands;
mod model;
mod pane_tree;
mod title_bar;
mod welcome_view;
mod workspace_view;

pub use commands::bind_workspace_keys;
pub use model::WorkspaceModel;
pub use workspace_view::WorkspaceView;
