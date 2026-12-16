use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use orgsync_core::{AgendaKind, Document, Field, Interval, Node, TodoConfig, Unit, agenda, merge3};

const SPRINT: &str = include_str!("fixtures/sprint.org");
const NOTES: &str = include_str!("fixtures/notes.org");

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

fn now() -> NaiveDateTime {
    date("2026-12-13").and_hms_opt(10, 0, 0).unwrap()
}

#[test]
fn round_trip_is_lossless() {
    let cases = [
        SPRINT,
        NOTES,
        "",
        "no headings\n",
        "* a",
        "* a\r\n  b\r\n",
        "**\n*\n",
        "* \n",
    ];
    for text in cases {
        assert_eq!(Document::parse(text).render(), text);
    }
}

#[test]
fn parses_structure_and_fields() {
    let document = Document::parse(SPRINT);
    let config = document.todo_config();
    let task = document.nodes[0].view(&config);

    assert_eq!(
        task.id.as_deref(),
        Some("0193b7c2-0000-7000-8000-000000000001")
    );
    assert_eq!(task.keyword.as_deref(), Some("TODO"));
    assert_eq!(task.priority, Some('A'));
    assert_eq!(task.title, "Implement OAuth login");
    assert_eq!(task.tags, ["backend", "auth"]);
    assert_eq!(task.planning.scheduled.unwrap().date, date("2026-12-14"));
    assert_eq!(
        task.planning.deadline.unwrap().warning,
        Some(Interval {
            value: 2,
            unit: Unit::Day
        })
    );
    assert_eq!(document.nodes[0].body(), "  Ticket: PROJ-123\n");
    assert_eq!(
        document.parents(),
        [None, Some(0), Some(0), None, None, Some(4), None]
    );

    let trailing = document.nodes[6].view(&config);
    assert_eq!(
        (trailing.title.as_str(), trailing.tags.as_slice()),
        ("Trailing spaces", ["tag".to_string()].as_slice())
    );

    let notes = Document::parse(NOTES);
    let titles: Vec<String> = notes
        .nodes
        .iter()
        .map(|node| node.view(&config).title)
        .collect();
    assert_eq!(titles, ["Git", "CSS global classes", "Layout", ""]);
    assert!(notes.nodes[2].body().contains("*bold at line start"));
}

#[test]
fn ensure_ids_inserts_drawer_after_planning() {
    let mut document = Document::parse("* TODO a\n  SCHEDULED: <2026-12-14 Mon>\n  body\n** b");
    assert_eq!(document.ensure_ids(), 2);
    assert_eq!(document.ensure_ids(), 0);

    let ids: Vec<String> = document
        .nodes
        .iter()
        .map(|node| node.id().unwrap())
        .collect();
    let expected = format!(
        "* TODO a\n  SCHEDULED: <2026-12-14 Mon>\n  :PROPERTIES:\n  :ID: {}\n  :END:\n  body\n\
         ** b\n   :PROPERTIES:\n   :ID: {}\n   :END:\n",
        ids[0], ids[1]
    );
    assert_eq!(document.render(), expected);
}

#[test]
fn headline_edits_touch_only_their_span() {
    let config = TodoConfig::default();
    let mut node = Node::new(1, "TODO [#A] Title   :x:y:\n  body\n");

    node.set_priority(&config, None);
    assert_eq!(node.raw, "TODO Title   :x:y:\n  body\n");
    node.set_tags(&config, &["z".into()]);
    assert_eq!(node.raw, "TODO Title   :z:\n  body\n");
    node.set_keyword(&config, None);
    node.set_tags(&config, &[]);
    node.set_title(&config, "New title");
    assert_eq!(node.raw, "New title\n  body\n");

    node.set_priority(&config, Some('B'));
    node.set_keyword(&config, Some("TODO"));
    node.set_tags(&config, &["a".into()]);
    assert_eq!(node.raw, "TODO [#B] New title :a:\n  body\n");
}

#[test]
fn done_closes_and_reopen_restores() {
    let config = TodoConfig::default();
    let original = "TODO Task\n  SCHEDULED: <2026-12-14 Mon>\n";
    let mut node = Node::new(1, original);

    node.set_todo(&config, Some("DONE"), now());
    assert_eq!(
        node.raw,
        "DONE Task\n  CLOSED: [2026-12-13 Sun 10:00] SCHEDULED: <2026-12-14 Mon>\n"
    );

    node.set_todo(&config, Some("TODO"), now());
    assert_eq!(node.raw, original);
}

