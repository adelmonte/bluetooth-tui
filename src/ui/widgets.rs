//! Common widgets shared by all three apps.

use std::time::{Duration, Instant};

use ratatui::{
    layout::{Alignment, Constraint, Flex, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use super::mouse::MouseMap;
use super::theme::Theme;

pub const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

static ANIMATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn spinner(tick: u64) -> &'static str {
    ANIMATED.store(true, std::sync::atomic::Ordering::Relaxed);
    SPINNER[(tick as usize) % SPINNER.len()]
}

/// Whether the last frame drew something that moves on its own (a spinner),
/// so the next tick needs a redraw. Resets the flag.
pub fn take_animated() -> bool {
    ANIMATED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// Whether a terminal event can change what's on screen. Plain mouse motion
/// (reported constantly with mouse capture on) can't.
pub fn event_redraws(e: &crossterm::event::Event) -> bool {
    !matches!(e, crossterm::event::Event::Mouse(m) if m.kind == crossterm::event::MouseEventKind::Moved)
}

/// A rect of at most `w` x `h`, centred in `area`.
pub fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [v] = Layout::vertical([Constraint::Length(h.min(area.height))]).flex(Flex::Center).areas(area);
    let [r] = Layout::horizontal([Constraint::Length(w.min(area.width))]).flex(Flex::Center).areas(v);
    r
}

pub fn panel<'a>(theme: &Theme, title: &'a str, focused: bool) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.border(focused))
        .title(Span::styled(
            format!(" {title} "),
            if focused { theme.accent().add_modifier(Modifier::BOLD) } else { theme.dim() },
        ))
}

/// Clear `area`, draw a modal frame and return the inner rect.
pub fn popup(f: &mut Frame, area: Rect, theme: &Theme, title: &str) -> Rect {
    f.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.accent())
        .title(Span::styled(format!(" {title} "), theme.accent().add_modifier(Modifier::BOLD)));
    let inner = block.inner(area);
    f.render_widget(block, area);
    inner
}

/// Tab bar: ` Devices   Adapters `. Each tab is clickable. When the
/// titles don't fit, other tabs collapse to their first letters.
pub fn tabs<T: Clone>(
    f: &mut Frame,
    area: Rect,
    titles: &[&str],
    selected: usize,
    theme: &Theme,
    mouse: &mut MouseMap<T>,
    target: impl Fn(usize) -> T,
) {
    // Shorten the other tabs until everything fits: full, 3 letters, 1 letter.
    let short = |t: &str, n: usize| t.chars().take(n).collect::<String>();
    let need = |n: usize| -> usize {
        1 + titles.iter().enumerate().map(|(i, t)| if i == selected { t.width() } else { short(t, n).width() } + 3).sum::<usize>()
    };
    let keep = [usize::MAX, 3, 1].into_iter().find(|&n| need(n) <= area.width as usize).unwrap_or(1);
    let mut x = area.x + 1;
    for (i, t) in titles.iter().enumerate() {
        let label = if i == selected { format!(" {t} ") } else { format!(" {} ", short(t, keep)) };
        let w = label.width() as u16;
        if x + w > area.right() {
            break;
        }
        let style = if i == selected {
            if theme.mono {
                Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
            } else {
                Style::default().fg(theme.accent).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            }
        } else {
            theme.dim()
        };
        let r = Rect::new(x, area.y, w, 1);
        mouse.add(r, target(i));
        f.render_widget(Span::styled(label, style), r);
        x += w + 1;
    }
}

/// Footer of key hints: `Enter connect · s scan · ? help`. Each hint is
/// clickable (registers `target`). Truncates cleanly at the right edge.
pub fn hints<T: Clone>(f: &mut Frame, area: Rect, items: &[(String, String, T)], theme: &Theme, mouse: &mut MouseMap<T>) {
    let mut spans = Vec::new();
    let mut x = area.x;
    for (i, (k, d, t)) in items.iter().enumerate() {
        let sep = if i > 0 { 3 } else { 0 };
        let w = (k.width() + 1 + d.width()) as u16;
        if x + sep + w > area.right() {
            break;
        }
        if i > 0 {
            spans.push(Span::styled(" · ", theme.dim()));
        }
        mouse.add(Rect::new(x + sep, area.y, w, 1), t.clone());
        spans.push(Span::styled(k.clone(), theme.key()));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(d.clone(), theme.dim()));
        x += sep + w;
    }
    f.render_widget(Line::from(spans), area);
}

