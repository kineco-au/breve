//! Note lines: events, their durations and the tokens around them.

use super::{PrintError, Printer, quote};
use crate::model::{
    Duration, EventId, EventKind, Marker, Placement, SpanKind, Technique, Text, VoiceItem,
};
use crate::parse::inferred_normal;

impl Printer<'_> {
    pub(super) fn note_line(&self, items: &[VoiceItem]) -> Result<String, PrintError> {
        let mut tokens = Vec::new();
        let mut sticky = None;
        self.items(items, &mut tokens, &mut sticky)?;
        Ok(tokens.join(" "))
    }

    fn items(
        &self,
        items: &[VoiceItem],
        tokens: &mut Vec<String>,
        sticky: &mut Option<Duration>,
    ) -> Result<(), PrintError> {
        for item in items {
            match item {
                VoiceItem::Event(id) => self.event(*id, tokens, sticky, false)?,
                VoiceItem::Tuplet(t) => {
                    let mut inner = Vec::new();
                    self.items(&t.items, &mut inner, sticky)?;
                    let ratio = if let Some(tremolo) = t.tremolo {
                        format!("trem{}", tremolo.suffix())
                    } else if inferred_normal(t.actual) == Some(t.normal) {
                        t.actual.to_string()
                    } else {
                        format!("{}:{}", t.actual, t.normal)
                    };
                    tokens.push(format!("{ratio}{{{}}}", inner.join(" ")));
                }
                VoiceItem::Marker(m) => tokens.push(self.marker(*m)),
                VoiceItem::Grace(g) => {
                    let mut grace_sticky = None;
                    let mut inner = Vec::new();
                    for (i, &id) in g.events.iter().enumerate() {
                        self.event(id, &mut inner, &mut grace_sticky, i > 0)?;
                    }
                    let first = inner
                        .iter()
                        .position(|t| {
                            t.trim_start_matches(['(', '.', '~', '^', '_'])
                                .starts_with(is_event)
                        })
                        .expect("a grace group has an event");
                    let core = inner.split_off(first);
                    tokens.extend(inner);
                    let (prefix, head) = split_prefix(&core[0]);
                    let slash = if g.slashed { "/" } else { "" };
                    let mut group = format!("{prefix}{{{slash}{head}");
                    for t in &core[1..] {
                        group.push(' ');
                        group.push_str(t);
                    }
                    group.push('}');
                    tokens.push(group);
                }
            }
        }
        Ok(())
    }

    /// The tokens of one event. A grace note after the first of its group may
    /// carry nothing but its pitch and duration.
    fn event(
        &self,
        id: EventId,
        tokens: &mut Vec<String>,
        sticky: &mut Option<Duration>,
        bare: bool,
    ) -> Result<(), PrintError> {
        let event = self.score.event(id);
        let opens = self.spans.before.get(&id).map_or(&[][..], Vec::as_slice);
        let closes = self.spans.after.get(&id).map_or(&[][..], Vec::as_slice);
        let in_grace = self.in_grace(id);
        let marked = !event.marks.is_empty() || event.connector.is_some() || !closes.is_empty();
        let before = !opens.is_empty() || event.dynamic.is_some() || !event.texts.is_empty();
        if in_grace && (marked || (bare && before)) {
            return Err(PrintError::GraceMarking(id));
        }
        if let Some(d) = event.reminder {
            tokens.push(format!("...<{}>", d.name()));
        } else if let Some(d) = self.context.dynamics.get(&id) {
            let dots = if self.plain { "" } else { "..." };
            tokens.push(format!("{dots}<{}>", d.name()));
        }
        for &(kind, continued, place) in opens.iter().filter(|o| o.0 != SpanKind::Slur) {
            let name = kind.name().expect("not a slur");
            let dots = if continued { "..." } else { "" };
            tokens.push(format!("{dots}{}{name}(", side(place)));
        }
        if let Some(d) = event.dynamic {
            tokens.push(format!("<{}>", d.name()));
        }
        for text in &event.texts {
            tokens.push(text_token(text));
        }
        let mut token = String::new();
        for &(_, continued, place) in opens.iter().filter(|o| o.0 == SpanKind::Slur) {
            if continued {
                token.push_str("...");
            }
            token.push_str(side(place));
            token.push('(');
        }
        if self.tied_in.contains(&id) {
            token.push('~');
        }
        let mut duration = |d: Duration| {
            if *sticky == Some(d) {
                String::new()
            } else {
                *sticky = Some(d);
                d.to_string()
            }
        };
        match &event.kind {
            EventKind::Note { pitch, duration: d } => {
                token.push_str(&format!("{pitch}{}", duration(*d)))
            }
            EventKind::Chord {
                pitches,
                duration: d,
            } => {
                let names: Vec<String> = pitches.iter().map(ToString::to_string).collect();
                token.push_str(&format!("[{}]{}", names.join(" "), duration(*d)));
            }
            EventKind::Hit { hits, duration: d } => {
                let names: Vec<String> = hits.iter().map(hit_token).collect();
                if names.len() == 1 {
                    token.push_str(&format!("{}{}", hit_place(&hits[0]), duration(*d)));
                    token.push_str(&hit_marks(&hits[0]));
                } else {
                    token.push_str(&format!("[{}]{}", names.join(" "), duration(*d)));
                }
            }
            EventKind::Rest(d) => token.push_str(&format!("r{}", duration(*d))),
            EventKind::Spacer(d) => token.push_str(&format!("s{}", duration(*d))),
            EventKind::BarRest => token.push('R'),
        }
        for mark in &event.marks {
            token.push('!');
            token.push_str(mark.name());
        }
        if let Some(c) = event.connector {
            token.push_str(c.token());
        }
        for _ in closes.iter().filter(|k| **k == SpanKind::Slur) {
            token.push(')');
        }
        tokens.push(token);
        for kind in closes.iter().filter(|k| **k != SpanKind::Slur) {
            tokens.push(format!("{})", kind.name().expect("not a slur")));
        }
        Ok(())
    }

    /// A change as written: `<clef=bass>`, `<pizz>`, `<staff=Pf.L>`.
    fn marker(&self, m: Marker) -> String {
        match m {
            Marker::Clef(c) => format!("<clef={c}>"),
            Marker::Technique(Technique::Pizz) => "<pizz>".into(),
            Marker::Technique(Technique::Arco) => "<arco>".into(),
            Marker::Mute(true) => "<mute=on>".into(),
            Marker::Mute(false) => "<mute=off>".into(),
            Marker::Breath => "<breath>".into(),
            Marker::Caesura => "<caesura>".into(),
            Marker::Staff(s) => format!("<staff={}>", self.score.staff_label(s)),
        }
    }

    fn in_grace(&self, id: EventId) -> bool {
        let at = self.score.event(id).at;
        let bar = &self.score.bars()[at.bar];
        fn find(items: &[VoiceItem], id: EventId) -> bool {
            items.iter().any(|i| match i {
                VoiceItem::Grace(g) => g.events.contains(&id),
                VoiceItem::Marker(_) => false,
                VoiceItem::Tuplet(t) => find(&t.items, id),
                VoiceItem::Event(_) => false,
            })
        }
        bar.voice(at.staff, at.voice)
            .is_some_and(|v| find(&v.items, id))
    }
}