#[test]
fn repeaters_shift_dates_and_log_state() {
    let config = TodoConfig::default();
    let mut node = Node::new(1, "TODO Water plants\n  SCHEDULED: <2026-11-26 Thu +1w>\n");
    node.set_todo(&config, Some("DONE"), now());
    assert_eq!(
        node.raw,
        "TODO Water plants\n  SCHEDULED: <2026-12-03 Thu +1w>\n  :PROPERTIES:\n  \
         :LAST_REPEAT: [2026-12-13 Sun 10:00]\n  :END:\n  :LOGBOOK:\n  \
         - State \"DONE\"       from \"TODO\"       [2026-12-13 Sun 10:00]\n  :END:\n"
    );
    assert_eq!(node.completions(&config), [now()]);

    for (repeater, expected) in [
        ("++1w", "2026-12-17"),
        (".+1w", "2026-12-20"),
        ("+1m", "2026-12-26"),
    ] {
        let mut node = Node::new(
            1,
            format!("TODO Task\n  DEADLINE: <2026-11-26 Thu {repeater}>\n"),
        );
        node.set_todo(&config, Some("DONE"), now());
        assert_eq!(
            node.planning().deadline.unwrap().date,
            date(expected),
            "{repeater}"
        );
    }
}

#[test]
fn agenda_follows_org_semantics() {
    let config = TodoConfig::default();
    let views = |text: &str| -> Vec<_> {
        Document::parse(text)
            .nodes
            .iter()
            .map(|node| node.view(&config))
            .collect()
    };
    let (today, end) = (date("2026-12-13"), date("2026-12-19"));

    let sprint = agenda(&views(SPRINT), today, end, today);
    let standups = sprint.iter().filter(|entry| entry.index == 4).count();
    assert_eq!((sprint.len(), standups), (8, 6));

    let flags = agenda(
        &views(
            "* TODO Late\n  DEADLINE: <2026-12-10 Thu>\n\
             * TODO Soon\n  DEADLINE: <2026-12-20 Sun>\n\
             * TODO Missed\n  SCHEDULED: <2026-12-11 Fri>\n\
             * DONE Old\n  SCHEDULED: <2026-12-11 Fri>\n",
        ),
        today,
        end,
        today,
    );
    let summary: Vec<_> = flags
        .iter()
        .map(|entry| (entry.index, entry.date, entry.kind))
        .collect();
    assert_eq!(
        summary,
        [
            (0, today, AgendaKind::DeadlineOverdue { days: 3 }),
            (1, today, AgendaKind::DeadlineUpcoming { days: 7 }),
            (2, today, AgendaKind::ScheduledPast { days: 2 }),
        ]
    );

    let habit = agenda(
        &views("* TODO Standup\n  SCHEDULED: <2026-12-11 Fri 09:30 +1d>\n"),
        today,
        today,
        today,
    );
    let kinds: Vec<_> = habit.iter().map(|entry| entry.kind).collect();
    assert_eq!(kinds, [AgendaKind::ScheduledPast { days: 2 }]);
}

#[test]
fn repeating_timestamps_show_as_events() {
    let config = TodoConfig::default();
    let document = Document::parse(
        "* Refinement\n  <2026-12-15 Tue 10:00-11:00 +2w>\n\
         * Planning\n  :PROPERTIES:\n  :ID: x\n  :END:\n  <2026-12-16 Wed +2w>\n",
    );
    let views: Vec<_> = document
        .nodes
        .iter()
        .map(|node| node.view(&config))
        .collect();
    let entries = agenda(
        &views,
        date("2026-12-14"),
        date("2027-01-13"),
        date("2026-12-15"),
    );
    let summary: Vec<_> = entries
        .iter()
        .map(|entry| (entry.index, entry.date, entry.kind))
        .collect();
    assert_eq!(
        summary,
        [
            (0, date("2026-12-15"), AgendaKind::Event),
            (1, date("2026-12-16"), AgendaKind::Event),
            (0, date("2026-12-29"), AgendaKind::Event),
            (1, date("2026-12-30"), AgendaKind::Event),
            (0, date("2027-01-12"), AgendaKind::Event),
            (1, date("2027-01-13"), AgendaKind::Event),
        ]
    );
    assert_eq!(entries[0].end_time, NaiveTime::from_hms_opt(11, 0, 0));
}

