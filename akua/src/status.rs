//! `akua`: what runs, may a server fail, what is to do. A person reads it, an agent takes `--json`.
use serde::{Deserialize, Serialize};

/// What the asked server sees.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Facts {
    pub apps: Vec<String>,
    pub servers: Vec<Server>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Server {
    pub name: String,
    pub id: String,
    pub state: ServerState,
    /// Since when it is gone, if this is known.
    pub gone_seconds: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServerState {
    /// Without an app: ready for one.
    Running,
    Starting,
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

/// The same for person and agent.
#[derive(Debug, Serialize)]
pub struct Report {
    pub state: State,
    pub summary: String,
    pub apps: Vec<String>,
    pub may_lose_a_server: bool,
    pub servers: Vec<Server>,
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
        Self { state, summary: summary.into(), apps: vec![], may_lose_a_server: false, servers: vec![], todo: vec![Todo { text: text.into(), command }] }
    }

    pub fn new(facts: Facts) -> Self {
        let names = |state| facts.servers.iter().filter(|s| s.state == state).map(|s| s.name.as_str()).collect::<Vec<_>>();
        let (running, starting, gone) = (names(ServerState::Running), names(ServerState::Starting), names(ServerState::Gone));
        let state = match (facts.apps.len(), running.len()) {
            (0, _) => State::NoApp,
            (_, 0) => State::AppStarting,
            _ => State::AppRunning,
        };
        let one = |one: &str, many: &str| if facts.apps.len() < 2 { one.to_owned() } else { many.to_owned() };
        // cello confirms an order when a second running server has it on its disk.
        let may_lose_a_server = state == State::AppRunning && running.len() > 1;

        // Whoever saw the other one go was running all the time and has every confirmed order.
        // Both may have been off otherwise, and what was only on their disks is lost if one returns alone.
        let saw_it_go = facts.servers.iter().any(|s| s.gone_seconds.is_some());
        let mut summary = vec![match gone.len() {
            0 => String::new(),
            1 if state == State::AppRunning && saw_it_go => "Ein Server ist weg, es fehlt nichts.".into(),
            1 if state == State::AppRunning => "Ein Server ist weg. Waren beide zugleich aus, können die letzten Sekunden davor fehlen.".into(),
            1 => "Ein Server ist weg.".into(),
            n => format!("{n} Server sind weg."),
        }];
        summary.push(match state {
            State::NoApp => "Deine Cloud ist bereit, noch ohne App.".into(),
            State::AppStarting => one("Die App startet gerade.", "Die Apps starten gerade."),
            _ if gone.is_empty() => "Alles läuft.".into(),
            _ => one("Die App läuft weiter.", "Die Apps laufen weiter."),
        });
        if state == State::AppRunning {
            summary.push(match (may_lose_a_server, starting.is_empty()) {
                (true, _) => "Ein Server darf ausfallen.".into(),
                (_, false) => "Gerade darf noch keiner ausfallen.".into(),
                _ => format!("Fällt {} aus, {}, bis er zurück ist.", running[0], one("steht die App", "stehen die Apps")),
            });
        }

        let mut list = vec![];
        if state == State::NoApp {
            list.push(todo("Bring im Ordner deiner App die App online.", Some("akua deploy")));
        }
        if !starting.is_empty() {
            list.push(todo(format!("Warte, {} startet noch. Dauert es länger als eine Minute, zeigt dort den Grund: journalctl -u akua-cello", starting.join(" und ")), None));
        }
        if !gone.is_empty() {
            list.push(todo(format!("Schalte {} wieder ein. Der Rest geht von selbst.", gone.join(" und ")), None));
        }
        if running.len() + starting.len() < 2 {
            list.push(todo(if gone.is_empty() { "Nimm einen zweiten Server dazu, damit einer ausfallen darf." } else { "Oder nimm einen neuen Server dazu." }, Some("akua invite")));
        }
        Self { state, summary: summary.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "), apps: facts.apps, may_lose_a_server, servers: facts.servers, todo: list }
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
                (ServerState::Running, _) => "läuft".into(),
                (ServerState::Starting, _) => "startet".into(),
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
    use ServerState::{Gone, Running, Starting};

    fn report(app: bool, states: &[ServerState]) -> Report {
        seen(app, states, None)
    }

    fn seen(app: bool, states: &[ServerState], gone_seconds: Option<u64>) -> Report {
        let servers = states
            .iter()
            .enumerate()
            .map(|(n, state)| Server { name: format!("s{n}"), id: String::new(), state: *state, gone_seconds: gone_seconds.filter(|_| *state == Gone) })
            .collect();
        Report::new(Facts { apps: app.then(|| "laden".into()).into_iter().collect(), servers })
    }

    #[test]
    fn says_when_a_server_may_fail() {
        for (states, may) in [(&[Running][..], false), (&[Running, Running], true), (&[Running, Starting], false), (&[Running, Gone], false), (&[Running, Running, Gone], true)] {
            assert_eq!(report(true, states).may_lose_a_server, may, "{states:?}");
        }
        assert!(!report(false, &[Running, Running]).may_lose_a_server);
    }

    #[test]
    fn promises_nothing_it_cannot_know() {
        let promises = |states: &[ServerState], gone_seconds| seen(true, states, gone_seconds).summary.contains("es fehlt nichts");
        assert!(promises(&[Running, Gone], Some(9)));
        assert!(!promises(&[Running, Gone], None));
        assert!(!promises(&[Running, Gone, Gone], Some(9)));
        assert!(!promises(&[Starting, Gone], Some(9)));
    }

    #[test]
    fn is_quiet_when_there_is_nothing_to_do() {
        assert!(report(true, &[Running, Running]).todo.is_empty());
        assert_eq!(report(true, &[Running]).todo[0].command.as_deref(), Some("akua invite"));
    }
}
