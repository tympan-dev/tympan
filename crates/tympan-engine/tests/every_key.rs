//! Nothing in a source is accepted and ignored (`#463`).
//!
//! Every key of every table, in every place it is allowed, has a witness here: a value of it
//! that changes what is drawn or what the report says, or that is refused there. The keys of a
//! place are not listed here: the parser is asked for them, with a key it does not know, so a new
//! key without a witness fails. The tables are those of `schema/figure-v1.json`, which
//! `crates/tympan/tests/schema.rs` holds to the parser; a table no place reads fails too.

#[path = "every_key/places.rs"]
mod places;
#[path = "every_key/support.rs"]
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

/// Keys that change nothing yet, each with the issue that will end that.
/// #453: the headings of a zone are being made to work with kernel-checked zones (#503).
const ZONE_HEADING: &str = "#453: made to work with kernel-checked zones (#503)";

/// The router does not attach edges by the ports of a custom shape yet: they are read, and only
/// checked against its outline (K012). The built-in packs state them, so they are not refused.
const PORTS: &str = "audited against the outline (K012); the router does not attach by them yet";

/// `slant` and `fold` place nothing but the `slant_e` and `slant_w` ports.
const SLANT: &str = "moves only the `slant_e` and `slant_w` ports, which the router does not read";

/// The keys with no witness, each with why.
const EXCEPTIONS: [(&str, &str, &str); 9] = [
    ("zone", "heading", ZONE_HEADING),
    ("zone", "heading_mode", ZONE_HEADING),
    ("shape", "ports", PORTS),
    ("shape.ports", "n", PORTS),
    ("shape.ports", "e", PORTS),
    ("shape.ports", "s", PORTS),
    ("shape.ports", "w", PORTS),
    ("shape.sizing, nine slice", "slant", SLANT),
    ("shape.sizing, nine slice", "fold", SLANT),
];

#[test]
fn every_key_changes_something_or_is_refused() {
    let places = places::all();
    let mut failures = Vec::new();

    let mut cases = Vec::new();
    for place in &places {
        let listed = match place.keys() {
            Ok(keys) => keys,
            Err(why) => {
                failures.push(why);
                continue;
            }
        };
        let witnessed: BTreeSet<&str> = place.witnesses.keys().copied().collect();
        let excepted: BTreeSet<&str> = EXCEPTIONS
            .iter()
            .filter(|(name, _, _)| *name == place.name)
            .map(|(_, key, _)| *key)
            .collect();
        for key in &listed {
            let key = key.as_str();
            match (witnessed.contains(key), excepted.contains(key)) {
                (false, false) => failures.push(format!("{}: `{key}` has no witness", place.name)),
                (true, true) => failures.push(format!(
                    "{}: `{key}` has a witness and is an exception; drop the exception",
                    place.name
                )),
                (true, false) | (false, true) => {}
            }
        }
        for key in witnessed.union(&excepted) {
            if !listed.contains(*key) {
                failures.push(format!(
                    "{}: `{key}` is witnessed or excepted and the parser does not take it",
                    place.name
                ));
            }
        }
        cases.extend(place.witnesses.values().map(|w| (place, w)));
    }
    for (name, key, _) in EXCEPTIONS {
        if !places.iter().any(|p| p.name == name) {
            failures.push(format!("the exception {name}.{key} is of no place"));
        }
    }

    // A witness holds only where a comment, which says nothing, changes nothing.
    for place in &places {
        if let Err(why) = place.control() {
            failures.push(why);
        }
    }

    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((place, witness)) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(why) = place.judge(witness) {
                        failed.lock().unwrap().push(why);
                    }
                }
            });
        }
    });
    failures.extend(failed.into_inner().unwrap());
    failures.sort();
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
    println!("{} keys in {} places", cases.len(), places.len());
}

/// Every table of the schema with a fixed set of keys, by its pointer, and those keys.
fn tables(value: &Value, at: &str, out: &mut BTreeMap<String, BTreeSet<String>>) {
    match value {
        Value::Object(fields) => {
            if fields.get("additionalProperties") == Some(&Value::Bool(false))
                && let Some(Value::Object(properties)) = fields.get("properties")
            {
                out.insert(at.to_owned(), properties.keys().cloned().collect());
            }
            for (name, field) in fields {
                tables(field, &format!("{at}/{name}"), out);
            }
        }
        Value::Array(items) => {
            for (n, item) in items.iter().enumerate() {
                tables(item, &format!("{at}/{n}"), out);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn every_table_of_the_schema_is_a_place() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/figure-v1.json")).unwrap();
    let mut wanted = BTreeMap::new();
    tables(&schema, "", &mut wanted);
    let mut read: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for place in places::all() {
        if let Some(pointer) = place.schema {
            read.entry(pointer.to_owned())
                .or_default()
                .extend(place.keys().unwrap());
        }
    }
    for (pointer, keys) in &wanted {
        assert_eq!(
            read.get(pointer),
            Some(keys),
            "the places of the schema table {pointer:?}"
        );
    }
    for pointer in read.keys() {
        assert!(wanted.contains_key(pointer), "{pointer:?} is in no schema");
    }
}
