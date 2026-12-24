//! Serialises a draw list as JSON, for design previews outside Windows.
use crate::theme::Color;
use crate::{Cmd, Rect};

fn rect(r: &Rect) -> String {
    format!("[{},{},{},{}]", r.x, r.y, r.w, r.h)
}

fn color(c: Color) -> String {
    format!("[{},{},{}]", c.0, c.1, c.2)
}

fn string(s: &str) -> String {
    let body: String = s
        .chars()
        .map(|c| match c {
            '"' | '\\' => format!("\\{c}"),
            c if c.is_control() => " ".into(),
            c => c.into(),
        })
        .collect();
    format!("\"{body}\"")
}

pub fn json(cmds: &[Cmd]) -> String {
    let items: Vec<String> = cmds
        .iter()
        .filter_map(|c| {
            Some(match c {
                Cmd::Fill {
                    rect: r,
                    radius,
                    color: c,
                } => {
                    format!("[\"fill\",{},{radius},{}]", rect(r), color(*c))
                }
                Cmd::Gradient {
                    rect: r,
                    radius,
                    from,
                    to,
                } => {
                    format!(
                        "[\"grad\",{},{radius},{},{}]",
                        rect(r),
                        color(*from),
                        color(*to)
                    )
                }
                Cmd::Stroke {
                    rect: r,
                    radius,
                    color: c,
                    width,
                } => {
                    format!("[\"stroke\",{},{radius},{},{width}]", rect(r), color(*c))
                }
                Cmd::Line {
                    from,
                    to,
                    color: c,
                    width,
                } => {
                    format!(
                        "[\"line\",[{},{}],[{},{}],{},{width}]",
                        from.0,
                        from.1,
                        to.0,
                        to.1,
                        color(*c)
                    )
                }
                Cmd::Text {
                    rect: r,
                    text,
                    color: c,
                    size,
                    bold,
                    align,
                } => format!(
                    "[\"text\",{},{},{},{size},{bold},{}]",
                    rect(r),
                    string(text),
                    color(*c),
                    *align as u8
                ),
                Cmd::Field {
                    rect: r,
                    text,
                    color: c,
                    mono,
                    ..
                } => {
                    format!(
                        "[\"text\",{},{},{},13.5,false,0,{mono}]",
                        rect(r),
                        string(text),
                        color(*c)
                    )
                }
                Cmd::Glass {
                    rect: r,
                    radius,
                    color: c,
                    alpha,
                } => {
                    format!("[\"glass\",{},{radius},{},{alpha}]", rect(r), color(*c))
                }
                Cmd::Image { .. } => return None,
            })
        })
        .collect();
    format!("[{}]", items.join(",\n"))
}
