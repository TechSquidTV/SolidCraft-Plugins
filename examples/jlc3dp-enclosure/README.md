# JLC3DP enclosure

A case to order from JLCPCB's 3D printing service, JLC3DP, with its threaded inserts already installed. Four `M3*4*5` inserts sit in the corner posts, and M3 x 8 button head screws hold the lid.

![Enclosure with a transparent lid, showing a solid post with an insert and a screw in each corner](jlc3dp-enclosure.png)

[Open the SolidCraft design](jlc3dp-enclosure.json) · [Read the build recipe](jlc3dp-enclosure.steps.json)

The posts follow JLC3DP's two layout rules. Each hole has at least 5.2 mm of plastic around it, where JLC3DP asks for 3 mm. Each post is 16 mm wide, which leaves a flat area of 14 x 14 mm around the insert.

![Transparent corner showing the insert at the top of its 7 mm deep hole](insert-detail.png)

To order it, export `Base` and `Lid` without the inserts and screws. Upload a drawing with the order that marks `M3*4*5` at the four holes.

The replay checks the insert hole, clearance hole, insert and screw at every corner.
