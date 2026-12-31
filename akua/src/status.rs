//! `akua`: what runs, may a server fail, what is to do. A person reads it, an agent takes `--json`.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// What a person can use of an answer of the bucket. It often comes as XML, with numbers that help nobody here.
pub fn reason(error: &str) -> String {
    let inside = error.split_once("<Message>").and_then(|(_, rest)| rest.split_once("</Message>")).map(|(message, _)| message);
    inside.filter(|message| !message.is_empty()).unwrap_or(error).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the asked server sees.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Facts {
    pub apps: Vec<String>,
    pub servers: Vec<Server>,
    /// What was confirmed and may be missing all the same: the last time for each server. Nothing if no server could say.
    #[serde(default)]
    pub losses: Option<Vec<Loss>>,
    /// Objects of an app that do not open, because something confirmed of theirs is not safe, and why.
    #[serde(default)]
    pub closed: BTreeMap<String, String>,
    /// Objects that stay closed on every server until the owner decides.
    #[serde(default)]
    pub disputed: BTreeMap<String, Disputed>,
    /// Servers that are gone and whose objects nobody can bring back yet, and why.
    #[serde(default)]
    pub failing: BTreeMap<String, String>,
    /// Who it is that says all this.
    #[serde(default)]
    pub asked: Option<String>,
}

/// A server had confirmed something, only one other disk had it as well, and that one did not come back in time.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Loss {
    /// Who had confirmed it. Nobody knows this any more once the server left the cloud.
    pub server: Option<String>,
    pub seconds_ago: u64,
}

/// Two sound copies of one write of an object differ, and nobody can tell which one was confirmed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Disputed {
    pub seconds_ago: u64,
    /// That one and those after it, as far as cello found them.
    pub writes: u64,
}

impl Disputed {
    /// What it costs to open the object again.
    pub fn given_up(&self) -> String {
        let writes = if self.writes == 1 { "Der eine Schreibvorgang danach fehlt, seine".into() } else { format!("Die {} Schreibvorgänge danach fehlen, ihre", self.writes) };
        format!("Es öffnet dann mit dem Stand von vor {}. {writes} Fassungen bleiben im gemeinsamen Speicher liegen. Was danach gelöscht wurde, kann wieder da sein, ein gelöschtes Unterobjekt aber meist leer.", duration(self.seconds_ago))
    }
}

/// The app of an object, and the object as a person reads it. cello calls it `Shelf.shop:5a1de82d…`, and a facet of it
/// `Shelf.shop:5a1de82d…/facets/0b7e31c4…`. Only the facet does not open then, the object above it runs.
pub fn spoken(object: &str) -> (&str, String) {
    let (kind, id) = object.split_once(':').unwrap_or((object, ""));
    let (class, app) = kind.split_once('.').unwrap_or((kind, ""));
    let short = |id: &str| id.chars().take(8).collect::<String>();
    let whole = format!("{class} {}", short(id));
    (app, id.rsplit_once("/facets/").map_or(whole.clone(), |(_, facet)| format!("das Unterobjekt {} von {whole}", short(facet))))
}

