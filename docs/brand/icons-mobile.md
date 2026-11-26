# Mobile icon set

Status: draft 0.1. The files are generated and read back, but they have not been checked on a device, in a launcher, or in a store listing. The brand rules are in [`BRAND.md`](BRAND.md). The masters are in [`logo/`](logo/).

The files live in `apps/mobile-assets/`. They are built by `apps/mobile-assets/build-icons.mjs` from `docs/brand/logo/mark.svg` and `mark-mono.svg`. Do not edit the PNG or SVG files by hand. Change the logo masters, then run the script again.

## Design rules

- **Tile.** Graphite `#1C222B`, the dark `surface.default` token. Chevron and cursor `#EA8A4E`, the dark `accent.default` token. No other colors.
- **Full-color launcher icons** keep the mark's rounded corners (radius 225 of 1024). The corners are transparent.
- **Square icons** (Play Store and iOS) have no transparency. They are flattened onto graphite, so the corner area becomes graphite. The store or the OS applies its own mask.
- **Adaptive foreground.** The chevron and cursor are centered on a 108 dp canvas. The Android safe zone is a 66 dp circle, so content must stay within 33 dp of the center. The farthest rendered point is 30.49 dp from the center, measured on the 432 px PNG. The chevron and cursor group is about 51.7 dp wide and 40.7 dp tall, from the geometry.
- **Themed (monochrome) icon.** The mark-mono tile, with the chevron and cursor cut out, is scaled to a 50 dp side. The farthest rendered point is 30.94 dp from the center, which is inside the 33 dp safe zone. It is one color, `#000000`. Only its alpha shape is used, and the launcher recolors it.

## Files

| File | Size (px) | Alpha | Use |
|---|---|---|---|
| `android/foreground.svg` | 108 x 108 dp viewBox | Transparent | Adaptive foreground master. Vector, chevron and cursor only, baked coordinates (no transforms). |
| `android/foreground-432.png` | 432 x 432 | Yes, transparent outside the glyph | Adaptive foreground at xxxhdpi. |
| `android/background.png` | 432 x 432 | No | Adaptive background, solid graphite. |
| `android/themed-monochrome.png` | 432 x 432 | Yes, single color `#000000` | Android 13+ themed icon. |
| `android/playstore-icon.png` | 512 x 512 | No, full-bleed square | Google Play listing icon. Upload it in the Play Console. It is not part of the APK. |
| `android/res/mipmap-*/ic_launcher.png` | 48, 72, 96, 144, 192 | Yes, rounded corners | Legacy launcher icons, for Android 7.1 and older. |
| `ios/appicon-1024.png` | 1024 x 1024 | No | iOS app icon, square, flattened onto graphite. |
| `ios/AppIcon.appiconset/Contents.json` | n/a | n/a | Single universal 1024 icon for an Xcode asset catalog. |
| `ios/AppIcon.appiconset/appicon-1024.png` | 1024 x 1024 | No | Same bytes as `ios/appicon-1024.png`, placed in the asset set. |

The files in `android/res/mipmap-xxxhdpi/` named `ic_launcher_foreground.png`, `ic_launcher_background.png` and `ic_launcher_monochrome.png` are copies of `foreground-432.png`, `background.png` and `themed-monochrome.png`. The script writes the copies from the masters, so they have the same bytes. Change the masters and run the script again.

## Android project layout

Copy `apps/mobile-assets/android/res/` into the app module as `app/src/main/res/`. The folder names below are the names an Android project uses.

```
res/
├─ mipmap-mdpi/ic_launcher.png           48 px
├─ mipmap-hdpi/ic_launcher.png           72 px
├─ mipmap-xhdpi/ic_launcher.png          96 px
├─ mipmap-xxhdpi/ic_launcher.png        144 px
├─ mipmap-xxxhdpi/ic_launcher.png       192 px
├─ mipmap-xxxhdpi/ic_launcher_foreground.png    432 px  (foreground-432.png)
├─ mipmap-xxxhdpi/ic_launcher_background.png    432 px  (background.png)
├─ mipmap-xxxhdpi/ic_launcher_monochrome.png    432 px  (themed-monochrome.png)
├─ mipmap-anydpi-v26/ic_launcher.xml     adaptive icon, Android 8.0 and later
└─ mipmap-anydpi-v26/ic_launcher_round.xml
```

The two XML files declare the adaptive icon with three layers: `@mipmap/ic_launcher_background`, `@mipmap/ic_launcher_foreground` and `@mipmap/ic_launcher_monochrome`. The monochrome layer is read only on Android 13 and later.

The adaptive layers are placed in `mipmap-xxxhdpi` only, since the 432 px masters match that density. If a check on a device shows a blurry or wrong layer on a lower-density screen, add the other adaptive densities (108, 162, 216 and 324 px) from `foreground.svg` and `background.png`. This is not done yet.

## iOS project layout

Copy `apps/mobile-assets/ios/AppIcon.appiconset/` into `Assets.xcassets/` of the iOS app. The set holds one 1024 px universal icon, and Xcode generates the other sizes. The icon has no alpha and no rounded corners, because iOS applies its own mask.

## Regenerate

Run from a scratch directory where `sharp` is installed. The script finds `sharp` from the current directory. The version used is 0.35.5.

```sh
mkdir -p <scratch-dir> && cd <scratch-dir>
npm i sharp@0.35.5
node /path/to/apps/mobile-assets/build-icons.mjs
```

The script takes `--out` and `--logo` if the defaults are not right. It writes all files and then reads them back. It stops with an error if a file has the wrong size, has an alpha channel where none is allowed, has a corner that is not transparent, or places the foreground or themed layer outside the 33 dp safe radius.

## Checks run

These are the results of the last run of `build-icons.mjs`.

- Sizes and alpha, read back with `sharp` metadata and raw pixels:
  - `playstore-icon.png` is 512 x 512 with no alpha.
  - `ios/appicon-1024.png` is 1024 x 1024 with no alpha, and its corner pixel is the graphite tile color.
  - `background.png` is 432 x 432 with no alpha, and every pixel is `#1C222B`.
  - `foreground-432.png` is 432 x 432 with alpha. Its corner is transparent, and its farthest opaque point is 30.49 dp from the center, inside the 33 dp safe radius.
  - `themed-monochrome.png` is 432 x 432 with alpha. Every pixel with alpha has RGB `#000000`, and its farthest opaque point is 30.94 dp from the center.
  - Each legacy `ic_launcher.png` has the size for its folder, and its corner is transparent.
- `xmllint --noout` passes for `foreground.svg` and both adaptive XML files. `Contents.json` parses as JSON.
- `foreground.svg` and `mark.svg` contain no `<text>` element and no font reference.
- A contact sheet was checked by eye in full color on dark and light backgrounds. The adaptive composition was checked against the safe circle. The grayscale check at 48 px (legacy) and 120 px (iOS) kept the chevron and the cursor distinct, so the mark stays legible without color.

## Not checked

- Rendering on real Android launchers, including the OEM mask shapes and the Android 13 themed color on a device.
- Android 7.1 and older, and Android 8.0 to 12 with the adaptive layers.
- The iOS asset catalog in Xcode, and the App Store and Play Console upload checks.
- The icon formats of other platforms, such as `.icns` for macOS or `.ico` for Windows. They are not generated here.
- Store screenshots and feature graphics. They are not part of this set.
