use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use chrono::{NaiveDate, TimeDelta};
use orgsync_core::{AgendaKind, Document, NodeView, agenda};

use crate::workspace;

pub fn render_agenda(root: &Path, today: NaiveDate, days: i64) -> Result<String> {
    let mut warnings = Vec::new();
    let mut views: Vec<NodeView> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    for file in workspace::scan(root, &mut warnings)? {
        let document = Document::parse(&file.text);
        let config = document.todo_config();
        for node in &document.nodes {
            views.push(node.view(&config));
            paths.push(file.path.clone());
        }
    }

    let to = today + TimeDelta::days(days.max(1) - 1);
    let mut output = String::new();
    let mut current: Option<NaiveDate> = None;
    for entry in agenda(&views, today, to, today) {
        if current != Some(entry.date) {
            let marker = if entry.date == today { "  (today)" } else { "" };
            writeln!(output, "{}{marker}", entry.date.format("%A %Y-%m-%d"))?;
            current = Some(entry.date);
        }
        let view = &views[entry.index];
        let time = entry.time.map_or_else(
            || "     ".to_string(),
            |time| time.format("%H:%M").to_string(),
        );
        let tags = if view.tags.is_empty() {
            String::new()
        } else {
            format!(" :{}:", view.tags.join(":"))
        };
        writeln!(
            output,
            "  {time}  {:<12} {:<5} {}{tags}  ({})",
            label(entry.kind),
            view.keyword.as_deref().unwrap_or_default(),
            view.title,
            paths[entry.index]
        )?;
    }
    if output.is_empty() {
        output.push_str("nothing scheduled\n");
    }
    for warning in warnings {
        writeln!(output, "warning: {warning}")?;
    }
    Ok(output)
}

fn label(kind: AgendaKind) -> String {
    match kind {
        AgendaKind::Scheduled => "scheduled".into(),
        AgendaKind::ScheduledPast { days } => format!("sched. {days}x"),
        AgendaKind::Deadline => "deadline".into(),
        AgendaKind::DeadlineUpcoming { days } => format!("in {days} d."),
        AgendaKind::DeadlineOverdue { days } => format!("{days} d. ago"),
        AgendaKind::Event => "event".into(),
    }
}
