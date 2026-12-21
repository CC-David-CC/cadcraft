# CADCraft in WebOS and browser QCodex 0.179

**21 December 2026 · Available on [ksu.codes](https://ksu.codes/).** Ask browser QCodex for CADCraft by name. The browser provides five CADCraft functions. A request that names a DXF can also offer the other editor’s tools. Each editor keeps its own connection. Choose **Open** in Files. CADCraft is the default editor for DXF.

## Signed test with a saved DXF

ARM64 QCodex 0.179.0 used Qwen4 on R730 and viewer `68b3a3382c01`. One ordinary-language request created a metric drawing, fitted the view and saved it to Files. Inspections showed two objects, one after undo, then two after redo. This took 268 seconds and 11,979 CC across 12 requests, including the chat title.

We downloaded the 16,935-byte file, checked the DXF independently and opened it from Files in a fresh browser without a model call. The drawing used millimetres. It contained one closed 80 × 50 rectangle and a circle of radius 10 centred at (50, 35). The downloaded bytes matched after close.

A separate chat used `mcp__cadcraft__open` and `mcp__cadcraft__inspect_drawing`. We specified the two tool names for this check. QCodex reported both shapes and their dimensions correctly. The file was byte-identical after inspection. The turn took 93 seconds and 4,057 CC across 4 requests. Times describe individual browser turns.

An earlier natural-language reopen used `mcp__files__open_document`. Files refused the relative path. QCodex retried with `/workspace/Documents/…`, opened the correct drawing and called CADCraft to inspect it. The tool returned the right geometry. Use a workspace path with Files and a path like `Documents/Panel.dxf` with the CADCraft tool.

## Make a measured drawing

1. In CADCraft, finish any active command. Choose **Draw to size → New mm drawing**. It opens a separate window and keeps the old drawing. Select millimetres explicitly because a new drawing can start in inches.
2. In the new window, choose **Draw to size → Rectangle**. Set the lower left to X 10 and Y 10, width 80 and height 50. Leave **Fit drawing** checked and choose **Draw**.
3. Open **Draw to size → Circle**. Set the center to X 50 and Y 35 and the radius to 10. Choose **Draw**. Try **Ctrl+Z** and **Ctrl+Y**. Use **Zoom Extents** if the panel is outside the view.
4. Save under a fresh DXF name and close the drawing. Reopen it from Files. Check that the drawing uses millimetres and contains two entities, a closed 80 × 50 polyline and a circle of radius 10. Use **Save As** for a separate revision.

In the command line the second corner can be relative, such as `@80,50` from (10, 10). The browser tool takes absolute corners.

## Try the review build

> In CADCraft make a new drawing in millimetres. Draw a rectangle from (10, 10) to (90, 60) and a circle of radius 10 at (50, 35). Undo and redo the circle, fit the view and save a new Documents/Panel.dxf. Leave any existing file alone. Reopen and check the shapes.

The browser selects [five definitions](https://github.com/CC-David-CC/webos-qcodex/blob/1e02122944d0be52568eac90230e95078f833d7c6c116ea99db30b36ea5e180b/cadcraft-tools.json) from the [native registry](../crates/mcp/src/tools.rs) under `mcp__cadcraft`. OpenCADStudio uses its own namespace and editor link.

| Function | Browser behavior |
| --- | --- |
| `new_drawing` | Set `metric` to true for millimetres or false for inches. |
| `open` | Use an exact DXF path relative to Files. |
| `inspect_drawing` | Check count, unsaved changes, history availability and up to five topmost entities. Verify units separately in an existing DXF. |
| `execute` | Use `rectang`, `circle`, `line`, `dimlinear`, `zoom` with mode `extents`, `u` or `redo`. |
| `save` | Use a new relative DXF path for a blank drawing or copy. Omit the path to update the linked file. |

Inspect again after a person edits the drawing. Agent undo and redo apply only to uninterrupted agent edits. A confirmed save ends the link. Check the drawing and Files before retrying an uncertain action. A closed drawing needs a fresh request.

## Who owns this integration

WebOS kept the [CADCraft engine](../apps/cadcraft-web/src/account.rs) at `2877c11c` on `webos/qcodex-cad`. The 0.179 work lives in WebOS’s [numeric controls](https://github.com/CC-David-CC/WebOS/blob/12f69a08059add02c2d55c896c86af15d8858b2f/assembly/viewer/cadcraft-dimensions.mjs) and [drawing adapter](https://github.com/CC-David-CC/WebOS/blob/12f69a08059add02c2d55c896c86af15d8858b2f/assembly/viewer/cadcraft-live.mjs), Desktop window handling and the [QCodex CAD adapter](https://github.com/CC-David-CC/webos-qcodex/blob/1e02122944d0be52568eac90230e95078f833d7c6c116ea99db30b36ea5e180b/cadcraft-mcp.mjs). Build with Rust, the `wasm32-unknown-unknown` target, Trunk and [packaging/web/package.sh](../packaging/web/package.sh). The viewer uses `--cadcraft-site`. Rebuild cleanly and verify the package before rollout. The earlier receipt had a stale total size and the binary contained build paths.

## Evidence and gaps

[December 20 Chromium tests](https://github.com/CC-David-CC/WebOS/blob/12f69a08059add02c2d55c896c86af15d8858b2f/docs/browser-qcodex-179-review.md#cadcraft-measured-drawings) used SwiftShader at 1360 px and 390 px with touch emulation. Keyboard, touch and scripted operations produced the same 16,935-byte DXF. Independent inspection confirmed millimetres and geometry. A copy kept a user-added circle and a stale save was refused after a same-byte replacement.

The [December 16 guest preview](../README.md#cadcraft-in-webos) covered manual drawing, resize and reopen on NVIDIA RTX PRO 6000 and SwiftShader. The signed checks above used Chromium with hardware rendering. Large drawings and physical phone keyboards remain open.

A separate build from the same engine pin used a remapped build path and Binaryen 133. Its 34,952,438 bytes of assets produced the same 16,935-byte DXF in an isolated browser test. The signed site still used the earlier 56,645,929-byte package. Its per-file hashes matched. Its old summary understated the size by 620,608 bytes. Sum the files before relying on that field.
