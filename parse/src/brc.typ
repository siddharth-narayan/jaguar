#import "@preview/finite:0.5.1": automaton, layout
#import "@preview/cetz:0.5.3"

#cetz.canvas({
  import cetz.draw: *

  let (lo, q1, med, q3, hi) = (5, 25, 45, 70, 95)
  let s = 0.12    // canvas units (cm) per data unit
  let half = 0.5  // half the box height

  // Whiskers and end caps
  line((lo * s, 0), (q1 * s, 0))
  line((q3 * s, 0), (hi * s, 0))
  line((lo * s, -half / 2), (lo * s, half / 2))
  line((hi * s, -half / 2), (hi * s, half / 2))

  // Box and median
  rect((q1 * s, -half), (q3 * s, half))
  line((med * s, -half), (med * s, half), stroke: 2pt)

  // Curved overline from data value a to data value b
  let overarc(a, b, body, y: 0.7, lift: 0.5) = {
    let (x1, x2) = (a * s, b * s)
    let d = (x2 - x1) * 0.2  // horizontal inset of control points
    bezier((x1, y), (x2, y), (x1 + d, y + lift), (x2 - d, y + lift))
    // The curve peaks at 3/4 of the control point height
    content(((x1 + x2) / 2, y + 0.75 * lift), body,
      anchor: "south", padding: 0.1)
  }

  overarc(lo, q1, [#(q1 - lo)])
  overarc(q1, med, [#(med - q1)])
  overarc(med, q3, [#(q3 - med)])
  overarc(q3, hi, [#(hi - q3)])
  overarc(q1, q3, [IQR = #(q3 - q1)], y: 1.8)
})

#automaton(
  (
    q0:       (q0: "*"),
    q1:       (q1: "*"),
    q2:       (q2: "*", q3: "\\n"),
    q3:       (q4: "* [0-9](mult)"),
    q4:       (q5: "* [.](negate)"),
    q5:       (q6: "[0-9](mult)"),
    q6:       (q9: "-", q7: "* (mult)"),
    q7:       (q8: "* (negate)", q9: "-"),
    q8:       (q9: "* (negate)"),
    q9:       (q3: "\\n", q9: "*"),
  ),
  initial: "q2",
  final: ("q0",),
  layout: layout.custom.with(positions: (
    q0: (0, 0),
    q1: (2, 0),
    q2: (4, 0),
    q3: (6, 0),
    q4: (9, 0),
    q5: (12, 0),
    q6: (12, -2),
    q7: (12, -4),
    q8: (12, -6),
    q9: (12, -10)
  )),
  style: (
    transition: (curve: 1, label: (angle: 0deg,)),
    q6-q9: (curve: 3)
  ),
)