fn is_event(c: char) -> bool {
    c.is_ascii_uppercase() || c == '['
}

/// `(~C5/16` into `(~` and `C5/16`.
fn split_prefix(token: &str) -> (&str, &str) {
    let at = token
        .find(is_event)
        .expect("an event token holds a pitch or chord");
    token.split_at(at)
}

pub(crate) fn text_token(text: &Text) -> String {
    let sign = match text.placement {
        Some(Placement::Above) => "^",
        Some(Placement::Below) => "_",
        None => "",
    };
    format!("{sign}{}", quote(&text.text))
}

/// `^` or `_` before a placed slur or hairpin.
pub(crate) fn side(place: Option<Placement>) -> &'static str {
    match place {
        Some(Placement::Above) => "^",
        Some(Placement::Below) => "_",
        None => "",
    }
}

fn hit_place(hit: &crate::model::Hit) -> String {
    hit.place.to_string()
}

fn hit_marks(hit: &crate::model::Hit) -> String {
    let mut s = String::new();
    if hit.open {
        s.push_str("!open");
    }
    if hit.ghost {
        s.push_str("!ghost");
    }
    s
}

/// A chord member as written: `G5x!open`.
fn hit_token(hit: &crate::model::Hit) -> String {
    format!("{}{}", hit_place(hit), hit_marks(hit))
}
