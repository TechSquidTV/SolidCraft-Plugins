# JLC3DP threaded inserts

Source: JLC3DP, [Threaded Insert Service](https://jlc3dp.com/help/article/threaded-insert-service), last updated 2026-11-20, read 2026-12-21. JLC3DP is JLCPCB's 3D printing service. Its [Chinese page](https://www.jlc-3dp.cn/technicalColumnsDetails/41455.html), dated 2023-09-11, was read as a second source.

`plugins/techsquid-inserts/src/jlc.rs` holds the rows, and its test `rows_match_jlc3dp` repeats the table below. All sizes are millimetres.

## The table as printed

| Type | OD | ID | Length | Boss | Hole depth | Hole | Boss depth | Boss hole | Wall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| TTH-M3*6.25-HD4.7 | 4.73 | 3 | 6.25 | 4.7 | 7 | 4.0 | 1.0 | 4.7 | 3.0 |
| DPLK-M3 | 4.5 | 3 | 5.8 | / | 7 | 3.9 | / | / | 3.0 |
| ELH1-M3*5.8*0.56-HD5.56 | 4.22 | 3 | 6.4 | 5.6 | 7 | 3.8 | 0.8 | 5.6 | 3.0 |
| M3*4*3 | 4 | 3 | 3 | / | 5 | 3.6 | / | / | 3.0 |
| M3*4*5 | 4 | 3 | 5 | / | 7 | 3.6 | / | / | 3.0 |
| M4*5*4 | 5 | 4 | 4 | / | 6 | 4.6 | / | / | 3.0 |
| M4*5*8 | 5 | 4 | 8 | / | 10 | 4.6 | / | / | 3.0 |
| M5*6*5 | 6.3 | 5 | 5 | / | 7 | 5.9 | / | / | 3.0 |

## What the drawings settle

- **Hole depth with a counterbore.** The hole drawings of the TTH and ELH1 types print 8.00 and 7.80 for the whole hole, and 7.00 below the counterbore. The table's 7 is the part below it.
- **ELH1 length.** The insert drawing prints 5.8 under a 0.56 flange, which is 6.36. The table rounds it to 6.4.
- **Wall.** The drawings measure the 3 mm from the narrow hole, not from the counterbore.

## What is read off the drawings

The page dimensions the length, the outside diameter and the flange. The tooth count, the tooth and barb shapes, the groove, the slot widths and where each band starts are estimates from the drawings. They show the type and don't affect the hole.

## What is assumed

The page doesn't show an ELH1 insert installed. Its flange is 0.56 mm thick and its counterbore 0.8 mm deep, so the model assumes the flange rests on the step, 0.24 mm below flush. The hole doesn't depend on this.

## Other rules on the page

- The area where an insert goes in is flat and at least 14 x 14 mm. One wall drawing on the same page shows round bosses 9.5 mm wide, so the two don't agree.
- Custom insert types aren't supported.
- The order needs a 2D drawing, PNG or PDF, with the type and place of each insert.

JLC3DP's blog posts give other hole sizes for some types and disagree with each other. They aren't used.
