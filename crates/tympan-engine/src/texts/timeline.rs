//! The texts of a timeline, field by field.

use tympan_model::texts::{ChartTextRole, TextRole, TimelineTextRole};
use tympan_model::timeline::{
    Axis as TimelineAxis, Day, Item as TimelineItem, Lane, Period, Timeline,
};

use super::Collector;

pub(super) fn collect_timeline(ctx: &mut Collector<'_>, timeline: &Timeline) {
    let Timeline {
        name,
        span: _,
        subtitle,
        source,
        lanes,
        items,
        dated: _,
        finest: _,
        axis: TimelineAxis {
            from: _,
            to: _,
            title,
        },
        lines,
        bands,
        size: _,
    } = timeline;
    let cname = name.value.as_str();
    ctx.push_opt(
        subtitle.as_ref(),
        TextRole::Chart(ChartTextRole::Subtitle),
        cname,
    );
    ctx.push_opt(
        source.as_ref(),
        TextRole::Chart(ChartTextRole::Source),
        cname,
    );
    ctx.push_opt(
        title.as_ref(),
        TextRole::Chart(ChartTextRole::Axis),
        format!("{cname}.x"),
    );
    for (
        idx,
        Lane {
            name: lname,
            color: _,
        },
    ) in lanes.iter().enumerate()
    {
        ctx.push_loc(
            lname,
            TextRole::Timeline(TimelineTextRole::Lane),
            format!("{cname}.lane[{idx}]"),
        );
    }
    for TimelineItem {
        id,
        stated: _,
        span: _,
        lane: _,
        label,
        color: _,
        extent: _,
        after: _,
    } in items
    {
        ctx.push_loc(
            label,
            TextRole::Timeline(TimelineTextRole::Item),
            format!("{cname}.{id}"),
        );
    }
    for (
        idx,
        Day {
            x: _,
            label,
            color: _,
            offset: _,
        },
    ) in lines.iter().enumerate()
    {
        ctx.push_opt(
            label.as_ref(),
            TextRole::Timeline(TimelineTextRole::Line),
            format!("{cname}.line[{idx}]"),
        );
    }
    for (
        idx,
        Period {
            from: _,
            to: _,
            label,
            color: _,
        },
    ) in bands.iter().enumerate()
    {
        ctx.push_opt(
            label.as_ref(),
            TextRole::Timeline(TimelineTextRole::Band),
            format!("{cname}.band[{idx}]"),
        );
    }
}