/// `● on` / `○ off` toggle label.
pub fn toggle(on: bool, theme: &Theme) -> Span<'static> {
    if on {
        Span::styled("● on ", theme.ok())
    } else {
        Span::styled("○ off", theme.dim())
    }
}

/// `[x]` / `[ ]` checkbox.
pub fn checkbox(on: bool, theme: &Theme) -> Span<'static> {
    if on {
        Span::styled("[x]", theme.accent())
    } else {
        Span::styled("[ ]", theme.dim())
    }
}

/// Four-step signal bars from a 0–100 strength.
pub fn signal_bars(strength: u8, theme: &Theme) -> Span<'static> {
    let level = match strength {
        0..=20 => 1,
        21..=45 => 2,
        46..=70 => 3,
        _ => 4,
    };
    let bars = ["▂", "▄", "▆", "█"];
    let s: String = bars.iter().enumerate().map(|(i, b)| if i < level { *b } else { " " }).collect();
    let style = match level {
        1 => theme.error(),
        2 => theme.warn(),
        _ => theme.ok(),
    };
    Span::styled(s, style)
}

/// Compact horizontal bar, e.g. battery or level: `▰▰▰▱▱`.
pub fn mini_bar(pct: u8, cells: usize) -> String {
    let filled = ((pct as usize * cells) + 50) / 100;
    (0..cells).map(|i| if i < filled { '▰' } else { '▱' }).collect()
}

// ---------------------------------------------------------------- toasts

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub level: Level,
    pub text: String,
    pub at: Instant,
}

#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    /// Errors stay longer than info.
    pub ttl: Option<Duration>,
}

