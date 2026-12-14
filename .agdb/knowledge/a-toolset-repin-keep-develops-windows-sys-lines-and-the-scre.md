---
type: Gotcha
title: "Checking the Toolset pin, Windows dependencies and Viewer screenshots"
description: How to preserve the Windows dependencies when moving the Toolset tag and distinguish a change in rendering from normal variation between runs.
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-14T00:45:41Z }
touches: [Cargo.lock, crates/mgv-ui/tests/screens.rs]
asks:
  - Why does cargo update -p mg-core change windows-sys in Cargo.lock?
  - How do I check that a Toolset update changes only the source entries in the lockfile?
  - Why do the Viewer screenshots differ from run to run?
  - How do I compare rendering across Toolset tags?
fingerprint: v2-b1549d000f34c617
created: 2026-12-14
author: august
---
## Check every dependency line

When updating from Toolset 5.25.0 to 5.26.0, `cargo update -p mg-core --offline` selected `windows-sys` 0.52.0 for six crates. The package names and versions stayed the same. Compare all lines against the starting lockfile to catch changes to individual dependencies. Commit `e3adebd` restored 0.60.2 for arboard and 0.61.2 for errno, os_pipe, rustix, tempfile and winapi-util.

For a tag with unchanged dependencies, update the Toolset tag in the manifest and replace the old tag and commit in the lockfile's Toolset source entries. Verify the commit against the release tag and run `cargo metadata --locked` and the test suite. If a tag needs new dependencies, review those changes separately.

## Repeat the screenshots

Two sets of 33 screenshots at 5.26.0 differed in five images. The lit models showed small pixel differences, and the gallery captured its animated model at a different time. The test advances the scene until the gallery thumbnails are ready. Compare the changed regions with a second run at the same tag before attributing differences to an update. Check the panel layout and the rendered scene separately.

The headless model, area and map outputs in the Viewer plan §10.32 were byte-identical across the two tags.
