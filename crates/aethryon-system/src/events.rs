//! Pulls the few fields we show out of an event's XML.

fn between<'a>(xml: &'a str, after: &str, until: char) -> Option<&'a str> {
    let start = xml.find(after)? + after.len();
    let rest = &xml[start..];
    Some(&rest[..rest.find(until)?])
}

#[derive(Debug, PartialEq, Eq)]
pub struct Event {
    pub source: String,
    pub id: String,
    pub level: &'static str,
    pub time: String,
}

pub fn parse(xml: &str) -> Event {
    let element = |tag: &str| {
        let open = xml.find(&format!("<{tag}"))?;
        between(&xml[open..], ">", '<')
    };
    let source =
        between(xml, "Provider Name='", '\'').or_else(|| between(xml, "Provider Name=\"", '"'));
    let time = between(xml, "SystemTime='", '\'').or_else(|| between(xml, "SystemTime=\"", '"'));
    let level = match element("Level") {
        Some("1") => "Critical",
        Some("2") => "Error",
        Some("3") => "Warning",
        _ => "Information",
    };
    Event {
        source: source.unwrap_or("unknown").into(),
        id: element("EventID").unwrap_or("").into(),
        level,
        time: time
            .and_then(|t| t.get(..19))
            .map_or(String::new(), |t| t.replace('T', " ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_windows_event_xml() {
        let xml = "<Event><System><Provider Name='Disk' Guid='x'/><EventID Qualifiers='0'>7</EventID><Level>2</Level><TimeCreated SystemTime='2026-12-24T10:11:12.5Z'/></System></Event>";
        let want = Event {
            source: "Disk".into(),
            id: "7".into(),
            level: "Error",
            time: "2026-12-24 10:11:12".into(),
        };
        assert_eq!(parse(xml), want);
        assert_eq!(parse("garbage").source, "unknown");
    }
}