impl Toasts {
    pub fn push(&mut self, level: Level, text: impl Into<String>) {
        let text = text.into();
        // Collapse exact repeats so a flapping device doesn't flood the screen.
        self.items.retain(|t| t.text != text);
        self.items.push(Toast { level, text, at: Instant::now() });
        if self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    pub fn prune(&mut self) -> bool {
        let base = self.ttl.unwrap_or(Duration::from_secs(4));
        let before = self.items.len();
        self.items.retain(|t| {
            let ttl = if t.level == Level::Error { base * 2 } else { base };
            t.at.elapsed() < ttl
        });
        before != self.items.len()
    }

    pub fn dismiss_all(&mut self) {
        self.items.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Draw stacked in the bottom-right corner of `area`.
    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let mut y = area.bottom();
        for t in self.items.iter().rev() {
            let (icon, style) = match t.level {
                Level::Info => ("ℹ", theme.info()),
                Level::Ok => ("✓", theme.ok()),
                Level::Warn => ("!", theme.warn()),
                Level::Error => ("✗", theme.error()),
            };
            let max_w = (area.width as usize).saturating_sub(4).min(70);
            let text: String = truncate(&t.text, max_w.saturating_sub(4));
            let w = (text.width() + 6) as u16;
            if y < area.y + 3 {
                break;
            }
            y -= 3;
            let r = Rect::new(area.right().saturating_sub(w + 1), y, w.min(area.width), 3);
            f.render_widget(Clear, r);
            let block = Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(style);
            let p = Paragraph::new(Line::from(vec![Span::styled(format!("{icon} "), style), Span::raw(text)])).block(block);
            f.render_widget(p, r);
        }
    }
}

/// Shortens a line to `w` cells, ending it with `…` when anything was cut.
pub fn fit_line(l: Line<'_>, w: usize) -> Line<'_> {
    if l.width() <= w {
        return l;
    }
    let style = l.style;
    let mut used = 0;
    let mut spans = Vec::new();
    for sp in l.spans {
        let sw = sp.content.width();
        if used + sw < w {
            used += sw;
            spans.push(sp);
        } else {
            spans.push(Span::styled(truncate(&sp.content, w - used), sp.style));
            break;
        }
    }
    Line::from(spans).style(style)
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.width() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = c.to_string().width();
        if w + cw + 1 > max {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    out
}

// ---------------------------------------------------------------- confirm

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmHit {
    Yes,
    No,
}

/// Yes/No dialog. Returns nothing; clicks are reported through `mouse`.
#[allow(clippy::too_many_arguments)]
pub fn confirm<T: Clone>(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    title: &str,
    message: &str,
    yes_label: &str,
    yes_selected: bool,
    mouse: &mut MouseMap<T>,
    target: impl Fn(ConfirmHit) -> T,
) {
    let w = (message.width() as u16 + 6).clamp(36, 70);
    let lines = (message.width() as u16 / (w - 4)) + 1;
    let r = centered(area, w, lines + 5);
    mouse.modal_barrier();
    let inner = popup(f, r, theme, title);
    let [msg, _, buttons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1), Constraint::Length(1)]).areas(inner.inner(ratatui::layout::Margin::new(1, 0)));
    f.render_widget(Paragraph::new(message.to_string()).wrap(Wrap { trim: true }).style(theme.text()), msg);
    let yes = format!("  {yes_label}  ");
    let no = "  Cancel  ".to_string();
    let total = yes.width() + no.width() + 2;
    let start = buttons.x + (buttons.width.saturating_sub(total as u16)) / 2;
    let ys = Rect::new(start, buttons.y, yes.width() as u16, 1);
    let ns = Rect::new(start + yes.width() as u16 + 2, buttons.y, no.width() as u16, 1);
    let btn = |sel: bool| {
        if sel {
            if theme.mono {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default().bg(theme.accent).fg(ratatui::style::Color::Black).add_modifier(Modifier::BOLD)
            }
        } else {
            theme.dim().add_modifier(Modifier::REVERSED)
        }
    };
    f.render_widget(Span::styled(yes, btn(yes_selected)), ys);
    f.render_widget(Span::styled(no, btn(!yes_selected)), ns);
    mouse.add(ys, target(ConfirmHit::Yes));
    mouse.add(ns, target(ConfirmHit::No));
}

// ---------------------------------------------------------------- help

/// One row of the help popup.
pub enum HelpRow {
    Section(String),
    /// keys, description, config name (may be empty)
    Key(String, String, String),
    Text(String),
}

/// Word-wrap `text` to `width` cells. Never returns an empty list.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let need = if cur.is_empty() { word.width() } else { cur.width() + 1 + word.width() };
        if need > width && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
        // A single word longer than the line is hard-split.
        while cur.width() > width {
            let mut head = String::new();
            for c in cur.chars() {
                if head.width() + c.to_string().width() > width {
                    break;
                }
                head.push(c);
            }
            cur = cur[head.len()..].to_string();
            lines.push(head);
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Scrollable help popup. Returns the max scroll so the caller can clamp.
///
/// Laid out as a table: keys, the description (wrapped when long), and the
/// config name used for rebinding, faint, when there's room. Section
/// headings are a coloured rule.
pub fn help(f: &mut Frame, area: Rect, theme: &Theme, title: &str, rows: &[HelpRow], scroll: u16) -> u16 {
    let key_w = rows.iter().filter_map(|r| if let HelpRow::Key(k, _, _) = r { Some(k.width()) } else { None }).max().unwrap_or(8).min(18);
    let name_w = rows.iter().filter_map(|r| if let HelpRow::Key(_, _, n) = r { Some(n.width()) } else { None }).max().unwrap_or(0).min(20);
    let longest = rows.iter().filter_map(|r| if let HelpRow::Key(_, d, _) = r { Some(d.width()) } else { None }).max().unwrap_or(30);
    // Size the popup to the table, so the columns sit close together.
    let room = area.width.saturating_sub(10) as usize;
    let mut show_names = name_w > 0;
    let fixed = |names: bool| key_w + 3 + if names { name_w + 3 } else { 0 };
    if room < fixed(true) + 30 {
        show_names = false;
    }
    let desc_w = longest.min(60).min(room.saturating_sub(fixed(show_names))).max(10);
    let w = fixed(show_names) + desc_w;
    let r = centered(area, (w as u16 + 6).max(title.width() as u16 + 8), area.height.saturating_sub(2).max(10));
    let inner = popup(f, r, theme, title);
    let body = Rect { x: inner.x + 2, width: inner.width.saturating_sub(4), y: inner.y + 1, height: inner.height.saturating_sub(2) };
    let w = body.width as usize;
    // Each section's description column is only as wide as its longest entry.
    let mut sec_w = vec![0usize; rows.len()];
    let mut start = 0;
    for i in 0..=rows.len() {
        if i == rows.len() || matches!(rows[i], HelpRow::Section(_)) {
            let m = rows[start..i].iter().filter_map(|r| if let HelpRow::Key(_, d, _) = r { Some(d.width()) } else { None }).max().unwrap_or(0);
            sec_w[start..i].fill(m.min(desc_w));
            start = i;
        }
    }
    let mut lines: Vec<Line> = Vec::new();
    for (ri, r) in rows.iter().enumerate() {
        let desc_w = sec_w[ri];
        match r {
            HelpRow::Section(s) => {
                if !lines.is_empty() {
                    lines.push(Line::raw(""));
                }
                let rule = w.saturating_sub(s.width() + 1);
                lines.push(Line::from(vec![Span::styled(format!("{s} "), theme.accent()), Span::styled("─".repeat(rule), theme.border(false))]));
            }
            HelpRow::Key(k, d, n) => {
                for (i, part) in wrap(d, desc_w).into_iter().enumerate() {
                    let key = if i == 0 { truncate(k, key_w) } else { String::new() };
                    let mut spans = vec![
                        Span::styled(format!(" {key:<key_w$}  "), theme.accent()),
                        Span::styled(format!("{part:<desc_w$}"), theme.text()),
                    ];
                    if show_names && i == 0 {
                        spans.push(Span::styled(format!("   {}", truncate(n, name_w)), theme.dim()));
                    }
                    lines.push(Line::from(spans));
                }
            }
            HelpRow::Text(t) => {
                for part in wrap(t, w.saturating_sub(1)) {
                    lines.push(Line::from(Span::styled(format!(" {part}"), theme.dim())));
                }
            }
        }
    }
    let max_scroll = (lines.len() as u16).saturating_sub(body.height);
    let scroll = scroll.min(max_scroll);
    f.render_widget(Paragraph::new(lines).scroll((scroll, 0)), body);
    let pos = if max_scroll == 0 { String::new() } else { format!("{}% · ", scroll as usize * 100 / max_scroll as usize) };
    let foot = format!(" {pos}j/k scroll · Esc close ");
    let fr = Rect::new(r.right().saturating_sub(foot.width() as u16 + 2), r.bottom() - 1, foot.width() as u16, 1);
    f.render_widget(Span::styled(foot, theme.dim()), fr);
    max_scroll
}

/// Full-area placeholder for "nothing to show" states (no adapter, daemon down...).
pub fn empty_state(f: &mut Frame, area: Rect, theme: &Theme, title: &str, body: &[&str]) {
    let mut lines = vec![Line::from(Span::styled(title.to_string(), theme.warn().add_modifier(Modifier::BOLD))), Line::raw("")];
    lines.extend(body.iter().map(|b| Line::from(Span::styled(b.to_string(), theme.dim()))));
    let h = lines.len() as u16;
    let r = centered(area, area.width.saturating_sub(4), h);
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center).wrap(Wrap { trim: true }), r);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_on_words() {
        assert_eq!(wrap("one two three four", 9), vec!["one two", "three", "four"]);
        assert_eq!(wrap("", 5), vec![String::new()]);
        assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
    }
}
