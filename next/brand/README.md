# UTM identity

**UEFN Transaction Manager** is the full name. Use **UTM** after first mention. The number **5** identifies this development line. It does not imply that the Windows release has changed.

## The ticket

The folded U is an admission ticket. The notch on each side and the amber stub keep the shape recognizable at taskbar size. Use the full tile on an application surface. Avoid small type inside it. The upper edge of the first letter repeats the angle of the ticket in the horizontal signature.

| File | Placement |
| --- | --- |
| [utm-mark.svg](utm-mark.svg) | Master, transparent corners, square. Preferred for the site and native workspace. |
| [utm-mono.svg](utm-mono.svg) | One ink. Invert all paths together when used on a dark ground. |
| [utm-on-dark.svg](utm-on-dark.svg) · [utm-on-light.svg](utm-on-light.svg) | Horizontal signatures. All letters are original outlines. Retain the same proportions. |
| [utm-wordmark.svg](utm-wordmark.svg) | Source outlines used to compose the signature. |
| [utm.ico](utm.ico) · [utm-128.png](utm-128.png) | Windows multi-resolution icon and Linux window icon. The 4.x installer, registered identifiers and existing project placeholder asset remain independent. |

Use at least one quarter of the tile width as clear space on a cover or poster. Use the tile alone at 16–95 px. Set the full product name in adjacent text or accessible markup when a reader may be unfamiliar with UTM. Include ADEPT Interactive as publisher. A separate ADEPT insignia always uses an approved master.

## Type and color

The machine-readable source is [tokens.json](tokens.json). On campaign surfaces use Inter 720 for display, 460 for text, with tracking of −0.047 em and −0.009 em respectively. Use tabular figures for prices. The desktop uses the platform UI and monospace families for native metrics and text scaling. On dark surfaces use ice for navigation and interaction, warm amber for the price or one consequential change, mint for confirmation and rose for errors. Status, selection, errors and prices must also be identified by text, glyph or shape. Use the darker semantic colors on paper.

Use the short movement for press, hover and focus feedback. Keep the longer one for a content reveal. Preserve keyboard focus through updates. Honor operating system reduced motion and the workspace preference. The film is user-initiated and has a still cover and captions.

## Reproduction

With Python 3.11 and `resvg-py==0.5.0`, run `python brand/build.py` from `next/` to rebuild the ICO, 128 px tile and two lockups. Use `--check` to verify them. Other PNG scales go to `target/brand/`. Rust builds consume the checked-in masters without installing the design tools. Changes to the visual identity must never rewrite a project texture or a published Verse key.

This repository’s [source-available license](../../LICENSE) applies to the original art. The campaign uses Inter under the SIL Open Font License. The separate edit kit includes the license at `launch/type/OFL.txt`.
