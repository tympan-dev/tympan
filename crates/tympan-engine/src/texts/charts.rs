//! Wildcard-free text collection for charts and timelines ([texts in the report RFC]).

use tympan_model::chart::{
    Band, Chart, HeatmapLayout, HeatmapSpec, Kind as ChartKind, Layout, Level, Mark, Overlays,
    Ranged, Series, Stretch, ValueAxis, WafflePart, WaffleSpec, XAxis, XColumn,
};
use tympan_model::span::Located;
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

fn series_is_drawn(kind: ChartKind, panels: bool, count: usize, end_label: bool) -> bool {
    match kind {
        ChartKind::Heatmap | ChartKind::Waffle => false,
        ChartKind::Line | ChartKind::Area => panels || end_label,
        ChartKind::Bar => panels || count > 1,
        ChartKind::Scatter => panels || (count > 1 && end_label),
    }
}

pub(super) fn collect_chart(ctx: &mut Collector<'_>, chart: &Chart) {
    let Chart {
        name,
        span: _,
        subtitle,
        kind,
        bars: _,
        x:
            XAxis {
                values: x,
                log: _,
                column: x_column,
                title: x_title,
                unit: x_unit,
            },
        names,
        y:
            ValueAxis {
                title: y_title,
                unit: y_unit,
                log: _,
                from: _,
                to: _,
            },
        series,
        overlays:
            Overlays {
                lines,
                bands,
                spans,
                ranges,
                marks,
            },
        layout: Layout {
            panels,
            columns: _,
            size: _,
        },
        heatmap,
        waffle,
    } = chart;

    let cname = name.value.as_str();
    ctx.push_opt(
        subtitle.as_ref(),
        TextRole::Chart(ChartTextRole::Subtitle),
        cname,
    );
    ctx.push_opt(
        x_title.as_ref(),
        TextRole::Chart(ChartTextRole::Axis),
        format!("{cname}.x"),
    );
    ctx.push_opt(
        x_unit.as_ref(),
        TextRole::Chart(ChartTextRole::Unit),
        format!("{cname}.x"),
    );
    ctx.push_opt(
        y_title.as_ref(),
        TextRole::Chart(ChartTextRole::Axis),
        format!("{cname}.y"),
    );
    ctx.push_opt(
        y_unit.as_ref(),
        TextRole::Chart(ChartTextRole::Unit),
        format!("{cname}.y"),
    );

    collect_chart_series(ctx, cname, *kind, *panels, series);
    collect_chart_x(ctx, cname, x, x_column);
    if let Some(heatmap) = heatmap {
        collect_heatmap(ctx, cname, x_column, heatmap);
    }
    if let Some(waffle) = waffle {
        collect_waffle(ctx, cname, waffle);
    }
    collect_chart_annotations(
        ctx,
        cname,
        lines,
        bands,
        spans,
        ranges,
        marks,
        names.as_deref(),
    );
}

fn collect_chart_series(
    ctx: &mut Collector<'_>,
    cname: &str,
    kind: ChartKind,
    panels: bool,
    series: &[Series],
) {
    for (idx, item) in series.iter().enumerate() {
        let Series {
            column,
            label,
            color: _,
            values: _,
            end_label,
        } = item;
        if !series_is_drawn(kind, panels, series.len(), *end_label) {
            continue;
        }
        let subject = format!("{cname}.series[{idx}]");
        match label {
            Some(lbl) => ctx.push_loc(lbl, TextRole::Chart(ChartTextRole::Series), subject),
            None => ctx.push(
                &column.value,
                TextRole::Chart(ChartTextRole::Series),
                subject,
                &column.path,
                column.span,
                true,
            ),
        }
    }
}

fn collect_chart_x(ctx: &mut Collector<'_>, cname: &str, x: &XColumn, x_column: &Located<String>) {
    match x {
        XColumn::Names(cats) => {
            for (idx, cat) in cats.iter().enumerate() {
                ctx.push(
                    cat,
                    TextRole::Chart(ChartTextRole::Category),
                    format!("{cname}.x.tick[{idx}]"),
                    &x_column.path,
                    x_column.span,
                    false,
                );
            }
        }
        XColumn::Numbers(_)
        | XColumn::Times {
            form: _,
            offset: _,
            at: _,
        } => {}
    }
}

