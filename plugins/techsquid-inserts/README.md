# Heat-set inserts

Check the [host requirements](../../docs/parts-library.md#host-requirements) before installing.

Add reusable threaded connections to your printed parts. This [SolidCraft](https://github.com/tangency-labs/solidcraft) plugin places heat-set inserts and prepares their holes in one step: CNC Kitchen's, which you install, or the ones JLCPCB's 3D printing service installs for you.

![Heat-set inserts and their screws in a transparent enclosure corner](../../examples/pcb-enclosure/insert-detail.png)

- Choose from CNC Kitchen metric and UN sizes, or customize the insert dimensions and thread.
- Choose JLCPCB / JLC3DP as the supplier for its eight insert types, each in the hole JLC3DP specifies.
- Create inserts, holes or both at once across multiple sketch points.
- Use straight heat-set holes or stepped glue-in holes for supported sizes, with blind or through depth.
- Adjust hole diameters to suit your printer. Metric threads can be modeled or cosmetic; UN threads remain cosmetic.

## Get started

Sketch on your part's face with a point or circle for each insert. Open **Plugins > Heat-set insert**, pick the points or circles for **Placement** in the view (clicking inside a circle picks it too), choose a size and press **Run**. Points or circles already selected when the dialog opens fill the field. The default is an M3 × 5.7 insert with a straight, blind hole.

Use **Create** to make the hole and insert together, or either one separately. A hole needs a part under the picked points; with nothing picked, the plugin can place a loose insert at the origin.

## Order a part from JLCPCB with its inserts installed

1. Set **Supplier** to **JLCPCB / JLC3DP**, pick a size, and run it on your points. The plugin cuts the exact hole for that type.
2. Keep 3 mm of plastic around every hole. The plugin doesn't measure this for you.
3. Export only the printed part. The insert bodies are there to check the fit.
4. With the order, upload a 2D drawing (PNG or PDF) that names the insert type at each hole, such as `M3*4*5`. The hole features carry those names.

The [enclosure example](../../examples/jlc3dp-enclosure/) is laid out this way. JLC3DP's rules and their source are in the [insert reference](REFERENCE.md#jlc3dp-inserts).

For the size catalog, hole dimensions, custom options and placement details, see the [insert reference](REFERENCE.md).

## License

[MIT](../../LICENSE)

Shared internal definitions retain insert rows and source status. Custom overrides and the three unsourced rows are custom models. See [catalog and reuse rules](../../docs/parts-library.md).
