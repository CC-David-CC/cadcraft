# CADCraft portrait and DXF workflow in WebOS

| Tested item | Version |
| --- | --- |
| CADCraft runtime | `e44d26945579273e3406eea8d4488c1e160de138` |
| WebOS viewer digest | `ed31e1b4f1c6ba81136ed5cea3740977b9b73abed675da6c408cf173496facac` |
| Phone | Galaxy S10+, portrait at 411 CSS pixels, Chrome 158.0.8127.92 |
| Chromium | 158.0.8127.36, tablet layout at 820 and desktop workflow at 1300 CSS pixels |

Launch **CAD → CADCraft** from the WebOS app menu. Guests can save to My files in the current browser tab. Signed-in users can reopen their DXF after signing in again.

The previous menu cut off Window and hid Help in portrait. All 11 categories now fit. The narrow menu uses 32 CSS-pixel buttons and wraps as needed. On the phone, tapping Window and Help opened both menus, and **Help → About CADCraft** opened a readable dialog. At 820 CSS pixels the tablet kept the app bar and CADCraft showed all categories on one row. The 1300 CSS-pixel drawing workspace retained its standard toolbar and docks.

## Draw, save, reopen and edit

1. Tap **Line**. Place two points and tap **Enter**. Tap **Circle**, then place the center and set the radius.
2. Tap **Save** and cancel the folder picker once. Tap **Save** again and select **Documents**. The prompt suggests `Drawing.dxf`. A bare name gets `.dxf`, and an explicit `.dxf` keeps one extension.
3. Close CADCraft and open the drawing from My files. A fresh disposable sign-in retrieved a drawing with one LINE and one CIRCLE. **File → Open** also opened an account DXF through the native menu.
4. Add another line and tap **Save**. A fresh sign-in retrieved one CIRCLE and two LINE records under the same filename.
5. In desktop Chromium, reopen the drawing and use **File → Export to PDF**. Chromium downloaded a one-page PDF.

The phone baseline covers two of ten workflows, basic 2D drawing and the editable DXF file cycle. The desktop checks cover those two plus PDF export. Remaining workflows for extended desktop coverage include viewport navigation, snaps and measurements, layers and properties, dimensions and annotations, reusable blocks and hatches, layouts, and exchange with other drawing formats.

## Build and checks

Run `packaging/web/package.sh` from the pinned source with the project's Rust/WASM, Trunk and font inputs. The verified `cadcraft-web-0.21.0.zip` supplies the native WASM runtime for WebOS. The WebOS viewer turns the Trunk bootstrap into a same-origin external module.

The native command `cargo test --locked -p cadcraft-ui-egui --lib` reported 328 passes and one ignored check. The menu regression covers startup at 336 CSS pixels and a transition from 1300 to 411 CSS pixels. The isolated browser replay used disposable account storage. The hosted guest replay used the same release bytes on the S10+. The deployment verified seven HTTPS assets.

For rollback, run `sudo python3 -I -B /var/backups/webos-cadcraft-phone-menu-ed31e1b4f1c6/deploy-viewer.py rollback` on box-webhost to restore viewer `60e3e542c4f9`.

## Galaxy S10+ screenshots

**Window opens from the second menu row.**

![CADCraft Window menu in portrait on the Galaxy S10+](window-portrait.png)

**About CADCraft opens from Help.**

![CADCraft About dialog in portrait on the Galaxy S10+](help-portrait.png)

**The reopened and edited DXF shows the circle and new line.**

![CADCraft account drawing after editing and saving again on the Galaxy S10+](drawing-portrait.png)