fn collect_heatmap(
    ctx: &mut Collector<'_>,
    cname: &str,
    x_column: &Located<String>,
    heatmap: &HeatmapSpec,
) {
    let HeatmapSpec {
        layout,
        value_column: _,
        y_column,
        unit,
        color: _,
        steps: _,
        range: _,
        mid: _,
        low_color: _,
        high_color: _,
        values: _,
        data_rows: _,
    } = heatmap;
    ctx.push_opt(unit.as_ref(), TextRole::Chart(ChartTextRole::Unit), cname);
    match layout {
        HeatmapLayout::Matrix {
            x_categories,
            y_categories,
            cells: _,
        } => {
            for (idx, cat) in x_categories.iter().enumerate() {
                ctx.push(
                    cat,
                    TextRole::Chart(ChartTextRole::Category),
                    format!("{cname}.x.tick[{idx}]"),
                    &x_column.path,
                    x_column.span,
                    false,
                );
            }
            let y_loc = y_column.as_ref().unwrap_or(x_column);
            for (idx, cat) in y_categories.iter().enumerate() {
                ctx.push(
                    cat,
                    TextRole::Chart(ChartTextRole::Category),
                    format!("{cname}.y.tick[{idx}]"),
                    &y_loc.path,
                    y_loc.span,
                    false,
                );
            }
        }
        HeatmapLayout::Calendar {
            first_monday: _,
            weeks: _,
            first_day: _,
            last_day: _,
            cells: _,
        } => {}
    }
}

fn collect_waffle(ctx: &mut Collector<'_>, cname: &str, waffle: &WaffleSpec) {
    let WaffleSpec {
        rows: _,
        columns: _,
        parts,
    } = waffle;
    for (
        idx,
        WafflePart {
            label,
            count: _,
            color: _,
        },
    ) in parts.iter().enumerate()
    {
        ctx.push_loc(
            label,
            TextRole::Chart(ChartTextRole::Series),
            format!("{cname}.part[{idx}]"),
        );
    }
}

#[expect(clippy::too_many_arguments, reason = "chart annotation slices")]
fn collect_chart_annotations(
    ctx: &mut Collector<'_>,
    cname: &str,
    lines: &[Level],
    bands: &[Band],
    spans: &[Stretch],
    ranges: &[Ranged],
    marks: &[Mark],
    names: Option<&[Option<String>]>,
) {
    for (
        idx,
        Level {
            y: _,
            label,
            color: _,
            offset: _,
        },
    ) in lines.iter().enumerate()
    {
        ctx.push_opt(
            label.as_ref(),
            TextRole::Chart(ChartTextRole::Line),
            format!("{cname}.line[{idx}]"),
        );
    }
    for (
        idx,
        Band {
            y: _,
            label,
            color: _,
            offset: _,
        },
    ) in bands.iter().enumerate()
    {
        ctx.push_opt(
            label.as_ref(),
            TextRole::Chart(ChartTextRole::Band),
            format!("{cname}.band[{idx}]"),
        );
    }
    for (
        idx,
        Stretch {
            x: _,
            label,
            color: _,
        },
    ) in spans.iter().enumerate()
    {
        ctx.push_opt(
            label.as_ref(),
            TextRole::Chart(ChartTextRole::Span),
            format!("{cname}.span[{idx}]"),
        );
    }
    for (
        idx,
        Ranged {
            low: _,
            high: _,
            rows: _,
            inside: _,
            label,
            color: _,
        },
    ) in ranges.iter().enumerate()
    {
        ctx.push_opt(
            label.as_ref(),
            TextRole::Chart(ChartTextRole::Range),
            format!("{cname}.range[{idx}]"),
        );
    }
    for (
        idx,
        Mark {
            series: _,
            row,
            label,
            note,
            span: _,
            offset: _,
        },
    ) in marks.iter().enumerate()
    {
        let subject = format!("{cname}.mark[{idx}]");
        ctx.push_loc(
            label,
            TextRole::Chart(ChartTextRole::Mark),
            subject.as_str(),
        );
        ctx.push_opt(
            note.as_ref(),
            TextRole::Chart(ChartTextRole::MarkNote),
            subject.as_str(),
        );
        let uses_name = label.value.contains("{name}")
            || note.as_ref().is_some_and(|n| n.value.contains("{name}"));
        if uses_name && let Some(Some(row_name)) = names.and_then(|list| list.get(*row)) {
            let target = if label.value.contains("{name}") {
                label
            } else {
                note.as_ref().unwrap_or(label)
            };
            ctx.push(
                row_name,
                TextRole::Chart(ChartTextRole::Category),
                subject,
                &target.path,
                target.span,
                false,
            );
        }
    }
}
