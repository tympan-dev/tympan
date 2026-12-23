// Original vector symbols. The icon viewport reserves 160 x 144 design units.
// All variants share an accent, a shadow colour and a light source.
use super::Icon;
use std::fmt::Write;

pub fn mix(color: &str, other: &str, t: f64) -> String {
    let mut out = String::from("#");
    for i in [1, 3, 5] {
        let a = u8::from_str_radix(&color[i..i + 2], 16).unwrap() as f64;
        let b = u8::from_str_radix(&other[i..i + 2], 16).unwrap() as f64;
        write!(out, "{:02X}", (a * (1. - t) + b * t).round() as u8).unwrap();
    }
    out
}
pub fn mark(kind: &Icon, id: &str, color: &str) -> String {
    let pale = mix(color, "#FFFFFF", 0.79);
    let light = mix(color, "#FFFFFF", 0.38);
    let dark = mix(color, "#090E42", 0.34);
    let deep = mix(color, "#090E42", 0.57);
    let mut out = format!(
        r##"<defs>
    <linearGradient id="{id}-top" x1="0" x2="0.84" y1="0" y2="0.93"><stop stop-color="{light}"/><stop offset="1" stop-color="{color}"/></linearGradient>
    <linearGradient id="{id}-glaze" x1="0" x2="0.83" y1="0" y2="1"><stop stop-color="#FFFFFF"/><stop offset="1" stop-color="{pale}"/></linearGradient>
    <linearGradient id="{id}-wall"><stop stop-color="{light}"/><stop offset="0.44" stop-color="{color}"/><stop offset="0.58" stop-color="{color}"/><stop offset="1" stop-color="{dark}"/></linearGradient>
    </defs><g stroke-linecap="round" stroke-linejoin="round">
    <ellipse cx="0" cy="59" rx="64" ry="11" fill="{color}" opacity="0.08"/>
    <ellipse cx="0" cy="58" rx="50" ry="7" fill="{color}" opacity="0.12"/>"##
    );
    let top = format!("url(#{id}-top)");
    let glaze = format!("url(#{id}-glaze)");
    let wall = format!("url(#{id}-wall)");
    match kind {
        Icon::Chip => {
            for (y, face, side) in [
                (21, &glaze, &light),
                (-1, &glaze, &light),
                (-23, &top, &wall),
            ] {
                write!(out,r##"<g transform="translate(0 {y})">
      <path d="M-70 0 V10 Q-70 13 -63 16 L-9 41 Q0 45 9 41 L63 16 Q70 13 70 10 V0 Z" fill="{side}" stroke="{dark}" stroke-width="2.1"/>
      <path d="M0 34 L69 0 V10 Q69 13 63 16 L9 41 Q3 43 0 43Z" fill="{deep}" opacity="0.24"/>
      <path d="M-64 -5 L-9 -31 Q0 -35 9 -31 L64 -5 Q76 0 64 6 L9 32 Q0 36 -9 32 L-64 6 Q-76 0 -64 -5Z" fill="{face}" stroke="{dark}" stroke-width="2.1"/>
      <path d="M-58 5 L-9 28 Q0 32 9 28 L58 5" fill="none" stroke="white" stroke-width="1.6" opacity="0.65"/>
      </g>"##).unwrap();
            }
            out.push_str(r##"<path d="M-21 -31 L-37 -23 -21 -15 M21 -31 L37 -23 21 -15 M7 -36 L-7 -10" stroke="white" fill="none" stroke-width="5.7"/>"##);
        }
        Icon::Log => {
            for (x, y, face) in [(-18, -21, &glaze), (0, -3, &glaze), (18, 15, &top)] {
                write!(out,r##"<g transform="translate({x} {y})">
      <rect x="-53" y="-42" width="106" height="89" rx="12" fill="{wall}" stroke="{dark}" stroke-width="2.3"/>
      <rect x="-53" y="-46" width="106" height="87" rx="12" fill="{face}" stroke="{dark}" stroke-width="2.3"/>
      <path d="M-44 -36 H41" stroke="white" opacity="0.6" stroke-width="2.1"/>
     </g>"##).unwrap();
            }
            for (y, len) in [(-6, 50), (12, 40), (30, 46)] {
                write!(out,r##"<circle cx="-14" cy="{y}" r="4.8" fill="white"/><path d="M1 {y} h{len}" stroke="white" stroke-width="5.2"/>"##).unwrap();
            }
        }
        Icon::Store => {
            for y in [24, -7, -38] {
                write!(
                    out,
                    r##"<g transform="translate(0 {y})">
     <path d="M-56 0 V20 A56 18 0 0 0 56 20 V0Z" fill="{wall}" stroke="{dark}" stroke-width="2.2"/>
     <ellipse rx="56" ry="18" fill="{glaze}" stroke="{dark}" stroke-width="2.2"/>
     <path d="M-50 2 A50 13 0 0 0 50 2" fill="none" stroke="white" opacity=".75" stroke-width="2"/>
     <path d="M-38 19 l0 7" fill="none" stroke="white" opacity=".28" stroke-width="4"/>
     <circle cx="32" cy="25" r="2.9" fill="#FFFFFF"/>
     <circle cx="42" cy="21.5" r="2.9" fill="{pale}"/>
    </g>"##
                )
                .unwrap();
            }
            write!(out,r##"<ellipse cy="-38" rx="39" ry="10" fill="{top}"/><ellipse cy="-38" rx="20" ry="5" fill="{pale}"/>"##).unwrap();
        }
        Icon::Chart | Icon::Donut => {
            write!(out,r##"<rect x="-72" y="-52" width="144" height="108" rx="13" fill="{wall}" stroke="{dark}" stroke-width="2.4"/>
    <rect x="-72" y="-56" width="144" height="106" rx="13" fill="{top}" stroke="{dark}" stroke-width="2.4"/>
    <path d="M-72 -31 H72 V37 Q72 50 59 50 H-59 Q-72 50 -72 37Z" fill="{glaze}" stroke="{dark}" stroke-width="2.4"/>
    <g fill="white"><circle cx="-56" cy="-43" r="3.3"/><circle cx="-44" cy="-43" r="3.3"/><circle cx="-32" cy="-43" r="3.3"/></g>"##).unwrap();
            if matches!(kind, Icon::Chart) {
                write!(out,r##"<path d="M-53 -12H53 M-53 8H53 M-53 28H53" stroke="{light}" stroke-width="1.5" opacity="0.52"/>
      <path d="M-53 28 L-34 9 -17 16 7 -8 29 4 51 -15 V34 H-53Z" fill="{color}" opacity=".2"/>
      <path d="M-53 28 L-34 9 -17 16 7 -8 29 4 51 -15" stroke="{color}" stroke-width="5.5" fill="none"/>
      <circle cx="51" cy="-15" r="5.2" fill="white" stroke="{color}" stroke-width="3.4"/>"##).unwrap();
            } else {
                write!(out,r##"<g fill="none" stroke-width="12" stroke-linecap="butt" transform="translate(-27 10) rotate(-90)">
       <circle r="22" stroke="{color}" stroke-dasharray="80 140"/>
       <circle r="22" stroke="{deep}" stroke-dasharray="32 140" stroke-dashoffset="-84"/>
       <circle r="22" stroke="{light}" stroke-dasharray="14 140" stroke-dashoffset="-120"/>
      </g><path d="M16 -6 H53 M16 10 H43 M16 26 H34" stroke="{dark}" stroke-width="5.8" fill="none"/>"##).unwrap();
            }
        }
    }
    out.push_str("</g>");
    out
}