/// A server does not start yet, because the disk of this other one may have confirmed orders that nobody else has.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Awaited {
    pub server: String,
    /// Then it starts without it, and what only that one had is a loss. Nothing while the other one runs: then it is not given up.
    pub seconds_left: Option<u64>,
    /// The other one answers, but only this.
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Server {
    pub name: String,
    pub id: String,
    pub state: ServerState,
    /// Since when it is gone, if this is known.
    pub gone_seconds: Option<u64>,
    #[serde(default)]
    pub awaits: Vec<Awaited>,
    /// It does not start, because the bucket takes nothing from it or does not answer. This is what the bucket says.
    #[serde(default)]
    pub bucket_error: Option<String>,
    /// It does not answer the asked server, and still the bucket shows that it runs: the line between the two is broken.
    #[serde(default)]
    pub runs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServerState {
    /// Without an app: ready for one.
    Running,
    /// It starts, or did not answer just now.
    NotReady,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// This laptop knows no cloud yet.
    NoCloud,
    NoServerAnswers,
    NoApp,
    AppStarting,
    AppRunning,
}

/// Why a server waits instead of starting.
pub const ONLY_THERE: &str = "Dort kann Bestätigtes liegen, das es sonst nirgends gibt.";
/// Long enough to be read. The bucket remembers it forever.
const TELL_A_LOSS: u64 = 7 * 86_400;

/// The same for person and agent.
#[derive(Debug, Serialize)]
pub struct Report {
    pub state: State,
    pub summary: String,
    pub apps: Vec<String>,
    pub may_lose_a_server: bool,
    pub servers: Vec<Server>,
    pub losses: Option<Vec<Loss>>,
    pub todo: Vec<Todo>,
}

#[derive(Debug, Serialize)]
pub struct Todo {
    pub text: String,
    pub command: Option<String>,
}

fn todo(text: impl Into<String>, command: Option<&str>) -> Todo {
    Todo { text: text.into(), command: command.map(str::to_owned) }
}

impl Report {
    pub fn without_servers(state: State, summary: &str, text: &str, command: Option<String>) -> Self {
        Self { state, summary: summary.into(), apps: vec![], may_lose_a_server: false, servers: vec![], losses: None, todo: vec![Todo { text: text.into(), command }] }
    }

    pub fn new(facts: Facts) -> Self {
        let names = |state, runs| facts.servers.iter().filter(|s| s.state == state && s.runs == runs).map(|s| s.name.as_str()).collect::<Vec<_>>();
        let (running, waiting, gone) = (names(ServerState::Running, false), names(ServerState::NotReady, false), names(ServerState::Gone, false));
        let asked = facts.asked.as_deref().unwrap_or("der gefragte Server");
        let state = match (facts.apps.len(), running.len()) {
            (0, _) => State::NoApp,
            (_, 0) => State::AppStarting,
            _ => State::AppRunning,
        };
        // One that is on answers at once. Only one that is off needs somebody to switch it on.
        let awaited = || facts.servers.iter().flat_map(|s| s.awaits.iter().map(move |other| (s.name.as_str(), other)));
        let waits: Vec<_> = facts.servers.iter().filter_map(|s| {
            let off: Vec<_> = s.awaits.iter().filter(|other| other.seconds_left.is_some() && gone.contains(&other.server.as_str())).collect();
            let seconds = off.iter().filter_map(|other| other.seconds_left).max()?;
            Some((s.name.as_str(), off.into_iter().map(|other| other.server.as_str()).collect::<Vec<_>>(), seconds))
        }).collect();
        // The bucket shows that both run, so the line between them is what is broken.
        let mut no_line: Vec<(&str, &str)> = awaited().filter(|(_, other)| other.seconds_left.is_none() && other.error.is_none()).map(|(who, other)| (who, other.server.as_str())).collect();
        no_line.extend(names(ServerState::Gone, true).into_iter().map(|name| (asked, name)));
        no_line.iter_mut().for_each(|pair| *pair = (pair.0.min(pair.1), pair.0.max(pair.1)));
        no_line.sort_unstable();
        no_line.dedup();
        let refused: Vec<_> = awaited().filter_map(|(who, other)| Some((who, other.server.as_str(), other.error.as_deref()?))).collect();
        // The same bucket says the same to all of them. Then this comes first: Nobody can start before it is solved.
        let mut no_bucket: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for server in &facts.servers {
            if let Some(error) = &server.bucket_error {
                no_bucket.entry(error).or_default().push(&server.name);
            }
        }
        let lost: Vec<_> = facts.losses.iter().flatten().filter(|loss| loss.seconds_ago < TELL_A_LOSS).collect();
        let one = |one: &str, many: &str| if facts.apps.len() < 2 { one.to_owned() } else { many.to_owned() };
        // cello confirms an order when a second running server has it on its disk.
        let may_lose_a_server = state == State::AppRunning && running.len() > 1;

        // Nobody here can prove that nothing is missing. But cello writes down what it had to give up.
        let mut summary = vec![];
        // Each server has its own time, only what is as old in words shares a sentence.
        let mut when: Vec<_> = lost.iter().map(|loss| (loss.seconds_ago, duration(loss.seconds_ago), loss.server.as_deref().unwrap_or("ein früherer Server"))).collect();
        when.sort_unstable();
        for same in when.chunk_by(|a, b| a.1 == b.1) {
            let whose: BTreeSet<_> = same.iter().map(|(.., who)| *who).collect();
            summary.push(format!("Vor {} aufgegeben: Was {} vor dem Ausfall zuletzt bestätigt {}, kann fehlen.", same[0].1, and(&whose), if whose.len() == 1 { "hat" } else { "haben" }));
        }
        let closed: Vec<_> = facts.closed.keys().map(String::as_str).collect();
        if !closed.is_empty() {
            summary.push(format!("{} {} nicht, weil dort sonst Bestätigtes fehlen würde.", and(&closed), if closed.len() == 1 { "öffnet" } else { "öffnen" }));
        }
        summary.extend(facts.disputed.keys().map(|object| spoken(object)).map(|(app, object)| format!("Ein Objekt der App {app} ist zu: {object}.")));
        if !facts.disputed.is_empty() {
            summary.push("Von einem seiner letzten Schreibvorgänge gibt es zwei verschiedene Fassungen, und niemand weiß, welche bestätigt war.".into());
        }
        summary.extend(no_line.iter().map(|(one, other)| format!("{one} und {other} erreichen sich nicht.")));
        summary.push(match gone.len() {
            0 => String::new(),
            1 => "Ein Server ist weg.".into(),
            n => format!("{n} Server sind weg."),
        });
        summary.push(match state {
            _ if !no_bucket.is_empty() && state != State::AppRunning => {
                let who: Vec<_> = no_bucket.values().flatten().copied().collect();
                format!("{} {} nicht: Der gemeinsame Speicher nimmt nichts an.", and(&who), if who.len() == 1 { "startet" } else { "starten" })
            }
            State::NoApp => "Deine Cloud ist bereit, noch ohne App.".into(),
            State::AppStarting if !waits.is_empty() => waits.iter().map(|(who, off, _)| format!("{who} wartet auf {}. {ONLY_THERE}", and(off))).collect::<Vec<_>>().join(" "),
            State::AppStarting if !refused.is_empty() => refused.iter().map(|(who, other, _)| format!("{who} wartet auf {other}, und {other} antwortet mit einem Fehler. {ONLY_THERE}")).collect::<Vec<_>>().join(" "),
            State::AppStarting if !no_line.is_empty() => format!("{asked} startet noch."),
            State::AppStarting => one("Die App startet gerade.", "Die Apps starten gerade."),
            _ if !facts.failing.is_empty() => {
                let who: Vec<_> = facts.failing.keys().map(String::as_str).collect();
                format!("Was zuletzt auf {} lief, kommt nicht zurück. Nur der Rest läuft.", and(&who))
            }
            _ if gone.is_empty() && waiting.is_empty() && no_line.is_empty() && lost.is_empty() && closed.is_empty() && facts.disputed.is_empty() && facts.losses.is_some() => "Alles läuft.".into(),
            _ if gone.is_empty() => one("Die App läuft.", "Die Apps laufen."),
            _ => one("Die App läuft weiter.", "Die Apps laufen weiter."),
        });
        if state == State::AppRunning {
            summary.push(match (may_lose_a_server, waiting.is_empty() && no_line.is_empty()) {
                (true, _) => "Ein Server darf ausfallen.".into(),
                (_, false) => "Gerade darf keiner ausfallen.".into(),
                _ => format!("Fällt {} aus, {}, bis er zurück ist.", running[0], one("steht die App", "stehen die Apps")),
            });
        }

        if facts.losses.is_none() && state != State::NoApp {
            summary.push("Ob etwas Bestätigtes fehlt, konnte gerade kein Server sagen.".into());
        }

        let mut list = vec![];
        for (error, who) in &no_bucket {
            list.push(todo(format!("Sieh beim gemeinsamen Speicher nach. {} {} von dort: {error}. Nimmt er wieder etwas an, geht es von selbst weiter.", and(who), if who.len() == 1 { "bekommt" } else { "bekommen" }), None));
        }
        if state == State::NoApp && no_bucket.is_empty() {
            list.push(todo("Bring im Ordner deiner App die App online.", Some("akua deploy")));
        }
        for (who, off, seconds) in &waits {
            list.push(todo(format!("Schalte {} ein, dann geht es sofort weiter. Sonst startet {who} in {} allein, und zuletzt Bestätigtes kann fehlen.", and(off), duration(*seconds)), None));
        }
        for (one, other) in &no_line {
            list.push(todo(format!("Prüfe die Leitung zwischen {one} und {other}: UDP-Port 7443 muss auf beiden offen sein. Danach geht es von selbst weiter."), None));
        }
        for (_, other, error) in &refused {
            list.push(todo(format!("Sieh auf {other} nach, dort steht mehr: journalctl -u akua -u akua-cello. Es antwortet: {error}"), None));
        }
        let explained = |name: &&str| no_bucket.values().flatten().any(|who| who == name) || waits.iter().any(|(who, ..)| who == name) || no_line.iter().any(|(one, other)| one == name || other == name) || refused.iter().any(|(who, ..)| who == name);
        let waiting: Vec<_> = waiting.into_iter().filter(|name| !explained(name)).collect();
        if !waiting.is_empty() {
            list.push(todo(format!("Warte, {} {} gerade nicht bereit. Dauert es länger als zwei Minuten, zeigt dort den Grund: journalctl -u akua -u akua-cello", and(&waiting), if waiting.len() == 1 { "ist" } else { "sind" }), None));
        }
        let off: Vec<_> = gone.iter().copied().filter(|name| waits.iter().all(|(_, off, _)| !off.contains(name))).collect();
        if !off.is_empty() {
            list.push(todo(format!("Schalte {} wieder ein. Der Rest geht von selbst.", and(&off)), None));
        }
        if no_bucket.is_empty() && waits.is_empty() && no_line.is_empty() && refused.is_empty() && running.len() + waiting.len() < 2 {
            list.push(todo(if gone.is_empty() { "Nimm einen zweiten Server dazu, damit einer ausfallen darf." } else { "Oder nimm einen neuen Server dazu." }, Some("akua invite")));
        }
        for (server, why) in &facts.failing {
            list.push(todo(format!("Das Zurückholen von {server} scheitert und beginnt von selbst immer wieder. Bleibt es dabei, hilft dieser Grund weiter: {why}"), None));
        }
        for (object, why) in &facts.closed {
            list.push(todo(format!("Schalte jeden Server ein, der etwas von {object} haben kann. Danach öffnet es beim nächsten Aufruf. Der Grund: {why}"), None));
        }
        for (object, disputed) in &facts.disputed {
            list.push(todo(format!("Öffne {} wieder. {}", spoken(object).1, disputed.given_up()), Some(&format!("akua reopen {object}"))));
        }
        if !lost.is_empty() {
            list.push(todo("Prüfe, was kurz vor dem Ausfall hereinkam. Dieser Hinweis verschwindet nach sieben Tagen.", None));
        }
        Self { state, summary: summary.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "), apps: facts.apps, may_lose_a_server, servers: facts.servers, losses: facts.losses, todo: list }
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{}", self.summary)?;
        let width = self.servers.iter().map(|s| s.name.chars().count()).max().unwrap_or(0);
        if width > 0 {
            writeln!(f)?;
        }
        for (n, app) in self.apps.iter().enumerate() {
            writeln!(f, "  {:<7}  {app}", if n > 0 { "" } else if self.apps.len() == 1 { "App" } else { "Apps" })?;
        }
        for (n, server) in self.servers.iter().enumerate() {
            let state = match (server.state, server.gone_seconds) {
                _ if server.runs => "läuft, aber nicht erreichbar".into(),
                (ServerState::Running, _) => "läuft".into(),
                (ServerState::NotReady, _) => "nicht bereit".into(),
                (ServerState::Gone, Some(seconds)) => format!("weg seit {}", duration(seconds)),
                (ServerState::Gone, None) => "weg".into(),
            };
            writeln!(f, "  {:<7}  {:<width$}  {state}", if n == 0 { "Server" } else { "" }, server.name)?;
        }
        for (n, todo) in self.todo.iter().enumerate() {
            write!(f, "{}{}", if n == 0 { "\nZu tun:\n" } else { "" }, format_args!("  {}\n", todo.text))?;
            if let Some(command) = &todo.command {
                writeln!(f, "    {command}")?;
            }
        }
        Ok(())
    }
}

fn and<'a>(names: impl IntoIterator<Item = &'a &'a str>) -> String {
    names.into_iter().copied().collect::<Vec<_>>().join(" und ")
}

fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        3600..172_800 => format!("{} h", seconds / 3600),
        _ => format!("{} Tagen", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ServerState::{Gone, NotReady, Running};

    fn facts(app: bool, states: &[ServerState]) -> Facts {
        let servers = states
            .iter()
            .enumerate()
            .map(|(n, state)| Server { name: format!("s{n}"), id: String::new(), state: *state, gone_seconds: (*state == Gone).then_some(9), awaits: vec![], bucket_error: None, runs: false })
            .collect();
        Facts { apps: app.then(|| "laden".into()).into_iter().collect(), servers, losses: Some(vec![]), closed: BTreeMap::new(), disputed: BTreeMap::new(), failing: BTreeMap::new(), asked: Some("s0".into()) }
    }

    fn report(app: bool, states: &[ServerState]) -> Report {
        Report::new(facts(app, states))
    }

    #[test]
    fn says_when_a_server_may_fail() {
        for (states, may) in [(&[Running][..], false), (&[Running, Running], true), (&[Running, NotReady], false), (&[Running, Gone], false), (&[Running, Running, Gone], true)] {
            assert_eq!(report(true, states).may_lose_a_server, may, "{states:?}");
        }
        assert!(!report(false, &[Running, Running]).may_lose_a_server);
    }

    #[test]
    fn says_what_may_be_missing_and_nothing_it_cannot_know() {
        assert_eq!(report(true, &[Running, Gone]).summary, "Ein Server ist weg. Die App läuft weiter. Fällt s0 aus, steht die App, bis er zurück ist.");

        let mut facts = facts(true, &[Running, Running]);
        let mut told = |first: Option<&str>, ago: [u64; 2]| {
            facts.losses = Some(vec![Loss { server: first.map(str::to_owned), seconds_ago: ago[0] }, Loss { server: Some("s1".into()), seconds_ago: ago[1] }]);
            Report::new(facts.clone())
        };
        let one = told(Some("s0"), [200, TELL_A_LOSS]);
        assert_eq!(one.summary, "Vor 3 min aufgegeben: Was s0 vor dem Ausfall zuletzt bestätigt hat, kann fehlen. Die App läuft. Ein Server darf ausfallen.");
        assert!(one.todo.len() == 1, "{one:?}");
        assert!(told(Some("s0"), [100, 90]).summary.starts_with("Vor 1 min aufgegeben: Was s0 und s1 vor dem Ausfall zuletzt bestätigt haben, kann fehlen. Die App"));
        assert!(told(Some("s0"), [540, 8]).summary.starts_with("Vor 8 s aufgegeben: Was s1 vor dem Ausfall zuletzt bestätigt hat, kann fehlen. Vor 9 min aufgegeben: Was s0 vor"));
        assert!(told(None, [100, 90]).summary.contains("Was ein früherer Server und s1 vor"));
        assert!(told(Some("s0"), [TELL_A_LOSS; 2]).summary.starts_with("Alles läuft."));
        facts.losses = None;
        assert_eq!(Report::new(facts).summary, "Die App läuft. Ein Server darf ausfallen. Ob etwas Bestätigtes fehlt, konnte gerade kein Server sagen.");
    }

    #[test]
    fn names_an_object_that_does_not_open() {
        let mut facts = facts(true, &[Running, Running]);
        facts.closed.insert("Shelf:a".into(), "no sound copy".into());
        let report = Report::new(facts);
        assert_eq!(report.summary, "Shelf:a öffnet nicht, weil dort sonst Bestätigtes fehlen würde. Die App läuft. Ein Server darf ausfallen.");
        assert!(report.todo.len() == 1 && report.todo[0].text.ends_with("no sound copy"), "{report:?}");
    }

    #[test]
    fn says_what_it_costs_to_open_a_disputed_object() {
        let mut facts = facts(true, &[Running, Running]);
        facts.disputed.insert("Regal.laden:5a1de82d77".into(), Disputed { seconds_ago: 130, writes: 2 });
        let report = Report::new(facts);
        assert_eq!(report.summary, "Ein Objekt der App laden ist zu: Regal 5a1de82d. Von einem seiner letzten Schreibvorgänge gibt es zwei verschiedene Fassungen, und niemand weiß, welche bestätigt war. Die App läuft. Ein Server darf ausfallen.");
        assert_eq!(report.todo.len(), 1, "{report:?}");
        assert_eq!(report.todo[0].text, "Öffne Regal 5a1de82d wieder. Es öffnet dann mit dem Stand von vor 2 min. Die 2 Schreibvorgänge danach fehlen, ihre Fassungen bleiben im gemeinsamen Speicher liegen. Was danach gelöscht wurde, kann wieder da sein, ein gelöschtes Unterobjekt aber meist leer.");
        assert_eq!(report.todo[0].command.as_deref(), Some("akua reopen Regal.laden:5a1de82d77"));

        // Only a facet, or one below it.
        for (facet, short) in [("Regal.laden:5a1de82d77/facets/0b7e31c4aa", "0b7e31c4"), ("Regal.laden:5a1de82d77/facets/0b7e31c4aa/facets/99aa77bb11", "99aa77bb")] {
            let mut facts = self::facts(true, &[Running, Running]);
            facts.disputed.insert(facet.into(), Disputed { seconds_ago: 130, writes: 1 });
            let report = Report::new(facts);
            assert!(report.summary.starts_with(&format!("Ein Objekt der App laden ist zu: das Unterobjekt {short} von Regal 5a1de82d.")), "{}", report.summary);
            assert!(report.todo[0].text.starts_with(&format!("Öffne das Unterobjekt {short} von Regal 5a1de82d wieder. ")), "{}", report.todo[0].text);
            assert_eq!(report.todo[0].command, Some(format!("akua reopen {facet}")));
        }
    }

    #[test]
    fn does_not_say_that_all_goes_on_while_a_server_cannot_be_brought_back() {
        let mut facts = facts(true, &[Running, Gone]);
        facts.failing.insert("s1".into(), "bad magic".into());
        let report = Report::new(facts);
        assert_eq!(report.summary, "Ein Server ist weg. Was zuletzt auf s1 lief, kommt nicht zurück. Nur der Rest läuft. Fällt s0 aus, steht die App, bis er zurück ist.");
        assert!(report.todo.iter().any(|todo| todo.text.ends_with("bad magic")), "{report:?}");
    }

    #[test]
    fn says_whom_it_waits_for_and_what_to_do() {
        let waiting = |states: &[ServerState]| {
            let mut facts = facts(true, states);
            facts.servers[0].awaits = vec![Awaited { server: "s1".into(), seconds_left: Some(14), error: None }];
            Report::new(facts)
        };
        let off = waiting(&[NotReady, Gone]);
        assert_eq!(off.summary, "Ein Server ist weg. s0 wartet auf s1. Dort kann Bestätigtes liegen, das es sonst nirgends gibt.");
        assert_eq!(off.todo.len(), 1);
        assert_eq!(off.todo[0].text, "Schalte s1 ein, dann geht es sofort weiter. Sonst startet s0 in 14 s allein, und zuletzt Bestätigtes kann fehlen.");
        // It is on and only needs a moment: nobody has to do anything.
        assert!(waiting(&[NotReady, NotReady]).summary.ends_with("Die App startet gerade."));
    }

    #[test]
    fn says_which_line_is_broken_and_not_to_switch_on_what_runs() {
        let line = "Prüfe die Leitung zwischen s0 und s1: UDP-Port 7443 muss auf beiden offen sein. Danach geht es von selbst weiter.";
        for state in [Running, NotReady] {
            let mut facts = facts(true, &[state, Gone]);
            facts.servers[1].runs = true;
            facts.servers[0].awaits = if state == NotReady { vec![Awaited { server: "s1".into(), seconds_left: None, error: None }] } else { vec![] };
            let report = Report::new(facts);
            let now = if state == Running { "Die App läuft. Gerade darf keiner ausfallen." } else { "s0 startet noch." };
            assert_eq!(report.summary, format!("s0 und s1 erreichen sich nicht. {now}"));
            assert!(report.todo.len() == 1 && report.todo[0].text == line, "{:?}", report.todo);
            assert!(report.to_string().contains("s1  läuft, aber nicht erreichbar"));
        }
    }

    #[test]
    fn says_who_answers_with_an_error_and_which() {
        let mut facts = facts(true, &[NotReady, NotReady]);
        facts.servers[0].awaits = vec![Awaited { server: "s1".into(), seconds_left: None, error: Some("disk full".into()) }];
        let report = Report::new(facts);
        assert_eq!(report.summary, format!("s0 wartet auf s1, und s1 antwortet mit einem Fehler. {ONLY_THERE}"));
        assert!(report.todo[0].text.starts_with("Sieh auf s1 nach") && report.todo[0].text.ends_with("disk full"), "{:?}", report.todo);
    }

    /// Nothing is wrong on the servers then, so nobody may be sent there.
    #[test]
    fn says_that_the_bucket_takes_nothing_and_why() {
        let full = r#"PUT http://10.0.0.9/x: 507: <?xml version="1.0"?>
            <Error><Code>InsufficientStorage</Code><Message>No space left on device</Message><RequestId>QC54</RequestId></Error>"#;
        assert_eq!(reason(full), "No space left on device");
        assert_eq!(reason("connection\n refused"), "connection refused");
        let told = |states: &[ServerState], refused: &[usize]| {
            let mut facts = facts(true, states);
            refused.iter().for_each(|n| facts.servers[*n].bucket_error = Some(reason(full)));
            facts.losses = None;
            Report::new(facts)
        };
        let both = told(&[NotReady, NotReady], &[0, 1]);
        assert!(both.summary.starts_with("s0 und s1 starten nicht: Der gemeinsame Speicher nimmt nichts an."), "{}", both.summary);
        assert_eq!(both.todo.len(), 1, "{:?}", both.todo);
        assert_eq!(both.todo[0].text, "Sieh beim gemeinsamen Speicher nach. s0 und s1 bekommen von dort: No space left on device. Nimmt er wieder etwas an, geht es von selbst weiter.");
        // The other one still runs, and so does the app.
        let one = told(&[Running, NotReady], &[1]);
        assert!(one.summary.starts_with("Die App läuft. Gerade darf keiner ausfallen."), "{}", one.summary);
        assert_eq!(one.todo.len(), 1, "{:?}", one.todo);
    }

    #[test]
    fn not_all_runs_while_one_is_not_ready() {
        assert!(report(true, &[Running, Running]).summary.starts_with("Alles läuft."));
        assert_eq!(report(true, &[Running, NotReady]).summary, "Die App läuft. Gerade darf keiner ausfallen.");
    }

    #[test]
    fn is_quiet_when_there_is_nothing_to_do() {
        assert!(report(true, &[Running, Running]).todo.is_empty());
        assert_eq!(report(true, &[Running]).todo[0].command.as_deref(), Some("akua invite"));
    }
}
