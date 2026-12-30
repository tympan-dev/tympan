//! The authoring guide and its topics, which `tympan guide` prints and `tympan mcp` answers with.

/// The authoring guide, carried in the binary so that it is there wherever Tympan is.
const GUIDE: &str = include_str!("../../../docs/guide.md");

/// The guide's further parts, each read by name.
const TOPICS: [(&str, &str); 9] = [
    ("charts", include_str!("../../../docs/guide/charts.md")),
    ("frames", include_str!("../../../docs/guide/frames.md")),
    ("kit", include_str!("../../../docs/guide/kit.md")),
    ("math", include_str!("../../../docs/guide/math.md")),
    ("plan", include_str!("../../../docs/guide/plan.md")),
    ("recipes", include_str!("../../../docs/guide/recipes.md")),
    ("sequence", include_str!("../../../docs/guide/sequence.md")),
    (
        "timelines",
        include_str!("../../../docs/guide/timelines.md"),
    ),
    ("trees", include_str!("../../../docs/guide/trees.md")),
];

/// Looks up the built-in guide text or a named topic (`tympan guide [TOPIC]`).
pub fn text(topic: Option<&str>) -> Result<&'static str, String> {
    let Some(topic) = topic else {
        return Ok(GUIDE);
    };
    if let Some((_, part)) = TOPICS.iter().find(|(name, _)| *name == topic) {
        return Ok(part);
    }
    let names: Vec<&str> = TOPICS.iter().map(|(name, _)| *name).collect();
    Err(format!(
        "There is no topic '{topic}' in the guide. Topics: {}.",
        names.join(", ")
    ))
}
