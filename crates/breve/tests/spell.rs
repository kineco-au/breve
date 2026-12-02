use breve::model::{Duration, Fraction, Meter};
use breve::{BarContext, SpellError, SpellKind, parse, spell};
use proptest::prelude::*;

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn shown(ds: &[Duration]) -> String {
    ds.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn spelled(
    meter: &str,
    len: Option<Fraction>,
    pickup: bool,
    onset: Fraction,
    length: Fraction,
    kind: SpellKind,
) -> String {
    let bar = BarContext::new(meter.parse().unwrap(), len, pickup);
    shown(&spell(&bar, onset, length, kind).unwrap())
}

fn note(meter: &str, onset: Fraction, length: Fraction) -> String {
    spelled(meter, None, false, onset, length, SpellKind::Note)
}

fn rest(meter: &str, onset: Fraction, length: Fraction) -> String {
    spelled(meter, None, false, onset, length, SpellKind::Rest)
}

#[test]
fn simple_meters() {
    for (meter, onset, length, expect) in [
        ("4/4", f(1, 4), f(5, 8), "/4 /4."),
        ("4/4", f(0, 1), f(1, 1), "/1"),
        ("4/4", f(0, 1), f(3, 4), "/2."),
        ("4/4", f(1, 4), f(1, 2), "/4 /4"),
        ("4/4", f(1, 8), f(1, 4), "/8 /8"),
        ("4/4", f(0, 1), f(5, 8), "/2 /8"),
        ("4/4", f(1, 2), f(1, 2), "/2"),
        ("4/4", f(3, 8), f(3, 8), "/8 /4"),
        ("2/4", f(0, 1), f(3, 8), "/4."),
        ("2/4", f(1, 8), f(3, 8), "/8 /4"),
        ("3/4", f(1, 4), f(1, 2), "/2"),
        ("3/4", f(0, 1), f(3, 4), "/2."),
        ("2/2", f(1, 4), f(1, 2), "/4 /4"),
        ("2/2", f(0, 1), f(3, 4), "/2."),
        ("3/8", f(0, 1), f(3, 8), "/4."),
        ("3/8", f(1, 16), f(1, 8), "/16 /16"),
    ] {
        assert_eq!(
            note(meter, onset, length),
            expect,
            "{meter} at {onset} for {length}"
        );
    }
}

#[test]
fn compound_meters() {
    for (meter, onset, length, expect) in [
        ("6/8", f(0, 1), f(3, 4), "/2."),
        ("6/8", f(0, 1), f(1, 2), "/4. /8"),
        ("6/8", f(1, 8), f(1, 4), "/4"),
        ("6/8", f(1, 4), f(1, 4), "/8 /8"),
        ("9/8", f(0, 1), f(3, 4), "/2."),
        ("12/8", f(3, 8), f(3, 4), "/4. /4."),
        ("12/8", f(0, 1), f(3, 2), "/1."),
    ] {
        assert_eq!(
            note(meter, onset, length),
            expect,
            "{meter} at {onset} for {length}"
        );
    }
}

#[test]
fn irregular_meters_group_only_by_beat() {
    assert_eq!(note("5/4", f(0, 1), f(5, 4)), "/1 /4");
    assert_eq!(note("5/4", f(1, 4), f(1, 1)), "/1");
    assert_eq!(note("7/8", f(1, 8), f(1, 2)), "/2");
}

#[test]
fn rests_are_dotted_only_in_compound_meters() {
    assert_eq!(rest("4/4", f(1, 2), f(3, 8)), "/4 /8");
    assert_eq!(rest("4/4", f(0, 1), f(3, 4)), "/2 /4");
    assert_eq!(rest("3/4", f(0, 1), f(3, 4)), "/2 /4");
    assert_eq!(rest("6/8", f(0, 1), f(3, 8)), "/4.");
    assert_eq!(rest("6/8", f(0, 1), f(3, 4)), "/2.");
}

#[test]
fn pickups_sit_at_the_end_of_a_full_bar() {
    let pickup = spelled(
        "4/4",
        Some(f(3, 8)),
        true,
        f(0, 1),
        f(3, 8),
        SpellKind::Note,
    );
    assert_eq!(pickup, "/8 /4");
    let plain = spelled(
        "4/4",
        Some(f(3, 8)),
        false,
        f(0, 1),
        f(3, 8),
        SpellKind::Note,
    );
    assert_eq!(plain, "/4.");
}

#[test]
fn long_bars_repeat_their_levels() {
    let long = |onset, length| spelled("4/4", Some(f(3, 2)), false, onset, length, SpellKind::Note);
    assert_eq!(long(f(1, 1), f(1, 2)), "/2");
    assert_eq!(long(f(3, 4), f(1, 2)), "/4 /4");
}

#[test]
fn errors() {
    let bar = BarContext::new("3/4".parse().unwrap(), None, false);
    assert_eq!(
        spell(&bar, f(0, 1), f(1, 6), SpellKind::Note),
        Err(SpellError::NeedsTuplet)
    );
    assert_eq!(
        spell(&bar, f(1, 2), f(1, 2), SpellKind::Rest),
        Err(SpellError::PastBarEnd { by: f(1, 4) })
    );
    assert_eq!(
        spell(&bar, f(1, 12), f(1, 4), SpellKind::Note),
        Err(SpellError::OffGrid)
    );
}

#[test]
fn the_shorthand_parses_to_its_spelling() {
    let ok = |s: &str| parse(s).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        ok("bar 20 key=C meter=4/4\nFl: r/4 C5:5/8 r/8\n"),
        ok("bar 20 key=C meter=4/4\nFl: r/4 C5/4~ C5/4. r/8\n")
    );
    assert_eq!(
        ok("bar 1 key=C meter=4/4\nFl: C5:1/4 D5 E5 F5/8 G5\n"),
        ok("bar 1 key=C meter=4/4\nFl: C5/4 D5 E5 F5/8 G5\n")
    );
    assert_eq!(
        ok("bar 1 key=C meter=4/4\nFl: r/8 [C4 E4]:3/8 r:1/2\n"),
        ok("bar 1 key=C meter=4/4\nFl: r/8 [C4 E4]/8~ [C4 E4]/4 r/2\n")
    );
    assert_eq!(
        ok("bar 1 key=C meter=6/8\nFl: C5:3/16 D5 r:3/8\n"),
        ok("bar 1 key=C meter=6/8\nFl: C5/8. D5/16~ D5/8 r/4.\n")
    );
}

