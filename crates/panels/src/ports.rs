use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    AppContext as _, AsyncApp, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use std::collections::HashSet;

use crate::process::hidden_command;

/// A TCP port currently listening on the local machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListeningPort {
    port: u16,
    pid: u32,
    address: String,
    protocol: String,
}

impl ListeningPort {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn protocol(&self) -> &str {
        &self.protocol
    }
}

/// Parses Windows `netstat -ano -p tcp` output into sorted, deduplicated listening ports.
pub fn parse_netstat_windows(output: &str) -> Vec<ListeningPort> {
    let mut ports = Vec::new();
    let mut seen = HashSet::new();

    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let proto = parts[0];
        let local_addr = parts[1];
        let state = parts[3];
        let pid_str = parts[4];

        if !proto.eq_ignore_ascii_case("TCP") || !state.eq_ignore_ascii_case("LISTENING") {
            continue;
        }

        let Some((addr, port_str)) = local_addr.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };

        if seen.insert((port, pid)) {
            ports.push(ListeningPort {
                port,
                pid,
                address: addr.to_string(),
                protocol: proto.to_uppercase(),
            });
        }
    }

    ports.sort_by_key(|p| (p.port, p.pid));
    ports
}

pub fn list_listening_ports() -> Result<Vec<ListeningPort>, String> {
    let output = hidden_command("netstat")
        .args(["-ano", "-p", "tcp"])
        .output()
        .map_err(|err| format!("Failed to run netstat: {err}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_netstat_windows(&stdout))
}

pub fn kill_process(pid: u32) -> Result<(), String> {
    let pid_arg = pid.to_string();
    let output = hidden_command("taskkill")
        .args(["/PID", &pid_arg, "/F"])
        .output()
        .map_err(|err| format!("Failed to run taskkill: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Sidebar Port Manager panel listing active TCP listeners with process termination.
pub struct PortPanelView {
    ports: Vec<ListeningPort>,
    loading: bool,
    error: Option<String>,
}

impl PortPanelView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            ports: Vec::new(),
            loading: false,
            error: None,
        };
        view.refresh(cx);
        view
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.loading = true;
        self.error = None;
        cx.notify();

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let result = cx.background_spawn(async move { list_listening_ports() }).await;

            this.update(cx, |view, cx| {
                view.loading = false;
                match result {
                    Ok(ports) => {
                        view.ports = ports;
                        view.error = None;
                    }
                    Err(err) => {
                        view.ports.clear();
                        view.error = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn confirm_kill_port(&self, port: u16, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            alert
                .title(format!("Stop process on port {port}?"))
                .description(format!("PID {pid} will be terminated."))
                .confirm()
                .ok_text("Stop")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    let res = kill_process(pid);
                    view.update(cx, |this, cx| {
                        match res {
                            Ok(()) => {
                                window.push_notification(
                                    format!("Stopped PID {pid} on port {port}"),
                                    cx,
                                );
                                this.refresh(cx);
                            }
                            Err(err) => {
                                window.push_notification(err, cx);
                            }
                        }
                    });
                    true
                })
        });
    }
}

impl Render for PortPanelView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();

        v_flex()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .p_2()
            .gap_1()
            .child(
                h_flex()
                    .px_2()
                    .py_1()
                    .justify_between()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(
                                Icon::new(LucideIcon::Network)
                                    .xsmall()
                                    .text_color(theme.primary),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("PORTS ({})", self.ports.len())),
                            ),
                    )
                    .child(
                        Button::new("ports-refresh")
                            .xsmall()
                            .ghost()
                            .icon(LucideIcon::RefreshCw)
                            .tooltip("Refresh Listening Ports")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh(cx);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("ports-scroll-list")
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
                    .children(
                        (self.ports.is_empty() && !self.loading && self.error.is_none()).then(
                            || {
                                div()
                                    .px_2()
                                    .py_2()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("No listening TCP ports")
                            },
                        ),
                    )
                    .children(self.ports.iter().map(|entry| {
                        let port = entry.port();
                        let pid = entry.pid();
                        let row_id: SharedString = format!("port-row-{port}-{pid}").into();
                        let btn_id: SharedString = format!("kill-port-{port}-{pid}").into();

                        h_flex()
                            .id(row_id)
                            .w_full()
                            .px_2p5()
                            .py_1p5()
                            .justify_between()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border.opacity(0.5))
                            .bg(theme.secondary.opacity(0.55))
                            .hover(|row| row.bg(theme.muted).border_color(theme.border))
                            .child(
                                v_flex()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                h_flex()
                                                    .w(px(10.))
                                                    .h(px(10.))
                                                    .justify_center()
                                                    .items_center()
                                                    .rounded_full()
                                                    .bg(theme.success.opacity(0.25))
                                                    .child(
                                                        div()
                                                            .w(px(5.))
                                                            .h(px(5.))
                                                            .rounded_full()
                                                            .bg(theme.success),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(theme.foreground)
                                                    .child(format!(":{port}")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("PID {pid} · {}", entry.address())),
                                    ),
                            )
                            .child(
                                Button::new(btn_id)
                                    .xsmall()
                                    .ghost()
                                    .label("Stop")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.confirm_kill_port(port, pid, window, cx);
                                    })),
                            )
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipv4_ipv6_dedupes_and_sorts() {
        let sample = "\
  TCP    0.0.0.0:3000           0.0.0.0:0              LISTENING       1234
  TCP    [::]:3000              [::]:0                 LISTENING       1234
  TCP    127.0.0.1:5173         0.0.0.0:0              LISTENING       4567
  TCP    127.0.0.1:5173         127.0.0.1:59000        ESTABLISHED     4567
";
        let ports = parse_netstat_windows(sample);
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].port(), 3000);
        assert_eq!(ports[0].pid(), 1234);
        assert_eq!(ports[1].port(), 5173);
        assert_eq!(ports[1].pid(), 4567);
    }
}
