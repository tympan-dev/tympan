// The lending figure in Typst with chronos, with the hues of the Tympan figure.
#import "@preview/chronos:0.3.0"

#let ink = rgb("#151C34")
#let hues = (
  member: (rgb("#FEF1E8"), rgb("#F07219"), rgb("#824726"), "Member"),
  desk: (rgb("#E9F1FE"), rgb("#2470FA"), rgb("#1C4697"), "Front desk"),
  shelf: (rgb("#E6F6F3"), rgb("#00A887"), rgb("#0A625E"), "Catalogue"),
  shop: (rgb("#F2ECFD"), rgb("#7846ED"), rgb("#463190"), "Workshop"),
  cover: (rgb("#FBEDF6"), rgb("#D446A1"), rgb("#7A2A5E"), "Insurer"),
  courier: (rgb("#E5F4F5"), rgb("#008A99"), rgb("#00525C"), "Courier"),
)

#set page(width: 830pt, height: auto, margin: 28pt, fill: white)
#set text(font: "DM Sans", size: 13pt, fill: ink)

#let diagram = chronos.diagram(width: 100%, {
  import chronos: *
  for (name, (fill, line, words, label)) in hues {
    _par(name, display-name: text(fill: words, weight: 600, label), color: fill)
  }
  let say(from, to, words, ..args) = _seq(
    from,
    to,
    comment: text(fill: hues.at(from).at(2), words),
    color: hues.at(from).at(1),
    ..args,
  )
  say("member", "desk", [may I borrow a cello?], enable-dst: true)
  say("desk", "shelf", [which are free?], enable-dst: true)
  say("shelf", "desk", [two: 3/4 and 4/4], dashed: true, disable-src: true)
  say("desk", "member", [which size fits?])
  say("member", "desk", [full size])
  say("desk", "shop", [check number 7], enable-dst: true)
  _loop("until in tune", {
    say("shop", "shop", [tune the strings])
    say("shop", "shop", [rest overnight])
  })
  say("shop", "desk", [ready to lend], dashed: true, disable-src: true)
  _delay(name: [two days later])
  say("desk", "cover", [insure it for one term], enable-dst: true)
  _alt(
    "the insurer accepts",
    {
      say("cover", "desk", [certificate], dashed: true, disable-src: true)
      say("desk", "shelf", [mark it as lent])
      say("desk", "courier", [collect on Monday], enable-dst: true)
      say("courier", "member", [deliver the cello])
      say("courier", "desk", [signed for], dashed: true, disable-src: true)
    },
    "it asks for a deposit",
    {
      say("cover", "desk", [deposit needed], dashed: true)
      say("desk", "member", [ask for the deposit])
      say("member", "desk", [paid at the desk])
      say("desk", "shelf", [reserve it])
    },
  )
  _note("over", [The loan runs to the end of term and \ renews once], pos: ("member", "desk"))
  say("desk", "member", [enjoy your playing], dashed: true, disable-src: true)
})

#text(font: "Space Grotesk", size: 26pt, weight: 700)[Borrowing a cello from the music library]
#v(12pt)
#diagram