#[test]
fn markings_go_to_the_first_and_last_values() {
    let ok = |s: &str| parse(s).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        ok(
            "bar 1 key=C meter=4/4\nFl: r/4 <p> \"dolce\" cresc( (C5:5/8!acc!ferm~gliss cresc) D5/8)\n"
        ),
        ok(
            "bar 1 key=C meter=4/4\nFl: r/4 <p> \"dolce\" cresc( (C5/4!acc~ C5/4.!ferm~gliss cresc) D5/8)\n"
        )
    );
}

#[test]
fn shorthand_errors() {
    let first = |s: &str| {
        let e = &parse(s).unwrap_err()[0];
        (e.column, e.to_string())
    };
    assert_eq!(
        first("bar 1 key=C meter=4/4\nFl: C5:1/3 D5:2/3\n"),
        (
            7,
            "2:7: bar 1: a length whose denominator is not a power of two needs a tuplet".into()
        )
    );
    assert_eq!(
        first("bar 1 key=C meter=4/4\nFl: C5/2 D5:3/4\n").1,
        "2:12: bar 1: the length runs past the bar by 1/4"
    );
    assert_eq!(
        first("bar 1 key=C meter=4/4\nFl: 3{C5:1/8 D5/8 E5} C5/2.\n").1,
        "2:9: bar 1: a length such as :5/8 cannot be used inside a tuplet or grace group"
    );
    assert_eq!(
        first("bar 1 key=C meter=4/4\nFl: C5:1/4 3{D5 E5 F5} G5/2\n").1,
        "2:14: bar 1: a length such as :5/8 cannot be used inside a tuplet or grace group"
    );
    assert_eq!(
        first("bar 1 key=C meter=4/4\nFl: 3{C5/8 D5} E5:1/2\n"),
        (
            18,
            "2:18: bar 1: the length starts off the beat grid".into()
        )
    );
}

