# Bearings reference

This plugin needs SolidCraft 0.51 or newer, and an older SolidCraft refuses to install it.

One dialog, **Bearing** (`make-bearing`), makes every part. Its choices name exactly one
listed ball bearing or CSK clutch, or a clutch of your own size.

## Fields

| Field | Default | Meaning |
|---|---|---|
| `type` | `Ball bearing` | `Ball bearing` or `One-way clutch` |
| `bore` | `8` | The bore in mm, as text: `5`, `6`, `8`, `10`, `12`, `15`, `17` or `20` for a ball bearing; `8`, `10`, `12`, `15`, `17`, `20`, `25`, `30`, `35`, `40` or `Custom` for a clutch |
| `diameter` | Smallest for the bore | The outside diameter in mm, as text. Not used with `Custom`. |
| `custom_bore`, `custom_diameter`, `custom_width` | 12, 32, 10 | With `Custom`. Any positive sizes in mm, up to 1000. A program should send all three. |
| `keyways` | `None` | Clutches only. `None`, `Inner` or `Inner and outer`; `Outer` with `Custom`. |
| `closure` | `Shielded` | `Shielded` or `Sealed`. `Open` for the 6 mm ball bearing, `Sealed one side` for some 8 mm clutches and `Custom`. |
| `inner_keyway_width`, `inner_keyway_depth` | Listed size; 4, 1.2 with `Custom` | With an inner keyway. Positive millimetres. |
| `outer_keyway_width`, `outer_keyway_depth` | Listed size; 2, 0.6 with `Custom` | With an outer keyway. Positive millimetres. |
| `inner_keyway_angle`, `outer_keyway_angle` | 0° / 180° | Clocking in degrees. Values wrap at 360°. |
| `placement` | Empty | [Placement](#placement-and-reuse) picks |
| `result`, `result_width` | | The greyed **Part** and **Width** rows. The dialog fills them in; a program leaves them out, and any value sent is ignored. |

The form offers only choices that exist together, and a choice that stops being available
goes back to one that is. **SolidCraft drops a field the form hides from a program's run
without an error**: `custom_bore` does nothing unless `type` is `One-way clutch` and `bore`
is `Custom`. A choice that doesn't exist for the bore is refused.

## Part and Width rows

**Part** shows the designation, such as `CSK12P-2RS`, and **Width** its width. A clutch with
a changed keyway or your own sizes shows `Custom clutch`; with your own sizes, **Width** is a
box to fill in instead. While the sizes make no part, **Part** shows `Not possible` and Preview gives
the reason.

## Keyways and custom clutches

Each slot starts at the listed clutch's size; its width, depth and angle are in a folded
section. The size of a listed clutch comes from the list: to change its bore, outside
diameter or width, set **Bore** to **Custom…**, which starts from the CSK12PP
size of 12 × 32 × 10 mm. A custom clutch has no designation.

**A size left out of a custom clutch takes the CSK12PP value, without an error**, whatever
the other sizes are: SolidCraft fills it in before the plugin sees the run. The same
goes for a box left empty in the dialog, and a custom keyway starts at 4 × 1.2 mm inside or
2 × 0.6 mm outside for every bore. Set the bore, outside diameter and width, and the width
and depth of each keyway.

Keyways pass through the full width. Inner slots default to +Y (0°), outer slots
to -Y (180°), matching the supplied 15PP/40PP references. Angles are independent
and counterclockwise from +Y as viewed from +Z; whole turns normalize for reuse.
Depth is measured radially from the bore/OD apex, width perpendicular to that
direction. Partial-length slots are not modeled.
Dimensions must be positive and finite, the bore smaller than the OD, and slots
must leave material between the bore and OD and between each other. Validation
runs before host edits.

Presets cover documented combinations, not every product sold under CSK names.
The 10 mm sealed family and 8/12 mm PP-2RS combinations lack a fully verified
baseline here. Set **Bore** to **Custom…** and use the part drawing to define one.
Each CSK has two separate chamfered steel rings and two annular cover/seal faces.
Keyways cut only their respective ring. The supplied CAD has flush closure faces;
no recess is invented. Colours distinguish covers from rubber seals but do not
assign materials. Size-8 sealed presets show one seal and one cover. Internal
sprags, raceways, balls and seal cross-sections remain omitted. These are exterior
representations, unsuitable for mass prediction or one-way motion simulation.

Eight supplied STEP files establish measured exterior profiles. Other sizes use
interpolated radial proportions; custom envelopes use the same estimation rule.
The generated table identifies measured versus estimated exteriors.
Deep custom slots widen the respective ring when necessary; combinations leaving
no room for a closure are rejected. The [source ledger](../../docs/sources/csk.md)
describes the measurements and interpolation limits.

## Geometry and reference records

A CSK part saves its actual geometry separately from the original reference baseline
and source URL. A changed preset retains its designation only as its starting point
and is marked custom; it does not claim that the modified shape is a catalog part.
Custom mode saves a null designation and null reference. The generator assigns no
manufacturer, supplier or BOM part number. The description of a changed or custom part
gives its sizes, such as `Custom CSK12P, 12 x 32 x 10 mm, dust covers, inner keyway 3 x
1.8 mm`, so two of them read apart in the BOM.

Repeated placements with the same starting designation and resolved dimensions
reuse one definition. Explicit overrides equal to defaults also reuse that preset.
Different starting designations remain distinct, even when dimensions coincide;
equal mounting geometry does not establish identical physical bearings.

`org.techsquid.specification` schema version 4 stores geometry, its source-neutral
identity, source, baseline and customization status, plus the exterior dimensions, measured/estimated basis,
source filenames and hashes. Save/reopen preserves these
records. **Breaking change:** the representation revision is now 3; newly generated
CSK definitions do not reuse older definitions. Existing saved geometry remains
intact. There are no legacy field aliases or migration fallbacks.

Purchasing assignment remains
[future work for a shared component workflow](../../docs/parts-library.md#future-component-purchasing-workflow)
after creation, outside this generator's inputs.

## Radial bearing geometry

All sizes offer shielded and sealed closures. For the thirteen new closed variants,
both rings, edge radii and the closure recess come from the measured variant of
the same size. Each estimated component records the section, estimation method and
donor identity in `org.techsquid.bearing.exterior` version 1. Twelve have verified
MISUMI catalog numbers. The sealed 105 is a design specification with a normal BOM
row and an empty part number. See the [catalog evidence](../../docs/sources/misumi.md#catalog-identities-for-estimated-closure-variants).

Open B626 has eight visible balls and measured raceways. Closed models omit hidden
balls. All closure faces have zero thickness.

## Placement and reuse

Pick sketch points or circles for **Placement** in the view; a circle, or a click
inside one, means its centre. Points or circles already selected when the dialog opens fill the field.
With nothing picked, insert at the origin. The centre plane sits on the point, with
local Z along the sketch normal. Up to 32 placements are accepted; complex documents
may require a smaller batch.

Programs pass a list of references, as the dialog does: `{"type": "external_sketch_point", "sketch": 2, "id": "p1"}` for a point, `{"type": "external_sketch_curve", "sketch": 2, "id": "c1"}` for a circle, `{"type": "profile", "sketch": 2, "index": 0}` for the inside of one. `sketch` is the sketch's feature id or its name. A region that is not the inside of a circle is refused against Placement, and so is an edge, face or body.

CSK components are named `CSK clutch <designation>` with `custom` appended when
a keyway differs from the reference. A clutch of your own size is named `CSK clutch Custom`. Their bodies are named `Inner ring`, `Outer ring`, and `Cover` or `Seal`
with a front/back suffix. These four bodies remain one BOM component. Radial components use `Bearing <designation>`. Both workflows
place occurrences under the `Bearings` folder. Renamed definitions remain reusable;
edited geometry or metadata is preserved and a new insertion builds a clean
replacement. See [verified reuse](../../docs/parts-library.md).

## Presets and reference dimensions

<!-- catalog-table:start -->

| Designation | Supplier | Part number | Bore × OD × width (mm) | Closure / mounting | Exterior |
|---|---|---|---|---|---|
| 625 2RS | OpenBuilds | 30 | 5 × 16 × 5 | Rubber seals, both sides | Measured |
| 105ZZ | OpenBuilds | 800 | 5 × 10 × 4 | Metal shields, both sides | Measured |
| B626 | MISUMI | B626 | 6 × 19 × 6 | Open, visible balls | Measured |
| B626ZZ | MISUMI | B626ZZ | 6 × 19 × 6 | Metal shields, both sides | Measured |
| B626DDU | MISUMI | B626DDU | 6 × 19 × 6 | Rubber seals, both sides | Measured |
| B608ZZ | MISUMI | B608ZZ | 8 × 22 × 7 | Metal shields, both sides | Measured |
| B6000ZZ | MISUMI | B6000ZZ | 10 × 26 × 8 | Metal shields, both sides | Measured |
| B6001ZZ | MISUMI | B6001ZZ | 12 × 28 × 8 | Metal shields, both sides | Measured |
| B6002ZZ | MISUMI | B6002ZZ | 15 × 32 × 9 | Metal shields, both sides | Measured |
| B6003ZZ | MISUMI | B6003ZZ | 17 × 35 × 10 | Metal shields, both sides | Measured |
| B6004ZZ | MISUMI | B6004ZZ | 20 × 42 × 12 | Metal shields, both sides | Measured |
| B6200ZZ | MISUMI | B6200ZZ | 10 × 30 × 9 | Metal shields, both sides | Measured |
| B6201ZZ | MISUMI | B6201ZZ | 12 × 32 × 10 | Metal shields, both sides | Measured |
| B6202ZZ | MISUMI | B6202ZZ | 15 × 35 × 11 | Metal shields, both sides | Measured |
| B6203ZZ | MISUMI | B6203ZZ | 17 × 40 × 12 | Metal shields, both sides | Measured |
| B6204ZZ | MISUMI | B6204ZZ | 20 × 47 × 14 | Metal shields, both sides | Measured |
| B625ZZ | MISUMI | B625ZZ | 5 × 16 × 5 | Metal shields, both sides | Estimated |
| 105 sealed | Unassigned | — | 5 × 10 × 4 | Rubber seals, both sides | Estimated |
| B608DDU | MISUMI | B608DDU | 8 × 22 × 7 | Rubber seals, both sides | Estimated |
| B6000DDU | MISUMI | B6000DDU | 10 × 26 × 8 | Rubber seals, both sides | Estimated |
| B6001DDU | MISUMI | B6001DDU | 12 × 28 × 8 | Rubber seals, both sides | Estimated |
| B6002DDU | MISUMI | B6002DDU | 15 × 32 × 9 | Rubber seals, both sides | Estimated |
| B6003DDU | MISUMI | B6003DDU | 17 × 35 × 10 | Rubber seals, both sides | Estimated |
| B6004DDU | MISUMI | B6004DDU | 20 × 42 × 12 | Rubber seals, both sides | Estimated |
| B6200DDU | MISUMI | B6200DDU | 10 × 30 × 9 | Rubber seals, both sides | Estimated |
| B6201DDU | MISUMI | B6201DDU | 12 × 32 × 10 | Rubber seals, both sides | Estimated |
| B6202DDU | MISUMI | B6202DDU | 15 × 35 × 11 | Rubber seals, both sides | Estimated |
| B6203DDU | MISUMI | B6203DDU | 17 × 40 × 12 | Rubber seals, both sides | Estimated |
| B6204DDU | MISUMI | B6204DDU | 20 × 47 × 14 | Rubber seals, both sides | Estimated |
| CSK8 | Unassigned | — | 8 × 22 × 9 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Measured |
| CSK8P | Unassigned | — | 8 × 22 × 9 | Inner keyway ([reference](https://www.peakbearings.com/keywaysize.htm)) | Estimated |
| CSK8PP | Unassigned | — | 8 × 22 × 9 | Inner and outer keyways ([reference](https://www.peakbearings.com/keywaysize.htm)) | Estimated |
| CSK8-2RS | Unassigned | — | 8 × 22 × 9 | Unkeyed; one lip seal ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK8P-2RS | Unassigned | — | 8 × 22 × 9 | Inner keyway; one lip seal ([reference](https://dkc-as.dk/wp-content/uploads/2015/05/DKC-FRIL%C3%98BSLEJER-ENVEJSLEJER-FREEWHEEL-BEARINGS-ONEWAY-CLUTCHES-needle-clutch-brg.pdf)) | Estimated |
| CSK10 | Unassigned | — | 10 × 30 × 9 | Unkeyed ([reference](https://www.ywsbearing.com/25x52x15mm-internal-and-external-keyway-without-groove-One-way-bearing-CSK25PP-BB25-CSK6205-CSK25P-CSK25-pd46892679.html)) | Estimated |
| CSK10P | Unassigned | — | 10 × 30 × 9 | Inner keyway ([reference](https://www.ywsbearing.com/25x52x15mm-internal-and-external-keyway-without-groove-One-way-bearing-CSK25PP-BB25-CSK6205-CSK25P-CSK25-pd46892679.html)) | Estimated |
| CSK10PP | Unassigned | — | 10 × 30 × 9 | Inner and outer keyways ([reference](https://www.ywsbearing.com/25x52x15mm-internal-and-external-keyway-without-groove-One-way-bearing-CSK25PP-BB25-CSK6205-CSK25P-CSK25-pd46892679.html)) | Estimated |
| CSK12 | Unassigned | — | 12 × 32 × 10 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK12P | Unassigned | — | 12 × 32 × 10 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK12PP | Unassigned | — | 12 × 32 × 10 | Inner and outer keyways ([reference](https://www.peakbearings.com/keywaysize.htm)) | Estimated |
| CSK12-2RS | Unassigned | — | 12 × 32 × 14 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Measured |
| CSK12P-2RS | Unassigned | — | 12 × 32 × 14 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK15 | Unassigned | — | 15 × 35 × 11 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK15P | Unassigned | — | 15 × 35 × 11 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Measured |
| CSK15PP | Unassigned | — | 15 × 35 × 11 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Measured |
| CSK15-2RS | Unassigned | — | 15 × 35 × 16 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Measured |
| CSK15P-2RS | Unassigned | — | 15 × 35 × 16 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK15PP-2RS | Unassigned | — | 15 × 35 × 16 | Inner and outer keyways; 2RS ([reference](https://static.s123-cdn-static-d.com/uploads/1952747/normal_5eb6121f4e1cf.pdf)) | Estimated |
| CSK17 | Unassigned | — | 17 × 40 × 12 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK17P | Unassigned | — | 17 × 40 × 12 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK17PP | Unassigned | — | 17 × 40 × 12 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK17-2RS | Unassigned | — | 17 × 40 × 17 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK17P-2RS | Unassigned | — | 17 × 40 × 17 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK17PP-2RS | Unassigned | — | 17 × 40 × 17 | Inner and outer keyways; 2RS ([reference](https://static.s123-cdn-static-d.com/uploads/1952747/normal_5eb6121f4e1cf.pdf)) | Estimated |
| CSK20 | Unassigned | — | 20 × 47 × 14 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK20P | Unassigned | — | 20 × 47 × 14 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK20PP | Unassigned | — | 20 × 47 × 14 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK20-2RS | Unassigned | — | 20 × 47 × 19 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK20P-2RS | Unassigned | — | 20 × 47 × 19 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK20PP-2RS | Unassigned | — | 20 × 47 × 19 | Inner and outer keyways; 2RS ([reference](https://static.s123-cdn-static-d.com/uploads/1952747/normal_5eb6121f4e1cf.pdf)) | Estimated |
| CSK25 | Unassigned | — | 25 × 52 × 15 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK25P | Unassigned | — | 25 × 52 × 15 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK25PP | Unassigned | — | 25 × 52 × 15 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK25-2RS | Unassigned | — | 25 × 52 × 20 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK25P-2RS | Unassigned | — | 25 × 52 × 20 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK25PP-2RS | Unassigned | — | 25 × 52 × 20 | Inner and outer keyways; 2RS ([reference](https://static.s123-cdn-static-d.com/uploads/1952747/normal_5eb6121f4e1cf.pdf)) | Estimated |
| CSK30 | Unassigned | — | 30 × 62 × 16 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK30P | Unassigned | — | 30 × 62 × 16 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK30PP | Unassigned | — | 30 × 62 × 16 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK30-2RS | Unassigned | — | 30 × 62 × 21 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK30P-2RS | Unassigned | — | 30 × 62 × 21 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK30PP-2RS | Unassigned | — | 30 × 62 × 21 | Inner and outer keyways; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK35 | Unassigned | — | 35 × 72 × 17 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK35P | Unassigned | — | 35 × 72 × 17 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK35PP | Unassigned | — | 35 × 72 × 17 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK35-2RS | Unassigned | — | 35 × 72 × 22 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK35P-2RS | Unassigned | — | 35 × 72 × 22 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK35PP-2RS | Unassigned | — | 35 × 72 × 22 | Inner and outer keyways; 2RS ([reference](https://static.s123-cdn-static-d.com/uploads/1952747/normal_5eb6121f4e1cf.pdf)) | Estimated |
| CSK40 | Unassigned | — | 40 × 80 × 22 | Unkeyed ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Estimated |
| CSK40P | Unassigned | — | 40 × 80 × 22 | Inner keyway ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Measured |
| CSK40PP | Unassigned | — | 40 × 80 × 22 | Inner and outer keyways ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Measured |
| CSK40-2RS | Unassigned | — | 40 × 80 × 27 | Unkeyed; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-1352-fc.pdf)) | Measured |
| CSK40P-2RS | Unassigned | — | 40 × 80 × 27 | Inner keyway; 2RS ([reference](https://www.formsprag.com/-/media/Project/Altramotion/shared/files/Literature/brand/formsprag-clutch/catalogs/p-956-fc-sections/mcc-p-956-fc-en-us_csk_p_csk_pp.pdf)) | Estimated |
| CSK40PP-2RS | Unassigned | — | 40 × 80 × 27 | Inner and outer keyways; 2RS ([reference](https://static.s123-cdn-static-d.com/uploads/1952747/normal_5eb6121f4e1cf.pdf)) | Estimated |

<!-- catalog-table:end -->

## Sources

The [CSK ledger](../../docs/sources/csk.md) records all dimensions and vendor
comparisons. For example, Formsprag lists a CSK12P inner keyway of 4 × 1.8 mm;
PEAK lists 4 × 1.2 mm. CSK is a common family designation, not proof of complete
interchangeability. Enter the actual purchased part's keyway measurements when needed.

The [MISUMI ledger](../../docs/sources/misumi.md) records the supplied radial bearing
profiles; the [OpenBuilds ledger](../../docs/sources/openbuilds.md) includes the
105ZZ width correction to 4 mm. Source STEP files are not required at runtime.

## Breaking changes

### Older field names

Since 0.5.0, one entry makes every bearing. These keys are refused, with no alias:

| 0.4.0 | 0.5.0 |
|---|---|
| `make-csk` | `make-bearing` with `"type":"One-way clutch"` |
| `make-bearing` with `size` | `bore` and `diameter`. `{"size":"6203"}` becomes `{"bore":"17","diameter":"40"}`. |
| `make-csk` with `size` | `bore`, `keyways` and `closure`. `{"size":"CSK15PP-2RS"}` becomes `{"type":"One-way clutch","bore":"15","keyways":"Inner and outer","closure":"Sealed"}`. |
| `find_by`, `start_from`, `match_bore`, `match_diameter`, `match_width`, `narrow_by_closure`, `narrow_by_inner_keyway`, `narrow_by_outer_keyway` | `bore`, `diameter`, `keyways` and `closure`. There is no search by width. |
| `"start_from":"From scratch"` | `"bore":"Custom"` |
| `inner_keyway`, `outer_keyway` | `keyways` |
| `closure` in `make-csk`: `Dust covers`, `Lip seals`, `Single lip seal` | `Shielded`, `Sealed`, `Sealed one side` |

`custom_bore`, `custom_diameter` and `custom_width` now apply only to a custom clutch, so a
listed clutch with a changed bore, outside diameter, width or closure becomes a custom one
with no designation. A slot added to an unkeyed clutch does too, unless a listed clutch has it.
Refresh catalog selections pinned before revision 12.

For scripts older than 0.4.0, see its
[release notes](https://github.com/TechSquidTV/SolidCraft-Plugins/blob/main/release-notes/v0.4.0.md)
and the [0.3 dialog migration](https://github.com/TechSquidTV/SolidCraft-Plugins/blob/main/release-notes/v0.3.0.md#bearings-dialog-migration)
first; both use the entry IDs of their own version.

Saved parts keep their geometry. Rust callers use `bearing.dimensions()` for the mounting
envelope and `bearing.section()` for ring details.
