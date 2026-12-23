use super::*;
use std::fmt::Write;
use typeface::{face, shape};

type Pt = [f64; 2];
pub struct Scene {
    pub svg: String,
    pub report: Value,
    pub w: f64,
    pub h: f64,
}
struct Label {
    id: String,
    text: String,
    x: f64,
    y: f64,
    room: f64,
    color: String,
    role: usize,
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn slot(i: usize, n: usize) -> f64 {
    i as f64 - (n - 1) as f64 / 2.
}
fn luminance(color: &str) -> f64 {
    let part = |i| {
        let x = f64::from(u8::from_str_radix(&color[i..i + 2], 16).unwrap()) / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}
fn contrast(a: &str, b: &str) -> f64 {
    let x = luminance(a) + 0.05;
    let y = luminance(b) + 0.05;
    x.max(y) / x.min(y)
}
fn route(points: &[Pt], color: &str, weight: u32, vertical: bool) -> String {
    let mut d = format!("M{} {}", points[0][0], points[0][1]);
    for r in points.windows(3) {
        let [a, b, c] = [r[0], r[1], r[2]];
        let rad = 26f64
            .min((b[0] - a[0]).hypot(b[1] - a[1]) / 2.)
            .min((c[0] - b[0]).hypot(c[1] - b[1]) / 2.);
        let inset = |v: f64| v.clamp(-rad, rad);
        write!(
            d,
            " L{} {} Q{} {} {} {}",
            b[0] + inset(a[0] - b[0]),
            b[1] + inset(a[1] - b[1]),
            b[0],
            b[1],
            b[0] + inset(c[0] - b[0]),
            b[1] + inset(c[1] - b[1])
        )
        .unwrap();
    }
    let [x, y] = *points.last().unwrap();
    let angle = if vertical { 90 } else { 0 };
    let [sx, sy] = points[0];
    let (ex, ey) = if vertical { (x, y - 11.) } else { (x - 11., y) };
    format!(
        r#"<path d="{d} L{ex} {ey}" stroke="{color}" stroke-width="{weight}" fill="none"/><circle cx="{sx}" cy="{sy}" r="5" fill="{color}"/><path d="M0 0 L-18 -9 Q-20 -10 -19 -7 L-16 0 -19 7 Q-20 10 -18 9Z" fill="{color}" transform="translate({x} {y}) rotate({angle})"/>"#
    )
}
fn cross(a: &[Pt], b: &[Pt]) -> bool {
    for p in a.windows(2) {
        for q in b.windows(2) {
            if (0..2).all(|i| {
                p[0][i].min(p[1][i]) <= q[0][i].max(q[1][i])
                    && q[0][i].min(q[1][i]) <= p[0][i].max(p[1][i])
            }) {
                return true;
            }
        }
    }
    false
}

pub(super) fn compile(doc: &Document, opt: &Options) -> Result<Scene, String> {
    let view = doc
        .views
        .get(&opt.view)
        .ok_or_else(|| format!("missing view {}", opt.view))?;
    let (ranks, vertical) = match (&view.columns, &view.rows) {
        (Some(c), None) => (c, false),
        (None, Some(r)) => (r, true),
        _ => return Err("each view must have either columns or rows".into()),
    };
    if ranks.is_empty() || ranks.iter().any(|r| r.is_empty() || r.len() > 6) || view.gap_extra > 400
    {
        return Err("provide 1..6 nodes per rank and 0..400 extra gap".into());
    }
    let mut anchors = Map::<Pt>::new();
    let mut rank_of = Map::<usize>::new();
    let mut diag = vec![];
    let style = &doc.style;
    let max_n = ranks.iter().map(|r| r.len()).max().unwrap() as f64;
    let extra = f64::from(view.gap_extra);
    let mut major = if vertical { 231. } else { 150. };
    let minor = if vertical {
        420. * max_n / 2.
    } else {
        241. + (max_n - 1.) * 139.
    };
    for (i, rank) in ranks.iter().enumerate() {
        if i > 0 {
            let split = ranks[i - 1].len() != rank.len();
            major += extra
                + match (vertical, split) {
                    (true, true) => 321.,
                    (true, false) => 300.,
                    (false, true) => 448.,
                    (false, false) => 360.,
                };
        }
        for (j, id) in rank.iter().enumerate() {
            if !doc.nodes.contains_key(id) || rank_of.insert(id.clone(), i).is_some() {
                return Err(format!("unknown or duplicated node {id}"));
            }
            let offset = slot(j, rank.len());
            let pt = if vertical {
                [minor + 420. * offset, major]
            } else {
                [major, minor + 278. * offset]
            };
            anchors.insert(id.clone(), pt);
        }
    }
    if rank_of.len() != doc.nodes.len() {
        return Err("place every node exactly once in this view".into());
    }
    let (w, h) = if vertical {
        (minor * 2., major + 161.)
    } else {
        (major + 150., minor + (max_n - 1.) * 139. + 161.)
    };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-labelledby="heading description"><title id="heading">{}</title><desc id="description">{}</desc><rect width="{w}" height="{h}" fill="{}"/>"#,
        escape(&doc.title),
        escape(&doc.alt),
        style.paper
    );
    let mut labels = vec![Label {
        id: "title".into(),
        text: doc.title.clone(),
        x: w / 2.,
        y: 89.,
        room: w - 72.,
        color: style.ink.clone(),
        role: 0,
    }];
    let mut routes = Map::<Vec<Pt>>::new();
    // Allocate ports in order across each rank, independent of declaration order.
    let axis = usize::from(!vertical);
    for (id, e) in &doc.edges {
        if rank_of[&e.from] + 1 != rank_of[&e.to] {
            return Err(format!("edges.{id} must connect adjacent, forward ranks"));
        }
        let port = |out: bool| -> Result<f64, String> {
            let mut links: Vec<_> = doc
                .edges
                .iter()
                .filter(|(_, s)| if out { s.from == e.from } else { s.to == e.to })
                .collect();
            links.sort_by(|(_, a), (_, b)| {
                let pos = |x: &Edge| anchors[if out { &x.to } else { &x.from }][axis];
                pos(a).total_cmp(&pos(b))
            });
            if links.len() > 2 {
                return Err(format!(
                    "at most two ports on each side of a node (edges.{id})"
                ));
            }
            Ok(slot(
                links.iter().position(|(k, _)| *k == id).unwrap(),
                links.len(),
            ) * 36.)
        };
        let [a, b] = anchors[&e.from];
        let [c, d] = anchors[&e.to];
        let [sx, sy, tx, ty] = if vertical {
            [a + port(true)?, b + 133., c + port(false)?, d - 79.]
        } else {
            [a + 89., b + port(true)?, c - 89., d + port(false)?]
        };
        let mut p = vec![[sx, sy]];
        if vertical && sx != tx {
            let bend = sy + 34.;
            p.extend([[sx, bend], [tx, bend]]);
        }
        if !vertical && sy != ty {
            let bend = sx + 62.;
            p.extend([[bend, sy], [bend, ty]]);
        }
        let [lx, ly] = *p.last().unwrap();
        p.push([tx, ty]);
        let tone = &doc.palette[e.color.as_ref().unwrap_or(&doc.nodes[&e.to].color)];
        let line = marks::mix(tone, &style.ink, 0.14);
        let tint = marks::mix(tone, &style.ink, 0.50);
        if contrast(&line, &style.paper) < 3. {
            diag.push(json!({"code":"E_RULE_CONTRAST","id":id,"ratio":contrast(&line,&style.paper),"min":3.}));
        }
        write!(
            svg,
            r#"<g id="edge-{id}">{}</g>"#,
            route(&p, &line, style.stroke, vertical)
        )
        .unwrap();
        let size = f64::from(style.edge_size);
        let (x, y, room) = if vertical {
            let sign = if tx < c || (tx == c && tx < w / 2.) {
                -1.
            } else {
                1.
            };
            (tx + sign * 107., (ly + ty) / 2. + size * 0.30, 176.)
        } else {
            (
                (lx + tx) / 2. + if p.len() == 4 { 5. } else { 0. },
                if ty > d {
                    ty + 17. + size * 0.75
                } else {
                    ty - 17.
                },
                tx - lx - if p.len() == 4 { 34. } else { 16. },
            )
        };
        labels.push(Label {
            id: format!("edges.{id}.label"),
            text: e.label.clone(),
            x,
            y,
            room,
            color: tint,
            role: 2,
        });
        for (other, path) in &routes {
            if cross(&p, path) {
                diag.push(json!({"code":"E_CROSSING","edges":[id,other],"fix":"reorder sibling nodes in this view"}));
            }
        }
        routes.insert(id.clone(), p);
    }
    for (id, node) in &doc.nodes {
        let [x, y] = anchors[id];
        write!(
            svg,
            r#"<g id="node-{id}" transform="translate({x} {y})"><title>{}</title>{}</g>"#,
            escape(&node.label),
            marks::mark(&node.icon, &format!("icon-{id}"), &doc.palette[&node.color])
        )
        .unwrap();
        labels.push(Label {
            id: format!("nodes.{id}.label"),
            text: node.label.clone(),
            x,
            y: y + 111.,
            room: if vertical { 380. } else { 270. },
            color: style.ink.clone(),
            role: 1,
        });
    }
    let fonts = [
        face(&style.heading_font)?,
        face(&style.node_font)?,
        face(&style.edge_font)?,
    ];
    let sizes = [style.heading_size, style.node_size, style.edge_size].map(f64::from);
    let mut measures = Map::new();
    let mut smallest = f64::INFINITY;
    for label in labels {
        let Label {
            id,
            text,
            x,
            y,
            room,
            color,
            role,
        } = label;
        let em = sizes[role];
        smallest = smallest.min(em);
        let run = shape(&text, &fonts[role], em);
        if !run.missing.is_empty() {
            diag.push(json!({"code":"E_GLYPH","id":id,"utf8_offsets":run.missing}));
        }
        if run.width > room {
            diag.push(json!({"code":"E_LABEL_WIDTH","id":id,"advance":run.width,"available":room,"fix":if role==2&&!vertical{"increase gap_extra or shorten the label"}else{"shorten this label or change the view"}}));
        }
        if contrast(&color, &style.paper) < 4.5 {
            diag.push(json!({"code":"E_TEXT_CONTRAST","id":id,"ratio":contrast(&color,&style.paper),"min":4.5}));
        }
        let height_limit = match role {
            0 => 76.,
            1 => 40.,
            _ => 36.,
        };
        if em > height_limit {
            diag.push(json!({"code":"E_LINE_HEIGHT","id":id,"max_size":height_limit}));
        }
        let start = x - run.width / 2.;
        write!(svg,r#"<g id="label-{id}" transform="translate({start} {y})" fill="{color}" aria-label="{}">{}</g>"#,escape(&text),run.svg).unwrap();
        measures.insert(
            id,
            json!({"baseline":[start,y],"advance":run.width,"room":room,"em":em}),
        );
    }
    svg.push_str("</svg>");
    let print_pt = opt.mm.map(|mm| smallest * mm * 72. / (25.4 * w));
    let min_mm = opt.min_pt * w * 25.4 / (smallest * 72.);
    if print_pt.is_some_and(|pt| pt < opt.min_pt) {
        diag.push(json!({"code":"E_PRINT_SIZE","view":opt.view,"actual_pt":print_pt,"min_pt":opt.min_pt,"required_width_mm":min_mm,"fix":"use a narrower view or increase the placed width"}));
    }
    let mut moved = vec![];
    let mut added = vec![];
    let mut removed = vec![];
    if let Some(base) = &opt.before {
        if base["view"] != opt.view {
            return Err("baseline must use the same view".into());
        }
        for (id, pt) in &anchors {
            if let Some(old) = base["anchors"].get(id) {
                if *old != json!(pt) {
                    moved.push(id.clone());
                }
            } else {
                added.push(id.clone());
            }
        }
        if let Some(old) = base["anchors"].as_object() {
            removed.extend(old.keys().filter(|id| !anchors.contains_key(*id)).cloned());
        }
        if !moved.is_empty() {
            diag.push(json!({"code":"E_MOVED","ids":moved,"fix":"review moved centres or restore the baseline layout"}));
        }
    }
    let report = json!({"ok":diag.is_empty(),"view":opt.view,"size":[w,h],"smallest_pt":print_pt,"min_width_mm":min_mm,
  "anchors":anchors,"routes":routes,"labels":measures,"moved":moved,"added":added,"removed":removed,"diagnostics":diag});
    Ok(Scene { svg, report, w, h })
}