#[test]
fn clocking_logs_into_logbook_and_merges() {
    let config = TodoConfig::default();
    let base = "TODO Task\n  :PROPERTIES:\n  :ID: x\n  :END:\n  body\n";
    let mut node = Node::new(1, base);
    assert!(node.clock_in(now()));
    assert!(!node.clock_in(now()));
    assert!(node.clock_out(now() + TimeDelta::minutes(95)));
    assert_eq!(
        node.raw,
        "TODO Task\n  :PROPERTIES:\n  :ID: x\n  :END:\n  :LOGBOOK:\n  \
         CLOCK: [2026-12-13 Sun 10:00]--[2026-12-13 Sun 11:35] =>  1:35\n  :END:\n  body\n"
    );
    assert_eq!(node.body(), "  body\n");
    let clock = node.clocks()[0];
    let day = date("2026-12-13").and_hms_opt(11, 0, 0).unwrap();
    assert_eq!(
        clock.minutes_between(day, day + TimeDelta::days(1), day),
        35
    );

    let mut theirs = Node::new(1, base);
    theirs.clock_in(now() + TimeDelta::hours(3));
    let outcome = merge3(1, base, &node.raw, &theirs.raw, &config);
    assert!(outcome.conflicts.is_empty());
    let merged = Node::new(1, outcome.raw);
    assert_eq!(merged.clocks().len(), 2);
    assert_eq!(merged.body(), "  body\n");
}

#[test]
fn merge_combines_disjoint_changes() {
    let config = TodoConfig::default();
    let base = "TODO Task :a:\n  SCHEDULED: <2026-12-14 Mon>\n  line1\n  line2\n  line3\n";
    let ours = "TODO Task :a:\n  SCHEDULED: <2026-12-15 Tue>\n  line1 edited\n  line2\n  line3\n";
    let theirs =
        "TODO Task :a:b:\n  SCHEDULED: <2026-12-14 Mon>\n  line1\n  line2\n  line3 edited\n";

    let outcome = merge3(1, base, ours, theirs, &config);
    assert_eq!(
        outcome.raw,
        "TODO Task :a:b:\n  SCHEDULED: <2026-12-15 Tue>\n  line1 edited\n  line2\n  line3 edited\n"
    );
    assert!(outcome.conflicts.is_empty());
}

#[test]
fn merge_conflicts_keep_server_version() {
    let config = TodoConfig::default();
    let theirs = "TODO Theirs title\n  theirs body\n";
    let outcome = merge3(
        1,
        "TODO Task\n  body\n",
        "TODO Ours title\n  ours body\n",
        theirs,
        &config,
    );
    assert_eq!(outcome.raw, theirs);
    assert_eq!(outcome.conflicts, [Field::Title, Field::Body]);
}

#[test]
fn custom_todo_keywords() {
    let document = Document::parse(
        "#+TODO: TODO(t) NEXT | DONE(d!) CANCELLED\n* NEXT Review PR\n* CANCELLED Old idea\n* Plain heading\n",
    );
    let config = document.todo_config();
    assert_eq!(
        (config.todo.as_slice(), config.done.as_slice()),
        (
            ["TODO".to_string(), "NEXT".to_string()].as_slice(),
            ["DONE".to_string(), "CANCELLED".to_string()].as_slice(),
        )
    );

    let views: Vec<_> = document
        .nodes
        .iter()
        .map(|node| node.view(&config))
        .collect();
    assert_eq!(
        (views[0].keyword.as_deref(), views[0].is_done),
        (Some("NEXT"), false)
    );
    assert_eq!(
        (views[1].keyword.as_deref(), views[1].is_done),
        (Some("CANCELLED"), true)
    );
    assert_eq!(
        (views[2].keyword.as_deref(), views[2].title.as_str()),
        (None, "Plain heading")
    );
}

#[test]
fn positions_sort_between_neighbours() {
    let first = orgsync_core::position_between(None, None);
    let last = orgsync_core::position_between(Some(&first), None);
    let middle = orgsync_core::position_between(Some(&first), Some(&last));
    let tight = orgsync_core::position_between(Some(&first), Some(&middle));
    assert!(first < tight && tight < middle && middle < last);

    let mut previous = String::new();
    for _ in 0..200 {
        let next = orgsync_core::position_between(Some(&previous), None);
        assert!(next > previous && !next.ends_with('0'));
        previous = next;
    }
}