/// Every value obeys the crossing rule of section 17, checked independently.
fn obeys_the_rule(meter: Meter, onset: Fraction, values: &[Duration]) -> bool {
    let unit = meter.unit().length();
    let compound = meter.count() > 3 && meter.count().is_multiple_of(3);
    let beat = if compound {
        unit * Fraction::from_integer(3)
    } else {
        unit
    };
    let mut periods = vec![meter.bar_length(), beat];
    match meter.count() {
        4 => periods.push(unit * Fraction::from_integer(2)),
        12 => periods.push(unit * Fraction::from_integer(6)),
        _ => {}
    }
    let mut p = if compound {
        unit
    } else {
        beat / Fraction::from_integer(2)
    };
    while p >= f(1, 128) {
        periods.push(p);
        p = p / Fraction::from_integer(2);
    }
    let whole = |x: Fraction| x.denom() == 1;
    let mut t = onset;
    for d in values {
        let end = t + d.length();
        for &p in &periods {
            let inside = (1..=64).any(|k| {
                let b = p * Fraction::from_integer(k);
                t < b && b < end
            });
            if inside && !whole(t / p) {
                return false;
            }
            if compound && p == beat && inside && !whole(d.length() / beat) {
                return false;
            }
        }
        t = end;
    }
    true
}

proptest! {
    #[test]
    fn spellings_add_up_and_obey_the_rule(
        m in 0usize..7,
        start in 0i64..48,
        span in 1i64..48,
        rests in any::<bool>(),
    ) {
        let meter: Meter = ["4/4", "3/4", "2/4", "2/2", "6/8", "12/8", "5/4"][m].parse().unwrap();
        let slots = (meter.bar_length() * Fraction::from_integer(16)).numer();
        let onset = f(start % slots, 16);
        let length = f(1 + (span - 1) % (slots - start % slots), 16);
        let kind = if rests { SpellKind::Rest } else { SpellKind::Note };
        let bar = BarContext::new(meter, None, false);
        let values = spell(&bar, onset, length, kind).unwrap();
        let total = values.iter().fold(Fraction::ZERO, |s, d| s + d.length());
        prop_assert_eq!(total, length);
        prop_assert!(values.iter().all(|d| d.dots() <= 1));
        prop_assert!(obeys_the_rule(meter, onset, &values), "{} at {}: {}", length, onset, shown(&values));
        let mut t = onset;
        for d in &values {
            prop_assert_eq!(spell(&bar, t, d.length(), kind).unwrap(), vec![*d]);
            t = t + d.length();
        }
    }
}

/// Option A of `docs/demos/compound-meter.md` is what `spell` does.
#[test]
fn the_compound_meter_demo_shows_the_built_rule() {
    for (meter, onset, length, expect) in [
        ("6/8", f(0, 1), f(1, 2), "/4. /8"),
        ("6/8", f(0, 1), f(5, 8), "/4. /4"),
        ("9/8", f(3, 8), f(1, 2), "/4. /8"),
        ("12/8", f(0, 1), f(1, 2), "/4. /8"),
        ("12/8", f(3, 4), f(5, 8), "/4. /4"),
    ] {
        assert_eq!(
            note(meter, onset, length),
            expect,
            "{meter} at {onset} for {length}"
        );
    }
}
